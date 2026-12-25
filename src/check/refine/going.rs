//! That what says it `ends` does, the part each body's walk proves
//! (docs/138-ends.md): that what a loop `ends by` goes down each time
//! round (lemma E2), as does what a call of a function in the package is
//! given to end by, from what the function the call is in was (lemma E3).
//! Which of those calls go round, and so must, only the whole package
//! says: `check/ends.rs` does, of what's found here (`Descent`).

use super::super::ends::Descent;
use super::guesses::Resolved;
use super::logic::{Failure, Formula, Lin};
use super::mir::Frame;
use super::{Checker, Env, Place, RefinedSig, Val, Walk, Walked};
use crate::ast::Expr;
use crate::error::{Error, Span};
use crate::mir::LoopNote;
use crate::types::Type;
use std::collections::HashMap;

/// What a body's walk keeps to prove that its loops, and it, go down.
#[derive(Default)]
pub(super) struct Going {
    /// The function's symbol and name, if it says it `ends`.
    says: Option<(String, String)>,
    /// What it ends by, of what it was given.
    given: Vec<Result<Lin, Failure>>,
    /// Of each loop, by its span, what it ends by, and what that was at its
    /// head. Said of the head's values, which are variables no path binds
    /// again, so any path from the head may read it.
    loops: HashMap<Span, Down>,
    /// The loops that couldn't be proved to end.
    pub(super) endless: Vec<Error>,
    pub(super) descents: Vec<Descent>,
}

/// What a loop ends by.
#[derive(Clone)]
struct Down {
    by: By,
    was: Vec<Result<Lin, Failure>>,
}

#[derive(Clone)]
enum By {
    /// What it says.
    Said(Vec<Expr>),
    /// What a `for`'s iterator, variable `.0`, has left at most, by its
    /// type's `most`: it says nothing, in a function that ends.
    Most(Place, Resolved),
    /// How far a range of integers is from its end.
    Range(Place, [Resolved; 2]),
    /// Nothing's known.
    Nothing,
}

/// The ranges of core a `for` over ends by itself, whatever their integers:
/// each `next` that gives a value takes the start up or the end down, and
/// gives one only while the start isn't past the end.
const RANGES: &[&str] = &[
    "core::ops::Range",
    "core::ops::RangeInclusive",
    "core::ops::StepBy",
];

/// That `now` is less than `was`, in order: the first that differs goes
/// down, from what isn't negative. Where one has more than the other,
/// those both have (lemma E1).
fn goes_down(
    now: &[Result<Lin, Failure>],
    was: &[Result<Lin, Failure>],
) -> Result<Formula, Failure> {
    let mut same = Vec::new();
    let mut ways = Vec::new();
    let limit = Failure::ArithmeticLimit;
    for (i, (now, was)) in now.iter().zip(was).enumerate() {
        let (now, was) = match (now, was) {
            (Ok(now), Ok(was)) => (now, was),
            // What comes before may go down still.
            (Err(e), _) | (_, Err(e)) if i == 0 => return Err(*e),
            _ => break,
        };
        let mut way = same.clone();
        way.push(Formula::lt(now, was).ok_or(limit)?);
        way.push(Formula::le(&Lin::constant(0), was).ok_or(limit)?);
        ways.push(Formula::and(way));
        same.push(Formula::eq(now, was).ok_or(limit)?);
    }
    Ok(Formula::or(ways))
}

/// `n - 1`, or `a, b`: what's written after an `ends by`.
fn text(by: &[Expr]) -> String {
    let by: Vec<String> = by.iter().map(crate::pretty::expr_text).collect();
    by.join(", ")
}

