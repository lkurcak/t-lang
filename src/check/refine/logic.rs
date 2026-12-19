//! The logic refinements are written in, and the procedure that decides
//! what follows from what (see docs/08-refinement-types.md).
//!
//! The logic is quantifier-free linear integer arithmetic: sums of
//! variables times constants, compared with `<=` and `==`, under `&&`, `||`
//! and `!`. A `bool` is a variable that's 0 or 1. Integers are the
//! mathematical ones; that a `u8` is between 0 and 255 is a fact like any
//! other, which each variable comes with. So is that a `usize` is between
//! 0 and the greatest `usize`, which is a variable too, as how big it is
//! depends on the machine, and all the checker knows of it is that it's
//! between the greatest 32-bit and the greatest 64-bit number: so what it
//! proves, it proves of every machine. A type parameter `T: Int`'s values
//! are between two such variables, the greatest at least -1 minus the
//! least, as in every two's complement type; of a `T: Unsigned` the least
//! is 0, and of a `T: Signed` it's -1 minus the greatest (see
//! docs/11-integers.md and docs/12-bits.md). What the bitwise operators
//! give isn't linear: the logic knows only some facts of it
//! (`refine::bitwise`).
//!
//! `valid(facts, goal)` proves that the goal follows from the facts. It
//! asks the opposite question, whether the facts and the goal's negation
//! can all hold at once. Only refuting every case establishes the goal;
//! otherwise it preserves why the proof failed. Failure does not refute
//! the goal. The procedure is *sound* but *incomplete*: it only ever proves
//! true things, but not every true thing. That's what it needs to be
//! trusted for: a weaker procedure rejects more programs, never accepts a
//! wrong one.
//!
//! It splits the question into cases, one for each way the `||`s can go
//! (*disjunctive normal form*), and refutes each case, a list of linear
//! constraints, by *Fourier–Motzkin elimination*: it removes the variables
//! one at a time, replacing the constraints on one with what they say
//! about the others together, until only constants are left, which are
//! either true or false. That's exact for rational numbers. For integers
//! it rounds each constraint's constant to what integers allow (dividing
//! `2x <= 3` by 2 gives `x <= 1`, not `x <= 1.5`): Chvátal–Gomory rounding,
//! which no integer solution notices, so a contradiction it finds is a
//! real one. Some contradictions only integers have, it misses.
//!
//! Each case's atoms remember which splits they come from, and so does
//! each constraint Fourier–Motzkin derives from them: a case refuted
//! without the alternative its last split took refutes the split's other
//! cases too, which are skipped (*backjumping*, `refuted`). And a fact said
//! twice is split once, and an atom with no variables is `true` or `false`
//! where it's made. So a disjunction a proof doesn't need costs one case,
//! not a doubling (docs/61-proof-search.md). The goal's negation is split
//! first, then what's known of its variables, then of theirs, and so on:
//! a goal the facts without disjunctions prove is proved before any of
//! the facts' disjunctions is split (`valid`, docs/62-t-chess-findings.md).
//!
//! Every step is bounded: cases, constraints and the size of numbers (with
//! checked `i128` arithmetic). A constraint whose numbers don't fit is left
//! out, which only weakens what's known; going past another bound gives up,
//! which is a "maybe". Either way the answer never depends on anything but
//! the question.

use crate::fx::FxBuild;
use std::collections::{BTreeMap, HashMap};

#[cfg(test)]
mod generated_tests;

/// A variable of the logic, by number (see `Kind`).
pub(crate) type Var = u32;

/// Why a proof was not established. None of these is a counterexample:
/// even `Unproved` can be a true goal this incomplete procedure misses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    Unproved,
    Unsupported,
    /// An `old(..)` that reads further into what a parameter was than is
    /// kept of it (`Walk::settled`).
    NotKept,
    ArithmeticLimit,
    CaseLimit,
    ConstraintLimit,
}

impl Failure {
    pub(crate) fn explanation(self) -> &'static str {
        match self {
            Self::Unproved => {
                "the current proof procedure could not establish this condition from the available facts; this does not show that it is false"
            }
            Self::Unsupported => {
                "the condition could not be represented by the supported reasoning: linear arithmetic, and products of two unknowns"
            }
            Self::NotKept => {
                "an `old(..)` reads what a parameter held more than four levels down, each \
                 reference, box and struct on the way one: what was there at the call isn't kept \
                 that deep, so nothing is known of it"
            }
            Self::ArithmeticLimit => {
                "the proof exceeded the solver's checked integer arithmetic range"
            }
            Self::CaseLimit => "the proof exceeded the solver's limit of 512 cases",
            Self::ConstraintLimit => {
                "the proof exceeded the solver's limit of 400 constraints per case"
            }
        }
    }
}

/// What values a variable stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Kind {
    /// An integer from the first sum to the second: its type's least and
    /// greatest values. Each is a constant, or a sum of `Bound`s.
    Int(Lin, Lin),
    /// A `bool`: 0 or 1.
    Bool,
    /// An integer from the first constant to the second: the least or
    /// greatest value of a type whose size isn't known, a `usize` or a type
    /// parameter's.
    Bound(i128, i128),
    /// The product of two other variables, integers, the lesser numbered
    /// first: a variable as any other to the procedure, which knows of it
    /// only what `lemmas` says, from what's known of the two.
    Product(Var, Var),
    /// An integer with no range of its own: the quotient of a sum by a
    /// constant (`Walk::divide`), which the law that defines it bounds.
    Integer,
}

/// The variable for `u · v`, made if there isn't one yet. There's one for
/// each pair, so `w · h` and `h · w` are the same value.
pub(crate) fn product(kinds: &mut Vec<Kind>, u: Var, v: Var) -> Var {
    let key = Kind::Product(u.min(v), u.max(v));
    if let Some(i) = kinds.iter().position(|k| *k == key) {
        return i as Var;
    }
    kinds.push(key);
    (kinds.len() - 1) as Var
}

/// Whether fact `f` is a bound of integer variable `x` that its range can
/// say, `x <= l` or `l <= x` for a sum `l` of constants and `Bound`s: then
/// it's in `x`'s range, which is narrowed to it if `narrow` and it's
/// narrower, or it's said by the range already. So it needn't be a fact,
/// which would join every variable it bounds by the `Bound`s it names
/// (`connected_taken`).
pub(crate) fn in_range(kinds: &mut [Kind], x: Var, f: &Formula, narrow: bool) -> bool {
    let Formula::Le(l) = f else {
        return false;
    };
    let Some(&(_, c)) = l.terms.iter().find(|(v, _)| *v == x) else {
        return false;
    };
    // `c·x + rest <= 0`.
    let rest = Lin {
        terms: (l.terms.iter()).filter(|(v, _)| *v != x).copied().collect(),
        k: l.k,
    };
    if c.abs() != 1
        || rest
            .terms
            .iter()
            .any(|(v, _)| !matches!(kinds[*v as usize], Kind::Bound(..)))
    {
        return false;
    }
    let Kind::Int(lo, hi) = kinds[x as usize].clone() else {
        return false;
    };
    // `x <= -rest` or `x >= rest`.
    let Some(bound) = (if c == 1 { rest.scale(-1) } else { Some(rest) }) else {
        return false;
    };
    // How far the range's bound is inside the new one, at least, whatever
    // the `Bound`s are.
    let inside = |a: &Lin, b: &Lin| a.sub(b).and_then(|d| range_of(&d, kinds)).map(|r| r.0);
    let (kept, narrower) = match c {
        1 => (inside(&bound, &hi), inside(&hi, &bound)),
        _ => (inside(&lo, &bound), inside(&bound, &lo)),
    };
    if kept.is_some_and(|d| d >= 0) {
        return true;
    }
    if !narrow || narrower.is_none_or(|d| d < 0) {
        return false;
    }
    kinds[x as usize] = match c {
        1 => Kind::Int(lo, bound),
        _ => Kind::Int(bound, hi),
    };
    true
}

/// The least and greatest values `l` can have by its variables' ranges
/// alone, which hold of every value of them, if those are constants.
pub(crate) fn range_of(l: &Lin, kinds: &[Kind]) -> Option<(i128, i128)> {
    let (mut lo, mut hi) = (l.k, l.k);
    for &(v, c) in &l.terms {
        let (vlo, vhi) = match &kinds[v as usize] {
            Kind::Int(lo, hi) => (lo.as_constant()?, hi.as_constant()?),
            Kind::Bound(lo, hi) => (*lo, *hi),
            Kind::Bool => (0, 1),
            Kind::Product(..) | Kind::Integer => return None,
        };
        let (a, b) = (c.checked_mul(vlo)?, c.checked_mul(vhi)?);
        lo = lo.checked_add(a.min(b))?;
        hi = hi.checked_add(a.max(b))?;
    }
    Some((lo, hi))
}

/// The least and greatest values `l` can have by its variables' ranges
/// alone, as `range_of`, each if it's a constant; and of a product of two
/// variables neither of which is below zero, as the least and greatest of
/// each.
fn reach(l: &Lin, kinds: &[Kind]) -> (Option<i128>, Option<i128>) {
    let of = |v: Var| -> (Option<i128>, Option<i128>) {
        match &kinds[v as usize] {
            Kind::Int(lo, hi) => (lo.as_constant(), hi.as_constant()),
            Kind::Bound(lo, hi) => (Some(*lo), Some(*hi)),
            Kind::Bool => (Some(0), Some(1)),
            Kind::Integer => (None, None),
            Kind::Product(..) => (None, None),
        }
    };
    let (mut lo, mut hi) = (Some(l.k), Some(l.k));
    for &(v, c) in &l.terms {
        let (vlo, vhi) = match &kinds[v as usize] {
            Kind::Product(a, b) => match (of(*a), of(*b)) {
                ((Some(alo), ahi), (Some(blo), bhi)) if alo >= 0 && blo >= 0 => (
                    alo.checked_mul(blo),
                    ahi.zip(bhi).and_then(|(x, y)| x.checked_mul(y)),
                ),
                _ => (None, None),
            },
            _ => of(v),
        };
        let (least, most) = match c > 0 {
            true => (vlo, vhi),
            false => (vhi, vlo),
        };
        lo = lo
            .zip(least)
            .and_then(|(s, x)| s.checked_add(c.checked_mul(x)?));
        hi = hi
            .zip(most)
            .and_then(|(s, x)| s.checked_add(c.checked_mul(x)?));
    }
    (lo, hi)
}

/// Which bounds of each variable a proof of `goal` from `facts` may take,
/// `[lower, upper]` (what a one-way guess of a loop's gives, docs/130-one-way.md):
/// of the goal's `lin <= 0`, an upper bound of a variable its coefficient
/// is positive in and a lower one of one it's negative in, but none of one
/// the variables' ranges settle, as `v + 1 <= 256` of a `u8` `v`; of
/// `lin == 0`, both. And of a fact `lin <= 0`, which bounds `x` above if
/// its coefficient is positive by what the others add up to, below if
/// it's negative, where the proof takes that bound of `x`: those of the
/// others that bound the sum the same way. Of a product, both of each
/// factor. A fact's `and`, `or` and `not` are taken apart: what it gives
/// as one case of several, it may give.
pub(crate) fn bounds_taken(
    goal: &Formula,
    facts: &[&Formula],
    kinds: &[Kind],
) -> HashMap<Var, [bool; 2]> {
    // As `lin <= 0` each, or `lin == 0` where it's `true`.
    fn atoms(f: &Formula, negated: bool, out: &mut Vec<(Lin, bool)>) {
        match f {
            Formula::Le(l) if negated => {
                // `not (l <= 0)` is `-l + 1 <= 0`.
                if let Some(n) = l.scale(-1).and_then(|n| n.plus(1)) {
                    out.push((n, false));
                }
            }
            Formula::Le(l) => out.push((l.clone(), false)),
            Formula::Eq(l) => out.push((l.clone(), true)),
            Formula::Not(g) => atoms(g, !negated, out),
            Formula::And(fs) | Formula::Or(fs) => {
                for g in fs {
                    atoms(g, negated, out);
                }
            }
            Formula::True | Formula::False => {}
        }
    }
    let mut taken: HashMap<Var, [bool; 2]> = HashMap::new();
    let take = |taken: &mut HashMap<Var, [bool; 2]>, v: Var, upper: bool| {
        let t = taken.entry(v).or_insert([false, false]);
        let changed = !t[upper as usize];
        t[upper as usize] = true;
        changed
    };
    let mut goal_atoms = Vec::new();
    atoms(goal, false, &mut goal_atoms);
    for (l, eq) in &goal_atoms {
        let (lo, hi) = reach(l, kinds);
        if !eq && (hi.is_some_and(|h| h <= 0) || lo.is_some_and(|l| l > 0)) {
            continue;
        }
        for &(v, c) in &l.terms {
            for upper in [true, false] {
                if *eq || (c > 0) == upper {
                    take(&mut taken, v, upper);
                }
            }
        }
    }
    let mut fact_atoms = Vec::new();
    for f in facts {
        atoms(f, false, &mut fact_atoms);
    }
    // An equation is `lin <= 0` and `-lin <= 0`.
    let mut sides = Vec::new();
    for (l, eq) in fact_atoms {
        if eq && let Some(n) = l.scale(-1) {
            sides.push(n);
        }
        sides.push(l);
    }
    loop {
        let mut changed = false;
        for v in 0..kinds.len() as Var {
            if let Kind::Product(a, b) = kinds[v as usize]
                && taken.get(&v).is_some_and(|t| t[0] || t[1])
            {
                for f in [a, b] {
                    for upper in [true, false] {
                        changed |= take(&mut taken, f, upper);
                    }
                }
            }
        }
        for l in &sides {
            for &(x, cx) in &l.terms {
                // `cx · x <= -(the rest)`: an upper bound of `x` if `cx` is
                // positive, else a lower one.
                let upper = cx > 0;
                if !taken.get(&x).is_some_and(|t| t[upper as usize]) {
                    continue;
                }
                for &(y, cy) in &l.terms {
                    if y != x {
                        // `y`'s coefficient in the bound is `-cy / cx`.
                        let same = (cy > 0) != (cx > 0);
                        changed |= take(&mut taken, y, if same { upper } else { !upper });
                    }
                }
            }
        }
        if !changed {
            return taken;
        }
    }
}

