//! Closures: checking a lambda against the signature its context wants
//! (`Checker::lambda`), and closures as values of types of their own (see
//! docs/06c-closures.md). One that captures nothing can be used where a
//! function type is wanted, as its body (`Checker::reify`).
//!
//! A closure is a struct of what it captures, with an impl of the `Fn`
//! traits whose body is the closure's: its type is a
//! `Type::Adt` named by its symbol, whose definition is a
//! `traits::ClosureDef`. How it captures each variable, and so which of the
//! traits it implements, depends on the types of what the body does with
//! them, so it's worked out once the function it's in has its types
//! (`Checker::settle_closures`), after that of each closure those types
//! have in them (`Checker::settle_captures`). Until then, what it
//! implements isn't asked (`Checker::oblige` waits).
//!
//! A variable is captured the least way that does what the body does with
//! it: by `&` if it's only read, by `&mut` if it's changed or borrowed
//! mutably, and by value if it's moved out of. `move` captures everything
//! by value. Then the closure is
//!
//! - `FnOnce` only, if its body moves out of what it captured by value, or
//!   it owns something that isn't `Discard`: a value that must be used up
//!   can only be used up once. Its body then has to (see `moves::linear`),
//!   so that whatever implements `FnMut` may be thrown away;
//! - `FnMut` if it changes what it captured, or borrows it mutably;
//! - `Fn` otherwise.
//!
//! The borrow checker checks the body as a function taking the closure by
//! `&`, `&mut` or by value, as its kind says, and each capture is a field
//! of that: so a closure can't give out what it holds by `&mut` twice, or
//! what it owns at all (see `borrowck::closure`).

use super::generics::Lifetimes;
use super::scope::Binding;
use super::typed::Captured;
use super::{Checker, Local, Target, result_span};
use crate::ast::*;
use crate::error::{Error, Span};
use crate::mir::Proj;
use crate::traits::FN_ONCE;
use crate::traits::{FnKind, Pred};
use crate::types::{FnType, Region, Type};
use std::collections::HashMap;
use std::sync::Arc;

/// A closure in the function being checked whose captures, and the
/// lifetimes of whose result, are to be worked out at its end.
#[derive(Clone)]
pub(super) struct Pending {
    /// Its type's symbol.
    pub(super) symbol: String,
    pub(super) lambda: Arc<Lambda>,
    /// The variables it captures, by id, in the order it names them.
    pub(super) captured: Vec<NodeId>,
    /// Its type, as the checker made it.
    pub(super) ty: Type,
    /// How many of its result's lifetimes are still to work out
    /// (`result_lifetime`).
    pub(super) later: usize,
    /// Is its signature what a bound says? Then none of its result's
    /// lifetimes is worked out from its body.
    pub(super) decided: bool,
}

/// The `i`th lifetime of closure `l`'s result, until it's worked out from
/// its body (`Checker::decide_result`). Each closure's are its own.
pub(super) fn result_lifetime(l: &Lambda, i: usize) -> Region {
    Region::Result(l.id, i)
}

/// The name of the `i`th lifetime parameter of closure `l`'s type, which no
/// program can write. No other closure has one of that name: the borrow
/// checker checks a closure's body with the lifetimes of the function or
/// closure it's written in beside its own, by their names
/// (`borrowck::closure`), so one written in another, each with a `'_k0`,
/// had what its body needs of its own asked of the other's (lemma L3 of
/// docs/06c-closures.md).
fn own_lifetime(l: &Lambda, i: usize) -> String {
    format!("'_k{}.{i}", l.id.0)
}

/// The symbol of closure `l`'s type, by its node and not by where it's
/// written: the `Ok` of `|| Ok` is a closure too (`variants`), written
/// where the other's body is.
fn symbol(l: &Lambda) -> String {
    format!("{{closure#{}}}", l.id.0)
}

/// Is `r` a lifetime of a closure's result still to work out?
pub(crate) fn is_result_lifetime(r: &Region) -> bool {
    matches!(r, Region::Result(..))
}

/// How a closure's body uses a variable, the most it needs: read it
/// through a `&`, through a `&mut`, or move it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Use {
    Read,
    /// Changes what it points to, if it's a reference.
    Unique,
    Mutate,
    Move,
}

impl Checker {
    //   Γ, x1 : T1, .., xn : Tn ⊢ e : R
    //  ---------------------------------- (T-Abs)
    //   Γ ⊢ |x1, .., xn| e : fn(T1, .., Tn) -> R
    //
    // Function *introduction*, the λ of the lambda calculus; T-App is its
    // elimination. The body sees Γ, so it can use the locals around it:
    // that's what makes it a closure.
    //
    // Nothing says what T1..Tn are. An annotation does, or else `sig`, the
    // signature wanted when checking (see `check`). Failing those, each is a
    // fresh variable, for `unify` to solve from how the body and the callers
    // use it.
    //
    // A `return` in the body returns from the closure, and nothing in it can
    // `break` out of a loop around it: the body is a function of its own.
    // Whether it diverges doesn't matter to the code around: making a
    // closure doesn't run it.
    //
    // Its effects are those of what's in its body, rather than the code
    // around it's: as a variable, at least what each has, worked out at
    // the end of the function (see `effects`).
    pub(super) fn lambda(&mut self, l: &Arc<Lambda>, sig: Option<FnType>) -> Result<Type, Error> {
        let outer_ret = self.ret.take();
        let outer_diverges = self.diverges.take();
        let outer_sites = std::mem::take(&mut self.effect_sites);
        self.loops.push(Target::Closure);
        let result = self.lambda_inner(l, sig);
        self.loops.pop();
        self.ret = outer_ret;
        self.diverges = outer_diverges;
        self.effect_sites = outer_sites;
        result
    }

