//! That a function that says it `ends` does, the part only the whole
//! package says (docs/138-ends.md): that what it calls says so too, and
//! that where its calls lead back to it, what it `ends by` goes down each
//! time round. What its loops end by, and what each call's end by is less
//! than, the walk of its body proves (`refine/going.rs`).
//!
//! A call that hasn't ended, whose loops all do, has called something that
//! hasn't: so there's a chain of calls with no end. The functions that say
//! they end are finitely many, and call only one another, so the chain goes
//! round among some of them for good (*a component* of the graph of their
//! calls), and what they end by goes down each time, from what isn't
//! negative: which can't go on (lemmas E1 to E4).
//!
//! What a function that ends calls through a value, a closure's body or a
//! `fn`, says nothing of ending, so it calls none. A method of a type
//! parameter's is whatever impl it's given, so it's asked of who gives it:
//! a call of `f<T: Eq>` ends if the `eq` it's given does.

use super::traits::fields;
use super::*;
use crate::error::Edit;
use crate::intrinsic::{held, is_intrinsic_type};
use crate::mir::{Bb, Const, Key, Operand, Point, Rvalue, StmtKind};
use crate::traits::{COPY, DISCARD, DISCARD_WHEN, EQ, MARKERS, ORD, SEALED_TRAITS, SEND, SYNC};
use crate::types::Subst;
use std::collections::{HashMap, HashSet};

/// What a body's walk found of one of its calls: whether what the function
/// called ends by is less than what the one it's in does.
#[derive(Clone)]
pub(super) struct Descent {
    pub(super) from: String,
    pub(super) to: String,
    pub(super) span: Span,
    /// If it couldn't be proved, the error to say, if the call leads back.
    pub(super) failed: Option<Box<Error>>,
}

/// A function that ends, `to`, that one that does may call, at `span`.
struct Edge {
    to: String,
    span: Span,
    /// By its name, so the walk saw what it's given; or, with what's said
    /// of it, by a method its types are given with, which proves nothing of
    /// what it's given.
    through: Option<String>,
}

/// What a bound says of a type, which a function is given by its caller: a
/// type parameter, or a projection of one, and a trait.
type Given = Vec<(Type, String)>;

/// The body being looked at.
struct Body {
    /// What its own bounds say, that its callers were asked of.
    given: Given,
    edges: Vec<Edge>,
    /// The impls it gives to what it calls, and those they need, each once.
    impls: Vec<Used>,
    /// Which of those each is, by its trait and type.
    at: HashMap<(String, Type), usize>,
    /// Where it's looked at now.
    span: Span,
}

/// An impl of trait `tr` that a body gives, for type `ty`, where it first
/// does.
struct Used {
    tr: String,
    ty: Type,
    span: Span,
    /// The impls it needs, by where they are among the body's.
    needs: Vec<usize>,
    /// Why it may not need itself, if it may not.
    once: Option<Once>,
}

/// Why an impl that needs itself, as `==` of a tree does, of the trees in
/// it, may never end (lemma E5): it does if each time round it's of a
/// smaller value, as what's in a value is.
enum Once {
    /// It's a reference's, or it's written, for a type that holds one to
    /// what its type parameters are, and a `Cell` can make a reference lead
    /// back to where it is.
    Shared,
    /// It's written, and given more of its type parameters than to compare
    /// and to drop them: so it may be given a way to make a new one, as big
    /// as it likes, or to change one it has, or be given itself, by a trait
    /// that needs the one it's of.
    Made,
}

/// How many impls a body gives, at most, are looked at. A type that has
/// more in it than itself, as `struct N<T> { n: Option<Box<N<(T, T)>>> }`
/// has, has no end of them.
const MOST: usize = 2000;

/// The traits by which a type parameter's values are only compared and
/// dropped, those that can be derived whose methods are run here: given no
/// others, code generic in the type can't make one of its values, or change
/// how deep one goes.
const COMPARES_OR_DROPS: &[&str] = &[DISCARD, DISCARD_WHEN, EQ, ORD, COPY, SEND, SYNC];