/// `a · b`, if the logic has it: products of two variables, but none of
/// three. `None` too if a number gets too big; `Product` says which.
pub(crate) fn times(a: &Lin, b: &Lin, kinds: &mut Vec<Kind>) -> Result<Lin, Failure> {
    if let Some(k) = a.as_constant() {
        return b.scale(k).ok_or(Failure::ArithmeticLimit);
    }
    if let Some(k) = b.as_constant() {
        return a.scale(k).ok_or(Failure::ArithmeticLimit);
    }
    let is_product = |kinds: &[Kind], v: Var| matches!(kinds[v as usize], Kind::Product(..));
    if a.vars().chain(b.vars()).any(|v| is_product(kinds, v)) {
        return Err(Failure::Unsupported);
    }
    // (Σ ci·xi + k)(Σ dj·yj + l) = Σ ci·dj·xi·yj + l·Σ ci·xi + k·Σ dj·yj + k·l
    let limit = Failure::ArithmeticLimit;
    let mut sum = Lin::constant(a.k.checked_mul(b.k).ok_or(limit)?);
    let linear_a = Lin {
        terms: a.terms.clone(),
        k: 0,
    };
    let linear_b = Lin {
        terms: b.terms.clone(),
        k: 0,
    };
    sum = sum.add(&linear_a.scale(b.k).ok_or(limit)?).ok_or(limit)?;
    sum = sum.add(&linear_b.scale(a.k).ok_or(limit)?).ok_or(limit)?;
    for &(x, c) in &a.terms {
        for &(y, d) in &b.terms {
            let p = product(kinds, x, y);
            let term = Lin::var(p)
                .scale(c.checked_mul(d).ok_or(limit)?)
                .ok_or(limit)?;
            sum = sum.add(&term).ok_or(limit)?;
        }
    }
    Ok(sum)
}

/// A linear sum, `c1·x1 + .. + cn·xn + k`, with no zero coefficients and
/// the variables in order, so that equal sums are equal values.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Lin {
    terms: Vec<(Var, i128)>,
    k: i128,
}

impl Lin {
    pub(crate) fn constant(k: i128) -> Lin {
        Lin {
            terms: Vec::new(),
            k,
        }
    }

    pub(crate) fn var(v: Var) -> Lin {
        Lin {
            terms: vec![(v, 1)],
            k: 0,
        }
    }

    /// Its value, if it has no variables.
    pub(crate) fn as_constant(&self) -> Option<i128> {
        self.terms.is_empty().then_some(self.k)
    }

    /// The sum, as source text, if all its variables can be named.
    pub(crate) fn text(&self, name: &impl Fn(Var) -> Option<String>) -> Option<String> {
        let mut out = String::new();
        for &(v, c) in &self.terms {
            let n = name(v)?;
            let sign = if c < 0 { "-" } else { "+" };
            match (out.is_empty(), c.unsigned_abs()) {
                (true, 1) if c < 0 => out = format!("-{n}"),
                (true, 1) => out = n,
                (true, m) if c < 0 => out = format!("-{m} * {n}"),
                (true, m) => out = format!("{m} * {n}"),
                (false, 1) => out = format!("{out} {sign} {n}"),
                (false, m) => out = format!("{out} {sign} {m} * {n}"),
            }
        }
        Some(match (out.is_empty(), self.k) {
            (true, k) => k.to_string(),
            (false, 0) => out,
            (false, k) if k < 0 => format!("{out} - {}", k.unsigned_abs()),
            (false, k) => format!("{out} + {k}"),
        })
    }

    pub(crate) fn as_var(&self) -> Option<Var> {
        match self.terms.as_slice() {
            [(v, 1)] if self.k == 0 => Some(*v),
            _ => None,
        }
    }

    pub(crate) fn vars(&self) -> impl Iterator<Item = Var> + '_ {
        self.terms.iter().map(|&(v, _)| v)
    }

    /// It, with each variable `v` renamed `to(v)`: each to one no other
    /// is, so no two terms become one.
    pub(crate) fn rename(&self, to: &mut impl FnMut(Var) -> Var) -> Lin {
        Lin {
            terms: self.terms.iter().map(|&(v, c)| (to(v), c)).collect(),
            k: self.k,
        }
    }

    /// `self + other`, or `None` if a number gets too big.
    pub(crate) fn add(&self, other: &Lin) -> Option<Lin> {
        let mut terms: BTreeMap<Var, i128> = self.terms.iter().copied().collect();
        for &(v, c) in &other.terms {
            let e = terms.entry(v).or_insert(0);
            *e = e.checked_add(c)?;
        }
        Some(Lin {
            terms: terms.into_iter().filter(|&(_, c)| c != 0).collect(),
            k: self.k.checked_add(other.k)?,
        })
    }

    /// `c · self`.
    pub(crate) fn scale(&self, c: i128) -> Option<Lin> {
        if c == 0 {
            return Some(Lin::constant(0));
        }
        let terms = self
            .terms
            .iter()
            .map(|&(v, d)| Some((v, d.checked_mul(c)?)))
            .collect::<Option<_>>()?;
        Some(Lin {
            terms,
            k: self.k.checked_mul(c)?,
        })
    }

    pub(crate) fn sub(&self, other: &Lin) -> Option<Lin> {
        self.add(&other.scale(-1)?)
    }

    pub(crate) fn plus(&self, k: i128) -> Option<Lin> {
        Some(Lin {
            terms: self.terms.clone(),
            k: self.k.checked_add(k)?,
        })
    }

    fn coeff(&self, v: Var) -> i128 {
        self.terms
            .iter()
            .find(|&&(w, _)| w == v)
            .map_or(0, |&(_, c)| c)
    }

    /// `self` with `v` replaced by `by`.
    fn substitute(&self, v: Var, by: &Lin) -> Option<Lin> {
        let c = self.coeff(v);
        if c == 0 {
            return Some(self.clone());
        }
        let rest = Lin {
            terms: self
                .terms
                .iter()
                .copied()
                .filter(|&(w, _)| w != v)
                .collect(),
            k: self.k,
        };
        rest.add(&by.scale(c)?)
    }
}

/// A statement of the logic.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Formula {
    True,
    False,
    /// `lin <= 0`
    Le(Lin),
    /// `lin == 0`
    Eq(Lin),
    Not(Box<Formula>),
    And(Vec<Formula>),
    Or(Vec<Formula>),
}

impl Formula {
    /// `a <= b`, or `None` if a number gets too big.
    pub(crate) fn le(a: &Lin, b: &Lin) -> Option<Formula> {
        Some(Formula::Le(a.sub(b)?))
    }

    /// `a < b`, which for integers is `a + 1 <= b`.
    pub(crate) fn lt(a: &Lin, b: &Lin) -> Option<Formula> {
        Some(Formula::Le(a.sub(b)?.plus(1)?))
    }

    pub(crate) fn eq(a: &Lin, b: &Lin) -> Option<Formula> {
        Some(Formula::Eq(a.sub(b)?))
    }

    /// That `bool` variable `b` is true.
    pub(crate) fn holds(b: Var) -> Formula {
        // 1 - b <= 0
        Formula::Le(Lin {
            terms: vec![(b, -1)],
            k: 1,
        })
    }

    pub(crate) fn not(self) -> Formula {
        match self {
            Formula::True => Formula::False,
            Formula::False => Formula::True,
            Formula::Not(f) => *f,
            f => Formula::Not(Box::new(f)),
        }
    }

    /// What it is, if it's an atom with no variables: `0 == 0` is true.
    fn constant(&self) -> Option<bool> {
        match self {
            Formula::Le(l) => Some(l.as_constant()? <= 0),
            Formula::Eq(l) => Some(l.as_constant()? == 0),
            _ => None,
        }
    }

    /// `true` or `false` for an atom with no variables, as `and` and `or`
    /// take them: a case that can't be taken is `false`, which the proof
    /// then needs no other fact to see (`relevant`).
    fn folded(self) -> Formula {
        match self.constant() {
            Some(true) => Formula::True,
            Some(false) => Formula::False,
            None => self,
        }
    }

    pub(crate) fn and(fs: impl IntoIterator<Item = Formula>) -> Formula {
        let mut out = Vec::new();
        for f in fs {
            match f.folded() {
                Formula::True => {}
                Formula::False => return Formula::False,
                Formula::And(gs) => out.extend(gs),
                f => out.push(f),
            }
        }
        match out.len() {
            0 => Formula::True,
            1 => out.pop().expect("one"),
            _ => Formula::And(out),
        }
    }

    pub(crate) fn or(fs: impl IntoIterator<Item = Formula>) -> Formula {
        let mut out = Vec::new();
        for f in fs {
            match f.folded() {
                Formula::False => {}
                Formula::True => return Formula::True,
                Formula::Or(gs) => out.extend(gs),
                f => out.push(f),
            }
        }
        match out.len() {
            0 => Formula::False,
            1 => out.pop().expect("one"),
            _ => Formula::Or(out),
        }
    }

    /// `a ⇔ b`.
    pub(crate) fn iff(a: Formula, b: Formula) -> Formula {
        Formula::or([
            Formula::and([a.clone(), b.clone()]),
            Formula::and([a.not(), b.not()]),
        ])
    }

    /// It, with each variable `v` renamed `to(v)` (`Lin::rename`).
    pub(crate) fn rename(&self, to: &mut impl FnMut(Var) -> Var) -> Formula {
        match self {
            Formula::True => Formula::True,
            Formula::False => Formula::False,
            Formula::Le(l) => Formula::Le(l.rename(to)),
            Formula::Eq(l) => Formula::Eq(l.rename(to)),
            Formula::Not(f) => Formula::Not(Box::new(f.rename(to))),
            Formula::And(fs) => Formula::And(fs.iter().map(|f| f.rename(to)).collect()),
            Formula::Or(fs) => Formula::Or(fs.iter().map(|f| f.rename(to)).collect()),
        }
    }

    pub(crate) fn vars(&self, out: &mut Vec<Var>) {
        match self {
            Formula::True | Formula::False => {}
            Formula::Le(l) | Formula::Eq(l) => out.extend(l.vars()),
            Formula::Not(f) => f.vars(out),
            Formula::And(fs) | Formula::Or(fs) => fs.iter().for_each(|f| f.vars(out)),
        }
    }

    /// A source-level condition, if all its values can be named here.
    /// Formatting uses magnitudes, so even i128::MIN needs no negation.
    pub(crate) fn text(&self, name: &impl Fn(Var) -> Option<String>) -> Option<String> {
        self.text_bounded(name, &mut 80)
    }