    // A closure is generic over lifetimes as a function type is: over the
    // ones `sig` is, if it's wanted, or else over those left out in its
    // annotations, `|x: &i64|` taking a reference of any lifetime, which
    // each call picks. Unless `sig` says, its result's lifetimes, written
    // or not, are worked out from its body at the end of the function, as
    // one of those, or one fixed where it's made, such as of what it
    // borrows (`closures::result_lifetime`): a lifetime left out in a
    // written result means what it does anywhere in a body, one to infer.
    // (The borrow checker checks the body for every lifetime it's generic
    // over: see `borrowck::closure`.)
    fn lambda_inner(&mut self, l: &Arc<Lambda>, sig: Option<FnType>) -> Result<Type, Error> {
        // What it captures: the variables around it its body uses. How, is
        // worked out once their types are known (see `closures`).
        let captured = self.captured(l);
        self.typed.captures.insert(l.id, captured.clone());
        for (i, p) in l.params.iter().enumerate() {
            let name = &p.name.name;
            if name != "_" && l.params[..i].iter().any(|q| q.name.name == *name) {
                return Err(Error::ty(
                    p.name.span,
                    format!("parameter `{name}` is declared twice"),
                ));
            }
        }
        let declared = self.lifetimes.clone();
        let mut lts = Lifetimes::ClosureParams {
            declared: &declared,
            bound: Vec::new(),
        };
        let mut written = Vec::new();
        for p in &l.params {
            let t = p.ty.as_ref();
            written.push(
                t.map(|t| self.resolve_here_with(t, &self.type_params, &mut lts))
                    .transpose()?,
            );
        }
        let Lifetimes::ClosureParams { mut bound, .. } = lts else {
            unreachable!("still a closure's parameters")
        };
        let mut lts = Lifetimes::Body {
            declared: &declared,
        };
        let written_ret = match &l.ret {
            Some(t) => Some(self.resolve_here_with(t, &self.type_params, &mut lts)?),
            None => None,
        };
        let decided = sig.is_some();
        let (wanted, wanted_ret) = match sig {
            Some(sig) => {
                bound = sig.bound;
                (Some(sig.params), Some(*sig.ret))
            }
            None => (None, None),
        };
        let scope = self.locals.len();
        let mut params = Vec::new();
        for (i, p) in l.params.iter().enumerate() {
            let name = &p.name.name;
            let wanted = wanted.as_ref().map(|ps| ps[i].clone());
            let t = match (&p.ty, written[i].take(), wanted) {
                (Some(ann), Some(t), wanted) => self.annotation(t, ann.span, wanted)?,
                (_, _, Some(t)) => t,
                _ => self.fresh(
                    p.name.span,
                    format!("the type of `{name}`"),
                    format!("annotate it, e.g. `|{name}: i64|`"),
                ),
            };
            params.push(t.clone());
            let mut local = Local::param(&p.name, t);
            local.mutable = p.mutable.is_some();
            local.mut_span = p.mutable.map(|m| Span::new(m.start, p.name.span.start));
            if let Some(t) = &p.ty
                && !self.written_out(t).refinements().is_empty()
            {
                self.refined_params.insert(local.id());
            }
            self.lambda_params.insert(local.id());
            self.note_binds(std::slice::from_ref(&local), p.ty.is_none());
            self.bind(&local);
            self.locals.push(local);
        }
        let ret = match (&l.ret, written_ret) {
            (Some(ann), Some(t)) => Some(self.annotation(t, ann.span, wanted_ret)?),
            _ => wanted_ret,
        };
        self.ret = ret.clone();
        let ret = match ret {
            Some(r) => {
                self.check(&l.body, &r)?;
                r
            }
            // Its result is that of the body, and of any `return` in it.
            None => {
                let t = self.synth(&l.body)?;
                match self.ret.clone() {
                    Some(r) => {
                        self.fits(&t, &r, result_span(&l.body), |t, r| {
                            format!("this closure returns `{r}`, but its body is `{t}`")
                        })?;
                        r
                    }
                    None => t,
                }
            }
        };
        self.end_scope(scope);
        // Each lifetime of its result that's left to work out gets a
        // region of its own, to say what it is by once that's done.
        let mut later = 0;
        let mut next = || {
            later += 1;
            result_lifetime(l, later - 1)
        };
        let ret = match decided {
            true => ret,
            false => self.solved(&ret).map_regions(&mut |r| match r {
                // A nested closure's result is still undecided here.
                // Infer this closure's own result lifetime from its body
                // too, rather than retaining the nested placeholder.
                Region::Erased | Region::Result(..) => next(),
                Region::Named(n) if bound.contains(n) || n.starts_with("'_") => next(),
                r => r.clone(),
            }),
        };
        let sites = std::mem::take(&mut self.effect_sites);
        let effects = self.closure_effects(l.body.span);
        self.closure_sites(sites, &effects);
        let sig = FnType {
            params,
            ret: Box::new(ret),
            bound,
            effects: Box::new(effects),
        };
        Ok(self.closure_type(l, captured, sig, later, decided))
    }

    /// The variables around closure `l` its body uses, by id.
    pub(super) fn captured(&self, l: &Lambda) -> Vec<NodeId> {
        l.captures
            .iter()
            .filter_map(|name| match self.binding(name) {
                Some(Binding::Local(i)) if i >= self.barrier => Some(self.locals[i].id()),
                _ => None,
            })
            .collect()
    }

    /// `t`, the type a closure's annotation at `span` names, which must fit
    /// the one `wanted` from the context, if any, which is then what it is.
    fn annotation(&mut self, t: Type, span: Span, wanted: Option<Type>) -> Result<Type, Error> {
        self.mention(&t);
        match wanted {
            Some(w) => {
                self.unify_or(&t, &w, span, |t, w| format!("expected `{w}`, found `{t}`"))?;
                Ok(w)
            }
            None => Ok(t),
        }
    }
}

impl Checker {
    /// The type of closure `l`, whose signature is `sig`, which captures
    /// the variables `captured`, by id: one of its own, generic over every
    /// type parameter in scope.
    pub(super) fn closure_type(
        &mut self,
        l: &Arc<Lambda>,
        captured: Vec<NodeId>,
        sig: FnType,
        later: usize,
        decided: bool,
    ) -> Type {
        let symbol = symbol(l);
        let def = crate::traits::ClosureDef {
            params: self.type_params.clone(),
            lifetimes: Vec::new(),
            sig,
            kind: None,
            fields: Vec::new(),
            lambda: l.id,
        };
        self.adts.insert(
            symbol.clone(),
            crate::types::AdtDef {
                params: def.params.clone(),
                lifetimes: Vec::new(),
                bounds: Vec::new(),
                preds: Vec::new(),
                eqs: Vec::new(),
                kind: crate::types::AdtKind::Struct(Vec::new()),
            },
        );
        self.adts.proj.closures.insert(symbol.clone(), def.clone());
        self.traits.closures.insert(symbol.clone(), def);
        let args = self
            .type_params
            .iter()
            .map(|p| self.type_params.ty(p))
            .collect();
        let ty = Type::Adt(symbol.clone(), Vec::new(), args);
        self.closures.push(Pending {
            symbol,
            lambda: l.clone(),
            captured,
            ty: ty.clone(),
            later,
            decided,
        });
        ty
    }

    /// What calls of type variable `v` take and give, if a bound on what
    /// it's for says, for a closure with `n` parameters: from the goal
    /// `<_ as FnOnce>::(signature)` = `fn(..) -> ..` that a call's bound
    /// `F: Fn(..) -> ..` makes, with the lifetimes it's generic over.
    pub(super) fn wanted_sig(&self, v: u32, n: usize) -> Option<FnType> {
        self.goals
            .iter()
            .find_map(|g| match (&g.proj, self.shallow(&g.is)) {
                (Type::Proj(s, _, name), Type::Fn(sig))
                    if name == crate::traits::SIG
                        && self.shallow(s) == Type::Var(v)
                        && sig.params.len() == n =>
                {
                    Some(sig)
                }
                _ => None,
            })
    }

    /// Is `t` a closure type whose captures, or its result's lifetimes,
    /// aren't worked out yet, or does it have one in it? Then what it
    /// implements can't be asked yet: whether its signature is what a bound
    /// says depends on them.
    pub(super) fn has_unsettled_closure(&self, t: &Type) -> bool {
        let mut found = false;
        super::each_adt(t, &mut |name, _| {
            found |= self
                .traits
                .closures
                .get(name)
                .is_some_and(|c| c.kind.is_none());
        });
        found || t.regions().into_iter().any(is_result_lifetime)
    }

    /// At the end of a function, once its types are known: how each of its
    /// closures captures what it does, and so which `Fn` traits it
    /// implements, and the types of its fields; then how each call of what
    /// isn't a function type gets at what it calls. A closure's captures
    /// come after those of each closure they're worked out from, the ones
    /// in its body for a start (`settle_captures`). It returns the closures
    /// in the order to give them their lifetimes in (`lifetime_order`),
    /// which waits for the types to be checked (`closure_lifetimes`).
    ///
    /// Their effects aren't settled yet, as proofs decide those of
    /// operators (see `refine`): until they are, a closure's signature, and
    /// the types of what it captures, may have effect variables in them,
    /// which `resettle_closures` replaces with what they turn out to be.
    /// Nothing here depends on effects: a closure's captures and which `Fn`
    /// traits it implements are of what its body does with values, and its
    /// result's lifetimes of the borrow checker's regions, which effects
    /// don't have.
    pub(super) fn settle_closures(&mut self) -> Result<Vec<Pending>, Error> {
        let pending = std::mem::take(&mut self.closures);
        if let Some(knot) = self.settle_captures(&pending) {
            // Refused, as a closure whose type would have itself in it if
            // it is one, which says more.
            self.lifetime_order(&pending)?;
            return Err(knot);
        }
        self.settle_calls()?;
        let order = self.lifetime_order(&pending)?;
        let mut pending: Vec<Option<Pending>> = pending.into_iter().map(Some).collect();
        Ok((order.into_iter())
            .map(|i| pending[i].take().expect("each once"))
            .collect())
    }