/// Why something may not end: what's said after "`f` says it `ends`, but",
/// and where a function that doesn't say so is, to say it there.
struct Why(String, Option<Box<(Span, Fix)>>);

impl Why {
    fn new(what: String) -> Why {
        Why(what, None)
    }
}

impl Checker {
    /// Checks that each function of the package's that says it `ends`
    /// does, once its bodies are checked. What doesn't is among the proofs
    /// that failed, which the other checks don't hang on.
    pub(super) fn endings(&mut self) {
        let descents = std::mem::take(&mut self.descents);
        let own = &self.fns[self.from.all_fns..];
        if self.typing_libraries {
            return;
        }
        let mut errors = Vec::new();
        let mut edges: HashMap<&str, Vec<Edge>> = HashMap::new();
        for f in own {
            let by = self.unrun_ends(f, &mut errors);
            if f.ends.is_some() {
                let mut all = self.ending_body(f, &mut errors);
                all.extend(by);
                edges.insert(&f.symbol, all);
            }
        }
        let found: HashMap<(&str, &str, Span), Option<&Error>> = {
            let mut found: HashMap<_, Option<&Error>> = HashMap::new();
            for d in &descents {
                let at = found
                    .entry((d.from.as_str(), d.to.as_str(), d.span))
                    .or_default();
                *at = at.or(d.failed.as_deref());
            }
            found
        };
        let back = |from: &str, to: &str| {
            let (mut seen, mut next) = (HashSet::new(), vec![to]);
            while let Some(f) = next.pop() {
                if f == from {
                    return true;
                }
                if let Some((f, es)) = edges.get_key_value(f)
                    && seen.insert(*f)
                {
                    next.extend(es.iter().map(|e| e.to.as_str()));
                }
            }
            false
        };
        for f in own.iter().filter(|f| f.ends.is_some()) {
            let mut said = HashSet::new();
            for e in &edges[f.symbol.as_str()] {
                if !back(&f.symbol, &e.to) || said.contains(&e.span) {
                    continue;
                }
                if let Some(error) = self.goes_round(f, e, &found) {
                    said.insert(e.span);
                    errors.push(error);
                }
            }
        }
        errors.sort_by_key(|e| (e.span.start, e.span.end));
        self.proof_errors.extend(errors);
    }

    /// The error at call `e` in `f`, which leads back to `f`, unless what's
    /// ended by goes down there.
    fn goes_round(
        &self,
        f: &FnDef,
        e: &Edge,
        found: &HashMap<(&str, &str, Span), Option<&Error>>,
    ) -> Option<Error> {
        let (name, itself) = (&f.name.name, f.symbol == e.to);
        let to = self.fn_def(&e.to).expect("a function that ends");
        let by = |f: &FnDef| f.ends.is_some_and(|(_, by)| by);
        if let Some(through) = &e.through {
            return Some(Error::ty(
                e.span,
                format!(
                    "`{name}` says it `ends`, but {through}, which may lead back to `{name}`, and \
                     nothing says what gets smaller there: only a call by a function's name can"
                ),
            ));
        }
        // Each needs something to end by.
        if let Some(needs) = [f, to].into_iter().find(|f| !by(f)) {
            let (at, _) = needs.ends.expect("it ends");
            let calls = match itself {
                true => "calls itself".to_string(),
                false => format!("calls `{}`, which leads back to it", to.name.name),
            };
            let error = Error::ty(
                e.span,
                format!("`{name}` says it `ends`, but {calls}, and nothing says what gets smaller"),
            );
            let what = format!(
                "say what `{}` ends by, an integer of its parameters that's less in each call: \
                 `ends by ..`",
                needs.name.name
            );
            return Some(error.with_note(at, what));
        }
        match found.get(&(f.symbol.as_str(), e.to.as_str(), e.span)) {
            Some(None) => None,
            Some(Some(e)) => Some((*e).clone()),
            // The walk never saw it, so nothing was proved.
            None => Some(Error::ty(
                e.span,
                format!(
                    "can't prove that what `{}` ends by goes down in this call",
                    to.name.name
                ),
            )),
        }
    }