    fn text_bounded(
        &self,
        name: &impl Fn(Var) -> Option<String>,
        budget: &mut usize,
    ) -> Option<String> {
        *budget = budget.checked_sub(1)?;
        Some(match self {
            Self::True => "true".into(),
            Self::False => "false".into(),
            Self::Le(l) | Self::Eq(l) => {
                *budget = budget.checked_sub(l.terms.len())?;
                if let Some(k) = l.as_constant() {
                    return Some(
                        (if matches!(self, Self::Le(_)) {
                            k <= 0
                        } else {
                            k == 0
                        })
                        .to_string(),
                    );
                }
                let strict = matches!(self, Self::Le(_)) && l.k == 1;
                let (mut left, mut right) = (Vec::new(), Vec::new());
                for &(v, c) in &l.terms {
                    let n = name(v)?;
                    let term = match c.unsigned_abs() {
                        1 => n,
                        c => format!("{c} * {n}"),
                    };
                    if c > 0 {
                        left.push(term)
                    } else {
                        right.push(term)
                    }
                }
                if l.k != 0 && !strict {
                    if left.is_empty() && !right.is_empty() {
                        left.push(l.k.to_string())
                    } else if l.k > 0 {
                        right.push(format!("-{}", l.k))
                    } else {
                        right.push(l.k.unsigned_abs().to_string())
                    }
                }
                let side = |xs: Vec<String>| {
                    if xs.is_empty() {
                        "0".into()
                    } else {
                        xs.join(" + ").replace(" + -", " - ")
                    }
                };
                let op = if strict {
                    "<"
                } else if matches!(self, Self::Le(_)) {
                    "<="
                } else {
                    "=="
                };
                format!("{} {op} {}", side(left), side(right))
            }
            Self::Not(f) => {
                let text = f.text_bounded(name, budget)?;
                if text == "true" {
                    return Some("false".into());
                }
                if text == "false" {
                    return Some("true".into());
                }
                match &**f {
                    Self::Eq(_) => text.replace(" == ", " != "),
                    Self::Le(l) if l.k == 1 => text.replace(" < ", " >= "),
                    Self::Le(_) => text.replace(" <= ", " > "),
                    _ => format!("!({text})"),
                }
            }
            Self::And(fs) | Self::Or(fs) => {
                let and = matches!(self, Self::And(_));
                let (identity, stop) = if and {
                    ("true", "false")
                } else {
                    ("false", "true")
                };
                let mut parts = Vec::new();
                for f in fs {
                    let text = f.text_bounded(name, budget)?;
                    if text == stop {
                        return Some(text);
                    }
                    if text != identity {
                        parts.push(if matches!(f, Self::And(_) | Self::Or(_)) {
                            format!("({text})")
                        } else {
                            text
                        });
                    }
                }
                if parts.is_empty() {
                    identity.into()
                } else {
                    parts.join(if and { " && " } else { " || " })
                }
            }
        })
    }

    /// The same statement with negations only on atoms, and those turned
    /// into atoms too: `!(l <= 0)` is `-l + 1 <= 0`, for integers, and
    /// `!(l == 0)` is `l < 0 || l > 0`. `None` if a number gets too big.
    fn nnf(&self, negate: bool) -> Option<Formula> {
        Some(match (self, negate) {
            (Formula::True, false) | (Formula::False, true) => Formula::True,
            (Formula::True, true) | (Formula::False, false) => Formula::False,
            (Formula::Le(l), n) if l.terms.is_empty() => {
                if (l.k <= 0) != n {
                    Formula::True
                } else {
                    Formula::False
                }
            }
            (Formula::Eq(l), n) if l.terms.is_empty() => {
                if (l.k == 0) != n {
                    Formula::True
                } else {
                    Formula::False
                }
            }
            (Formula::Le(l), false) => Formula::Le(l.clone()),
            (Formula::Le(l), true) => Formula::Le(l.scale(-1)?.plus(1)?),
            (Formula::Eq(l), false) => Formula::Eq(l.clone()),
            (Formula::Eq(l), true) => {
                Formula::or([Formula::Le(l.plus(1)?), Formula::Le(l.scale(-1)?.plus(1)?)])
            }
            (Formula::Not(f), n) => f.nnf(!n)?,
            (Formula::And(fs), false) | (Formula::Or(fs), true) => {
                let v = fs
                    .iter()
                    .map(|f| f.nnf(negate))
                    .collect::<Option<Vec<_>>>()?;
                match Formula::and(v) {
                    Formula::And(gs) => Formula::And(dedup(gs)),
                    f => f,
                }
            }
            (Formula::And(fs), true) | (Formula::Or(fs), false) => {
                let v = fs
                    .iter()
                    .map(|f| f.nnf(negate))
                    .collect::<Option<Vec<_>>>()?;
                match Formula::or(v) {
                    Formula::Or(gs) => Formula::Or(dedup(gs)),
                    f => f,
                }
            }
        })
    }
}

/// `fs`, each said once, in order; hashed in place, not copied, as each
/// may be big.
fn dedup(fs: Vec<Formula>) -> Vec<Formula> {
    let mut seen = std::collections::HashSet::new();
    let first: Vec<bool> = fs.iter().map(|f| seen.insert(f)).collect();
    drop(seen);
    (fs.into_iter().zip(first))
        .filter_map(|(f, first)| first.then_some(f))
        .collect()
}

/// The most cases `valid` looks at before giving up.
const MAX_CASES: usize = 512;

thread_local! {
    /// How much `valid` has done on this thread (`work`).
    static WORK: std::cell::Cell<Work> =
        const { std::cell::Cell::new(Work { refutations: 0, cases: 0, carried: 0 }) };
}

/// How much checking refinements has done on this thread: how many
/// conjunctions Fourier–Motzkin was run on, how many cases were looked at,
/// and how big the carried refinements said of values were, summed over
/// each time one was (`targs`). Each is what the program asked, not how
/// fast the machine is, so tests can bound them (`tests/proof_work.rs`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Work {
    pub refutations: u64,
    pub cases: u64,
    pub carried: u64,
}

/// What's been done on this thread since it started.
pub fn work() -> Work {
    WORK.with(|w| w.get())
}

pub(super) fn count(f: impl FnOnce(&mut Work)) {
    WORK.with(|w| {
        let mut v = w.get();
        f(&mut v);
        w.set(v);
    })
}

/// The most constraints one case may grow to while variables are
/// eliminated.
const MAX_CONSTRAINTS: usize = 400;

/// Proves `goal` from `facts`, where variable `v` is of kind `kinds[v]`.
/// Only `Ok(())` establishes it; an error never establishes its negation.
#[cfg(test)]
pub(crate) fn valid(facts: &[Formula], goal: &Formula, kinds: &[Kind]) -> Result<(), Failure> {
    let facts: Vec<&Formula> = facts.iter().collect();
    valid_in(&facts, goal, kinds, &mut Contradictions::default())
}

/// `valid`, asking `contradictory` of each group of facts only once while
/// `known` knows its answer: a walk keeps one, and asks of the facts it
/// has so far, which grow along a path and are mostly the same from one
/// proof to the next.
pub(crate) fn valid_in(
    facts: &[&Formula],
    goal: &Formula,
    kinds: &[Kind],
    known: &mut Contradictions,
) -> Result<(), Failure> {
    let (parts, layer, taken) = connected_taken(facts, goal, kinds);
    let failed = match from_connected(parts, layer, goal, kinds) {
        Ok(()) => return Ok(()),
        Err(failed) => failed,
    };
    // The facts left out can be made true on their own, unless they're
    // contradictory: then no run gets here, and every goal holds here
    // (lemma P3a of docs/81-contradictions-and-fn-types.md). Each group of them that
    // shares variables can be made true apart from the others, so they're
    // contradictory if one group is (P3b), and each is tried on its own.
    // Only once the goal's own facts fail: a proof is the same as before
    // wherever it was found then.
    let rest: Vec<&Formula> = (facts.iter().zip(&taken))
        .filter(|&(_, &t)| !t)
        .map(|(&f, _)| f)
        .collect();
    known.products_now(kinds);
    for group in components(&rest, kinds) {
        if known.contradictory(&group, kinds) {
            return Ok(());
        }
    }
    Err(failed)
}

/// What `contradictory` said of each group of facts it was asked of, by
/// what the group says. Each answer is what it would say again, while
/// `kinds` has the same products: what it says depends only on the
/// group's facts, the kinds of their variables, which never change, and
/// which products there are, as a lemma names the product of two
/// variables by the one `kinds` has if it has one (`product`), and a
/// product is a variable whose number may order the elimination. A
/// variable made since is greater than every one before, as one
/// `contradictory` makes for a product is, so no other order changes.
#[derive(Default, Clone)]
pub(crate) struct Contradictions {
    /// How many products `kinds` had when these were said.
    products: usize,
    /// Each group, by its hash, with what was said of it.
    said: HashMap<u64, Vec<(Vec<Formula>, bool)>>,
}

impl Contradictions {
    /// Forgets what was said, if `kinds` has another number of products
    /// than when it was. Products are only ever added.
    fn products_now(&mut self, kinds: &[Kind]) {
        let n = (kinds.iter())
            .filter(|k| matches!(k, Kind::Product(..)))
            .count();
        if n != self.products {
            self.products = n;
            self.said.clear();
        }
    }

    /// `contradictory(group, kinds)`, said once of each group.
    fn contradictory(&mut self, group: &[&Formula], kinds: &[Kind]) -> bool {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        group.hash(&mut h);
        let key = h.finish();
        let same =
            |g: &[Formula]| g.len() == group.len() && g.iter().zip(group).all(|(a, b)| a == *b);
        let found = (self.said.get(&key)).and_then(|gs| gs.iter().find(|(g, _)| same(g)));
        if let Some(&(_, said)) = found {
            return said;
        }
        let said = contradictory(group, kinds);
        let owned = group.iter().map(|&f| f.clone()).collect();
        self.said.entry(key).or_default().push((owned, said));
        said
    }
}

/// Is the conjunction of `facts` false, whatever its variables are? Only
/// `true` establishes it: running out of cases or arithmetic says `false`.
fn contradictory(facts: &[&Formula], kinds: &[Kind]) -> bool {
    let Some(known) = Formula::and(facts.iter().map(|&f| f.clone())).nnf(false) else {
        return false;
    };
    let mut todo: Vec<(Formula, Deps)> = match known {
        Formula::And(fs) => fs.into_iter().map(|f| (f, 0)).collect(),
        f => vec![(f, 0)],
    };
    let mut cases = 0;
    let mut kinds = kinds.to_vec();
    matches!(
        refuted(&mut todo, &mut Vec::new(), &mut kinds, &mut cases, 0, false),
        Ok(Some(_))
    )
}

/// `facts` in groups that share no variable, a product sharing its
/// factors' (as in `connected`), each in their original order, the groups
/// in the order of their first facts.
fn components<'a>(facts: &[&'a Formula], kinds: &[Kind]) -> Vec<Vec<&'a Formula>> {
    // Union–find over the facts: two are in one group if they share a
    // variable.
    let mut parent: Vec<usize> = (0..facts.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut owner: HashMap<Var, usize> = HashMap::new();
    for (i, f) in facts.iter().enumerate() {
        let mut vs = Vec::new();
        f.vars(&mut vs);
        with_factors(&mut vs, kinds);
        for v in vs {
            match owner.get(&v) {
                Some(&j) => {
                    let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                    parent[a.max(b)] = a.min(b);
                }
                None => {
                    owner.insert(v, i);
                }
            }
        }
    }
    let mut groups: Vec<Vec<&Formula>> = Vec::new();
    let mut index: HashMap<usize, usize> = HashMap::new();
    for (i, f) in facts.iter().enumerate() {
        let r = root(&mut parent, i);
        let g = *index.entry(r).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[g].push(f);
    }
    groups
}

/// `vs`, with the factors of each product in it, and theirs, and so on.
fn with_factors(vs: &mut Vec<Var>, kinds: &[Kind]) {
    let mut i = 0;
    while i < vs.len() {
        if let Some(Kind::Product(u, v)) = kinds.get(vs[i] as usize) {
            vs.extend([*u, *v]);
        }
        i += 1;
    }
}

/// `valid`, from the facts `connected` to the goal, `parts`.
fn from_connected(
    parts: Vec<&Formula>,
    layer: HashMap<Var, usize>,
    goal: &Formula,
    kinds: &[Kind],
) -> Result<(), Failure> {
    let known = Formula::and(parts.into_iter().cloned())
        .nnf(false)
        .ok_or(Failure::ArithmeticLimit)?;
    let denied = goal.nnf(true).ok_or(Failure::ArithmeticLimit)?;
    // What's split on first is what the goal says, then what's said of its
    // variables, then of theirs, and so on (`refuted` splits the last
    // disjunction first): a proof that needs none of the facts'
    // disjunctions needs none of their cases.
    let mut known = match known {
        Formula::And(fs) => fs,
        f => vec![f],
    };
    let distance = |f: &Formula| {
        let mut vs = Vec::new();
        f.vars(&mut vs);
        vs.iter()
            .filter_map(|v| layer.get(v))
            .min()
            .copied()
            .unwrap_or(0)
    };
    known.sort_by_key(|f| std::cmp::Reverse(distance(f)));
    let mut todo: Vec<(Formula, Deps)> = known.into_iter().map(|f| (f, 0)).collect();
    todo.push((denied, 0));
    let mut cases = 0;
    let mut kinds = kinds.to_vec();
    match refuted(&mut todo, &mut Vec::new(), &mut kinds, &mut cases, 0, false)? {
        Some(_) => Ok(()),
        None => Err(Failure::Unproved),
    }
}