    /// Then the lifetimes of each of the closures `pending`, and what those
    /// of its result left to work out are, which a closure's body needs all
    /// that `settle_closures` works out to say, and every type in it known,
    /// and every bound to hold: the borrow checker reads it, and would find
    /// no lifetimes in a type nobody knows, or in the `Try::Residual` of
    /// one that has none (`Checker::solve_types`). It returns the closures'
    /// symbols.
    pub(super) fn closure_lifetimes(
        &mut self,
        mut pending: Vec<Pending>,
    ) -> Result<Vec<String>, Error> {
        for p in &mut pending {
            self.settle_lifetimes(p)?;
            if p.later > 0 {
                self.settle_result(p)?;
            }
        }
        for p in &pending {
            self.has_its_closures_lifetimes(&p.symbol);
        }
        Ok(pending.into_iter().map(|p| p.symbol).collect())
    }

    /// The order to give the closures `pending` their lifetimes in
    /// (`settle_lifetimes`, `settle_result`): each after those in its
    /// fields' types and its signature, whose lifetimes are among its own,
    /// and after those written in its body, which working out its result's
    /// lifetimes lowers. Otherwise as they're written, innermost first:
    /// where a body is all another closure, as the `Ok` of `|| Ok` is one
    /// at the same place, that's which is in which.
    ///
    /// There's no such order for a closure whose type would have itself in
    /// it: its lifetimes would be among its own, and those among them, with
    /// no end. `let f = |g| n; f(f)` is one, and so is a closure that
    /// captures a variable it's later put in. It's refused, as Rust refuses
    /// it (lemma L2 of docs/06c-closures.md).
    fn lifetime_order(&self, pending: &[Pending]) -> Result<Vec<usize>, Error> {
        let index: HashMap<&str, usize> = (pending.iter().enumerate())
            .map(|(i, p)| (p.symbol.as_str(), i))
            .collect();
        let mut after: Vec<Vec<(usize, Via)>> = Vec::new();
        for (i, p) in pending.iter().enumerate() {
            let def = &self.traits.closures[&p.symbol];
            let mut needs = Vec::new();
            let mut note = |t: &Type, via: Via| {
                each_closure(t, &mut |name, _| {
                    if let Some(&j) = index.get(name) {
                        needs.push((j, via));
                    }
                })
            };
            for (k, (_, t)) in def.fields.iter().enumerate() {
                note(t, Via::Capture(k));
            }
            for (k, t) in def.sig.params.iter().enumerate() {
                note(t, Via::Param(k));
            }
            note(&def.sig.ret, Via::Result);
            let body = p.lambda.body.span;
            for (j, q) in pending.iter().enumerate() {
                let inner = q.lambda.body.span;
                let within = body.start <= inner.start && inner.end <= body.end;
                if within && (j < i || inner != body) {
                    needs.push((j, Via::Body));
                }
            }
            after.push(needs);
        }
        // Depth first: a closure is in the order once all it comes after
        // are. One that's met again before it's in is one that comes after
        // itself.
        fn visit(
            i: usize,
            after: &[Vec<(usize, Via)>],
            state: &mut [Visit],
            order: &mut Vec<usize>,
        ) -> Result<(), (usize, usize, Via)> {
            state[i] = Visit::Started;
            for &(j, via) in &after[i] {
                match state[j] {
                    Visit::No => visit(j, after, state, order)?,
                    Visit::Started => return Err((i, j, via)),
                    Visit::Done => {}
                }
            }
            state[i] = Visit::Done;
            order.push(i);
            Ok(())
        }
        let mut state = vec![Visit::No; pending.len()];
        let mut order = Vec::new();
        for i in 0..pending.len() {
            if state[i] == Visit::No
                && let Err((i, j, via)) = visit(i, &after, &mut state, &mut order)
            {
                let p = &pending[i];
                let how = match via {
                    Via::Capture(k) => {
                        let c = &self.typed.modes[&p.lambda.id][k];
                        format!("it captures `{}`, of type `{}`", c.name, self.solved(&c.ty))
                    }
                    Via::Param(k) => {
                        let def = &self.traits.closures[&p.symbol];
                        format!(
                            "its parameter `{}` is of type `{}`",
                            p.lambda.params[k].name.name, def.sig.params[k]
                        )
                    }
                    Via::Result => {
                        let def = &self.traits.closures[&p.symbol];
                        format!("its result is of type `{}`", def.sig.ret)
                    }
                    Via::Body => "a closure in its body holds it".to_string(),
                };
                let other = match i == j || via == Via::Body {
                    true => "",
                    false => ", and that closure's type has this one in it",
                };
                return Err(Error::ty(
                    p.lambda.body.span,
                    format!("this closure's type would have itself in it: {how}{other}"),
                ));
            }
        }
        Ok(order)
    }

    /// Gives closure `p` its lifetime parameters: one for each region in
    /// its fields' types and its signature, but for those of its result
    /// still to work out, which `settle_result` works out next.
    ///
    /// A closure's type in them is there with that closure's lifetimes,
    /// which the checker left out, as it makes the type before it knows
    /// how many there are. So each of them is one of this closure's too:
    /// what a closure it holds borrows, it borrows, and what one it takes
    /// or gives borrows is in its signature, as a reference's lifetime is
    /// (lemma L1 of docs/06c-closures.md). In its result, where no bound
    /// says what it gives, they're lifetimes left out, to work out with the
    /// rest; and so is any that the function's types brought there since
    /// the closure was checked.
    ///
    /// One that holds two of another has twice its lifetimes, so a few
    /// lines can make more than can be checked: more than
    /// `MOST_LIFETIMES` is refused.
    fn settle_lifetimes(&mut self, p: &mut Pending) -> Result<(), Error> {
        let l = p.lambda.clone();
        let mut def = self.traits.closures[&p.symbol].clone();
        let mut sig = def.sig.clone();
        sig.params = (sig.params.iter())
            .map(|t| self.closure_regions(t))
            .collect();
        let ret = self.closure_regions(&sig.ret);
        *sig.ret = match p.decided {
            true => ret,
            false => ret.map_regions(&mut |r| match r {
                Region::Result(of, _) if *of == l.id => r.clone(),
                Region::Erased | Region::Result(..) => {
                    p.later += 1;
                    result_lifetime(&l, p.later - 1)
                }
                r => r.clone(),
            }),
        };
        // Each region is a lifetime parameter of its own. Another closure's
        // result's, which a value that closure gave has in its type until
        // it's worked out, is a region as any other is.
        let mut lifetimes = Vec::new();
        let mut own = |r: &Region| {
            if matches!(r, Region::Result(of, _) if *of == l.id) {
                return r.clone();
            }
            let name = own_lifetime(&l, lifetimes.len());
            lifetimes.push(name.clone());
            Region::Named(name)
        };
        def.fields = (def.fields.iter())
            .map(|(n, t)| (n.clone(), self.closure_regions(t).map_regions(&mut own)))
            .collect();
        let Type::Fn(sig) = Type::Fn(sig).map_regions(&mut own) else {
            unreachable!("a signature is a function type")
        };
        if lifetimes.len() > MOST_LIFETIMES {
            return Err(Error::ty(
                l.body.span,
                format!(
                    "this closure's type would have {} lifetimes, one for each in the types of \
                     what it holds, takes and gives, those of the closures there too: the most \
                     is {MOST_LIFETIMES}",
                    lifetimes.len()
                ),
            ));
        }
        def.sig = sig;
        def.lifetimes = lifetimes;
        self.define_closure(&p.symbol, &def);
        Ok(())
    }

