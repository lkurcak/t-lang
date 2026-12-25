//! What the logic knows, as a message says it: in the names the program
//! has where the message is, and as one would write it there.
//!
//! A value that has no name there, what `n` was before `n = n + 1`, is said
//! by those that have, if an equation ties it to them: `n < 10` of the old
//! `n` is `n <= 10` of the new one. So what's said is what's known now,
//! whenever it was learned, and a fact is left out only when nothing says
//! it of what's there now.

use super::super::diagnostics::bare;
use super::*;

/// The greatest `usize`, as a predicate says it.
const USIZE: &str = "core::num::greatest::<usize>()";
/// And the greatest `isize`.
const ISIZE: &str = "core::num::greatest::<isize>()";

/// What the variables of the logic are called, where a message is said.
pub(in crate::check::refine) struct Names<'a> {
    of: HashMap<Var, String>,
    /// The variable for the greatest `isize`, if there's one. The greatest
    /// `usize` is twice it, plus one, which nobody writes so.
    size: Option<Var>,
    kinds: &'a [Kind],
    /// What a variable with no name is, by an equation that's known, and
    /// when it was solved for: its sum is of variables that have names or
    /// are solved for later (`solve`).
    solved: HashMap<Var, (usize, Lin)>,
}

/// What `Formula::text` may look at, atoms and their terms.
const BUDGET: usize = 80;

impl<'a> Names<'a> {
    pub(in crate::check::refine) fn new(size: Option<Var>, kinds: &'a [Kind]) -> Self {
        Names {
            of: HashMap::new(),
            size,
            kinds,
            solved: HashMap::new(),
        }
    }

    pub(in crate::check::refine) fn get(&self, v: Var) -> Option<&str> {
        self.of.get(&v).map(String::as_str)
    }

    pub(in crate::check::refine) fn insert(&mut self, v: Var, name: String) {
        self.of.insert(v, name);
    }

    /// Names `v` so, if it has no name.
    pub(in crate::check::refine) fn or_insert(&mut self, v: Var, name: impl FnOnce() -> String) {
        self.of.entry(v).or_insert_with(name);
    }

    /// Leaves each name to one value. Shadowed bindings can both still
    /// occur in the facts, and a name in the source may describe only one:
    /// of several, the one that's in `goal`, if just one is.
    pub(in crate::check::refine) fn keep_one_each(&mut self, goal: &[Var]) {
        let mut counts: HashMap<String, [usize; 2]> = HashMap::new();
        for (v, name) in &self.of {
            let [all, in_goal] = counts.entry(name.clone()).or_default();
            *all += 1;
            *in_goal += usize::from(goal.contains(v));
        }
        self.of.retain(|v, name| {
            let [all, in_goal] = counts[name];
            all == 1 || in_goal == 1 && goal.contains(v)
        });
    }

    /// Names `p` the product of `u` and `v`, if they have names.
    pub(in crate::check::refine) fn product(&mut self, p: Var, u: Var, v: Var) {
        if let (Some(a), Some(b)) = (self.get(u), self.get(v)) {
            let name = format!("{} * {}", factor(a), factor(b));
            self.insert(p, name);
        }
    }

    /// Names `q` the quotient of `a` by `m`, if what's in `a` has names.
    pub(in crate::check::refine) fn quotient(&mut self, q: Var, a: &Lin, m: i128) {
        let Some((terms, k)) = self.terms(a) else {
            return;
        };
        let sum = terms.len() + usize::from(k != 0) > 1;
        let a = sum_text(&terms, k);
        self.insert(
            q,
            match sum {
                true => format!("({a}) / {m}"),
                false => format!("{a} / {m}"),
            },
        );
    }

    pub(super) fn kinds(&self) -> &[Kind] {
        self.kinds
    }

    pub(super) fn named(&self, v: Var) -> bool {
        self.of.contains_key(&v) || self.size == Some(v)
    }