/// Facts connected to the goal by shared variables, in their original
/// order. Used both by the proof and its explanation.
pub(crate) fn relevant<'a>(
    facts: &'a [Formula],
    goal: &Formula,
    kinds: &[Kind],
) -> Vec<&'a Formula> {
    connected(facts, goal, kinds).0
}

/// The facts `relevant` gives, and how far each variable they mention is
/// from the goal: 0 if the goal mentions it, 1 if a fact mentioning one
/// of those does, and so on.
fn connected<'a>(
    facts: &'a [Formula],
    goal: &Formula,
    kinds: &[Kind],
) -> (Vec<&'a Formula>, HashMap<Var, usize>) {
    let facts: Vec<&Formula> = facts.iter().collect();
    let (facts, layer, _) = connected_taken(&facts, goal, kinds);
    (facts, layer)
}

/// `connected`, and which of `facts` it took.
fn connected_taken<'a>(
    facts: &[&'a Formula],
    goal: &Formula,
    kinds: &[Kind],
) -> (Vec<&'a Formula>, HashMap<Var, usize>, Vec<bool>) {
    // Only the facts that share variables with the goal, or with facts that
    // do, and so on, can matter to a proof from them: the rest can be made
    // true on their own, unless they're contradictory, which `valid` asks
    // only when this fails. A fact with no variables at all, `false` on a
    // path that can't be taken, matters by itself. A product shares its
    // factors' variables: what bounds them bounds it (`lemmas`).
    let mut wanted = Vec::new();
    goal.vars(&mut wanted);
    with_factors(&mut wanted, kinds);
    let vars_of: Vec<Vec<Var>> = facts
        .iter()
        .map(|f| {
            let mut vs = Vec::new();
            f.vars(&mut vs);
            with_factors(&mut vs, kinds);
            vs
        })
        .collect();
    let mut taken = vec![false; facts.len()];
    let mut layer: HashMap<Var, usize> = HashMap::new();
    // Layer by layer: the facts that mention a variable of the layers so
    // far give the next one. A fact is taken at the depth after its
    // nearest variable's, so the facts of each new variable are looked at
    // once, when it's in a layer, and each fact once it's taken; one with
    // no variables is in the first.
    let mut mention: HashMap<Var, Vec<usize>> = HashMap::new();
    for (i, vs) in vars_of.iter().enumerate() {
        for &v in vs {
            mention.entry(v).or_default().push(i);
        }
    }
    let mut frontier = Vec::new();
    for &v in &wanted {
        if layer.insert(v, 0).is_none() {
            frontier.push(v);
        }
    }
    for (i, vs) in vars_of.iter().enumerate() {
        taken[i] = vs.is_empty();
    }
    for depth in 1.. {
        let mut next = Vec::new();
        for v in &frontier {
            for &i in mention.get(v).into_iter().flatten() {
                if !taken[i] {
                    taken[i] = true;
                    next.extend(vars_of[i].iter().copied());
                }
            }
        }
        frontier.clear();
        for v in next {
            if let std::collections::hash_map::Entry::Vacant(e) = layer.entry(v) {
                e.insert(depth);
                frontier.push(v);
            }
        }
        if frontier.is_empty() {
            break;
        }
    }
    let kept = facts
        .iter()
        .zip(&taken)
        .filter(|&(_, &t)| t)
        .map(|(&f, _)| f)
        .collect();
    (kept, layer, taken)
}

/// The most lemmas `lemmas` adds to one proof.
const MAX_LEMMAS: usize = 64;

/// How many lemmas deep `lemmas` goes: a product a lemma makes gets lemmas
/// of its own, and so on, this many times.
const MAX_DEPTH: usize = 2;

/// The most factors of unknown sign `lemmas` splits a proof on.
const MAX_SPLITS: usize = 3;

/// Facts about the products in a case, a conjunction of `atoms`, each
/// true of every integer, so adding them proves nothing false: for a
/// product `u · v` and a bound `u <= L` among the atoms, if the atoms
/// prove `v >= 0` then `u · v <= L · v`, and if they prove `v <= 0` then
/// `u · v >= L · v`; the same for `u >= L`, `u == L`, the constant bounds
/// of `u`'s type, and with `u` and `v` swapped. `L · v` is expanded, which
/// may make products the logic hadn't had (in `kinds`), but not of three
/// variables: those lemmas are left out. A square isn't negative. For a
/// factor of unknown sign, the case is split on its sign, into one where
/// it's at least 0 and one where it's at most 0, but only for the first
/// few: each doubles the cases.
///
/// The bounds are the atoms', never other lemmas'. A product a lemma makes
/// gets lemmas too, `MAX_DEPTH` deep, and there are at most `MAX_LEMMAS`,
/// those of bounds of the fewest variables where there are more (`plan`):
/// so it ends, and the answer depends on nothing but the question.
///
/// Each lemma comes with the splits of the atoms it follows from: the
/// bound's, the sign's (what refuted the other sign), and the equations'
/// that make a variable equal to a factor; a type's bounds and a square's
/// sign hold of every case, and depend on none. A lemma holds in every
/// case that has those atoms, so a refutation that uses it holds in every
/// case that agrees with this one on those splits, and `refuted` may skip
/// the rest (lemma L4 of docs/61-proof-search.md). Given all of the
/// atoms' splits, as they once were, a case refuted only with a lemma
/// skipped nothing, and a failed proof looked at every case its limit
/// allowed.
fn lemmas(
    atoms: &[(Formula, Deps)],
    kinds: &mut Vec<Kind>,
    by_class: bool,
) -> Vec<(Formula, Deps)> {
    let mut vars = Vec::new();
    for (f, _) in atoms {
        f.vars(&mut vars);
    }
    let congruent = congruences(atoms, kinds);
    // The factors of each product in the atoms.
    let mut products: Vec<(Var, Var)> = Vec::new();
    for &p in &vars {
        if let Kind::Product(u, v) = kinds[p as usize]
            && !products.contains(&(u, v))
        {
            products.push((u, v));
        }
    }
    if products.is_empty() {
        return congruent;
    }
    // `by_class`: the others each variable is equal to, by the atoms'
    // equations, whose bounds bound it too, and the splits of those
    // equations. A `for` knows its item is below the iterator's `end()`,
    // which is equal to the `n` of `0..n`, not below `n` itself (lemma P1
    // of docs/128-step-by.md). With none of a product's factors equal to
    // another variable, there's nothing to add.
    let mut same: HashMap<Var, (Vec<Var>, Deps)> = HashMap::new();
    if by_class {
        let mut classes = Classes::of(atoms, &vars);
        let mut keys: Vec<Var> = classes.parent.keys().copied().collect();
        keys.sort_unstable();
        let mut members: BTreeMap<Var, Vec<Var>> = BTreeMap::new();
        for v in keys {
            let r = classes.root(v);
            members.entry(r).or_default().push(v);
        }
        for (r, class) in members.iter().filter(|(_, c)| c.len() > 1) {
            let d = classes.deps(*r);
            for &v in class {
                let others = class.iter().copied().filter(|&w| w != v).collect();
                same.insert(v, (others, d));
            }
        }
        if !(products.iter()).any(|&(u, v)| same.contains_key(&u) || same.contains_key(&v)) {
            return Vec::new();
        }
    }
    // The bounds the atoms state of each factor: (`L`, which way, the
    // splits it depends on), with `Ordering::Less` for `u <= L`. Those of
    // a variable equal to it come after its own and its type's, so a case
    // with no such equation has the lemmas it had.
    use std::cmp::Ordering::{self, Equal, Greater, Less};
    let bounds = |u: Var, kinds: &[Kind]| -> Vec<(Lin, Ordering, Deps)> {
        let mut out = Vec::new();
        let (class, class_deps) = match same.get(&u) {
            Some((c, d)) => (&c[..], *d),
            None => (&[][..], 0),
        };
        // The bounds the atoms state of `w`: of `u`'s class, if it's
        // equal to `u`, by the class's equations, `by`. One in terms of
        // the class, as `u == w` is, says nothing the class doesn't: `u ·
        // v == w · v` holds of every pair of a class, by its being a class.
        let of = |w: Var, by: Deps, out: &mut Vec<(Lin, Ordering, Deps)>| {
            for (a, d) in atoms {
                let (Formula::Le(l) | Formula::Eq(l)) = a else {
                    continue;
                };
                // c·w + rest <= 0, c = ±1: w <= -rest, or w >= rest.
                let c = l.coeff(w);
                if c != 1 && c != -1 {
                    continue;
                }
                let Some(rest) = Lin::var(w).scale(c).and_then(|cw| l.sub(&cw)) else {
                    continue;
                };
                if rest.coeff(u) != 0 || class.iter().any(|&x| rest.coeff(x) != 0) {
                    continue;
                }
                let Some(bound) = rest.scale(-c) else {
                    continue;
                };
                let way = match (a, c) {
                    (Formula::Eq(_), _) => Equal,
                    (_, 1) => Less,
                    _ => Greater,
                };
                out.push((bound, way, d | by));
            }
        };
        of(u, 0, &mut out);
        let range = match &kinds[u as usize] {
            Kind::Int(lo, hi) => (lo.as_constant(), hi.as_constant()),
            Kind::Bound(lo, hi) => (Some(*lo), Some(*hi)),
            _ => (None, None),
        };
        if let Some(lo) = range.0 {
            out.push((Lin::constant(lo), Greater, 0));
        }
        if let Some(hi) = range.1 {
            out.push((Lin::constant(hi), Less, 0));
        }
        for &w in class.iter().rev() {
            of(w, class_deps, &mut out);
        }
        out
    };
    // The sign the atoms prove of a factor, and the splits of the atoms
    // that prove it: `v >= 0` if they can't hold with `v <= -1`.
    let sign = |v: Var, kinds: &[Kind]| -> Option<(Ordering, Deps)> {
        let x = Lin::var(v);
        let with = |f: Formula| {
            let mut all = atoms.to_vec();
            all.push((f, 0));
            match impossible(&all, kinds) {
                Ok(Some(d)) => Some(d),
                _ => None,
            }
        };
        if let Some(d) = with(Formula::Le(x.plus(1)?)) {
            Some((Greater, d))
        } else {
            with(Formula::Le(x.scale(-1)?.plus(1)?)).map(|d| (Less, d))
        }
    };
    // Which lemmas are made, and in what order.
    let mut known = Known {
        bounds: HashMap::new(),
        of: &bounds,
    };
    let made = plan(&products, &mut known, kinds);
    // By the factor `b` they're about: the lemmas that hold if `b >= 0`,
    // and those that hold if `b <= 0`. Those that hold either way are
    // `out`, with the products the atoms' equations make equal.
    type Lemmas = Vec<(Formula, Deps)>;
    let mut out = congruent;
    let mut by_sign: BTreeMap<Var, (Lemmas, Lemmas)> = BTreeMap::new();
    for m in made {
        match m {
            Made::Square(u) => {
                // A square isn't negative.
                let pv = Lin::var(product(kinds, u, u));
                out.extend(Formula::le(&Lin::constant(0), &pv).map(|f| (f, 0)));
            }
            Made::Times { of, a, b, i } => {
                let (bound, way, d) = &known.bounds[&a][i];
                // a <= L and b >= 0 give a·b <= L·b; b <= 0 turns it round.
                let Ok(lb) = times(bound, &Lin::var(b), kinds) else {
                    continue;
                };
                let pv = Lin::var(product(kinds, of.0, of.1));
                let with = |f: Option<Formula>| f.map(|f| (f, *d));
                let (pos, neg) = by_sign.entry(b).or_default();
                match way {
                    Equal => out.extend(with(Formula::eq(&pv, &lb))),
                    Less => {
                        pos.extend(with(Formula::le(&pv, &lb)));
                        neg.extend(with(Formula::le(&lb, &pv)));
                    }
                    Greater => {
                        pos.extend(with(Formula::le(&lb, &pv)));
                        neg.extend(with(Formula::le(&pv, &lb)));
                    }
                }
            }
        }
    }
    // A factor whose sign the facts don't say is split on, into the case
    // where it's at least 0 and the one where it's at most 0, but only for
    // the first few: each doubles the cases. The split holds where the
    // bounds of both its sides do.
    let mut splits = 0;
    for (b, (pos, neg)) in by_sign {
        match sign(b, kinds) {
            Some((Greater, s)) => out.extend(pos.into_iter().map(|(f, d)| (f, d | s))),
            Some((_, s)) => out.extend(neg.into_iter().map(|(f, d)| (f, d | s))),
            None if splits < MAX_SPLITS => {
                splits += 1;
                let zero = Lin::constant(0);
                let x = Lin::var(b);
                let (Some(nonneg), Some(nonpos)) = (Formula::le(&zero, &x), Formula::le(&x, &zero))
                else {
                    continue;
                };
                let d = pos.iter().chain(&neg).fold(0, |d, (_, e)| d | e);
                let side = |first: Formula, rest: Lemmas| {
                    Formula::and(std::iter::once(first).chain(rest.into_iter().map(|(f, _)| f)))
                };
                out.push((Formula::or([side(nonneg, pos), side(nonpos, neg)]), d));
            }
            None => {}
        }
    }
    out
}