    /// The functions that end that `f`, which says it does, may call; and
    /// in `errors`, what it does that may not end.
    fn ending_body(&self, f: &FnDef, errors: &mut Vec<Error>) -> Vec<Edge> {
        let mir = self.mir.borrow();
        let Some(body) = mir.get(&Key::Fn(f.symbol.clone())) else {
            // An intrinsic, or one that didn't check.
            return Vec::new();
        };
        // What's made only for what it proves is asked more, on its own.
        let unrun = body.unrun_calls().expect("each gives something back");
        let unrun: HashSet<Point> = unrun.into_iter().flat_map(|(_, _, ps)| ps).collect();
        let mut run = Vec::new();
        let mut seen = HashSet::new();
        let mut next = vec![Bb(0)];
        while let Some(at) = next.pop() {
            if !seen.insert(at) {
                continue;
            }
            next.extend(body.successors(at));
            run.extend(
                (0..body.blocks[at.0].stmts.len())
                    .map(|index| Point { block: at, index })
                    .filter(|p| !unrun.contains(p)),
            );
        }
        let given = self.given(&f.scheme.preds);
        let says = format!("`{}` says it `ends`, but", f.name.name);
        self.points_end(body, &run, given, &says, errors)
    }

    /// That each call `f`'s body, and its closures', make only for what it
    /// proves, `by g(x);`, ends, whether `f` says that it does or not: else
    /// what `g` says it gives back, it may never (docs/139-by.md). In
    /// `errors`, what may not; and the functions that end that `f` itself,
    /// not a closure of its, may call there.
    ///
    /// Nothing is given there: only a caller that says it ends is asked
    /// whether the impls it gives do (lemma B3).
    fn unrun_ends(&self, f: &FnDef, errors: &mut Vec<Error>) -> Vec<Edge> {
        let mir = self.mir.borrow();
        let mut out = Vec::new();
        let mut next = vec![Key::Fn(f.symbol.clone())];
        while let Some(key) = next.pop() {
            let Some(body) = mir.get(&key) else { continue };
            for (_, _, points) in body.unrun_calls().expect("each gives something back") {
                let says = "what's after `by` must end, but it";
                let edges = self.points_end(body, &points, Vec::new(), says, errors);
                if matches!(key, Key::Fn(_)) {
                    out.extend(edges);
                }
            }
            next.extend(body.closures_made().map(Key::Closure));
        }
        out
    }

    /// The functions that end that the statements of `body` at `points` may
    /// call, given `given`; and in `errors`, what there may not end, which
    /// `says` starts to say.
    fn points_end(
        &self,
        body: &crate::mir::Body,
        points: &[Point],
        given: Given,
        says: &str,
        errors: &mut Vec<Error>,
    ) -> Vec<Edge> {
        let mut b = Body {
            given,
            edges: Vec::new(),
            impls: Vec::new(),
            at: HashMap::new(),
            span: Span::new(0, 0),
        };
        let mut said = HashSet::new();
        for p in points {
            let s = &body.blocks[p.block.0].stmts[p.index];
            b.span = s.span;
            let done = match &s.kind {
                StmtKind::Assign { value, .. } => match value {
                    Rvalue::Call(Operand::Const(Const::Fn(to, targs)), _) => {
                        self.call_ends(&mut b, to, targs)
                    }
                    Rvalue::Call(..) => Err(Why::new(
                        "calls a function it's given, or a closure, of which nothing says \
                         that it ends"
                            .into(),
                    )),
                    // `a < b` of what isn't an integer is `Ord`'s method.
                    Rvalue::Binary(_, _, _, id) if self.info.ord_calls.contains(id) => {
                        match self.info.instances.get(id) {
                            Some(Instance::Fn(to, targs)) => self.call_ends(&mut b, to, targs),
                            _ => unreachable!("a comparison calls an `Ord` method"),
                        }
                    }
                    Rvalue::Binary(BinOp::Eq | BinOp::Ne, x, y, _) => {
                        match x.place().or(y.place()) {
                            Some(p) => {
                                let mut t = body.locals[p.local.0].ty.clone();
                                for step in &p.proj {
                                    t = crate::borrowck::project(&self.adts, &t, *step);
                                }
                                self.impl_ends(&mut b, EQ, &t, None)
                            }
                            None => Ok(()),
                        }
                    }
                    _ => Ok(()),
                },
                StmtKind::Drop(_, t) => self.impl_ends(&mut b, DISCARD, t, None),
                _ => Ok(()),
            };
            let Err(Why(what, fix)) = done else {
                continue;
            };
            if said.insert((s.span, what.clone())) {
                let mut e = Error::ty(s.span, format!("{says} {what}"));
                if let Some(fix) = fix {
                    let (at, fix) = *fix;
                    e = e.with_note(at, "declared here").with_fix(fix);
                }
                errors.push(e);
            }
        }
        for (i, used) in b.impls.iter().enumerate() {
            let Some(once) = &used.once else { continue };
            if !b.needs_itself(i) {
                continue;
            }
            let (does, ty) = (does(&used.tr), &used.ty);
            let why = match once {
                Once::Shared => "which may lead back to itself, through a reference".to_string(),
                Once::Made => format!(
                    "whose impl of `{}` needs itself, and is given more than to compare and drop \
                     what's in it: so it may go round for ever",
                    source_name(&used.tr)
                ),
            };
            errors.push(Error::ty(
                used.span,
                format!("{says} {does} a `{ty}`, {why}"),
            ));
        }
        b.edges
    }