    /// Solves the equations among `facts` for the variables that have no
    /// name, the last learned first: of a value counted up many times, that
    /// says each it had by the one it has.
    pub(in crate::check::refine) fn solve<'f>(
        &mut self,
        facts: impl IntoIterator<Item = &'f Formula, IntoIter: DoubleEndedIterator>,
    ) {
        for f in facts.into_iter().rev() {
            self.solve_one(f);
        }
    }

    fn solve_one(&mut self, f: &Formula) {
        match f {
            Formula::And(fs) => fs.iter().rev().for_each(|f| self.solve_one(f)),
            Formula::Eq(l) => {
                let Some(l) = self.resolved(l) else {
                    return;
                };
                let v = (l.terms.iter()).find(|&&(v, c)| (c == 1 || c == -1) && !self.named(v));
                let Some(&(v, c)) = v else {
                    return;
                };
                // `c · v + rest == 0`, so `v` is `-c · rest`.
                let rest = Lin {
                    terms: l.terms.iter().copied().filter(|t| t.0 != v).collect(),
                    k: l.k,
                };
                if let Some(is) = rest.scale(-c) {
                    self.solved.insert(v, (self.solved.len(), is));
                }
            }
            _ => {}
        }
    }

    /// `l`, with what's solved for in place of each variable that is, or
    /// `None` if a number gets too big. The first solved for goes first:
    /// what it is may be of those solved for later, never the other way,
    /// so each goes once.
    fn resolved(&self, l: &Lin) -> Option<Lin> {
        let mut l = l.clone();
        while let Some((_, v)) = (l.vars())
            .filter_map(|v| Some((self.solved.get(&v)?.0, v)))
            .min()
        {
            l = l.substitute(v, &self.solved[&v].1)?;
        }
        Some(l)
    }

    /// `f`, of the variables it's said by: with what's solved for in place of
    /// each that is.
    pub(super) fn said_by(&self, f: &Formula) -> Formula {
        let of = |l: &Lin| self.resolved(l).unwrap_or_else(|| l.clone());
        let all = |fs: &[Formula]| fs.iter().map(|f| self.said_by(f)).collect();
        match f {
            Formula::True => Formula::True,
            Formula::False => Formula::False,
            Formula::Le(l) => Formula::Le(of(l)),
            Formula::Eq(l) => Formula::Eq(of(l)),
            Formula::Not(f) => Formula::Not(Box::new(self.said_by(f))),
            Formula::And(fs) => Formula::And(all(fs)),
            Formula::Or(fs) => Formula::Or(all(fs)),
        }
    }

    /// The variables `f` is of as it's said, those solved for by what
    /// they're said by.
    pub(in crate::check::refine) fn vars(&self, f: &Formula, out: &mut Vec<Var>) {
        match f {
            Formula::True | Formula::False => {}
            Formula::Le(l) | Formula::Eq(l) => {
                out.extend(self.resolved(l).iter().flat_map(Lin::vars));
            }
            Formula::Not(f) => self.vars(f, out),
            Formula::And(fs) | Formula::Or(fs) => fs.iter().for_each(|f| self.vars(f, out)),
        }
    }

    /// The variables that `f`, one part of what's known, says are at most
    /// some number, each with `true`, or at least one, with `false`.
    pub(in crate::check::refine) fn bounded(&self, f: &Formula, out: &mut Vec<(Var, bool)>) {
        let (l, eq) = match f {
            Formula::Le(l) => (l, false),
            Formula::Eq(l) => (l, true),
            _ => return,
        };
        if let Some([(v, c)]) = self.resolved(l).as_ref().map(|l| l.terms.as_slice()) {
            out.push((*v, *c > 0));
            if eq {
                out.push((*v, *c < 0));
            }
        }
    }

    /// The terms of `l`, each a number and what it's a multiple of, and its
    /// constant, if all of its variables can be said.
    fn terms(&self, l: &Lin) -> Option<(Vec<(i128, String)>, i128)> {
        let l = self.resolved(l)?;
        let mut k = l.k;
        let mut terms = Vec::new();
        for &(v, c) in &l.terms {
            terms.push(match self.size == Some(v) {
                // `isize::MAX` is half of what's one less than `usize::MAX`.
                true if c % 2 == 0 => {
                    k = k.checked_sub(c / 2)?;
                    (c / 2, USIZE.to_string())
                }
                true => (c, ISIZE.to_string()),
                false => (c, self.get(v)?.to_string()),
            });
        }
        Some((terms, k))
    }

    /// The `bool` that `l` is of alone, and what `l` is where that's false
    /// and where it's true.
    fn bool_of(&self, l: &Lin) -> Option<(&str, i128, i128)> {
        let [(v, c)] = l.terms.as_slice() else {
            return None;
        };
        match self.kinds.get(*v as usize) {
            Some(Kind::Bool) => Some((self.get(*v)?, l.k, l.k.checked_add(*c)?)),
            _ => None,
        }
    }
}