impl Walk<'_> {
    /// As the walk of function `symbol` starts, of signature `sig`: what it
    /// ends by, of what it's given, if it says it ends.
    pub(super) fn starts_down(&mut self, symbol: &str, sig: Option<&RefinedSig>) {
        let Some(def) = self.cx.fn_def(symbol).filter(|d| d.ends.is_some()) else {
            return;
        };
        self.going.says = Some((symbol.to_string(), def.name.name.clone()));
        if let Some(sig) = sig {
            let entry = self.entry.clone();
            self.going.given = self.ending_terms(&sig.ends, Env::Call(&entry, &[]));
        }
    }

    /// The integers `by` are, in `env`.
    fn ending_terms(&mut self, by: &[Expr], env: Env) -> Vec<Result<Lin, Failure>> {
        (by.iter())
            .map(|e| match self.term(e, &Val::Other, env)? {
                Val::Int(l) => Ok(l),
                _ => Err(Failure::Unsupported),
            })
            .collect()
    }

    /// Is the walk in the body of a function that says it ends, rather than
    /// in a closure's, which a function that ends calls none of?
    fn must_end(&self) -> bool {
        self.going.says.is_some() && self.closures == 0
    }

    /// At the head of loop `lp`, whose invariant is known: what it ends by
    /// is what it is here, if it says it ends, or if the function does.
    pub(super) fn loop_starts_down(
        &mut self,
        fr: &Frame,
        lp: &LoopNote,
        it: Option<&super::guesses::ForIter>,
    ) {
        let by = match fr.ends(lp.head) {
            Some(by) => By::Said(by.into_iter().cloned().collect()),
            None if !self.must_end() => return,
            None => it.map_or(By::Nothing, |it| self.ending_iterator(it)),
        };
        let was = self.ending_now(&by);
        self.going.loops.insert(lp.span, Down { by, was });
    }

    /// What a `for` over `it` ends by.
    fn ending_iterator(&self, it: &super::guesses::ForIter) -> By {
        let place = Place::local(it.id);
        if let Some((_, most)) = self.most_measure(it) {
            return By::Most(place, most);
        }
        let ty = self.place_ty(&place);
        let Type::Adt(name, _, args) = &ty else {
            return By::Nothing;
        };
        if !RANGES.contains(&name.as_str()) {
            return By::Nothing;
        }
        let ends = ["start", "end"].map(|m| {
            let of = (self.cx.traits.impls.iter())
                .filter(|d| d.trait_name.is_none())
                .filter(|d| matches!(&d.self_ty, Type::Adt(n, ..) if n == name))
                .find_map(|d| d.methods.iter().find(|(n, _)| n == m))
                .map(|(_, s)| s.clone())?;
            let names = self.cx.scheme_of(&of)?.params.as_slice();
            let types = (names.len() == args.len())
                .then(|| std::rc::Rc::new(crate::types::Subst::new(names, args)));
            Some((of, types))
        });
        match ends {
            [Some(start), Some(end)] => By::Range(place, [start, end]),
            _ => By::Nothing,
        }
    }

    /// What a loop that ends by `by` ends by, here.
    fn ending_now(&mut self, by: &By) -> Vec<Result<Lin, Failure>> {
        match by {
            By::Said(by) => self.ending_terms(by, Env::Here),
            By::Most(it, most) => vec![self.most_of(it, most).ok_or(Failure::Unsupported)],
            By::Range(it, [start, end]) => {
                let (start, end) = (self.most_of(it, start), self.most_of(it, end));
                let left = start.and_then(|s| end?.sub(&s));
                vec![left.ok_or(Failure::Unsupported)]
            }
            By::Nothing => Vec::new(),
        }
    }

    /// Where loop `lp` goes round again, at `span`: what it ends by must
    /// be less than at its head.
    pub(super) fn loop_goes_down(&mut self, lp: &LoopNote, span: Span) {
        if !self.reachable {
            return;
        }
        let Some(Down { by, was }) = self.going.loops.get(&lp.span).cloned() else {
            return;
        };
        let now = self.ending_now(&by);
        if let By::Nothing = by {
            let e = self.may_not_end(lp);
            return self.endless(e);
        }
        let Err((reason, goal)) = self.proves_down(&now, &was) else {
            return;
        };
        let e = match &by {
            By::Said(said) => {
                let by = text(said);
                let at = said[0].span.to(said[said.len() - 1].span);
                let failure = self.not_less(&now, &was, reason, goal.as_ref(), &less(&by));
                let e = Error::ty(
                    span,
                    format!(
                        "can't prove `{by}`, which the loop ends by, goes down each time round"
                    ),
                );
                failure.attach(e).with_note(at, DOWN)
            }
            _ => self.may_not_end(lp),
        };
        self.endless(e);
    }

    /// `e`, of a loop, is said once.
    fn endless(&mut self, e: Error) {
        let said = &mut self.going.endless;
        if !said
            .iter()
            .any(|x| x.span == e.span && x.message == e.message)
        {
            said.push(e);
        }
    }

    /// That nothing says loop `lp` ends, in a function that says it does.
    fn may_not_end(&self, lp: &LoopNote) -> Error {
        let name = self.going.says.as_ref().map_or("", |(_, n)| n);
        Error::ty(
            lp.span,
            format!(
                "`{name}` says it `ends`, but this loop may not: say what gets smaller each time \
                 round, `ends by ..`, last before its body"
            ),
        )
    }

    /// Is `now` less than `was`? If it can't be proved, why, and what.
    fn proves_down(
        &mut self,
        now: &[Result<Lin, Failure>],
        was: &[Result<Lin, Failure>],
    ) -> Result<(), (Failure, Option<Formula>)> {
        let goal = goes_down(now, was).map_err(|e| (e, None))?;
        match self.proves(Some(&goal)) {
            Ok(()) => Ok(()),
            Err(reason) => Err((reason, Some(goal))),
        }
    }

    /// What to say of `goal`, that `now` is less than `was`, which can't be
    /// proved: it's `goes_down`'s, which leaves out what the logic can't say
    /// of the later values, so that it's false doesn't show that nothing
    /// goes down then.
    fn not_less(
        &self,
        now: &[Result<Lin, Failure>],
        was: &[Result<Lin, Failure>],
        reason: Failure,
        goal: Option<&Formula>,
        fallback: &str,
    ) -> super::ProofFailure {
        match now.iter().chain(was).all(Result::is_ok) {
            true => self.refused(reason, goal, None, fallback),
            false => self.proof_failure(reason, goal, None, fallback).unproved(),
        }
    }

    /// At a call at `span` of `symbol`, of signature `sig`, given `vals`,
    /// at type arguments `targs`: whether what it ends by is less than what
    /// the function the call is in does, if both say, and are of one
    /// package.
    pub(super) fn goes_down_to(
        &mut self,
        symbol: &str,
        sig: &RefinedSig,
        vals: &[Val],
        targs: &[(String, Type)],
        span: Span,
    ) {
        if sig.ends.is_empty() || self.going.given.is_empty() || !self.must_end() {
            return;
        }
        let Some((from, name)) = self.going.says.clone() else {
            return;
        };
        if !self.cx.one_package(&from, symbol) {
            return;
        }
        let now = self.ending_terms(&sig.ends, Env::Call(vals, targs));
        let was = self.going.given.clone();
        let failed = self.proves_down(&now, &was).err().map(|(reason, goal)| {
            let by = text(&sig.ends);
            let failure = self.not_less(&now, &was, reason, goal.as_ref(), &less(&by));
            let at = sig.ends[0].span.to(sig.ends[sig.ends.len() - 1].span);
            let what = match from == symbol {
                true => format!("can't prove `{by}` goes down in this call of `{name}` by itself"),
                false => format!(
                    "can't prove `{by}`, which `{}` ends by, is less here than what `{name}` does, \
                     which it may call in turn",
                    sig.name
                ),
            };
            failure.attach(Error::ty(span, what)).with_note(at, DOWN)
        });
        self.going.descents.push(Descent {
            from,
            to: symbol.to_string(),
            span,
            failed: failed.map(Box::new),
        });
    }
}

/// What's asked of `by`, what a loop or a call ends by, where the numbers
/// of it can't be said.
fn less(by: &str) -> String {
    format!("`{by}` is less than it was")
}

/// What a proof that something goes down needs.
const DOWN: &str = "it must be less than it was, and what it was at least 0; of several, the first \
                    that changes";

impl Walked {
    /// How many calls it found that may not go down.
    pub(super) fn not_down(&self) -> usize {
        self.descents.iter().filter(|d| d.failed.is_some()).count()
    }
}

impl Checker {
    /// Are functions `a` and `b` in one package?
    fn one_package(&self, a: &str, b: &str) -> bool {
        let root = |s| Some(self.modules.package_root(self.fn_def(s)?.module));
        root(a) == root(b)
    }
}