    /// Is `symbol`, not a trait's method without a body, one that ends: one
    /// that says it does, or that isn't run at all, a const, whose value is
    /// worked out before the program runs, or a measure, which the logic
    /// unfolds, and which can't lead back to itself (`measure_loops`).
    fn says_it_ends(&self, symbol: &str) -> bool {
        self.measures.contains_key(symbol)
            || (self.fn_def(symbol)).is_some_and(|d| d.ends.is_some() || d.konst)
    }

    /// Trait `tr`, and those it needs, and those they do.
    fn with_supers(&self, tr: &str) -> Vec<String> {
        let mut out = vec![tr.to_string()];
        let mut i = 0;
        while i < out.len() {
            for s in (self.traits.traits.get(&out[i])).map_or(&[][..], |d| &d.supers) {
                if !out.contains(s) {
                    out.push(s.clone());
                }
            }
            i += 1;
        }
        out
    }

    /// The methods of trait `tr` that a function that ends may call of
    /// a type it's given, and that every impl such a type is given with is
    /// asked to have end: those without a body, and those whose body in the
    /// trait says it `ends`; but none that's given impls of its own, by a
    /// bound it has. One that is can be given itself: `fn m<U: Tr>(&self,
    /// u: U) { u.m(u) }`.
    fn callable<'a>(&'a self, tr: &'a str) -> impl Iterator<Item = &'a crate::traits::MethodDef> {
        let own =
            move |p: &Pred| p.trait_name == tr && matches!(&p.ty, Type::Param(s, _) if s == "Self");
        (self.traits.traits.get(tr).into_iter())
            .flat_map(|d| &d.methods)
            .filter(move |m| m.scheme.preds.iter().all(own))
            .filter(|m| !m.provided || self.says_it_ends(&m.symbol))
    }

    /// What `preds`, a function's bounds or an impl's, give its body to
    /// call, which whoever gives it is asked of. What a trait's associated
    /// type is bounded by isn't among it, `T::Out: Tr` of a `T: Tr`: that
    /// comes with the impl for `T`, and may be the same one, so nobody is
    /// asked of it, and nothing is called through it (lemma E4).
    fn given(&self, preds: &[Pred]) -> Given {
        let mut out = Vec::new();
        for p in preds {
            for tr in self.with_supers(&p.trait_name) {
                let is = (p.ty.erased(), tr);
                if !out.contains(&is) {
                    out.push(is);
                }
            }
        }
        out
    }

    /// `t`, with the projections in it worked out that can be.
    fn worked_out(&self, t: &Type) -> Type {
        let t = self.solved(t);
        crate::traits::normalise(&self.traits.impls, &self.traits.anon(), &[], &t).erased()
    }