/// Is one of `ops` in `text`, outside all of its parentheses?
fn outside(text: &str, ops: &[&str]) -> bool {
    let mut depth = 0;
    text.char_indices().any(|(i, c)| {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        depth == 0 && ops.iter().any(|op| text[i..].starts_with(op))
    })
}

/// `n`, a name, where it's multiplied or negated: a quotient has
/// parentheses there, so that `4 * (x / 4)` reads as what it is.
fn factor(n: &str) -> String {
    match outside(n, &[" / "]) {
        true => format!("({n})"),
        false => n.to_string(),
    }
}

/// `c` times what's named `n`. Alone, `*r` needs none of the parentheses its
/// name has.
fn times(c: u128, n: &str) -> String {
    match c {
        1 => bare(n).to_string(),
        c => format!("{c} * {}", factor(n)),
    }
}

/// The sum of `terms` and `k`.
fn sum_text(terms: &[(i128, String)], k: i128) -> String {
    let mut out = String::new();
    for (c, n) in terms {
        let term = times(c.unsigned_abs(), n);
        match (out.is_empty(), *c < 0) {
            (true, false) => out = term,
            (true, true) if *c == -1 => out = format!("-{}", factor(n)),
            (true, true) => out = format!("-{term}"),
            (false, false) => out += &format!(" + {term}"),
            (false, true) => out += &format!(" - {term}"),
        }
    }
    match (out.is_empty(), k) {
        (true, k) => k.to_string(),
        (false, 0) => out,
        (false, k) if k < 0 => format!("{out} - {}", k.unsigned_abs()),
        (false, k) => format!("{out} + {k}"),
    }
}

impl Formula {
    /// What it says, a part at a time: those of an `&&`, or it alone.
    pub(in crate::check::refine) fn parts(&self) -> &[Formula] {
        match self {
            Formula::And(fs) => fs,
            f => std::slice::from_ref(f),
        }
    }

    /// It, as a condition of the program's, if all its values can be said.
    pub(in crate::check::refine) fn text(&self, names: &Names) -> Option<String> {
        let mut budget = BUDGET;
        self.text_bounded(names, &mut budget)
    }

    fn text_bounded(&self, names: &Names, budget: &mut usize) -> Option<String> {
        *budget = budget.checked_sub(1)?;
        Some(match self {
            Self::True => "true".into(),
            Self::False => "false".into(),
            Self::Le(l) => atom(l, false, false, names, budget)?,
            Self::Eq(l) => atom(l, true, false, names, budget)?,
            Self::Not(f) => match &**f {
                Self::Le(l) => atom(l, false, true, names, budget)?,
                Self::Eq(l) => atom(l, true, true, names, budget)?,
                f => match f.text_bounded(names, budget)?.as_str() {
                    "true" => "false".into(),
                    "false" => "true".into(),
                    text => format!("!({text})"),
                },
            },
            // That two are both so or neither is: a `bool`, by what decides
            // it, `full == (n > 8)`.
            Self::Or(fs) if let Some((a, b)) = either_way(fs) => {
                let mut text = |f: &Self| f.text_bounded(names, budget);
                let (is, by) = (text(a)?, text(b)?);
                match (is.as_str(), by.as_str()) {
                    ("true", _) => by,
                    (_, "true") => is,
                    ("false", _) => text(&b.clone().not())?,
                    (_, "false") => text(&a.clone().not())?,
                    _ => {
                        let word = |f: &Self, t: &str| {
                            f.as_holds(names.kinds).is_some() || !t.contains(' ')
                        };
                        let (is, by) = ((word(a, &is), is), (word(b, &by), by));
                        let (is, by) = if by.0 && !is.0 { (by, is) } else { (is, by) };
                        let part = |(word, t)| if word { t } else { format!("({t})") };
                        format!("{} == {}", part(is), part(by))
                    }
                }
            }
            Self::And(fs) | Self::Or(fs) => {
                let and = matches!(self, Self::And(_));
                let (identity, stop) = match and {
                    true => ("true", "false"),
                    false => ("false", "true"),
                };
                // One part decides it, whatever can't be said of the rest.
                let mut parts = Some(Vec::new());
                for f in fs {
                    let Some(text) = f.text_bounded(names, budget) else {
                        parts = None;
                        continue;
                    };
                    if text == stop {
                        return Some(text);
                    }
                    if let Some(parts) = &mut parts
                        && text != identity
                        && !parts.contains(&text)
                    {
                        parts.push(text);
                    }
                }
                let mut parts = parts?;
                match parts.len() {
                    0 => identity.into(),
                    1 => parts.remove(0),
                    _ => (parts.into_iter())
                        .map(|t| match outside(&t, &[" && ", " || "]) {
                            true => format!("({t})"),
                            false => t,
                        })
                        .collect::<Vec<_>>()
                        .join(if and { " && " } else { " || " }),
                }
            }
        })
    }
}