/// A bound a case states of a factor: `L`, which way (`Less` for `u <=
/// L`), and the splits it depends on.
type Bound = (Lin, std::cmp::Ordering, Deps);

/// Each factor's bounds, as `lemmas` finds them, found once.
struct Known<'a> {
    bounds: HashMap<Var, Vec<Bound>>,
    of: &'a dyn Fn(Var, &[Kind]) -> Vec<Bound>,
}

impl Known<'_> {
    fn of(&mut self, u: Var, kinds: &[Kind]) -> &[Bound] {
        let of = self.of;
        self.bounds.entry(u).or_insert_with(|| of(u, kinds))
    }
}

/// A lemma `lemmas` makes: that the square of `u` isn't negative, or of
/// the product of `of`, its factor `a`'s `i`th bound, `a <= L`, times the
/// other factor, `b`.
#[derive(Clone, Copy)]
enum Made {
    Square(Var),
    Times {
        of: (Var, Var),
        a: Var,
        b: Var,
        i: usize,
    },
}

/// Which lemmas `lemmas` makes of the products `first`, by their factors,
/// and in what order.
///
/// Every one there is, if there are at most `MAX_LEMMAS`: the products in
/// turn, each factor's bounds in the order `bounds` gives them, and a
/// product a lemma makes after those before it, as `L · b` for an `L`
/// that names another factor: `h.width() == g.width()` and `g.width() ==
/// 2` say what `h.width() * h.height()` is only in two steps.
///
/// Past that, those of bounds of the fewest variables first: a lemma's
/// class is the most variables of its bound and of the bounds of the
/// lemmas that made its product, one at least, an equation's counted as
/// one, and the classes come one after another, each in the order above.
/// So a case whose inequalities are each of one variable or none has the
/// lemmas it had, the first `MAX_LEMMAS`, and an inequality of more
/// variables can't push one of them out. One did: a guess of a loop that
/// bounds `a` by `a₀ + m₀ - it.most()` made products of `m₀` and of
/// `it.most()` with what `a` was multiplied by, whose lemmas took all 64
/// before those of `b >= b₀` and `b₀ == 1`, which a case without the
/// guess had room for (`halves` in docs/130-one-way.md). An equation is
/// what a product most often needs, as t-mnist's `rows == end - start` of
/// a matrix whose length is `rows * cols`, and a guess is never one: an
/// equation of two variables after the inequalities of one refused it.
///
/// Not by the variables a lemma's path brings in, added up: then the
/// constant bounds of the products the first lemmas made, mostly their
/// types', came before bounds of one variable of those in the atoms,
/// spreading the lemmas over half as many products again, which proved
/// nothing more and took a third longer (D9 of docs/130-one-way.md).
fn plan(first: &[(Var, Var)], known: &mut Known, kinds: &[Kind]) -> Vec<Made> {
    let (made, more) = in_order(first, known, kinds, false);
    match more {
        true => in_order(first, known, kinds, true).0,
        false => made,
    }
}

/// The lemmas of `first`, in the order `plan` says, all of one class
/// unless `by_class`; and whether there were more than `MAX_LEMMAS`, one
/// of which had an inequality of more than one variable, so that by class
/// they would be others.
fn in_order(
    first: &[(Var, Var)],
    known: &mut Known,
    kinds: &[Kind],
    by_class: bool,
) -> (Vec<Made>, bool) {
    // As `times` says: a lemma of a bound or a factor that's a product
    // would make a product of three.
    let is_product = |v: Var| matches!(kinds[v as usize], Kind::Product(..));
    // What's next: by class, then in the order found, with how deep its
    // product is, the product, and the lemma's `a`, `b` and bound. A
    // product's square comes as its turn does, before its lemmas, even
    // past the limit.
    use std::cmp::Reverse;
    type Next = Reverse<(usize, usize, usize, (Var, Var), Option<(Var, Var, usize)>)>;
    let mut next: std::collections::BinaryHeap<Next> = Default::default();
    let mut products: Vec<(Var, Var)> = Vec::new();
    let mut found = 0;
    let mut wider = false;
    // Product `p`, made `depth` lemmas deep by one of class `class`, if
    // it isn't there yet.
    let mut add = |p: (Var, Var),
                   depth: usize,
                   class: usize,
                   known: &mut Known,
                   next: &mut std::collections::BinaryHeap<Next>| {
        if products.contains(&p) {
            return;
        }
        products.push(p);
        let (u, v) = p;
        if u == v {
            next.push(Reverse((class, found, depth, p, None)));
            found += 1;
        }
        for (a, b) in [(u, v), (v, u)] {
            for (i, (bound, way, _)) in known.of(a, kinds).iter().enumerate() {
                if is_product(b) || bound.vars().any(is_product) {
                    continue;
                }
                let n = match way {
                    std::cmp::Ordering::Equal => 1,
                    _ => bound.vars().count(),
                };
                wider |= n > 1;
                let c = match by_class {
                    true => class.max(n).max(1),
                    false => 1,
                };
                next.push(Reverse((c, found, depth, p, Some((a, b, i)))));
                found += 1;
            }
            if u == v {
                break;
            }
        }
    };
    for &p in first {
        add(p, 0, 1, known, &mut next);
    }
    // The variable each product will be, as `times` makes them in the
    // order the lemmas are, numbered after those there are; the products
    // a lemma makes come in the order of their variables, as `L · b`'s.
    let mut numbers: HashMap<(Var, Var), usize> = HashMap::new();
    let mut fresh = kinds.len();
    let mut number = |w: (Var, Var)| -> usize {
        *numbers.entry(w).or_insert_with(|| {
            let key = Kind::Product(w.0, w.1);
            kinds.iter().position(|k| *k == key).unwrap_or_else(|| {
                fresh += 1;
                fresh - 1
            })
        })
    };
    let mut made = Vec::new();
    let mut count = 0;
    let mut more = false;
    while let Some(Reverse((class, _, depth, p, lemma))) = next.pop() {
        let Some((a, b, i)) = lemma else {
            made.push(Made::Square(p.0));
            continue;
        };
        if count == MAX_LEMMAS {
            more = true;
            continue;
        }
        count += 1;
        made.push(Made::Times { of: p, a, b, i });
        let mut made_here: Vec<(usize, (Var, Var))> = (known.bounds[&a][i].0.vars())
            .map(|x| (x.min(b), x.max(b)))
            .map(|w| (number(w), w))
            .collect();
        made_here.sort_unstable();
        if depth < MAX_DEPTH {
            for (_, w) in made_here {
                add(w, depth + 1, class, known, &mut next);
            }
        }
    }
    (made, more && wider)
}

/// The most factors `congruences` writes a value as: past this many, what
/// a factor is defined as isn't looked into.
const MAX_DEGREE: usize = 8;

/// The classes of variables that the equations of two variables among a
/// case's atoms make equal, `x == y`, or `x - y <= 0` with `y - x <= 0`,
/// by union–find: in every assignment of integers satisfying the atoms,
/// the variables of a class have one value. Each variable's parent is
/// another of its class, or itself, the class's least, at its root
/// (`root`); and each root has the splits of the equations that made its
/// class, which is all the class's being one depends on.
struct Classes {
    parent: HashMap<Var, Var>,
    deps: HashMap<Var, Deps>,
}

impl Classes {
    /// The classes of `vars` by `atoms`.
    fn of(atoms: &[(Formula, Deps)], vars: &[Var]) -> Classes {
        let mut classes = Classes {
            parent: vars.iter().map(|&v| (v, v)).collect(),
            deps: HashMap::new(),
        };
        let pair = |l: &Lin| match l.terms.as_slice() {
            [(x, c), (y, d)] if l.k == 0 && *c == -*d && c.abs() == 1 => Some((*x, *y, *c)),
            _ => None,
        };
        let mut halves: Vec<(Var, Var, i128, Deps)> = Vec::new();
        for (a, d) in atoms {
            let (x, y, d) = match a {
                Formula::Eq(l) => match pair(l) {
                    Some((x, y, _)) => (x, y, *d),
                    None => continue,
                },
                // `x - y <= 0` and `y - x <= 0` both: `x == y`.
                Formula::Le(l) => match pair(l) {
                    Some((x, y, c)) => {
                        let other = (halves.iter()).find(|h| (h.0, h.1, h.2) == (x, y, -c));
                        match other {
                            Some(h) => (x, y, d | h.3),
                            None => {
                                halves.push((x, y, c, *d));
                                continue;
                            }
                        }
                    }
                    None => continue,
                },
                _ => continue,
            };
            let (rx, ry) = (classes.root(x), classes.root(y));
            let joined = classes.deps(rx) | classes.deps(ry) | d;
            classes.parent.insert(rx.max(ry), rx.min(ry));
            classes.deps.insert(rx.min(ry), joined);
        }
        classes
    }

    /// The least variable of `v`'s class.
    fn root(&mut self, v: Var) -> Var {
        let parent = &mut self.parent;
        let mut r = v;
        while parent[&r] != r {
            r = parent[&r];
        }
        let mut w = v;
        while parent[&w] != r {
            let next = parent[&w];
            parent.insert(w, r);
            w = next;
        }
        r
    }

    /// The splits the class of root `r` depends on.
    fn deps(&self, r: Var) -> Deps {
        self.deps.get(&r).copied().unwrap_or(0)
    }
}

/// Equalities between the variables of a case, a conjunction of `atoms`,
/// that its equations say by multiplication's being a function (docs/109):
/// each variable is a *monomial*, a product of variables none of which is a
/// product, with each replaced by the least of those an equation chain says
/// it equals (`x == y`, as an `==` or two `<=`s) and each that equals a
/// product (`x == u · v`) by that product's factors' monomials, in turn.
/// Two variables of the same monomial are equal: in every assignment of
/// integers satisfying the atoms, each is that product of the values of
/// what's in it. So `rows == n · p` and `pc == p · c` make `rows · c` and
/// `n · pc` both `c · n · p`, and `a == b` and `b == c` make `a · d` and `c
/// · d` one. Only variables the atoms name are compared, so no product of
/// more than two is made. A chain that comes back to a variable being
/// expanded, or a monomial past `MAX_DEGREE` factors, stops at that
/// variable, which is still what it equals. Each equality depends on the
/// splits of the classes the two monomials went through.
fn congruences(atoms: &[(Formula, Deps)], kinds: &[Kind]) -> Vec<(Formula, Deps)> {
    let mut vars = Vec::new();
    for (f, _) in atoms {
        f.vars(&mut vars);
    }
    with_factors(&mut vars, kinds);
    vars.sort_unstable();
    vars.dedup();
    if !vars
        .iter()
        .any(|&v| matches!(kinds[v as usize], Kind::Product(..)))
    {
        return Vec::new();
    }
    let mut classes = Classes::of(atoms, &vars);
    // Each class's product, if it has one: the least.
    let mut defined: HashMap<Var, (Var, Var)> = HashMap::new();
    for &v in &vars {
        if let Kind::Product(u, w) = kinds[v as usize] {
            let r = classes.root(v);
            defined.entry(r).or_insert((u, w));
        }
    }
    // Each class's monomial, its roots sorted, and the splits of the
    // classes it went through.
    fn monomial(
        r: Var,
        classes: &mut Classes,
        defined: &HashMap<Var, (Var, Var)>,
        open: &mut Vec<Var>,
        out: &mut Vec<Var>,
        deps: &mut Deps,
    ) {
        *deps |= classes.deps(r);
        let Some(&(u, w)) = defined.get(&r) else {
            out.push(r);
            return;
        };
        if open.contains(&r) || out.len() + open.len() >= MAX_DEGREE {
            out.push(r);
            return;
        }
        open.push(r);
        for f in [u, w] {
            let rf = classes.root(f);
            monomial(rf, classes, defined, open, out, deps);
        }
        open.pop();
    }
    let mut roots: Vec<Var> = vars.iter().map(|&v| classes.root(v)).collect();
    roots.sort_unstable();
    roots.dedup();
    let mut by_monomial: BTreeMap<Vec<Var>, (Var, Deps)> = BTreeMap::new();
    let mut out = Vec::new();
    for r in roots {
        if !defined.contains_key(&r) {
            continue;
        }
        let (mut m, mut d) = (Vec::new(), 0);
        monomial(r, &mut classes, &defined, &mut Vec::new(), &mut m, &mut d);
        m.sort_unstable();
        match by_monomial.get(&m) {
            Some(&(s, e)) => {
                out.extend(Formula::eq(&Lin::var(s), &Lin::var(r)).map(|f| (f, d | e)))
            }
            None => {
                by_monomial.insert(m, (r, d));
            }
        }
    }
    out
}