    /// Checks that each closure type in closure `symbol`'s fields' types
    /// and its signature has as many regions as that closure has
    /// lifetimes, which the borrow checker goes by: with fewer, what the
    /// closure there borrows would be nothing to it.
    fn has_its_closures_lifetimes(&self, symbol: &str) {
        let def = &self.traits.closures[symbol];
        let fields = def.fields.iter().map(|(_, t)| t);
        for t in fields.chain(&def.sig.params).chain([&*def.sig.ret]) {
            each_closure(t, &mut |name, regions| {
                if let Some(c) = self.traits.closures.get(name) {
                    assert_eq!(
                        regions.len(),
                        c.lifetimes.len(),
                        "a closure in `{t}`, of closure `{symbol}`, without its lifetimes"
                    );
                }
            });
        }
    }

    /// Once the function's effects are settled, the closures `symbols`
    /// with them in their signatures and the types of what they capture
    /// (see `settle_closures`).
    pub(super) fn resettle_closures(&mut self, symbols: &[String]) {
        for symbol in symbols {
            let mut def = self.traits.closures[symbol].clone();
            let Type::Fn(sig) = self.solved(&Type::Fn(def.sig.clone())) else {
                unreachable!("a signature is a function type")
            };
            def.sig = sig;
            for (_, t) in &mut def.fields {
                *t = self.solved(t);
            }
            self.define_closure(symbol, &def);
        }
    }

    /// Works out how each of the closures `pending` captures what it does
    /// (`captures`), each after those its own are worked out from. How a
    /// closure takes a variable depends on whether a type is `Copy`,
    /// whether it may be thrown away and how it's called, and of a
    /// closure's type those are what it captures, and how. So one that
    /// meets a closure without them (`settled`) has that one's worked out
    /// first, and starts again: `let id = |k| k; let keep = || *s + 1;
    /// id(keep)` has `keep`'s first, though it's written second. Otherwise
    /// as they're written, innermost first.
    ///
    /// That's asked of the types of what a body does something with, not
    /// of each variable it names: `|| pair.0` waits for no closure in the
    /// type of `pair.1`, which may be one that calls it.
    ///
    /// Where there's no such order, a closure's captures would be worked
    /// out from themselves, and it's refused, as each is that waits for it
    /// (lemma L4 of docs/06c-closures.md). It keeps the fields it would
    /// have were nothing so of what it asked, and no kind, so that nothing
    /// is asked of it. Its type mostly has itself in it then, which
    /// `lifetime_order` says best; if not, it's refused with the error this
    /// returns.
    fn settle_captures(&mut self, pending: &[Pending]) -> Option<Error> {
        let index: HashMap<&str, usize> = (pending.iter().enumerate())
            .map(|(i, p)| (p.symbol.as_str(), i))
            .collect();
        let mut state = vec![Visit::No; pending.len()];
        let mut knot = None;
        for i in 0..pending.len() {
            if state[i] == Visit::No {
                self.settle_from(i, pending, &index, &mut state, &mut knot);
            }
        }
        knot
    }

    /// `settle_captures` for closure `i` of `pending`, and those it waits
    /// for.
    fn settle_from(
        &mut self,
        i: usize,
        pending: &[Pending],
        index: &HashMap<&str, usize>,
        state: &mut [Visit],
        knot: &mut Option<Error>,
    ) {
        let p = &pending[i];
        state[i] = Visit::Started;
        loop {
            let wait = Wait::new();
            let found = self.captures(p, &wait);
            let Some((symbol, ty)) = wait.into_inner() else {
                self.keep_captures(p, found, true);
                break;
            };
            let j = index[symbol.as_str()];
            if state[j] == Visit::No {
                self.settle_from(j, pending, index, state, knot);
                continue;
            }
            // That one waits for this one, or for one that's refused.
            knot.get_or_insert_with(|| {
                let other = match i == j {
                    true => "what it captures itself",
                    false => "what that closure captures, and that on what this one does",
                };
                Error::ty(
                    p.lambda.body.span,
                    format!(
                        "this closure's captures can't be worked out: how it takes a value of \
                         type `{ty}` depends on {other}"
                    ),
                )
            });
            self.keep_captures(p, found, false);
            break;
        }
        state[i] = Visit::Done;
    }

    /// How closure `p` captures what it does, which `Fn` traits it
    /// implements for that, and its fields. If something that takes isn't
    /// known yet, `wait` says a closure it waits for (`settled`), and
    /// what's found is what it would be were nothing so of it.
    fn captures(&self, p: &Pending, wait: &Wait) -> Captures {
        let l = &*p.lambda;
        let mut uses: Uses = HashMap::new();
        self.uses_in(&l.body, Use::Read, true, &p.captured, &mut uses, wait);
        // What a predicate in it names, it reads whole, as checking the
        // predicate, and the interpreter, need the variable's place.
        let mut named = Vec::new();
        predicate_names(&l.body, &mut named);
        for p in (l.params.iter()).filter_map(|p| p.ty.as_ref()) {
            p.refinements()
                .into_iter()
                .for_each(|(_, _, pred)| names_in(pred, &mut named));
        }
        for id in &p.captured {
            if named.contains(&self.typed.binds[id].name) {
                note(&mut uses, *id, Vec::new(), Use::Read);
            }
        }
        let mut fields = Vec::new();
        let mut captures = Vec::new();
        let mut kind = FnKind::Fn;
        let mut why = String::new();
        for id in &p.captured {
            let bind = &self.typed.binds[id];
            let (var, t) = (bind.name.clone(), self.solved(&bind.ty));
            let used = uses
                .remove(id)
                .unwrap_or_else(|| vec![(Vec::new(), Use::Read)]);
            let moves = l.moves.is_some();
            for (path, used, cut) in self.capture_places(*id, &t, used, moves, wait) {
                let (name, t) = self.capture_name(&var, &t, &path);
                let mode = match (l.moves, used) {
                    (Some(_), _) | (None, Use::Move) => Capture::Value,
                    (None, Use::Mutate) => Capture::Mut,
                    (None, Use::Unique) => Capture::Unique,
                    (None, Use::Read) => Capture::Ref,
                };
                // What it holds is asked whenever the closure is, of the
                // closures in it too: taken whole where a place in it was
                // named, they weren't waited for yet.
                let known = mode != Capture::Value || self.settled(&t, wait);
                // What the body does with it, and what the closure is then.
                let (k, reason) = match (mode, used) {
                    (Capture::Value, Use::Move) => {
                        (FnKind::FnOnce, format!("it moves `{name}` out"))
                    }
                    (Capture::Value, _) if !(known && self.is_discard(&t)) => (
                        FnKind::FnOnce,
                        format!("it owns `{name}`, which must be used up"),
                    ),
                    (_, Use::Mutate) => (FnKind::FnMut, format!("it changes `{name}`")),
                    (_, Use::Unique) => {
                        (FnKind::FnMut, format!("it changes what `{name}` points to"))
                    }
                    _ => (FnKind::Fn, String::new()),
                };
                if k > kind {
                    kind = k;
                    why = reason;
                }
                let field = match mode {
                    Capture::Ref => Type::Ref(Region::Erased, false, Box::new(t.clone())),
                    Capture::Mut | Capture::Unique => {
                        Type::Ref(Region::Erased, true, Box::new(t.clone()))
                    }
                    Capture::Value => t.clone(),
                };
                fields.push((name.clone(), field));
                captures.push(Captured {
                    var: *id,
                    path,
                    name,
                    ty: t,
                    mode,
                    cut,
                });
            }
        }
        Captures {
            fields,
            captures,
            kind,
            why,
        }
    }