/// The two that `fs`, an `||`, says are both so, or neither is, if that's
/// what it says (`Formula::iff`).
fn either_way(fs: &[Formula]) -> Option<(&Formula, &Formula)> {
    let [Formula::And(both), Formula::And(neither)] = fs else {
        return None;
    };
    let ([a, b], [c, d]) = (both.as_slice(), neither.as_slice()) else {
        return None;
    };
    let denies = |f: &Formula, g: &Formula| match (f, g) {
        (Formula::Not(f), g) | (g, Formula::Not(f)) => **f == *g,
        _ => false,
    };
    (denies(a, c) && denies(b, d)).then_some((a, b))
}

/// `l == 0`, if `eq`, or else `l <= 0`; or with `not`, that it isn't so.
/// Written with magnitudes, so that even `i128::MIN` needs no negation.
fn atom(l: &Lin, eq: bool, not: bool, names: &Names, budget: &mut usize) -> Option<String> {
    *budget = budget.checked_sub(l.terms.len())?;
    let l = &names.resolved(l)?;
    let holds = |k: i128| (if eq { k == 0 } else { k <= 0 }) != not;
    if let Some(k) = l.as_constant() {
        return Some(holds(k).to_string());
    }
    if let Some((b, off, on)) = names.bool_of(l) {
        return Some(match (holds(off), holds(on)) {
            (false, true) => b.to_string(),
            (true, false) => format!("!{b}"),
            (all, _) => all.to_string(),
        });
    }
    let (terms, k) = names.terms(l)?;
    let strict = !eq && k == 1;
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for (c, n) in &terms {
        let term = times(c.unsigned_abs(), n);
        match *c > 0 {
            true => left.push(term),
            false => right.push(term),
        }
    }
    let constant = left.is_empty();
    if k != 0 && !strict {
        match (constant, k > 0) {
            (true, _) => left.push(k.to_string()),
            (false, true) => right.push(format!("-{k}")),
            (false, false) => right.push(k.unsigned_abs().to_string()),
        }
    }
    let side = |xs: Vec<String>| match xs.is_empty() {
        true => "0".to_string(),
        false => xs.join(" + ").replace(" + -", " - "),
    };
    let (left, right) = (side(left), side(right));
    Some(match (eq, strict, not) {
        (true, _, false) => format!("{left} == {right}"),
        (true, _, true) => format!("{left} != {right}"),
        (false, true, false) => format!("{left} < {right}"),
        (false, false, false) => format!("{left} <= {right}"),
        // A number goes last, where it can.
        (false, true, true) if constant => format!("{right} <= {left}"),
        (false, false, true) if constant => format!("{right} < {left}"),
        (false, true, true) => format!("{left} >= {right}"),
        (false, false, true) => format!("{left} > {right}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const I64: Kind = Kind::Int(
        Lin {
            terms: Vec::new(),
            k: i64::MIN as i128,
        },
        Lin {
            terms: Vec::new(),
            k: i64::MAX as i128,
        },
    );

    fn sum(terms: &[(Var, i128)], k: i128) -> Lin {
        Lin {
            terms: terms.to_vec(),
            k,
        }
    }

    /// Names of `index`, `items.len()`, the greatest `isize`, a `bool` and
    /// two values that have none, 0 to 5.
    fn names(kinds: &[Kind]) -> Names<'_> {
        let mut names = Names::new(Some(2), kinds);
        for (v, n) in [(0, "index"), (1, "items.len()"), (3, "on")] {
            names.insert(v, n.to_string());
        }
        names
    }

    fn kinds() -> Vec<Kind> {
        vec![I64, I64, Kind::Bound(0, 1 << 126), Kind::Bool, I64, I64]
    }

    #[test]
    fn a_condition_reads_as_one_writes_it() {
        let kinds = kinds();
        let names = names(&kinds);
        let le = |terms: &[_], k| Formula::Le(sum(terms, k));
        let eq = |terms: &[_], k| Formula::Eq(sum(terms, k));
        let not = |f: Formula| Formula::Not(Box::new(f));
        for (f, text) in [
            (le(&[(0, 1), (1, -1)], 1), "index < items.len()"),
            (not(le(&[(0, 1), (1, -1)], 1)), "index >= items.len()"),
            (le(&[(0, 1)], -25), "index <= 25"),
            (not(le(&[(0, -1)], 0)), "index < 0"),
            (not(le(&[(0, -1)], 1)), "index <= 0"),
            (eq(&[(0, 1), (1, -1)], 97), "index == items.len() - 97"),
            (
                le(&[(0, i128::MIN)], 0),
                "0 <= 170141183460469231731687303715884105728 * index",
            ),
            // The greatest `usize`, and one less, and the greatest `isize`.
            (
                le(&[(0, 1), (2, -2)], -1),
                "index <= core::num::greatest::<usize>()",
            ),
            (
                le(&[(0, 1), (2, -2)], 0),
                "index < core::num::greatest::<usize>()",
            ),
            (
                le(&[(1, 1), (2, -1)], 0),
                "items.len() <= core::num::greatest::<isize>()",
            ),
            (le(&[(3, -1)], 1), "on"),
            (not(le(&[(3, -1)], 1)), "!on"),
            (le(&[(3, 1)], 0), "!on"),
            (le(&[(3, 1)], -1), "true"),
            // Both or neither.
            (
                Formula::iff(le(&[(3, -1)], 1), le(&[(0, 1)], -8)),
                "on == (index <= 8)",
            ),
            (
                Formula::iff(le(&[(0, 1)], -8), le(&[(3, -1)], 1).not()),
                "!on == (index <= 8)",
            ),
            // Said once, and with parentheses where there are two.
            (
                Formula::And(vec![
                    le(&[(0, 1)], -8),
                    Formula::Or(vec![le(&[(0, 1)], -8), le(&[(0, 1)], -8)]),
                ]),
                "index <= 8",
            ),
            (
                Formula::Or(vec![
                    le(&[(3, -1)], 1),
                    Formula::And(vec![le(&[(0, 1)], -8), le(&[(1, 1)], -8)]),
                ]),
                "on || (index <= 8 && items.len() <= 8)",
            ),
            (
                Formula::Or(vec![
                    not(Formula::And(vec![le(&[(0, 1)], -8), le(&[(1, 1)], -8)])),
                    le(&[(3, -1)], 1),
                ]),
                "!(index <= 8 && items.len() <= 8) || on",
            ),
            // One part decides it, whatever's not said of another.
            (Formula::And(vec![le(&[(4, 1)], 0), le(&[], 1)]), "false"),
        ] {
            assert_eq!(f.text(&names).as_deref(), Some(text));
        }
        assert_eq!(le(&[(4, 1)], 0).text(&names), None);
    }

    #[test]
    fn what_is_divided_has_parentheses() {
        let mut kinds = kinds();
        kinds.extend([I64, I64, I64, I64]);
        let mut names = names(&kinds);
        names.quotient(6, &sum(&[(0, 1)], 1), 2);
        names.quotient(7, &sum(&[(0, -1)], 0), 2);
        names.quotient(8, &sum(&[(0, 10)], 0), 4);
        names.product(9, 0, 6);
        for (l, text) in [
            (sum(&[(6, 1)], 0), "(index + 1) / 2"),
            (
                sum(&[(6, 3), (0, 1)], 1),
                "3 * ((index + 1) / 2) + index + 1",
            ),
            (sum(&[(6, -1)], 0), "-((index + 1) / 2)"),
            (sum(&[(7, 1)], 0), "-index / 2"),
            (sum(&[(8, 1)], 0), "10 * index / 4"),
            (sum(&[(9, 1)], 0), "index * ((index + 1) / 2)"),
        ] {
            let (terms, k) = names.terms(&l).unwrap();
            assert_eq!(sum_text(&terms, k), text);
        }
    }

    #[test]
    fn a_value_with_no_name_is_said_by_those_that_have() {
        let kinds = kinds();
        let mut names = names(&kinds);
        // `index` was 4, which was 5, one less each time; and 5 < items.len().
        let facts = [
            Formula::Le(sum(&[(5, 1), (1, -1)], 1)),
            Formula::Eq(sum(&[(4, 1), (5, -1)], -1)),
            Formula::Eq(sum(&[(0, 1), (4, -1)], -1)),
        ];
        assert_eq!(facts[0].text(&names), None);
        names.solve(&facts);
        assert_eq!(
            facts[0].text(&names).as_deref(),
            Some("index <= items.len() + 1")
        );
        // What it was solved by says nothing more.
        assert_eq!(facts[1].text(&names).as_deref(), Some("true"));
        // The same whichever is learned first.
        let mut other = super::tests::names(&kinds);
        other.solve(facts.iter().rev());
        assert_eq!(facts[0].text(&other), facts[0].text(&names));
    }

    /// What expression `e` of T is, `true` as 1 and `false` as 0, where
    /// `named` says what a name is. `None` if the machine's numbers don't
    /// hold it.
    fn value(e: &crate::ast::Expr, named: &HashMap<String, i128>) -> Option<i128> {
        use crate::ast::{BinOp, ExprKind, UnOp};
        let of = |e| value(e, named);
        Some(match &e.kind {
            ExprKind::Int(n, _) => i128::from(*n),
            ExprKind::Bool(b) => i128::from(*b),
            ExprKind::Unary(UnOp::Neg, x) => of(x)?.checked_neg()?,
            ExprKind::Unary(UnOp::Not, x) => i128::from(of(x)? == 0),
            ExprKind::Binary(op, l, r) => {
                let (a, b) = (of(l)?, of(r)?);
                match op {
                    BinOp::Add => a.checked_add(b)?,
                    BinOp::Sub => a.checked_sub(b)?,
                    BinOp::Mul => a.checked_mul(b)?,
                    BinOp::Div => a.checked_div(b)?,
                    BinOp::Eq => i128::from(a == b),
                    BinOp::Ne => i128::from(a != b),
                    BinOp::Lt => i128::from(a < b),
                    BinOp::Le => i128::from(a <= b),
                    BinOp::Gt => i128::from(a > b),
                    BinOp::Ge => i128::from(a >= b),
                    BinOp::And => a & b,
                    BinOp::Or => a | b,
                    op => panic!("`{op}` in a condition"),
                }
            }
            _ => {
                let text = crate::pretty::expr_text(e);
                *(named.get(&text)).unwrap_or_else(|| panic!("`{text}` is nothing's name"))
            }
        })
    }

    /// `text`, as T reads it.
    fn parsed(text: &str) -> crate::ast::Expr {
        let tokens = crate::lexer::lex(&format!("fn f() -> bool {{ {text} }}"));
        let program = tokens.and_then(crate::parser::parse);
        let program = program.unwrap_or_else(|e| panic!("`{text}` isn't T's: {}", e.message));
        match &program.fns[0].body.kind {
            crate::ast::ExprKind::Block(_, Some(value)) => (**value).clone(),
            other => panic!("`{text}` is {other:?}"),
        }
    }

    /// Every condition's text is T's, and means, read as T reads it, what
    /// the condition does: of values that have names, a quotient's and a
    /// product's among them, and of some that don't, which the equations
    /// known of them say.
    #[test]
    fn generated_conditions_mean_what_they_say() {
        const X: Var = 0;
        const Y: Var = 1;
        const SIZE: Var = 2;
        const B: Var = 3;
        // With no name: `OLD == X + 1`, and `OLDER == Y - OLD`.
        const OLD: Var = 4;
        const OLDER: Var = 5;
        // `(X + Y - 1) / 3`, `-X / 2`, `Y * ((X + Y - 1) / 3)`, and that by 2.
        const THIRD: Var = 6;
        const HALF: Var = 7;
        const PRODUCT: Var = 8;
        const OF_PRODUCT: Var = 9;
        let mut kinds = kinds();
        kinds.extend([I64, I64, I64, I64]);
        let mut names = Names::new(Some(SIZE), &kinds);
        names.insert(X, "(*x)".into());
        names.insert(Y, "y.len()".into());
        names.insert(B, "b".into());
        names.quotient(THIRD, &sum(&[(X, 1), (Y, 1)], -1), 3);
        names.quotient(HALF, &sum(&[(X, -1)], 0), 2);
        names.product(PRODUCT, Y, THIRD);
        names.quotient(OF_PRODUCT, &sum(&[(PRODUCT, 1)], 0), 2);
        let known = [
            Formula::Eq(sum(&[(X, -1), (OLD, 1)], -1)),
            Formula::Eq(sum(&[(Y, -1), (OLD, 1), (OLDER, 1)], 0)),
        ];
        names.solve(&known);

        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut pick = move |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 16) as usize % n
        };
        fn formula(pick: &mut impl FnMut(usize) -> usize, depth: usize) -> Formula {
            match if depth == 0 { pick(2) } else { pick(6) } {
                0 | 1 => {
                    let mut terms = Vec::new();
                    for v in 0..10 {
                        let c = [-6, -4, -2, -1, 1, 2, 3, 4][pick(8)];
                        if v != B && pick(4) == 0 {
                            terms.push((v, c));
                        }
                    }
                    let l = sum(&terms, pick(9) as i128 - 4);
                    match pick(5) {
                        0 | 1 => Formula::Le(l),
                        2 | 3 => Formula::Eq(l),
                        _ => Formula::holds(B),
                    }
                }
                2 => Formula::not(formula(pick, depth - 1)),
                3 => Formula::and([formula(pick, depth - 1), formula(pick, depth - 1)]),
                4 => Formula::or([formula(pick, depth - 1), formula(pick, depth - 1)]),
                _ => Formula::iff(formula(pick, depth - 1), formula(pick, depth - 1)),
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
        let (mut said, mut both) = (0, 0);
        for _ in 0..4000 {
            let f = formula(&mut pick, 2);
            let Some(text) = f.text(&names) else {
                continue;
            };
            said += 1;
            let read = parsed(&text);
            let mut seen = [false; 2];
            for _ in 0..40 {
                let [x, y] = [pick(17) as i128 - 8, pick(17) as i128 - 8];
                let size = pick(12) as i128;
                let b = pick(2) as i128;
                let third = (x + y - 1) / 3;
                let product = y * third;
                let old = x + 1;
                let values = [
                    x,
                    y,
                    size,
                    b,
                    old,
                    y - old,
                    third,
                    -x / 2,
                    product,
                    product / 2,
                ];
                let named = [
                    ("*x", x),
                    ("y.len()", y),
                    ("b", b),
                    (ISIZE, size),
                    (USIZE, 2 * size + 1),
                ];
                let named = named.map(|(n, v)| (n.to_string(), v)).into();
                let want = holds(&f, &values);
                seen[usize::from(want)] = true;
                assert_eq!(
                    value(&read, &named),
                    Some(i128::from(want)),
                    "`{text}` of {named:?}, from {f:?}"
                );
            }
            both += usize::from(seen == [true, true]);
        }
        // Most can be said, and of those many are true of some values and
        // false of others.
        assert!(said > 3000 && both > 1500, "{said} {both}");
    }
}