    /// That a call of `to` at type arguments `targs` ends, if what it does
    /// itself does (lemma E3).
    fn call_ends(&self, b: &mut Body, to: &str, targs: &[Type]) -> Result<(), Why> {
        let targs: Vec<Type> = targs.iter().map(|t| self.worked_out(t)).collect();
        let (mut to, mut targs) = self.callee_at(to, targs);
        let of = (self.traits.traits.iter())
            .find_map(|(tr, d)| Some((tr, d.methods.iter().find(|m| m.symbol == to)?)));
        if let Some((tr, m)) = of {
            let ty = targs[0].clone();
            let given = headless(&ty) && b.given.contains(&(ty.erased(), tr.clone()));
            // What a blanket impl gives a type parameter, as `IntoIterator`
            // of an iterator is, is what runs at every type it is (lemma R1
            // of docs/73-for-over-collections.md).
            let blanket = match headless(&ty) && !given {
                true => (self.traits.select(&ty, Some(tr), &[])).and_then(|(k, args)| {
                    let own = self.traits.impls[k].methods.iter();
                    let (_, s) = own.clone().find(|(n, _)| *n == m.name)?;
                    Some((s.clone(), args))
                }),
                false => None,
            };
            if let Some((symbol, mut args)) = blanket {
                args.extend(targs.drain(1..));
                (to, targs) = (symbol, args);
            } else if headless(&ty) {
                if !given || !self.callable(tr).any(|c| c.symbol == to) {
                    return Err(Why::new(format!(
                        "calls `{}`, a method of whatever type `{ty}` is, of which nothing says \
                         that it ends",
                        m.name
                    )));
                }
                if self.says_it_ends(&to) {
                    b.leads(&to, None);
                }
                return Ok(());
            } else if !(self.traits.select(&ty, Some(tr), &[]))
                .is_some_and(|(k, _)| !self.traits.impls[k].derived)
            {
                // The impl's own method isn't one of the trait's: so a
                // derived one's, or a built-in one's, or else, after, the
                // trait's default.
                return match self.callable(tr).any(|c| c.symbol == to) {
                    true => {
                        if m.provided {
                            b.leads(&to, None);
                        }
                        self.impl_ends(b, tr, &ty, None)
                    }
                    false => Err(Why::new(format!(
                        "calls `{}`, of `{}`'s own `{}`, which doesn't say that it does",
                        m.name,
                        ty,
                        source_name(tr)
                    ))),
                };
            }
        }
        let Some(def) = self.fn_def(&to) else {
            return Err(Why::new(format!("calls `{}`", source_name(&to))));
        };
        if !self.says_it_ends(&to) {
            return Err(self.unsaid(
                format!("calls `{}`, which doesn't say that it does", def.name.name),
                def,
            ));
        }
        b.leads(&to, None);
        // What it's given to call, of which an intrinsic may only drop.
        let s = Subst::new(&def.scheme.params, &targs);
        let intrinsic = self.info.intrinsics.contains_key(&to);
        let mut given = self.given(&def.scheme.preds);
        given.retain(|(_, tr)| !intrinsic || tr == DISCARD);
        for (ty, tr) in given {
            self.impl_ends(b, &tr, &s.apply(&ty), None)?;
        }
        Ok(())
    }

    /// That `what`, by function `def`, may not end, with the fix that says
    /// that it does, if it's the program's.
    fn unsaid(&self, what: String, def: &FnDef) -> Why {
        if self.modules.in_library(def.module) {
            return Why::new(what);
        }
        let fix = Fix::new(
            format!("say that `{}` ends", def.name.name),
            vec![Edit {
                span: def.ends_at,
                text: " ends".into(),
            }],
        );
        Why(what, Some(Box::new((def.name.span, fix))))
    }

