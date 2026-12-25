//! What a message says of what's known: each fact as what the others leave
//! of it, and what they say of the values a condition is of through values
//! nobody can name.
//!
//! A `for` over `1..n` knows of its `i` that, if the iterator had another,
//! `start <= i && i < end`; that it had; that `end` is `n`; and that `1 <=
//! start`. A message says `1 <= i` and `i < n`. All of it follows from the
//! facts, and nothing here is asked of a proof.

use super::text::Names;
use super::*;
use crate::check::HashSet;

/// How often what's left of facts is taken to say more of the others.
const ROUNDS: usize = 4;
/// How many bounds may be made of those of one value with no name.
const PAIRS: usize = 16;

/// The atoms among some facts, by what they bound.
#[derive(Default)]
struct Atoms {
    /// Of a sum of terms, the greatest `k` that `sum + k <= 0` is known for.
    most: HashMap<Vec<(Var, i128)>, i128>,
    /// What's known not to be 0.
    not: HashSet<Lin>,
}

impl Atoms {
    fn of(facts: &[Formula], kinds: &[Kind]) -> Atoms {
        let mut atoms = Atoms::default();
        for f in facts {
            match f {
                Formula::Le(l) => atoms.le(l),
                Formula::Eq(l) => {
                    atoms.le(l);
                    atoms.ge(l, 0);
                }
                Formula::Not(f) => match &**f {
                    Formula::Le(l) => atoms.ge(l, 1),
                    Formula::Eq(l) => {
                        atoms.not.insert(l.clone());
                        atoms.not.extend(l.scale(-1));
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        // A `bool` that isn't 1 is 0, and one that isn't 0 is 1.
        for l in atoms.not.clone() {
            if let [(v, 1)] = l.terms.as_slice()
                && matches!(kinds.get(*v as usize), Some(Kind::Bool))
            {
                match l.k {
                    -1 => atoms.le(&Lin::var(*v)),
                    0 => atoms.ge(&Lin::var(*v), 1),
                    _ => {}
                }
            }
        }
        atoms
    }

    /// Learns that `l <= 0`.
    fn le(&mut self, l: &Lin) {
        let k = self.most.entry(l.terms.clone()).or_insert(l.k);
        *k = l.k.max(*k);
    }

    /// Learns that `l >= least`.
    fn ge(&mut self, l: &Lin, least: i128) {
        if let Some(l) = l.scale(-1).and_then(|l| l.plus(least)) {
            self.le(&l);
        }
    }

    /// The least and the greatest `l` may be, of what's known of its terms.
    fn range(&self, l: &Lin, kinds: &[Kind]) -> (Option<i128>, Option<i128>) {
        let is_bool = |v: Var| matches!(kinds.get(v as usize), Some(Kind::Bool));
        // `sum <= -k`, and of a `bool` alone, at most 1, and at least 0.
        let most = |l: &Lin| {
            let known = self.most.get(&l.terms).and_then(|k| k.checked_neg());
            let of_bool = match l.terms.as_slice() {
                [(v, 1)] if is_bool(*v) => Some(1),
                [(v, -1)] if is_bool(*v) => Some(0),
                _ => None,
            };
            (known.into_iter().chain(of_bool).min())?.checked_add(l.k)
        };
        let least = l.scale(-1).and_then(|l| most(&l)?.checked_neg());
        (least, most(l))
    }

    /// Whether `f`, an atom, is so, if the others say.
    fn decide(&self, f: &Formula, kinds: &[Kind]) -> Option<bool> {
        if let Some(so) = f.constant() {
            return Some(so);
        }
        match f {
            Formula::True => Some(true),
            Formula::False => Some(false),
            Formula::Le(l) => match self.range(l, kinds) {
                (_, Some(most)) if most <= 0 => Some(true),
                (Some(least), _) if least > 0 => Some(false),
                _ => None,
            },
            Formula::Eq(l) => match self.range(l, kinds) {
                (Some(0), Some(0)) => Some(true),
                (Some(least), _) if least > 0 => Some(false),
                (_, Some(most)) if most < 0 => Some(false),
                _ => self.not.contains(l).then_some(false),
            },
            _ => None,
        }
    }

    /// What the atoms leave of `f`, if that's not all of it.
    fn leave(&self, f: &Formula, kinds: &[Kind]) -> Option<Formula> {
        let parts = |fs: &[Formula]| {
            let left: Vec<_> = fs.iter().map(|f| self.leave(f, kinds)).collect();
            let some = left.iter().any(Option::is_some);
            let all = left.into_iter().zip(fs);
            some.then(|| all.map(|(l, f)| l.unwrap_or_else(|| f.clone())))
                .map(Iterator::collect::<Vec<_>>)
        };
        match f {
            Formula::Not(f) => self.leave(f, kinds).map(Formula::not),
            Formula::And(fs) => parts(fs).map(Formula::and),
            Formula::Or(fs) => parts(fs).map(Formula::or),
            atom => (self.decide(atom, kinds)).map(|so| match so {
                true => Formula::True,
                false => Formula::False,
            }),
        }
    }
}

fn is_atom(f: &Formula) -> bool {
    match f {
        Formula::Not(f) => is_atom(f),
        Formula::And(_) | Formula::Or(_) => false,
        _ => true,
    }
}

impl Names<'_> {
    /// What `facts` say, a part at a time and in the order they were
    /// learned: of `!more || i < n`, where `more` is known, `i < n`; of two
    /// bounds of one sum, the tighter; and last, of the values `asked`, the
    /// bounds they have through values with no name.
    pub(in crate::check::refine) fn known<'f>(
        &self,
        facts: impl IntoIterator<Item = &'f Formula>,
        asked: &[Var],
    ) -> Vec<Formula> {
        let kinds = self.kinds();
        let mut all: Vec<Formula> = (facts.into_iter().flat_map(Formula::parts))
            .map(|f| self.said_by(f))
            .collect();
        let mut atoms = Atoms::of(&all, kinds);
        for _ in 0..ROUNDS {
            if all.iter().all(is_atom) {
                break;
            }
            let mut changed = false;
            let mut left = Vec::new();
            for f in all {
                match atoms.leave(&f, kinds).filter(|_| !is_atom(&f)) {
                    Some(of_it) => {
                        changed = true;
                        left.extend_from_slice(of_it.parts());
                    }
                    None => left.push(f),
                }
            }
            all = left;
            if !changed {
                break;
            }
            atoms = Atoms::of(&all, kinds);
        }
        for l in self.through_unnamed(&all) {
            if l.vars().any(|v| asked.contains(&v)) {
                atoms.le(&l);
                all.push(Formula::Le(l));
            }
        }
        // A bound says nothing beside a tighter one, its type's own too, and
        // two that meet are an equation.
        let mut said: Vec<Formula> = Vec::new();
        for f in all {
            let f = match f {
                Formula::Le(l) if atoms.range(&l, kinds) == (Some(0), Some(0)) => {
                    let first = l.terms.first().map_or(1, |t| t.1.signum());
                    Formula::Eq(l.scale(first).unwrap_or(l))
                }
                Formula::Le(l) if atoms.most.get(&l.terms).is_some_and(|k| *k > l.k) => continue,
                Formula::Le(l) if self.of_its_type(&l) => continue,
                f => f,
            };
            if !said.contains(&f) {
                said.push(f);
            }
        }
        said
    }

    /// Is `l <= 0` what the type of its only variable says, or less?
    fn of_its_type(&self, l: &Lin) -> bool {
        let [(v, c)] = l.terms.as_slice() else {
            return false;
        };
        let Some(Kind::Int(least, most)) = self.kinds().get(*v as usize) else {
            return false;
        };
        let end = if *c > 0 { most } else { least };
        let greatest = (end.as_constant())
            .and_then(|end| end.checked_mul(*c))
            .and_then(|l_is| l_is.checked_add(l.k));
        greatest.is_some_and(|g| g <= 0)
    }

    /// The bounds that `facts` have of values with names, each made of two
    /// or more of values that have none: `1 <= i`, of `1 <= start` and
    /// `start <= i`.
    fn through_unnamed(&self, facts: &[Formula]) -> Vec<Lin> {
        // Each with whether it was made here.
        let mut bounds: Vec<(Lin, bool)> = (facts.iter())
            .filter_map(|f| match f {
                Formula::Le(l) => Some((l.clone(), false)),
                Formula::Not(f) => match &**f {
                    Formula::Le(l) => Some((l.scale(-1)?.plus(1)?, false)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let mut unnamed: Vec<Var> = (bounds.iter().flat_map(|(l, _)| l.vars()))
            .filter(|&v| !self.named(v))
            .collect();
        unnamed.sort();
        unnamed.dedup();
        for v in unnamed {
            let (of_it, mut rest): (Vec<_>, Vec<_>) =
                (bounds.into_iter()).partition(|(l, _)| l.coeff(v) != 0);
            let side = |c| of_it.iter().filter(move |(l, _)| l.coeff(v) == c);
            if side(1).count() * side(-1).count() <= PAIRS {
                for (above, _) in side(1) {
                    rest.extend(side(-1).filter_map(|(below, _)| Some((above.add(below)?, true))));
                }
            }
            bounds = rest;
        }
        (bounds.into_iter())
            .filter(|(l, made)| *made && l.as_constant().is_none())
            .map(|(l, _)| l)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const I: Var = 0;
    const N: Var = 1;
    const X: Var = 2;
    const MORE: Var = 3;
    /// With no name.
    const START: Var = 4;
    const OLD: Var = 5;

    /// Integers from 0 to 3, but for a `bool`.
    fn kinds() -> Vec<Kind> {
        let small = || Kind::Int(Lin::constant(0), Lin::constant(3));
        vec![small(), small(), small(), Kind::Bool, small(), small()]
    }

    fn names(kinds: &[Kind], of: &[(Var, &str)]) -> Names<'static> {
        let mut names = Names::new(None, kinds.to_vec().leak());
        for (v, name) in of {
            names.insert(*v, name.to_string());
        }
        names
    }

    fn sum(terms: &[(Var, i128)], k: i128) -> Lin {
        Lin {
            terms: terms.to_vec(),
            k,
        }
    }

    fn holds(f: &Formula, values: &[i128]) -> bool {
        let at = |l: &Lin| (l.terms.iter()).fold(l.k, |s, &(v, c)| s + c * values[v as usize]);
        match f {
            Formula::True => true,
            Formula::False => false,
            Formula::Le(l) => at(l) <= 0,
            Formula::Eq(l) => at(l) == 0,
            Formula::Not(f) => !holds(f, values),
            Formula::And(fs) => fs.iter().all(|f| holds(f, values)),
            Formula::Or(fs) => fs.iter().any(|f| holds(f, values)),
        }
    }

    /// What's said of `facts`, of which the goal is of `i`.
    fn said(facts: &[Formula]) -> Vec<String> {
        let kinds = kinds();
        let mut names = names(&kinds, &[(I, "i"), (N, "n"), (X, "x"), (MORE, "more")]);
        names.solve(facts);
        (names.known(facts, &[I]).iter())
            .filter_map(|f| f.text(&names))
            .collect()
    }

    #[test]
    fn a_loops_variable_has_the_bounds_of_what_it_goes_over() {
        let le = |terms: &[_], k| Formula::Le(sum(terms, k));
        // As a `for` over `1..n` learns it: `1 <= start`, that there was
        // another if `start < n`, and if so, `start <= i && i < n`.
        let more = Formula::holds(MORE);
        let facts = [
            le(&[(START, -1)], 1),
            Formula::iff(more.clone(), le(&[(N, -1), (START, 1)], 1)),
            Formula::or([
                more.clone().not(),
                Formula::and([le(&[(I, -1), (START, 1)], 0), le(&[(I, 1), (N, -1)], 1)]),
            ]),
            more,
        ];
        assert_eq!(said(&facts), ["i < n", "more", "0 < i"]);
        // Without the last, nothing's known of `i`.
        assert!(!said(&facts[..3]).contains(&"0 < i".to_string()));
    }

    #[test]
    fn of_two_bounds_the_tighter_is_said() {
        let le = |terms: &[_], k| Formula::Le(sum(terms, k));
        // `n` is at most 3 as it is, and `i` at least 0.
        let facts = [
            le(&[(I, 1)], -2),
            le(&[(I, 1)], -1),
            le(&[(N, 1)], -9),
            le(&[(I, -1)], -4),
        ];
        assert_eq!(said(&facts), ["i <= 1"]);
        let meet = [le(&[(I, 1), (N, -1)], 0), le(&[(I, -1), (N, 1)], 0)];
        assert_eq!(said(&meet), ["i == n"]);
    }

    /// What's said follows from the facts, whatever has a name; and with a
    /// name for everything, the facts follow from it: nothing's left out
    /// that isn't said by the rest, or by a type.
    #[test]
    fn generated_facts_are_said_as_they_are() {
        let kinds = kinds();
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut pick = move |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 16) as usize % n
        };
        fn formula(pick: &mut impl FnMut(usize) -> usize, depth: usize) -> Formula {
            let next = depth.saturating_sub(1);
            match if depth == 0 { 0 } else { pick(6) } {
                0..=2 => {
                    let mut terms = Vec::new();
                    for v in [I, N, X, START, OLD] {
                        if pick(3) == 0 {
                            terms.push((v, [-1, 1, -1, 1, 2][pick(5)]));
                        }
                    }
                    let l = sum(&terms, pick(5) as i128 - 2);
                    match pick(6) {
                        0..=2 => Formula::Le(l),
                        3 => Formula::Eq(l),
                        4 => Formula::holds(MORE),
                        _ => Formula::holds(MORE).not(),
                    }
                }
                3 => Formula::not(formula(pick, next)),
                4 => Formula::and([formula(pick, next), formula(pick, next)]),
                _ => Formula::or([formula(pick, next), formula(pick, next)]),
            }
        }
        let worlds: Vec<[i128; 6]> = (0..4 * 4 * 4 * 2 * 4 * 4)
            .map(|w| {
                [
                    w % 4,
                    w / 4 % 4,
                    w / 16 % 4,
                    w / 64 % 2,
                    w / 128 % 4,
                    w / 512,
                ]
            })
            .collect();
        let all = [
            (I, "i"),
            (N, "n"),
            (X, "x"),
            (MORE, "more"),
            (START, "start"),
            (OLD, "old"),
        ];
        let (mut possible, mut made, mut shorter) = (0, 0, 0);
        for round in 0..3000 {
            let facts: Vec<Formula> = (0..2 + pick(4)).map(|_| formula(&mut pick, 2)).collect();
            let true_in = |fs: &[Formula], w: &[i128]| fs.iter().all(|f| holds(f, w));
            // Every other time, two of them have no name.
            let whole = round % 2 == 0;
            let mut names = names(&kinds, if whole { &all } else { &all[..4] });
            names.solve(&facts);
            let known = names.known(&facts, &[I, N, X]);
            for w in &worlds {
                let (given, told) = (true_in(&facts, w), true_in(&known, w));
                assert!(!given || told, "{facts:?}\n{known:?}\n{w:?}");
                assert!(!whole || given == told, "{facts:?}\n{known:?}\n{w:?}");
            }
            possible += usize::from(worlds.iter().any(|w| true_in(&facts, w)));
            let size = |fs: &[Formula]| format!("{fs:?}").len();
            made += usize::from(!whole && size(&known) > size(&facts));
            shorter += usize::from(size(&known) < size(&facts));
        }
        assert!(
            possible > 1000 && made > 20 && shorter > 500,
            "{possible} {made} {shorter}"
        );
    }
}