/// The case splits a statement depends on, by depth: bit `d` is the
/// alternative taken at the `d`th split of the current case. Splits past
/// the 128th get no bit, so nothing is skipped there (`refuted`).
type Deps = u128;

/// The bit for the split at `depth`, if it has one.
fn marker(depth: usize) -> Deps {
    if depth < 128 { 1 << depth } else { 0 }
}

/// Whether every case of `todo` with `atoms` is impossible: `Some(deps)`
/// if it found that each is, where `deps` are the splits above that this
/// depends on, `None` if one may not be, an error if it gave up. `todo`
/// is in negation normal form, each with the splits it depends on, as is
/// each atom.
///
/// *Backjumping*: if a case of a split is refuted without what its
/// alternative says, so is every other case of it, the same way, and
/// they're skipped. Irrelevant disjunctions then cost one case each, not
/// a doubling (Horrocks's dependency-directed backtracking).
fn refuted(
    todo: &mut Vec<(Formula, Deps)>,
    atoms: &mut Vec<(Formula, Deps)>,
    kinds: &mut Vec<Kind>,
    cases: &mut usize,
    depth: usize,
    lemmas_added: bool,
) -> Result<Option<Deps>, Failure> {
    // Atoms and `&&` first, so a case is as narrow as can be before it's
    // split: in order, what a `&&` says after the rest, and the `||`s left
    // in theirs.
    let mut queue: std::collections::VecDeque<(Formula, Deps)> = todo.drain(..).collect();
    while let Some(item) = queue.pop_front() {
        match item {
            (Formula::Or(_), _) => todo.push(item),
            (Formula::True, _) => {}
            (Formula::False, d) => return Ok(Some(d)),
            (Formula::And(fs), d) => queue.extend(fs.into_iter().map(|f| (f, d))),
            atom => atoms.push(atom),
        }
    }
    let Some((Formula::Or(alts), or_deps)) = todo.pop() else {
        // A case: what its atoms say of the products in it, once, may
        // refute it where the atoms alone don't.
        if !lemmas_added {
            let mut more = lemmas(atoms, kinds, false);
            if !more.is_empty() {
                if let Ok(Some(d)) = impossible(atoms, kinds) {
                    return Ok(Some(d));
                }
                let before = atoms.clone();
                if let Some(d) = refuted(&mut more, atoms, kinds, cases, depth, true)? {
                    return Ok(Some(d));
                }
                // Then, of a case they didn't refute, with the bounds of
                // the variables its equations make equal to a factor. Only
                // then: each lemma more is constraints more, which can
                // change the order variables are eliminated in, and with
                // it which numbers get too big, so a case refuted with the
                // first lemmas is refuted as it was (docs/128-step-by.md).
                let mut more = lemmas(&before, kinds, true);
                if more.is_empty() {
                    return Ok(None);
                }
                *atoms = before;
                return refuted(&mut more, atoms, kinds, cases, depth, true);
            }
        }
        *cases += 1;
        count(|w| w.cases += 1);
        if *cases > MAX_CASES {
            return Err(Failure::CaseLimit);
        }
        return impossible(atoms, kinds);
    };
    // If the atoms so far can't all hold, neither can any case of them.
    if let Ok(Some(d)) = impossible(atoms, kinds) {
        return Ok(Some(d));
    }
    let mark = marker(depth);
    let mut deps = or_deps;
    for alt in alts {
        let mut todo = todo.clone();
        todo.push((alt, or_deps | mark));
        let mut atoms = atoms.clone();
        match refuted(&mut todo, &mut atoms, kinds, cases, depth + 1, lemmas_added)? {
            None => return Ok(None),
            Some(d) if mark != 0 && d & mark == 0 => return Ok(Some(d)),
            Some(d) => deps |= d & !mark,
        }
    }
    Ok(Some(deps))
}

/// Whether the conjunction of `atoms` (each `Le` or `Eq`) has no integer
/// solution, as far as Fourier–Motzkin with rounding can tell, preserving
/// why it gave up: `Some` with the splits of the atoms it used.
fn impossible(atoms: &[(Formula, Deps)], kinds: &[Kind]) -> Result<Option<Deps>, Failure> {
    count(|w| w.refutations += 1);
    // A constraint whose numbers get too big is left out: what's left
    // follows from the atoms still, so a contradiction found is a real
    // one. But not finding one is then said to be why.
    let mut dropped = false;
    let mut les: Vec<(Lin, Deps)> = Vec::new();
    let mut eqs: Vec<(Lin, Deps)> = Vec::new();
    for (a, d) in atoms {
        match a {
            Formula::Le(l) => les.push((l.clone(), *d)),
            Formula::Eq(l) => eqs.push((l.clone(), *d)),
            _ => unreachable!("atoms only"),
        }
    }
    // Each variable's range, and the ranges of the bounds those mention.
    let mut vars: Vec<Var> = Vec::new();
    for (l, _) in les.iter().chain(&eqs) {
        vars.extend(l.vars());
    }
    let mut seen: std::collections::HashSet<Var, FxBuild> = Default::default();
    let mut i = 0;
    while i < vars.len() {
        let v = vars[i];
        i += 1;
        if !seen.insert(v) {
            continue;
        }
        let (lo, hi) = match &kinds[v as usize] {
            Kind::Int(lo, hi) => {
                vars.extend(lo.vars().chain(hi.vars()));
                (lo.clone(), hi.clone())
            }
            Kind::Bool => (Lin::constant(0), Lin::constant(1)),
            Kind::Bound(lo, hi) => (Lin::constant(*lo), Lin::constant(*hi)),
            // A product of integers is an integer, with no range of its own,
            // as is a quotient.
            Kind::Product(..) | Kind::Integer => continue,
        };
        // lo - v <= 0 and v - hi <= 0, which hold of every case.
        for l in [lo.sub(&Lin::var(v)), Lin::var(v).sub(&hi)] {
            match l {
                Some(l) => les.push((l, 0)),
                None => dropped = true,
            }
        }
    }
    // Equations: one with a variable of coefficient ±1 says what that
    // variable is, everywhere. Others become two inequalities. Each
    // constraint, by its place in `les` or `eqs`, under each variable it
    // may mention (`at`): what mentions the variable said is rewritten, and
    // no other; one left out leaves its place empty, so the rest keep
    // theirs, and their order.
    let mut les: Vec<Option<(Lin, Deps)>> = les.into_iter().map(Some).collect();
    let mut eqs: Vec<Option<(Lin, Deps)>> = eqs.into_iter().map(Some).collect();
    let mut at: HashMap<Var, Vec<(bool, usize)>, FxBuild> = HashMap::default();
    for (eq, xs) in [(false, &les), (true, &eqs)] {
        for (i, x) in xs.iter().enumerate() {
            for v in x.as_ref().map(|(l, _)| l.vars()).into_iter().flatten() {
                at.entry(v).or_default().push((eq, i));
            }
        }
    }
    while let Some(slot) = eqs.pop() {
        let Some((e, d)) = slot else {
            continue;
        };
        let Some(e) = tighten_eq(e) else {
            dropped = true;
            continue;
        };
        let Some(e) = e else {
            return Ok(Some(d));
        };
        if let Some(k) = e.as_constant() {
            if k != 0 {
                return Ok(Some(d));
            }
            continue;
        }
        match e.terms.iter().find(|&&(_, c)| c == 1 || c == -1) {
            Some(&(v, c)) => {
                // c·v + rest = 0, so v = -rest / c = -c·rest.
                let rest = Lin {
                    terms: e.terms.iter().copied().filter(|&(w, _)| w != v).collect(),
                    k: e.k,
                };
                let Some(by) = rest.scale(-c) else {
                    dropped = true;
                    continue;
                };
                // What mentions `v` is said of `by` instead, or left out.
                // Nothing mentions `v` after: not `by`, nor what's left of
                // `eqs`, from which every `by` after this one comes.
                for (eq, i) in at.remove(&v).unwrap_or_default() {
                    let xs = match eq {
                        true => &mut eqs,
                        false => &mut les,
                    };
                    let Some(Some((l, ld))) = xs.get_mut(i) else {
                        continue;
                    };
                    if l.coeff(v) == 0 {
                        continue;
                    }
                    *ld |= d;
                    match l.substitute(v, &by) {
                        Some(m) => {
                            *l = m;
                            for w in by.vars() {
                                at.entry(w).or_default().push((eq, i));
                            }
                        }
                        None => {
                            dropped = true;
                            xs[i] = None;
                        }
                    }
                }
            }
            None => match e.scale(-1) {
                Some(neg) => {
                    for l in [e, neg] {
                        for v in l.vars() {
                            at.entry(v).or_default().push((false, les.len()));
                        }
                        les.push(Some((l, d)));
                    }
                }
                None => dropped = true,
            },
        }
    }
    let les: Vec<(Lin, Deps)> = les.into_iter().flatten().collect();
    match eliminate(les)? {
        (Some(d), _) => Ok(Some(d)),
        (None, more) if dropped || more => Err(Failure::ArithmeticLimit),
        (None, _) => Ok(None),
    }
}

/// `e == 0` divided through by the gcd of its coefficients, or `None`
/// inside if that leaves a fraction: no integers make it true.
fn tighten_eq(e: Lin) -> Option<Option<Lin>> {
    let g = e.terms.iter().try_fold(0, |g, &(_, c)| gcd(g, c))?;
    if g <= 1 {
        return Some(Some(e));
    }
    if e.k % g != 0 {
        return Some(None);
    }
    Some(Some(Lin {
        terms: e.terms.iter().map(|&(v, c)| (v, c / g)).collect(),
        k: e.k / g,
    }))
}

/// `l <= 0` divided through by the gcd of its coefficients, with the
/// constant rounded up, as integers allow: `2x - 3 <= 0` is `x - 1 <= 0`.
fn tighten(l: Lin) -> Option<Lin> {
    let g = l.terms.iter().try_fold(0, |g, &(_, c)| gcd(g, c))?;
    if g <= 1 {
        return Some(l);
    }
    Some(Lin {
        terms: l.terms.iter().map(|&(v, c)| (v, c / g)).collect(),
        k: l.k.div_euclid(g) + i128::from(l.k.rem_euclid(g) != 0),
    })
}

fn gcd(a: i128, b: i128) -> Option<i128> {
    // A coefficient can be i128::MIN even though its magnitude doesn't
    // fit. Give up like every other arithmetic limit, in all build modes.
    let (mut a, mut b) = (a.checked_abs()?, b.checked_abs()?);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    Some(a)
}