    /// That each method of type `ty`'s impl of trait `tr` ends, if
    /// what it does itself does. `of` is the impl that needs it, among the
    /// body's, if one does. One that needs itself is asked of once: whether
    /// it may, `ending_body` says, when it knows them all.
    fn impl_ends(&self, b: &mut Body, tr: &str, ty: &Type, of: Option<usize>) -> Result<(), Why> {
        // Nothing of a marker's runs; and a scalar has no `discard`, `eq` or
        // `cmp` but the machine's and core's, which lead nowhere: an
        // integer's `Ord` is of an `Int`, which is `Ord`.
        if MARKERS.contains(&tr) && tr != DISCARD || SEALED_TRAITS.contains(&tr) {
            return Ok(());
        }
        let ty = self.worked_out(ty);
        let scalar = matches!(
            ty,
            Type::Int(_) | Type::Float(_) | Type::Bool | Type::Char | Type::Unit | Type::Never
        );
        if scalar && COMPARES_OR_DROPS.contains(&tr) {
            return Ok(());
        }
        if headless(&ty) {
            if !b.given.contains(&(ty.erased(), tr.to_string())) {
                return Err(Why::new(format!(
                    "{} a `{ty}`, of which nothing says that it ends",
                    does(tr)
                )));
            }
            return Ok(());
        }
        let is = (tr.to_string(), ty.clone());
        let known = b.at.get(&is).copied();
        let here = known.unwrap_or(b.impls.len());
        if let Some(of) = of {
            b.impls[of].needs.push(here);
        }
        if known.is_some() {
            return Ok(());
        }
        if here >= MOST {
            return Err(Why::new(format!(
                "{} a type with more types in it than are looked at",
                does(tr)
            )));
        }
        b.at.insert(is, here);
        b.impls.push(Used {
            tr: tr.to_string(),
            ty: ty.clone(),
            span: b.span,
            needs: Vec::new(),
            once: None,
        });
        self.impl_ends_at(b, tr, &ty, here)?;
        // What a bound of the trait's gives, its supertraits' do too.
        for s in self.with_supers(tr).iter().skip(1) {
            self.impl_ends(b, s, &ty, Some(here))?;
        }
        Ok(())
    }

    /// Does a value of `t`, what a written impl is for, lead to one of what
    /// the impl's type parameters are through a reference, or to anything by
    /// an address, which may be of anything? The fields it's said to have
    /// say so, and what's in an intrinsic type, as a list's buffer, is its
    /// own (lemma E5).
    fn shares(&self, t: &Type) -> bool {
        let (mut seen, mut next) = (HashSet::new(), vec![t.clone()]);
        while let Some(t) = next.pop() {
            match &t {
                Type::Ref(_, _, to) if has_params(to) => return true,
                Type::Ref(..) => {}
                Type::Adt(name, ..) if name == PTR => return true,
                Type::Adt(name, _, args) if is_intrinsic_type(name) => {
                    next.extend(held(name, args).iter().cloned());
                }
                Type::Adt(name, _, args) => {
                    if !seen.insert(t.erased()) {
                        continue;
                    }
                    // One with no end of types in it may have one there.
                    let Some(def) = self.adts.get(name).filter(|_| seen.len() < MOST) else {
                        return true;
                    };
                    let s = Subst::new(&def.params, args);
                    next.extend(fields(&def.kind).iter().map(|(_, t)| s.apply(t)));
                }
                t => next.extend(t.parts().cloned()),
            }
        }
        false
    }