    /// Keeps what `captures` found of closure `p`: its fields, and its
    /// kind if it's `settled`. Without one, nothing is asked of it
    /// (`settle_captures`).
    fn keep_captures(&mut self, p: &Pending, found: Captures, settled: bool) {
        let symbol = &p.symbol;
        // Its lifetimes, one for each region in these, come once those of
        // the closures in them are known (`settle_lifetimes`).
        let def = &self.traits.closures[symbol];
        let sig = Type::Fn(def.sig.clone());
        let Type::Fn(sig) = self.solved(&sig) else {
            unreachable!("a signature is a function type")
        };
        let def = crate::traits::ClosureDef {
            params: def.params.clone(),
            lifetimes: Vec::new(),
            sig,
            kind: settled.then_some(found.kind),
            fields: found.fields,
            lambda: p.lambda.id,
        };
        self.closure_why.insert(symbol.clone(), found.why);
        self.define_closure(symbol, &def);
        self.info.captures.insert(
            p.lambda.id,
            (found.captures.iter())
                .map(|c| (c.name.clone(), c.mode))
                .collect(),
        );
        self.typed.modes.insert(p.lambda.id, found.captures);
    }

    /// Are the captures worked out of every closure in `t`, the type of
    /// something a closure's captures are being worked out from? If not,
    /// whether `t` is `Copy`, whether it may be thrown away and how it's
    /// called have no answer yet, and `wait` is told the first such
    /// closure, if it's the first it's told.
    ///
    /// It looks where `lifetime_order` does, so that a closure waited for
    /// that's in this one's fields or signature is one its lifetimes come
    /// after too; and at more than the trait solver would, which stops at a
    /// reference, as how much that reads of a type is its own to say.
    fn settled(&self, t: &Type, wait: &Wait) -> bool {
        let mut first = None;
        each_closure(t, &mut |name, _| {
            let closure = self.traits.closures.get(name);
            if first.is_none() && closure.is_some_and(|c| c.kind.is_none()) {
                first = Some(name);
            }
        });
        match first {
            Some(name) => {
                wait.get_or_init(|| (name.to_string(), t.clone()));
                false
            }
            None => true,
        }
    }

    /// `is_copy` of `t`, where a closure's captures are worked out: no, if
    /// that's not known yet (`settled`).
    fn settled_copy(&self, t: &Type, wait: &Wait) -> bool {
        self.settled(t, wait) && self.is_copy(t)
    }

    /// `is_discard` of `t`, as `settled_copy`.
    fn settled_discard(&self, t: &Type, wait: &Wait) -> bool {
        self.settled(t, wait) && self.is_discard(t)
    }

    /// The places in variable `id`, of type `var_ty`, a closure captures,
    /// from what its body does with each it names, `uses`, as the fields and
    /// `*`s from the variable, and how; all by value if it's `move` (lemmas
    /// K1 to K4 of docs/76-widths-and-captures.md):
    ///
    /// - K1. By `&`, it's the place the body names, through references and
    ///   boxes too: nothing changes it while the closure lives.
    /// - K2. By `&mut`, uniquely, or by value, it's no more than fields of
    ///   the variable: not through a reference or box, nor into a variable
    ///   declared with a refinement, nor a field of a struct whose fields
    ///   have refinements. Those relate the place to the rest, which the
    ///   function could change while the closure lives; what the closure
    ///   changes must keep them, and the rest is checked as it was when the
    ///   closure was made. Nor below a tuple's element or a field whose
    ///   type is a type argument (K2a), nor into a closure's parameter
    ///   (K2b): what's declared of those, which may relate places in them,
    ///   only the refinement checker knows (lemma O of
    ///   docs/79-what-a-capture-splits.md).
    /// - K3. By value, a place that isn't `Copy` is moved out: not out of a
    ///   struct that can't be taken apart here, which is taken whole.
    /// - K4. Where one place is in another, the other is captured, the
    ///   most either needs; which may cut it again.
    ///
    /// So the places are apart, and each the body names is in one.
    ///
    /// With each, why it's short of a place the body names in it, if it is
    /// (`cut`), for a note on a borrow it makes that clashes.
    fn capture_places(
        &self,
        id: NodeId,
        var_ty: &Type,
        uses: Vec<(Vec<Proj>, Use)>,
        moves: bool,
        wait: &Wait,
    ) -> Vec<(Vec<Proj>, Use, Option<String>)> {
        let refined = self.refined_var(id);
        let cut = |(path, used): (Vec<Proj>, Use)| {
            let (path, used, _) = self.cut(id, var_ty, path, used, moves, refined, wait);
            (path, used)
        };
        let mut places: Vec<(Vec<Proj>, Use)> = uses.iter().cloned().map(cut).collect();
        let merged = loop {
            // In order, a place comes right before those in it.
            places.sort_by(|a, b| a.0.cmp(&b.0));
            let mut merged: Vec<(Vec<Proj>, Use)> = Vec::new();
            for (path, used) in places {
                match merged.last_mut() {
                    // Changing a place through a reference in `q` only
                    // needs `q` unique.
                    Some((q, u)) if path.starts_with(q) => {
                        let used = match used {
                            Use::Mutate if !moves && self.through_ref(var_ty, &path, q.len()) => {
                                Use::Unique
                            }
                            used => used,
                        };
                        *u = (*u).max(used)
                    }
                    _ => merged.push((path, used)),
                }
            }
            let cut_again: Vec<(Vec<Proj>, Use)> = merged.iter().cloned().map(cut).collect();
            if cut_again == merged {
                break merged;
            }
            places = cut_again;
        };
        // Why each is short of what's named in it: unless the body names it
        // itself, why the first place in it that's cut to it was.
        (merged.into_iter())
            .map(|(q, used)| {
                let named = uses.iter().any(|(u, _)| *u == q);
                let why = (uses.iter())
                    .filter(|(u, _)| !named && u.starts_with(&q))
                    .find_map(|(u, how)| {
                        let (p, _, why) =
                            self.cut(id, var_ty, u.clone(), *how, moves, refined, wait);
                        (p == q).then_some(why).flatten()
                    });
                (q, used, why)
            })
            .collect()
    }