/// Fourier–Motzkin on `les`, each `l <= 0` with the splits it depends
/// on: `Some(deps)` if it derives a false constant from statements
/// depending on `deps`; and whether it left out a constraint whose
/// numbers got too big.
fn eliminate(les: Vec<(Lin, Deps)>) -> Result<(Option<Deps>, bool), Failure> {
    // Of constraints with the same variables and coefficients, only the
    // strongest matters: the one with the greatest constant, and of equal
    // ones, either. Hashed by `Fx`: hashing them was a third of the time
    // here with the standard library's hash, whose order, a new one each
    // time `t` runs, decided which of two equal ones was kept, and so which
    // splits a refutation depended on and how many cases a proof took.
    type Set = HashMap<Vec<(Var, i128)>, (i128, Deps), FxBuild>;
    let mut set: Set = HashMap::default();
    let mut dropped = false;
    // A constraint that's false by itself, with what it depends on.
    let add = |set: &mut Set, dropped: &mut bool, l: Option<Lin>, d: Deps| -> Option<Deps> {
        let Some(l) = l.and_then(tighten) else {
            *dropped = true;
            return None;
        };
        if l.terms.is_empty() {
            return (l.k > 0).then_some(d);
        }
        let e = set.entry(l.terms).or_insert((l.k, d));
        if l.k > e.0 || (l.k == e.0 && d.count_ones() < e.1.count_ones()) {
            *e = (l.k, d);
        }
        None
    };
    for (l, d) in les {
        if let Some(d) = add(&mut set, &mut dropped, Some(l), d) {
            return Ok((Some(d), dropped));
        }
    }
    loop {
        // The variable whose elimination makes fewest new constraints.
        let mut counts: BTreeMap<Var, (usize, usize)> = BTreeMap::new();
        for terms in set.keys() {
            for &(v, c) in terms {
                let e = counts.entry(v).or_default();
                if c > 0 { e.0 += 1 } else { e.1 += 1 }
            }
        }
        let Some((&v, _)) = counts
            .iter()
            .min_by_key(|&(_, &(p, n))| (p * n) as isize - (p + n) as isize)
        else {
            return Ok((None, dropped));
        };
        let (mut uppers, mut lowers, mut rest) = (Vec::new(), Vec::new(), Set::default());
        for (terms, (k, d)) in set.drain() {
            let l = Lin { terms, k };
            match l.coeff(v) {
                c if c > 0 => uppers.push((l, d)),
                c if c < 0 => lowers.push((l, d)),
                _ => {
                    rest.insert(l.terms, (l.k, d));
                }
            }
        }
        set = rest;
        for (u, ud) in &uppers {
            for (l, ld) in &lowers {
                // a·v + .. <= 0 and -b·v + .. <= 0 give b·(..) + a·(..) <= 0.
                let (a, b) = (u.coeff(v), l.coeff(v).checked_neg());
                let combined = b.and_then(|b| u.scale(b)?.add(&l.scale(a)?));
                if let Some(d) = add(&mut set, &mut dropped, combined, ud | ld) {
                    return Ok((Some(d), dropped));
                }
            }
        }
        if set.len() > MAX_CONSTRAINTS {
            return Err(Failure::ConstraintLimit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn x() -> Lin {
        Lin::var(0)
    }

    fn y() -> Lin {
        Lin::var(1)
    }

    fn c(k: i128) -> Lin {
        Lin::constant(k)
    }

    fn i64() -> Kind {
        Kind::Int(c(i64::MIN as i128), c(i64::MAX as i128))
    }

    fn ints() -> Vec<Kind> {
        vec![i64(), i64(), i64()]
    }

    #[test]
    fn simple() {
        // x > 0 ⇒ x != 0
        let f = Formula::lt(&c(0), &x()).unwrap();
        let g = Formula::eq(&x(), &c(0)).unwrap().not();
        assert_eq!(valid(std::slice::from_ref(&f), &g, &ints()), Ok(()));
        // x > 0 ⇏ x > 1
        let g = Formula::lt(&c(1), &x()).unwrap();
        assert_eq!(valid(&[f], &g, &ints()), Err(Failure::Unproved));
    }

    #[test]
    fn arithmetic_limit_is_not_an_unproved_goal() {
        let goal = Formula::eq(&x(), &c(1)).unwrap();
        let fact = Formula::Le(x().scale(i128::MIN).unwrap());
        assert_eq!(
            valid(&[fact], &goal, &ints()),
            Err(Failure::ArithmeticLimit)
        );
        // Negation normalisation can overflow before elimination starts.
        let goal = Formula::Le(x().plus(i128::MIN).unwrap());
        assert_eq!(valid(&[], &goal, &ints()), Err(Failure::ArithmeticLimit));
    }

    #[test]
    fn case_limit_preserves_the_acceptance_boundary() {
        // x is one of 0, 1, .., n - 1: each a case of its own.
        let fact =
            |n: usize| Formula::or((0..n).map(|i| Formula::eq(&x(), &c(i as i128)).unwrap()));
        let goal = Formula::eq(&x(), &c(-1)).unwrap().not();
        assert_eq!(valid(&[fact(MAX_CASES)], &goal, &ints()), Ok(()));
        assert_eq!(
            valid(&[fact(MAX_CASES + 1)], &goal, &ints()),
            Err(Failure::CaseLimit)
        );
    }

    #[test]
    fn constraint_limit_is_reported_through_valid() {
        let mut facts = Vec::new();
        for a in 0..31 {
            for b in a + 1..31 {
                facts.push(Formula::Le(Lin::var(a).add(&Lin::var(b)).unwrap()));
            }
        }
        assert_eq!(
            valid(&facts, &Formula::Le(x()), &vec![i64(); 31]),
            Err(Failure::ConstraintLimit)
        );
    }

    #[test]
    fn readable_conditions_include_extreme_coefficients() {
        let names = |v| {
            Some(if v == 0 {
                "index".into()
            } else {
                "items.len()".into()
            })
        };
        assert_eq!(
            Formula::lt(&x(), &y()).unwrap().text(&names).unwrap(),
            "index < items.len()"
        );
        assert_eq!(
            Formula::Le(x().scale(i128::MIN).unwrap())
                .text(&names)
                .unwrap(),
            "0 <= 170141183460469231731687303715884105728 * index"
        );
    }

    /// Runs `valid`, and says how many cases it looked at.
    fn cases_of(facts: &[Formula], goal: &Formula, kinds: &[Kind]) -> (Result<(), Failure>, u64) {
        let (r, w) = work_of(facts, goal, kinds);
        (r, w.cases)
    }

    /// Runs `valid`, and says how much it did.
    fn work_of(facts: &[Formula], goal: &Formula, kinds: &[Kind]) -> (Result<(), Failure>, Work) {
        let before = work();
        let r = valid(facts, goal, kinds);
        let after = work();
        let w = Work {
            refutations: after.refutations - before.refutations,
            cases: after.cases - before.cases,
            carried: 0,
        };
        (r, w)
    }

    #[test]
    fn the_same_disjunction_twice_is_split_once() {
        // x == 0 || x == 2, said 30 times: still two cases, not 2^30.
        let f = Formula::or([
            Formula::eq(&x(), &c(0)).unwrap(),
            Formula::eq(&x(), &c(2)).unwrap(),
        ]);
        let g = Formula::eq(&x(), &c(1)).unwrap().not();
        let (r, n) = cases_of(&vec![f; 30], &g, &ints());
        assert_eq!(r, Ok(()));
        assert!(n <= 2, "{n} cases");
    }

    #[test]
    fn constant_atoms_are_true_or_false() {
        // x == 0 || 0 == 1 || 0 == 1 || ..: one case; and x == 1 || 0 == 0
        // is true, whatever x is.
        let mut alts = vec![Formula::eq(&x(), &c(0)).unwrap()];
        alts.extend((0..MAX_CASES).map(|_| Formula::Eq(c(1))));
        let g = Formula::eq(&x(), &c(1)).unwrap().not();
        let (r, n) = cases_of(&[Formula::Or(alts)], &g, &ints());
        assert_eq!(r, Ok(()));
        assert!(n <= 1, "{n} cases");
        let t = Formula::Or(vec![Formula::eq(&x(), &c(1)).unwrap(), Formula::Eq(c(0))]);
        assert_eq!(valid(&[], &t, &ints()), Ok(()));
    }

    #[test]
    fn a_case_that_cant_be_taken_needs_no_other_fact() {
        // y == 3 && 0 == 1 can't hold, whatever y is: so anything follows,
        // x == 5 too, though x isn't in it (`relevant` keeps a fact with no
        // variables, which it is once `and` has folded `0 == 1`).
        let f = Formula::and([Formula::eq(&y(), &c(3)).unwrap(), Formula::Eq(c(1))]);
        let g = Formula::eq(&x(), &c(5)).unwrap();
        assert_eq!(valid(&[f], &g, &ints()), Ok(()));
    }

    #[test]
    fn disjunctions_a_proof_doesnt_use_cost_a_case_each() {
        // x == 5, and 40 disjunctions about x and other numbers that have
        // nothing to do with why x == 5 (x <= y_i || x >= y_i + 3): proving
        // x == 5 splits on x < 5 || x > 5, and each of those cases is
        // refuted without any of them, so their other cases aren't looked
        // at (backjumping).
        let n = 40;
        let mut kinds = vec![i64(); n + 1];
        kinds[0] = i64();
        let y = |i: usize| Lin::var(i as Var + 1);
        let mut facts: Vec<Formula> = (0..n)
            .map(|i| {
                Formula::or([
                    Formula::le(&x(), &y(i)).unwrap(),
                    Formula::le(&y(i).plus(3).unwrap(), &x()).unwrap(),
                ])
            })
            .collect();
        facts.insert(n / 2, Formula::eq(&x(), &c(5)).unwrap());
        let g = Formula::eq(&x(), &c(5)).unwrap();
        let (r, w) = work_of(&facts, &g, &kinds);
        assert_eq!(r, Ok(()));
        // Each split is refuted by its first case: two runs of
        // Fourier–Motzkin a split, not two to the number of splits.
        assert!(w.cases <= 4 && w.refutations <= 4 * n as u64, "{w:?}");
    }

    /// Each goal here follows where a split takes its first alternative,
    /// by a lemma of what that alternative says: a factor's bound, its
    /// sign, an equation that makes a variable equal to a factor, a class
    /// a product's monomial goes through, or the bounds a split on a
    /// factor's sign is made of. Where it takes its second, the finite
    /// model has a counterexample. A lemma that said it depended on fewer
    /// splits than it does would refute the first alternative without
    /// it, the second would be skipped as refuted the same way, and the
    /// goal would be proved (lemma L4 of docs/61-proof-search.md). In
    /// every order of the facts, as that orders the splits and which
    /// equation joins a class last.
    #[test]
    fn a_lemma_depends_on_the_splits_it_follows_from() {
        // u, v, a, b, w in -2..=2, and their products.
        let mut kinds = vec![Kind::Int(c(-2), c(2)); 5];
        let [u, v, a, b, w] = [0, 1, 2, 3, 4].map(Lin::var);
        let mut times = |x: &Lin, y: &Lin| super::times(x, y, &mut kinds).unwrap();
        let (uv, vw, aw, ub) = (times(&u, &v), times(&v, &w), times(&a, &w), times(&u, &b));
        let le = |x: &Lin, y: &Lin| Formula::le(x, y).unwrap();
        let eq = |x: &Lin, y: &Lin| Formula::eq(x, y).unwrap();
        let plus = |x: &Lin, k: i128| x.plus(k).unwrap();
        let cases: Vec<(&str, Formula, Formula, Vec<Formula>, Formula)> = vec![
            // u <= 1 and v >= 0 give u·v <= v.
            (
                "bound",
                le(&u, &c(1)),
                le(&c(2), &u),
                vec![le(&c(0), &v)],
                le(&uv, &v),
            ),
            (
                "sign >= 0",
                le(&c(0), &v),
                le(&v, &c(-2)),
                vec![le(&u, &c(1))],
                le(&uv, &v),
            ),
            (
                "sign <= 0",
                le(&v, &c(0)),
                le(&c(2), &v),
                vec![le(&u, &c(1))],
                le(&v, &uv),
            ),
            // u == a == b == w <= 1, a chain too long for the products
            // lemmas make, so u's class's bounds give it.
            (
                "class",
                eq(&a, &b),
                eq(&a, &plus(&b, 1)),
                vec![eq(&u, &a), eq(&b, &w), le(&w, &c(1)), le(&c(0), &v)],
                le(&uv, &v),
            ),
            (
                "class by halves",
                le(&a, &b),
                eq(&a, &plus(&b, 1)),
                vec![
                    le(&b, &a),
                    eq(&u, &a),
                    eq(&b, &w),
                    le(&w, &c(1)),
                    le(&c(0), &v),
                ],
                le(&uv, &v),
            ),
            (
                "class joined after",
                eq(&a, &b),
                eq(&a, &plus(&b, 1)),
                vec![
                    eq(&u, &a),
                    Formula::or([eq(&b, &w), eq(&b, &plus(&w, 5))]),
                    le(&w, &c(1)),
                    le(&c(0), &v),
                ],
                le(&uv, &v),
            ),
            // `u == b`, nearer the goal, is split on first, and `a == b`
            // then joins `a`'s class to `u`'s, which is the second of the
            // two.
            (
                "class joined to",
                eq(&u, &b),
                eq(&u, &plus(&b, 1)),
                vec![
                    Formula::or([eq(&a, &b), eq(&a, &plus(&b, 5))]),
                    eq(&a, &w),
                    le(&w, &c(1)),
                    le(&c(0), &v),
                ],
                le(&uv, &v),
            ),
            // Where `a <= b` is split on before `b <= a`, its half is the
            // first of the two.
            (
                "class by halves, both split",
                le(&a, &b),
                eq(&a, &plus(&b, 1)),
                vec![
                    Formula::or([le(&b, &a), eq(&b, &plus(&a, 5))]),
                    eq(&u, &a),
                    eq(&b, &w),
                    le(&w, &c(1)),
                    le(&c(0), &v),
                ],
                le(&uv, &v),
            ),
            // a == u·v and b == v·w make a·w and u·b both u·v·w.
            (
                "congruence, left",
                eq(&a, &uv),
                eq(&a, &plus(&uv, 1)),
                vec![eq(&b, &vw)],
                eq(&aw, &ub),
            ),
            (
                "congruence, right",
                eq(&b, &vw),
                eq(&b, &plus(&vw, 1)),
                vec![eq(&a, &uv)],
                eq(&aw, &ub),
            ),
            // -1 <= u <= 1: u·v <= 2, splitting on v's sign.
            (
                "sign split",
                Formula::and([le(&u, &c(1)), le(&c(-1), &u)]),
                le(&c(2), &u),
                vec![],
                le(&uv, &c(2)),
            ),
        ];
        let products = [(&uv, &u, &v), (&vw, &v, &w), (&aw, &a, &w), (&ub, &u, &b)];
        let value = |l: &Lin, x: &[i128; 5]| -> i128 {
            let of = |t: Var| match products.iter().find(|(p, ..)| p.as_var() == Some(t)) {
                Some((_, f, g)) => {
                    x[f.as_var().unwrap() as usize] * x[g.as_var().unwrap() as usize]
                }
                None => x[t as usize],
            };
            l.terms.iter().fold(l.k, |s, &(t, k)| s + k * of(t))
        };
        fn holds(f: &Formula, val: &dyn Fn(&Lin) -> i128) -> bool {
            match f {
                Formula::True => true,
                Formula::False => false,
                Formula::Le(l) => val(l) <= 0,
                Formula::Eq(l) => val(l) == 0,
                Formula::Not(f) => !holds(f, val),
                Formula::And(fs) => fs.iter().all(|f| holds(f, val)),
                Formula::Or(fs) => fs.iter().any(|f| holds(f, val)),
            }
        }
        for (name, first, second, rest, goal) in cases {
            let mut alone = rest.clone();
            alone.push(first.clone());
            assert_eq!(
                valid(&alone, &goal, &kinds),
                Ok(()),
                "{name}: the first alone"
            );
            let mut facts = rest;
            facts.push(Formula::or([first, second]));
            let counterexample = (0..5usize.pow(5)).any(|i| {
                let x = [0, 1, 2, 3, 4].map(|j| (i / 5usize.pow(j)) as i128 % 5 - 2);
                let val = |l: &Lin| value(l, &x);
                facts.iter().all(|f| holds(f, &val)) && !holds(&goal, &val)
            });
            assert!(counterexample, "{name}: no counterexample");
            for order in permutations(facts.len()) {
                let facts: Vec<Formula> = order.iter().map(|&i| facts[i].clone()).collect();
                assert!(
                    valid(&facts, &goal, &kinds).is_err(),
                    "{name}: proved, with the facts in the order {order:?}"
                );
            }
        }
    }

    /// Every order of `0..n`.
    fn permutations(n: usize) -> Vec<Vec<usize>> {
        if n == 0 {
            return vec![Vec::new()];
        }
        let mut out = Vec::new();
        for p in permutations(n - 1) {
            for i in 0..n {
                let mut q = p.clone();
                q.insert(i, n - 1);
                out.push(q);
            }
        }
        out
    }

    #[test]
    fn a_split_inside_an_alternative_depends_on_it() {
        // x == 0, and (z == 1 && (x == 1 || x == 2)) || y == 5: the first
        // alternative can't hold, but the second can, so y != 5 doesn't
        // follow. Refuting the first's cases uses x == 1 and x == 2, which
        // are there only because the first was taken: so the split on it
        // isn't skipped past.
        let z = || Lin::var(2);
        let f = Formula::or([
            Formula::and([
                Formula::eq(&z(), &c(1)).unwrap(),
                Formula::or([
                    Formula::eq(&x(), &c(1)).unwrap(),
                    Formula::eq(&x(), &c(2)).unwrap(),
                ]),
            ]),
            Formula::eq(&y(), &c(5)).unwrap(),
        ]);
        let facts = [Formula::eq(&x(), &c(0)).unwrap(), f];
        let g = Formula::eq(&y(), &c(5)).unwrap().not();
        assert_eq!(valid(&facts, &g, &ints()), Err(Failure::Unproved));
        // And y == 5 does.
        let g = Formula::eq(&y(), &c(5)).unwrap();
        assert_eq!(valid(&facts, &g, &ints()), Ok(()));
    }

    #[test]
    fn lemmas_past_the_limit_are_of_the_fewest_variables() {
        // p = x·y and q = z·w, x bounded by 64 sums of three variables,
        // whose lemmas, in turn, are all there's room for: q <= 100, z >= 1
        // and w >= 0 give w <= 100 only by the lemma of z's constant bound,
        // q >= 1·w, which comes after them in turn but not by class
        // (`halves` in docs/130-one-way.md).
        let mut kinds = vec![i64(); 7];
        let (x, y, z, w) = (0, 1, 2, 3);
        let p = Lin::var(product(&mut kinds, x, y));
        let q = Lin::var(product(&mut kinds, z, w));
        let v = Lin::var;
        let sum = v(4).add(&v(5)).unwrap().add(&v(6)).unwrap();
        let mut facts: Vec<Formula> = (0..MAX_LEMMAS as i128)
            .map(|i| Formula::le(&v(x), &sum.plus(i).unwrap()).unwrap())
            .collect();
        facts.extend([
            Formula::le(&c(0), &v(y)).unwrap(),
            Formula::le(&c(1), &v(z)).unwrap(),
            Formula::le(&p, &q).unwrap(),
            Formula::le(&q, &c(100)).unwrap(),
            Formula::le(&c(0), &v(w)).unwrap(),
        ]);
        let g = Formula::le(&v(w), &c(100)).unwrap();
        assert_eq!(valid(&facts, &g, &kinds), Ok(()));
    }

    #[test]
    fn an_equation_is_made_before_inequalities_of_fewer_variables() {
        // u·y == 50 and v·y == 20, with x == u - v: x·y == 30 only by the
        // lemma of that equation, of two variables, which comes in turn
        // before q = z·w's 70 lemmas of `z <= t + i`, of one; an equation
        // counts as one variable, so it still does past the limit, as
        // t-mnist's `rows == end - start` must.
        let mut kinds = vec![i64(); 7];
        let (x, y, u, v, z, w, t) = (0, 1, 2, 3, 4, 5, 6);
        let v_ = Lin::var;
        let uy = v_(product(&mut kinds, u, y));
        let vy = v_(product(&mut kinds, v, y));
        let p = v_(product(&mut kinds, x, y));
        let q = v_(product(&mut kinds, z, w));
        let mut facts = vec![
            Formula::eq(&v_(x), &v_(u).sub(&v_(v)).unwrap()).unwrap(),
            Formula::le(&c(0), &v_(y)).unwrap(),
            Formula::eq(&uy, &c(50)).unwrap(),
            Formula::eq(&vy, &c(20)).unwrap(),
            Formula::le(&c(0), &v_(w)).unwrap(),
            Formula::le(&q, &p.plus(1000).unwrap()).unwrap(),
        ];
        facts.extend((0..70).map(|i| Formula::le(&v_(z), &v_(t).plus(i).unwrap()).unwrap()));
        let g = Formula::eq(&p, &c(30)).unwrap();
        assert_eq!(valid(&facts, &g, &kinds), Ok(()));
    }

    #[test]
    fn a_number_too_big_leaves_out_its_constraint_not_the_proof() {
        // 2^100·x + y <= 0 and x's range can't be combined in i128, which
        // eliminating x, first, would do: so that's left out, and z <= 5
        // and z >= 6 refute without it.
        let z = || Lin::var(2);
        let big = Formula::Le(x().scale(1 << 100).unwrap().add(&y()).unwrap());
        let atoms = |fs: Vec<Formula>| fs.into_iter().map(|f| (f, 0)).collect::<Vec<_>>();
        let refuted = atoms(vec![
            big.clone(),
            Formula::le(&z(), &c(5)).unwrap(),
            Formula::le(&c(6), &z()).unwrap(),
        ]);
        assert_eq!(impossible(&refuted, &ints()), Ok(Some(0)));
        // Not refuted, having left something out: that's said to be why.
        let open = atoms(vec![big, Formula::le(&z(), &c(5)).unwrap()]);
        assert_eq!(impossible(&open, &ints()), Err(Failure::ArithmeticLimit));
    }

    #[test]
    fn machine_range() {
        // x + 1 <= MAX doesn't follow from nothing, but from x < y.
        let g = Formula::le(&x().plus(1).unwrap(), &c(i64::MAX as i128)).unwrap();
        assert!(valid(&[], &g, &ints()).is_err());
        let f = Formula::lt(&x(), &y()).unwrap();
        assert_eq!(valid(&[f], &g, &ints()), Ok(()));
    }

    #[test]
    fn extreme_coefficients_do_not_prove_false_goals() {
        let goal = Formula::eq(&x(), &c(1)).unwrap();
        for coefficient in [i128::MIN, i128::MIN + 1, i128::MAX] {
            let term = x().scale(coefficient).unwrap();
            for fact in [Formula::Le(term.clone()), Formula::Eq(term)] {
                // x = 0 satisfies each fact and falsifies the goal.
                assert!(valid(&[fact], &goal, &ints()).is_err());
            }
        }
    }

    #[test]
    fn unknown_size() {
        // x: usize, whose greatest, y, is from 2^32 - 1 to 2^64 - 1.
        let kinds = &[
            Kind::Int(c(0), y()),
            Kind::Bound((1 << 32) - 1, (1 << 64) - 1),
        ];
        // x < 2^32 - 1 ⇒ x + 1 <= y, but x < 2^32 ⇏ x + 1 <= y.
        let g = Formula::le(&x().plus(1).unwrap(), &y()).unwrap();
        let f = Formula::lt(&x(), &c((1 << 32) - 1)).unwrap();
        assert_eq!(valid(&[f], &g, kinds), Ok(()));
        let f = Formula::lt(&x(), &c(1 << 32)).unwrap();
        assert!(valid(&[f], &g, kinds).is_err());
        // And nothing says x + 1 fits, without a fact.
        assert!(valid(&[], &g, kinds).is_err());
    }

    #[test]
    fn integers_round() {
        // 2x == 1 has no integer solution, so anything about x follows.
        let anything = Formula::eq(&x(), &c(5)).unwrap();
        let f = Formula::eq(&x().scale(2).unwrap(), &c(1)).unwrap();
        assert_eq!(valid(&[f], &anything, &ints()), Ok(()));
        // 1 <= 2x <= 1 neither, which only rounding sees.
        let lo = Formula::le(&c(1), &x().scale(2).unwrap()).unwrap();
        let hi = Formula::le(&x().scale(2).unwrap(), &c(1)).unwrap();
        assert_eq!(valid(&[lo, hi], &anything, &ints()), Ok(()));
    }

    #[test]
    fn cases() {
        // x == 0 || x == 2 ⇒ x != 1
        let f = Formula::or([
            Formula::eq(&x(), &c(0)).unwrap(),
            Formula::eq(&x(), &c(2)).unwrap(),
        ]);
        let g = Formula::eq(&x(), &c(1)).unwrap().not();
        assert_eq!(valid(std::slice::from_ref(&f), &g, &ints()), Ok(()));
        let g = Formula::eq(&x(), &c(2)).unwrap().not();
        assert!(valid(&[f], &g, &ints()).is_err());
    }

    #[test]
    fn bools() {
        let kinds = &[Kind::Bool, i64()];
        // b ⇔ y > 0, b ⇒ y != 0
        let f = Formula::iff(Formula::holds(0), Formula::lt(&c(0), &y()).unwrap());
        let g = Formula::eq(&y(), &c(0)).unwrap().not();
        assert_eq!(valid(&[f.clone(), Formula::holds(0)], &g, kinds), Ok(()));
        assert!(valid(&[f], &g, kinds).is_err());
    }
}