    /// As `impl_ends`, of the impl itself, `here` among the body's.
    fn impl_ends_at(&self, b: &mut Body, tr: &str, ty: &Type, here: usize) -> Result<(), Why> {
        let found = (self.traits.select(ty, Some(tr), &[])).or_else(|| {
            (tr == DISCARD)
                .then(|| self.traits.select(ty, Some(DISCARD_WHEN), &[]))
                .flatten()
        });
        // What the impl needs, whether it's written or derived: an intrinsic
        // struct has no fields to say what's in it, as an arena's `Slots`
        // hasn't, whose values are dropped with it.
        if let Some((k, args)) = &found {
            let d = &self.traits.impls[*k];
            // What's dropped is owned, whatever it was found through.
            if !d.derived && !matches!(tr, DISCARD | DISCARD_WHEN) && self.shares(&d.self_ty) {
                b.impls[here].once = Some(Once::Shared);
            }
            let s = Subst::new(&d.params, args);
            for (t, tr) in self.given(&d.preds) {
                if !d.derived && !COMPARES_OR_DROPS.contains(&tr.as_str()) {
                    b.impls[here].once = Some(Once::Made);
                }
                self.impl_ends(b, &tr, &s.apply(&t), Some(here))?;
            }
        }
        let parts: Vec<Type> = match (&found, ty) {
            (Some((k, args)), _) if !self.traits.impls[*k].derived => {
                let d = &self.traits.impls[*k];
                for m in self.callable(d.trait_name.as_ref().expect("a trait's")) {
                    // One it leaves to the trait's default is called by name.
                    let Some((_, symbol)) = d.methods.iter().find(|(n, _)| *n == m.name) else {
                        continue;
                    };
                    let what = format!("{} a `{ty}`", does(tr));
                    if !self.says_it_ends(symbol) {
                        let what = format!("{what}, whose `{}` doesn't say that it does", m.name);
                        return Err(match self.fn_def(symbol) {
                            Some(def) => self.unsaid(what, def),
                            None => Why::new(what),
                        });
                    }
                    b.leads(symbol, Some(what));
                }
                return Ok(());
            }
            // Dropping a closure drops what it captured, and runs nothing of
            // its own.
            (_, Type::Adt(name, ..)) if let Some(c) = self.traits.closures.get(name) => {
                c.fields_at(ty)
            }
            (_, Type::Adt(name, _, args)) if let Some(def) = self.adts.get(name) => {
                let s = Subst::new(&def.params, args);
                if found.is_none() {
                    return Err(Why::new(format!(
                        "{} a `{ty}`, of which nothing says that it ends",
                        does(tr)
                    )));
                }
                fields(&def.kind).iter().map(|(_, t)| s.apply(t)).collect()
            }
            (_, Type::Ref(..)) if tr == DISCARD => return Ok(()),
            (_, Type::Ref(_, _, t)) => {
                b.impls[here].once = Some(Once::Shared);
                vec![(**t).clone()]
            }
            (_, Type::Box(t) | Type::Slice(t) | Type::Array(t, _)) => vec![(**t).clone()],
            (_, Type::Tuple(ts)) => ts.clone(),
            (
                _,
                Type::Int(_)
                | Type::Float(_)
                | Type::Bool
                | Type::Char
                | Type::Unit
                | Type::Never
                | Type::Str
                | Type::Fn(_),
            ) => return Ok(()),
            _ => {
                return Err(Why::new(format!(
                    "{} a `{ty}`, of which nothing says that it ends",
                    does(tr)
                )));
            }
        };
        for t in &parts {
            self.impl_ends(b, tr, t, Some(here))?;
        }
        Ok(())
    }
}

/// Is `t` a type with no head, whose impls are picked by whoever says what
/// it is?
fn headless(t: &Type) -> bool {
    matches!(
        t,
        Type::Param(..) | Type::Proj(..) | Type::Opaque(..) | Type::Var(_)
    )
}

/// Has `t` a type parameter in it?
fn has_params(t: &Type) -> bool {
    matches!(t, Type::Param(..)) || t.parts().any(has_params)
}

/// What using an impl of `tr` is called.
fn does(tr: &str) -> String {
    match tr {
        DISCARD | DISCARD_WHEN => "drops".to_string(),
        EQ => "compares".to_string(),
        tr => format!("uses the `{}` of", source_name(tr)),
    }
}

impl Body {
    /// Notes that it may call `to`, which ends, where it's looked at now;
    /// and how, if not by its name.
    fn leads(&mut self, to: &str, through: Option<String>) {
        self.edges.push(Edge {
            to: to.to_string(),
            span: self.span,
            through,
        });
    }

    /// Does the impl at `i` need itself, by whichever way round?
    fn needs_itself(&self, i: usize) -> bool {
        let mut seen = vec![false; self.impls.len()];
        let mut next = self.impls[i].needs.clone();
        while let Some(at) = next.pop() {
            if at == i {
                return true;
            }
            if !std::mem::replace(&mut seen[at], true) {
                next.extend(&self.impls[at].needs);
            }
        }
        false
    }
}