    /// Where a capture of place `path` in variable `id`, of type `var_ty`,
    /// used `used`, stops (`capture_places`), and how it's used then:
    /// changing what's through a reference only needs the reference to be
    /// unique, not `mut`. And why it stops short of `path`, if it does, as
    /// a note says it: "the closure captures `r`, not just `r.x`, as ...".
    #[allow(clippy::too_many_arguments)]
    fn cut(
        &self,
        id: NodeId,
        var_ty: &Type,
        path: Vec<Proj>,
        used: Use,
        moves: bool,
        refined: bool,
        wait: &Wait,
    ) -> (Vec<Proj>, Use, Option<String>) {
        let by_value = moves || used == Use::Move;
        if !by_value && used == Use::Read {
            return (path, used, None);
        }
        // The type of what each projection is of.
        let mut tys = vec![var_ty.clone()];
        for p in &path {
            let t = crate::borrowck::project(&self.adts, &tys[tys.len() - 1], *p);
            tys.push(self.solved(&t));
        }
        let var = &self.typed.binds[&id].name;
        let name = |k: usize| self.capture_name(var, var_ty, &path[..k]).0;
        let stop = |k: usize, why: Option<String>| {
            let through =
                (k..path.len()).any(|j| path[j] == Proj::Deref && matches!(tys[j], Type::Ref(..)));
            let used = match used {
                Use::Mutate if through && !moves => Use::Unique,
                used => used,
            };
            let why = why.map(|why| {
                let (q, named) = (name(k), name(path.len()));
                format!("the closure captures `{q}`, not just `{named}`, as {why}")
            });
            (path[..k].to_vec(), used, why)
        };
        if refined && !path.is_empty() {
            return stop(0, Some(format!("`{var}` is declared with a refinement")));
        }
        // A closure's parameter is declared what its call gives it (K2b).
        if self.lambda_params.contains(&id) && matches!(path.first(), Some(Proj::Field(_))) {
            return stop(
                0,
                Some(format!(
                    "`{var}` is a closure's parameter, which may be declared with a refinement \
                     where the closure is called"
                )),
            );
        }
        // Through a function's parameter that's a `&mut`, to a field of what
        // it points to: what's declared there is what its type says
        // (lemma E1 of docs/77-method-captures.md).
        let through_param = !by_value
            && self.fn_params.get(&id) == Some(&false)
            && matches!(var_ty, Type::Ref(_, true, _))
            && path.len() > 1;
        let mut end = path.len();
        let mut why = None;
        for (k, p) in path.iter().enumerate() {
            match p {
                Proj::Deref if k == 0 && through_param => {}
                Proj::Deref => {
                    end = k;
                    let r = name(k);
                    why = match &tys[k] {
                        // Named whole, `*r` is `r`: nothing's short.
                        _ if by_value || path.len() == 1 => None,
                        Type::Box(_) => Some(format!("`{r}` is a box")),
                        _ if k == 0 && self.fn_params.get(&id) == Some(&true) => {
                            Some(format!("`{r}` is declared `mut`"))
                        }
                        _ => Some(format!("`{r}` isn't a function's parameter")),
                    };
                    break;
                }
                Proj::Field(i) => {
                    // A field a refinement relates to another is captured
                    // with it, in the struct; one with a refinement of its
                    // own, whole (lemmas E2 and E3).
                    if let Type::Adt(s, ..) = &tys[k]
                        && let Some(fields) = self.field_refined.get(s)
                    {
                        if let Some(relates) = fields.relates(*i) {
                            (end, why) = (k, Some(relates));
                            break;
                        }
                        if k + 1 < path.len()
                            && let Some(own) = fields.own(*i)
                        {
                            (end, why) = (k + 1, Some(own));
                            break;
                        }
                    }
                    // So is one at a type argument's place, whose
                    // refinement, if it has one, may relate places in it
                    // (K2a).
                    if k + 1 < path.len() && self.at_type_argument(&tys[k], *i) {
                        let f = name(k + 1);
                        (end, why) = (
                            k + 1,
                            Some(format!(
                                "the type of `{f}` is a type argument, which may have a \
                                 refinement relating the places in it"
                            )),
                        );
                        break;
                    }
                }
                Proj::Variant(..) => unreachable!("a capture is never in a variant"),
                Proj::Front(_) | Proj::Back(..) | Proj::Rest(..) => {
                    unreachable!("a capture is never in a slice")
                }
            }
        }
        // Not just what a parameter points to: that's the parameter,
        // uniquely, as before.
        if end == 1 && path[0] == Proj::Deref {
            end = 0;
        }
        // Moved out, it can't take apart what only its module may.
        if by_value && !self.settled_copy(&tys[end], wait) {
            let whole = tys[..end]
                .iter()
                .position(|t| matches!(t, Type::Adt(s, ..) if !self.may_take_apart(s, t, wait)));
            end = whole.unwrap_or(end);
        }
        match end == path.len() {
            true => (path, used, None),
            false => stop(end, why),
        }
    }

    /// Is field `i` of a value of type `t` at a type argument's place: a
    /// tuple's element, or a struct's field declared of a type parameter or
    /// a projection? What a refinement of a type argument says is declared
    /// there (`targs::field_decl`), which the types written here needn't
    /// show (a `let` without one declares what its value's type has).
    fn at_type_argument(&self, t: &Type, i: usize) -> bool {
        match t {
            Type::Tuple(_) => true,
            Type::Adt(s, ..) => match self.adts.get(s).map(|d| &d.kind) {
                Some(crate::types::AdtKind::Struct(fs)) => {
                    matches!(fs.get(i), Some((_, Type::Param(..) | Type::Proj(..))))
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Does place `path` in a variable of type `var_ty` go through a
    /// reference after its first `from` projections?
    fn through_ref(&self, var_ty: &Type, path: &[Proj], from: usize) -> bool {
        let mut t = var_ty.clone();
        for (k, p) in path.iter().enumerate() {
            if k >= from && *p == Proj::Deref && matches!(t, Type::Ref(..)) {
                return true;
            }
            t = self.solved(&crate::borrowck::project(&self.adts, &t, *p));
        }
        false
    }

    /// May the function being checked take a value of struct `s`, of type
    /// `t`, apart, as `moves::abstraction` says?
    fn may_take_apart(&self, s: &str, t: &Type, wait: &Wait) -> bool {
        let own_discard = self.traits.own_discard(s) && !self.within_module_of(s);
        let abstract_ = self.is_abstract(s) && !self.settled_discard(t, wait);
        !own_discard && !abstract_
    }

    /// Is variable `id` declared with a refinement: a `let`'s, or a
    /// parameter's?
    fn refined_var(&self, id: NodeId) -> bool {
        self.refined_params.contains(&id)
            || (self.refined_lets.keys())
                .any(|pat| self.typed.sites.get(pat).copied().unwrap_or(*pat) == id)
    }

    /// How place `path` in variable `var`, of type `t`, is written, and its
    /// type: `p.x`, `r.x` for `(*r).x`, `*r`.
    fn capture_name(&self, var: &str, t: &Type, path: &[Proj]) -> (String, Type) {
        let mut name = var.to_string();
        let mut t = t.clone();
        let mut derefs = 0;
        for p in path {
            match p {
                Proj::Field(i) => {
                    let fields = crate::types::struct_fields(&self.adts, &t).expect("a struct");
                    name = format!("{name}.{}", fields[*i].0);
                    derefs = 0;
                }
                Proj::Deref => derefs += 1,
                Proj::Variant(..) => unreachable!("a capture is never in a variant"),
                Proj::Front(_) | Proj::Back(..) | Proj::Rest(..) => {
                    unreachable!("a capture is never in a slice")
                }
            }
            t = self.solved(&crate::borrowck::project(&self.adts, &t, *p));
        }
        ("*".repeat(derefs) + &name, t)
    }

    /// Works out the lifetimes of closure `p`'s result left to work out,
    /// from its body (`borrowck::decide_result`).
    fn settle_result(&mut self, p: &Pending) -> Result<(), Error> {
        let ty = self.solution(&p.ty);
        let decided = crate::borrowck::decide_result(self, &p.lambda, &ty, p.later)?;
        let l = p.lambda.id;
        let symbol = &p.symbol;
        let mut def = self.traits.closures[symbol].clone();
        // One fixed where it's made is a lifetime parameter of its own.
        let decided: Vec<Region> = decided
            .into_iter()
            .map(|r| match r {
                Region::Erased => {
                    let own = own_lifetime(&p.lambda, def.lifetimes.len());
                    def.lifetimes.push(own.clone());
                    Region::Named(own)
                }
                r => r,
            })
            .collect();
        let sig = Type::Fn(def.sig.clone()).map_regions(&mut |r| match r {
            Region::Result(of, i) if *of == l => decided[*i].clone(),
            r => r.clone(),
        });
        let Type::Fn(sig) = sig else {
            unreachable!("a signature is a function type")
        };
        def.sig = sig;
        self.define_closure(symbol, &def);
        Ok(())
    }

    /// Defines closure `symbol`'s struct, and what it implements, as `def`
    /// says.
    fn define_closure(&mut self, symbol: &str, def: &crate::traits::ClosureDef) {
        let adt = self.adts.get_mut(symbol).expect("the closure's struct");
        adt.lifetimes = def.lifetimes.clone();
        adt.kind = crate::types::AdtKind::Struct(def.fields.clone());
        self.adts
            .proj
            .closures
            .insert(symbol.to_string(), def.clone());
        self.traits.closures.insert(symbol.to_string(), def.clone());
    }

    /// Notes in `uses` what `e` does with the variables `captured`, as it's
    /// used as `how`. `value` says `e`'s value is what's used, rather than
    /// the place it names: a read of one that's `Copy` copies it, which
    /// only needs a `&`.
    fn uses_in(
        &self,
        e: &Expr,
        how: Use,
        value: bool,
        captured: &[NodeId],
        uses: &mut Uses,
        wait: &Wait,
    ) {
        // Using a value of `e`'s type: moving it, unless it's `Copy`.
        let ty = |e: &Expr| self.typed.exprs.get(&e.id).map(|t| self.solved(t));
        // A `&mut` used is reborrowed, as `Builder::use_place` does.
        let read = |e: &Expr| match ty(e) {
            Some(Type::Ref(_, true, _)) => Use::Unique,
            Some(t) if !self.settled_copy(&t, wait) => Use::Move,
            _ => Use::Read,
        };
        let mut go =
            |e: &Expr, how: Use, value: bool| self.uses_in(e, how, value, captured, uses, wait);
        // A reference used as another is reborrowed: `&*r`, or `&mut *r`,
        // which needs `r` unique, not `mut`. One that's at no place, `&mut
        // n` given where a `&` is wanted, or what a call gives, is made as
        // it is before it's reborrowed, so it uses what making it does:
        // `place_uses` would only send it back here.
        if let Some(&(_, mutable)) = self.typed.coerced.get(&e.id)
            && let ExprKind::Var(..) | ExprKind::Field(..) | ExprKind::Unary(UnOp::Deref, _) =
                &e.kind
        {
            let how = if mutable { Use::Unique } else { Use::Read };
            return self.place_uses(e, how, captured, uses, wait);
        }
        let how = match (how, value) {
            (Use::Read, true) => read(e),
            (how, _) => how,
        };
        match &e.kind {
            ExprKind::Var(..) | ExprKind::Field(..) | ExprKind::Unary(UnOp::Deref, _) => {
                self.place_uses(e, how, captured, uses, wait)
            }
            ExprKind::Unary(UnOp::Ref, x) => go(x, Use::Read, false),
            ExprKind::Unary(UnOp::RefMut, x) => go(x, Use::Mutate, false),
            ExprKind::Assign(_, place, v) => {
                go(place, Use::Mutate, false);
                go(v, Use::Read, true);
            }
            // `==` borrows both sides.
            ExprKind::Binary(BinOp::Eq | BinOp::Ne, l, r) => {
                go(l, Use::Read, false);
                go(r, Use::Read, false);
            }
            ExprKind::MethodCall(x, _, _, args) => {
                // Through references, `r.push(1)` is `push(&mut *r, 1)`.
                let receiver = self.typed.methods.get(&e.id);
                match receiver.map(|(_, derefs, autoref)| (*derefs, *autoref)) {
                    Some((_, Some(false))) => go(x, Use::Read, false),
                    Some((0, Some(true))) => go(x, Use::Mutate, false),
                    Some((_, Some(true))) => go(x, Use::Unique, false),
                    _ => go(x, Use::Read, true),
                }
                args.iter().for_each(|a| go(a, Use::Read, true));
            }
            ExprKind::Call(f, args) => {
                let callee = ty(f);
                let kind = match &callee {
                    Some(Type::Fn(_)) | None => None,
                    Some(t) => self.call_kind(t),
                };
                match kind {
                    // Called through what it points to: `&*f` or `&mut *f`,
                    // or as it is: by `&`, by `&mut`, or taking it. A
                    // closure without its captures has no kind yet, and is
                    // waited for as what's taken is.
                    Some((_, FnKind::Fn)) => go(f, Use::Read, false),
                    Some((0, FnKind::FnMut)) => go(f, Use::Mutate, false),
                    Some((_, FnKind::FnMut)) => go(f, Use::Unique, false),
                    Some((_, FnKind::FnOnce)) | None => go(f, Use::Read, true),
                }
                args.iter().for_each(|a| go(a, Use::Read, true));
            }
            ExprKind::Match(scrutinee, arms) => {
                let moves = (arms.iter()).any(|a| self.pattern_moves(&a.pat, scrutinee, wait));
                go(scrutinee, if moves { Use::Move } else { Use::Read }, false);
                for a in arms {
                    for cond in a.guard.iter().flat_map(|g| &g.conds) {
                        match cond {
                            Cond::Let(l) => {
                                let moves = self.pattern_moves(&l.pat, &l.expr, wait);
                                go(&l.expr, if moves { Use::Move } else { Use::Read }, false);
                            }
                            Cond::Bool(e) => go(e, Use::Read, true),
                        }
                    }
                    go(&a.body, Use::Read, true);
                }
            }
            ExprKind::Block(stmts, tail) => {
                for s in stmts {
                    match s {
                        Stmt::Let {
                            pat,
                            init: Some(init),
                            ..
                        } => {
                            let moves = self.pattern_moves(pat, init, wait);
                            go(init, if moves { Use::Move } else { Use::Read }, false);
                        }
                        Stmt::Expr(x) | Stmt::BlockLike(x) => go(x, Use::Read, true),
                        _ => {}
                    }
                }
                tail.iter().for_each(|t| go(t, Use::Read, true));
            }
            // An inner closure captures what it does from here: the same
            // places, the same way, but a copy of a `Copy` value only needs
            // a `&`. So its captures come first.
            ExprKind::Lambda(l) => {
                let inner = symbol(l);
                if let Some(c) = self.traits.closures.get(&inner)
                    && c.kind.is_none()
                {
                    let args = c.params.iter().map(|p| c.params.ty(p)).collect();
                    wait.get_or_init(|| (inner.clone(), Type::Adt(inner, Vec::new(), args)));
                    return;
                }
                let Some(captures) = self.typed.modes.get(&l.id) else {
                    return;
                };
                for c in captures {
                    if !captured.contains(&c.var) {
                        continue;
                    }
                    let used = match c.mode {
                        Capture::Ref => Use::Read,
                        Capture::Mut => Use::Mutate,
                        Capture::Unique => Use::Unique,
                        Capture::Value if self.is_copy(&c.ty) => Use::Read,
                        Capture::Value => Use::Move,
                    };
                    note(uses, c.var, c.path.clone(), used);
                }
            }
            _ => e
                .children()
                .into_iter()
                .for_each(|c| go(c, Use::Read, true)),
        }
    }

    /// `uses_in` for an expression used as a place, `how`: a variable,
    /// what's at a field of one, or what one points to, which is a use of
    /// that place in it (`Typed::place_path`); or a place in a value that
    /// isn't a variable's, `f().x`, which uses what it's made of.
    fn place_uses(&self, e: &Expr, how: Use, captured: &[NodeId], uses: &mut Uses, wait: &Wait) {
        if let Some((id, path)) = self.typed.place_path(e) {
            if captured.contains(&id) {
                note(uses, id, path, how);
            }
            return;
        }
        match &e.kind {
            // A function, a static or a const: nothing captured.
            ExprKind::Var(..) => {}
            ExprKind::Field(x, _) | ExprKind::Unary(UnOp::Deref, x) => {
                self.place_uses(x, how, captured, uses, wait)
            }
            _ => self.uses_in(e, how, false, captured, uses, wait),
        }
    }

    /// Does matching `pat` against `scrutinee` move out of it: does it bind
    /// a value that isn't `Copy` by value, or take apart one that isn't
    /// `Discard`, which uses it up?
    fn pattern_moves(&self, pat: &Pattern, scrutinee: &Expr, wait: &Wait) -> bool {
        let Some(t) = self.typed.exprs.get(&scrutinee.id) else {
            return true;
        };
        let t = self.solved(t);
        if matches!(t, Type::Ref(..)) {
            return false;
        }
        let takes_apart = !matches!(pat.kind, PatternKind::Wild | PatternKind::Bind(..));
        if takes_apart && !self.settled_discard(&t, wait) {
            return true;
        }
        let mut moves = false;
        pattern_sites(pat, &mut |site| {
            let Some(id) = self.typed.sites.get(&site) else {
                return;
            };
            let bind = &self.typed.binds[id];
            if bind.by_ref.is_none() && !self.settled_copy(&self.solved(&bind.ty), wait) {
                moves = true;
            }
        });
        moves
    }

    /// How a call of `t`, which isn't a function type, gets at what's
    /// called: through how many references, and by which of the `Fn`
    /// traits. `None` if it can't be called.
    pub(super) fn call_kind(&self, t: &Type) -> Option<(usize, FnKind)> {
        match self.solved(t) {
            Type::Fn(_) => Some((0, FnKind::Fn)),
            Type::Ref(_, m, inner) => {
                let (derefs, kind) = self.call_kind(&inner)?;
                match (m, kind) {
                    (false, FnKind::Fn) => Some((derefs + 1, FnKind::Fn)),
                    (true, FnKind::Fn | FnKind::FnMut) => Some((derefs + 1, FnKind::FnMut)),
                    _ => None,
                }
            }
            Type::Adt(symbol, ..) => Some((0, self.traits.closures.get(&symbol)?.kind?)),
            // What its bounds say: the strongest of the `Fn` traits they do.
            t @ (Type::Param(_, _) | Type::Proj(..) | Type::Opaque(..)) => {
                let env = (&self.adts.proj.env, &self.adts.proj.local);
                [FnKind::Fn, FnKind::FnMut, FnKind::FnOnce]
                    .into_iter()
                    .find(|k| self.traits.implements(&t, k.name(), env.0, env.1).is_ok())
                    .map(|k| (0, k))
            }
            _ => None,
        }
    }

    /// At the end of a function, once its closures are settled: how each of
    /// its calls of what isn't a function type gets at what it calls.
    pub(super) fn settle_calls(&mut self) -> Result<(), Error> {
        for (e, t, span) in std::mem::take(&mut self.calls) {
            let t = self.solved(&t);
            if super::unify::has_type_vars(&t) {
                continue;
            }
            let Some(call) = self.call_kind(&t) else {
                return Err(Error::ty(
                    span,
                    format!("this can't be called through a reference: `{t}` can be only once"),
                ));
            };
            self.typed.calls.insert(e, call);
            self.info.calls.insert(e, call);
        }
        Ok(())
    }

    /// Why a closure type, if `t` is one, implements only the `Fn` traits
    /// it does, for a message: "it moves `b` out".
    pub(super) fn closure_why(&self, t: &Type) -> Option<(FnKind, &str)> {
        let Type::Adt(symbol, ..) = t else {
            return None;
        };
        let kind = self.traits.closures.get(symbol)?.kind?;
        Some((kind, self.closure_why.get(symbol)?.as_str()))
    }

    /// The obligation for a callable `t` to be called, at `span`: the
    /// trait its calls need.
    pub(super) fn callable_pred(t: &Type) -> Pred {
        Pred {
            ty: t.clone(),
            trait_name: FN_ONCE.into(),
        }
    }
}

/// The most lifetimes a closure's type may have (`Checker::settle_lifetimes`).
/// What the borrow checker does with a closure's grows faster than their
/// number: a closure of 256 took `t check` 0.7 seconds, one of 1,024 took 7,
/// and one of 4,096 took 169, each two of the one before.
const MOST_LIFETIMES: usize = 1000;

/// How a closure captures what it does (`Checker::captures`).
struct Captures {
    /// Its fields, each with its type, but for its lifetimes.
    fields: Vec<(String, Type)>,
    /// The places it captures, a field each.
    captures: Vec<Captured>,
    /// The most of the `Fn` traits it implements, and why no more.
    kind: FnKind,
    why: String,
}

/// The first closure met without its captures while another's are worked
/// out, by its symbol, and the type asked about that it's in
/// (`Checker::settled`).
type Wait = std::cell::OnceCell<(String, Type)>;

/// How a closure's type has another's in it, or its lifetimes wait for
/// another's (`Checker::lifetime_order`): in the type of the field of its
/// `.0`th capture, of its `.0`th parameter or of its result, or as the
/// other is written in its body.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Via {
    Capture(usize),
    Param(usize),
    Result,
    Body,
}

/// Where `Checker::lifetime_order` is with a closure, or
/// `Checker::settle_captures`: not come to, come to but not past all it
/// comes after, or in the order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
    No,
    Started,
    Done,
}

/// Calls `f` with the name and regions of every struct and enum in `t`
/// that a value of it could hold, take or give: at any depth, but not in
/// effects, which are no values.
fn each_closure<'t>(t: &'t Type, f: &mut impl FnMut(&'t str, &'t [Region])) {
    match t {
        Type::Effects(_) => return,
        Type::Fn(sig) => {
            for p in sig.params.iter().chain([&*sig.ret]) {
                each_closure(p, f);
            }
            return;
        }
        Type::Adt(name, regions, _) => f(name, regions),
        _ => {}
    }
    for p in t.parts() {
        each_closure(p, f);
    }
}

/// What a closure's body does with the places in the variables it
/// captures: for each, by id, each place it names in it, as the fields and
/// `*`s from the variable, and how, in the order the body names them.
type Uses = HashMap<NodeId, Vec<(Vec<Proj>, Use)>>;

/// Notes that place `path` in variable `id` is used `how`, if that's more
/// than it was.
fn note(uses: &mut Uses, id: NodeId, path: Vec<Proj>, how: Use) {
    let places = uses.entry(id).or_default();
    match places.iter_mut().find(|(p, _)| *p == path) {
        Some((_, u)) => *u = (*u).max(how),
        None => places.push((path, how)),
    }
}

/// Adds to `out` the names the predicates in `e` name: its loops'
/// invariants and its `let`s' refinements, and its closures' parameters'.
fn predicate_names(e: &Expr, out: &mut Vec<String>) {
    let invariant = match &e.kind {
        ExprKind::While(_, _, inv, _) | ExprKind::WhileLet(_, _, inv, _) => inv.as_deref(),
        ExprKind::Loop(_, inv, _) => inv.as_deref(),
        ExprKind::For(f) => f.invariant.as_deref(),
        _ => None,
    };
    invariant.into_iter().for_each(|p| names_in(p, out));
    match &e.kind {
        ExprKind::Block(stmts, _) => {
            for s in stmts {
                if let Stmt::Let { ty: Some(t), .. } = s {
                    (t.refinements().into_iter()).for_each(|(_, _, p)| names_in(p, out));
                }
            }
        }
        ExprKind::Lambda(l) => {
            for t in l.params.iter().filter_map(|p| p.ty.as_ref()) {
                (t.refinements().into_iter()).for_each(|(_, _, p)| names_in(p, out));
            }
        }
        _ => {}
    }
    e.children()
        .into_iter()
        .for_each(|c| predicate_names(c, out));
}

/// Adds to `out` the names of variables `e` names.
fn names_in(e: &Expr, out: &mut Vec<String>) {
    if let ExprKind::Var(name, _) = &e.kind
        && !out.contains(name)
    {
        out.push(name.clone());
    }
    e.children().into_iter().for_each(|c| names_in(c, out));
}

/// Calls `f` with where each variable `p` binds is bound, out of the value
/// it matches: not under a `&` or `&mut` pattern, whose variables are copied
/// out from behind the reference, moving nothing of the value.
fn pattern_sites(p: &Pattern, f: &mut impl FnMut(NodeId)) {
    match &p.kind {
        PatternKind::Bind(..) => f(p.id),
        PatternKind::Variant(_, _, _, pats)
        | PatternKind::Or(pats)
        | PatternKind::Tuple(pats)
        | PatternKind::Array(pats) => pats.iter().for_each(|p| pattern_sites(p, f)),
        PatternKind::Struct(_, _, fields, _) => {
            fields.iter().for_each(|fp| pattern_sites(&fp.pat, f))
        }
        PatternKind::Rest(Some(p)) => pattern_sites(p, f),
        _ => {}
    }
}
