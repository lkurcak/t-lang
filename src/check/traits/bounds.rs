//! Bounds and `where` clauses: the predicates and equality bounds they
//! say, and the projections in them.

use crate::ast::*;
use crate::check::Checker;
use crate::check::generics::Lifetimes;
use crate::error::{Error, Span};
use crate::traits::FN_ONCE;
use crate::traits::Pred;
use crate::types::Type;

impl Checker {
    /// The trait bounds in `g`, whose type parameters are `params` and
    /// lifetimes `lifetimes`, and what its equality bounds say: `T: Iter`
    /// and `(T::Item, i64)` for `T: Iter<Item = i64>`. Bounds on
    /// projections, like `T::Item: Discard` for `T: Iter<Item: Discard>`,
    /// only if `on_projections`: a function's, not an impl's or a struct's,
    /// whose bounds resolution would then have to prove of what `T::Item`
    /// stands for, which may be a bigger type than the impl's.
    pub(in crate::check) fn preds(
        &mut self,
        g: &Generics,
        params: &crate::types::Params,
        lifetimes: &[String],
        on_projections: bool,
    ) -> Result<Bounded, Error> {
        // A type in a bound can name an associated type of a parameter,
        // as `F: Fn(I::Item)` does, which the parameter's own bounds say
        // which trait's it is: in scope while the types are worked out.
        let saved = self.adts.proj.env.clone();
        for (p, after) in &g.bounds {
            for b in after.iter().filter(|b| !b.name.name.starts_with('\'')) {
                if params.contains(&p.name)
                    && let Ok(tr) = self.trait_named(&b.name)
                {
                    self.adts.proj.env.push(Pred {
                        ty: params.ty(&p.name),
                        trait_name: tr,
                    });
                }
            }
        }
        let result = self.preds_in(g, params, lifetimes, on_projections);
        self.adts.proj.env = saved;
        result
    }

    fn preds_in(
        &mut self,
        g: &Generics,
        params: &crate::types::Params,
        lifetimes: &[String],
        on_projections: bool,
    ) -> Result<Bounded, Error> {
        let mut out: Vec<Pred> = Vec::new();
        let mut eqs: Vec<(Type, Type)> = Vec::new();
        // Where each of `eqs` is written.
        let mut spans: Vec<Span> = Vec::new();
        let mut effects: Vec<EffectBound> = Vec::new();
        let push = |out: &mut Vec<Pred>, pred: Pred| {
            if !out.contains(&pred) {
                out.push(pred);
            }
        };
        // What each bound is on, and how it's written, for messages: a type
        // parameter in `<..>`, or a type in a `where` clause, which can be
        // `Self` or a projection too.
        let mut subjects: Vec<(Option<Type>, String, &Vec<BoundItem>)> = g
            .bounds
            .iter()
            .map(|(p, after)| {
                let ty = params.contains(&p.name).then(|| params.ty(&p.name));
                (ty, p.name.clone(), after)
            })
            .collect();
        for (subject, after) in &g.wheres {
            let mut lts = Lifetimes::Assoc {
                declared: lifetimes,
            };
            let ty = self.resolve_unsized_with(subject, params, &mut lts)?;
            if !bounded(&ty) {
                return Err(Error::ty(
                    subject.span,
                    format!(
                        "a `where` clause can only bound a type parameter, `Self`, or an \
                         associated type of one, not `{ty}`"
                    ),
                ));
            }
            if let Some(l) = after.iter().find(|b| b.name.name.starts_with('\'')) {
                return Err(Error::ty(
                    l.span,
                    "a `where` clause can't say what outlives what (yet); say it in `<..>`",
                ));
            }
            subjects.push((Some(ty.clone()), ty.to_string(), after));
        }
        for (subject_ty, subject_name, after) in subjects {
            for b in after.iter().filter(|b| !b.name.name.starts_with('\'')) {
                let tr = self.trait_named(&b.name)?;
                let Some(ty) = subject_ty.clone() else {
                    continue;
                };
                let subject = Ident {
                    name: subject_name.clone(),
                    span: b.span,
                    id: self.fresh_id(),
                };
                push(
                    &mut out,
                    Pred {
                        ty: ty.clone(),
                        trait_name: tr.clone(),
                    },
                );
                // `F: Fn(i64) -> i64` says what `F`'s calls take and give,
                // as an equality bound on `FnOnce`'s signature.
                let callable = crate::traits::FN_TRAITS.contains(&tr.as_str());
                match (&b.sig, callable) {
                    (Some((ps, ret)), true) => {
                        let unit = TypeExpr {
                            kind: TypeExprKind::Unit,
                            span: b.span,
                            id: self.fresh_id(),
                        };
                        let written = TypeExpr {
                            kind: TypeExprKind::Fn(
                                ps.clone(),
                                Box::new(ret.as_deref().cloned().unwrap_or(unit)),
                                b.effects.clone(),
                            ),
                            span: b.span,
                            id: self.fresh_id(),
                        };
                        let mut lts = Lifetimes::Assoc {
                            declared: lifetimes,
                        };
                        let mut rhs = self.resolve_with(&written, params, &mut lts)?;
                        // With no `with`, an opaque type's or a type's
                        // parameter's: what its calls do is what they do,
                        // `<F as FnOnce>::e`, and nothing more is said
                        // (lemmas O3 and O4 of docs/104-open-fn-bounds.md).
                        // A function's, an impl's and a method's have an
                        // effect parameter of their own by now
                        // (`modules::Rewrite::open_effects`).
                        if b.effects.is_none()
                            && let Type::Fn(f) = &mut rhs
                        {
                            *f.effects = Type::effects([Type::Proj(
                                Box::new(ty.clone()),
                                FN_ONCE.into(),
                                crate::traits::CALLS.into(),
                            )]);
                        }
                        let lhs = Type::Proj(
                            Box::new(ty.clone()),
                            FN_ONCE.into(),
                            crate::traits::SIG.into(),
                        );
                        if eqs.iter().any(|(l, _)| *l == lhs) {
                            return Err(Error::ty(
                                b.span,
                                format!(
                                    "`{}` is said to take and give things twice; say it once",
                                    subject.name
                                ),
                            ));
                        }
                        eqs.push((lhs, rhs));
                        spans.push(b.span);
                    }
                    (None, true) => {
                        return Err(Error::ty(
                            b.span,
                            format!(
                                "say what calls of `{0}` take and give, as in `{0}: {tr}(i64) -> \
                                 i64`",
                                subject.name
                            ),
                        ));
                    }
                    (Some(_), false) => {
                        return Err(Error::ty(
                            b.span,
                            format!(
                                "`{tr}` isn't one of `Fn`, `FnMut` and `FnOnce`, so it takes no \
                                 signature"
                            ),
                        ));
                    }
                    (None, false) => {}
                }
                for a in &b.assoc {
                    let owner = match self.traits.assoc_owner(&tr, &a.name.name)[..] {
                        [ref o] => o.clone(),
                        [] => {
                            return Err(Error::ty(
                                a.name.span,
                                format!("trait `{tr}` has no associated type `{}`", a.name.name),
                            ));
                        }
                        ref more => {
                            return Err(Error::ty(
                                a.name.span,
                                format!(
                                    "`{}` is an associated type of several of `{tr}`'s traits: \
                                     {}; bound it on one of those",
                                    a.name.name,
                                    more.join(", ")
                                ),
                            ));
                        }
                    };
                    let lhs = Type::Proj(Box::new(ty.clone()), owner.clone(), a.name.name.clone());
                    let effect = (self.traits.traits.get(&owner))
                        .is_some_and(|d| d.assoc.iter().any(|x| x.name == a.name.name && x.effect));
                    // `e = {alloc}`: what the associated effect is at most,
                    // an upper bound as every effect bound is
                    // (docs/68.1-effect-bindings.md); `e = panic` is
                    // written as a type until here.
                    if effect {
                        let set = match &a.kind {
                            AssocBoundKind::Effects(set) => set.clone(),
                            AssocBoundKind::Eq(t) => match as_effect(t) {
                                Some(e) => EffectSet {
                                    items: vec![e],
                                    span: t.span,
                                    with: false,
                                },
                                None => {
                                    return Err(Error::ty(
                                        t.span,
                                        format!(
                                            "`{0}` is an associated effect of `{1}`: say what it \
                                             may be with effects, as in `{0} = {{alloc}}`",
                                            a.name.name,
                                            self.traits.shorten(&owner)
                                        ),
                                    ));
                                }
                            },
                            AssocBoundKind::Bounds(_) => {
                                return Err(Error::ty(
                                    a.name.span,
                                    format!(
                                        "`{0}` is an associated effect: it implements no traits; \
                                         say what it may be, as in `{0} = {{alloc}}`",
                                        a.name.name
                                    ),
                                ));
                            }
                        };
                        let mut lts = Lifetimes::Assoc {
                            declared: lifetimes,
                        };
                        let rhs = self.resolve_effects_with(&set, params, &mut lts)?;
                        if effects.iter().any(|(l, _)| *l == lhs) {
                            return Err(Error::ty(
                                a.name.span,
                                format!("`{lhs}` is said to be something twice"),
                            ));
                        }
                        effects.push((lhs, rhs));
                        continue;
                    }
                    if let AssocBoundKind::Effects(set) = &a.kind {
                        return Err(Error::ty(
                            set.span,
                            format!(
                                "`{0}` is an associated type, not an effect: say what it is with \
                                 a type, as in `{0} = i64`",
                                a.name.name
                            ),
                        ));
                    }
                    match &a.kind {
                        AssocBoundKind::Eq(t) => {
                            let mut lts = Lifetimes::Assoc {
                                declared: lifetimes,
                            };
                            // Its right side may have projections in it,
                            // `C: FromIterator<Item = Self::Item>`, as long
                            // as working it out never comes back to its
                            // left (`Checker::bounds_end`).
                            let rhs = self.resolve_with(t, params, &mut lts)?;
                            if eqs.iter().any(|(l, _)| *l == lhs) {
                                return Err(Error::ty(
                                    a.name.span,
                                    format!("`{lhs}` is said to be something twice"),
                                ));
                            }
                            eqs.push((lhs, rhs));
                            spans.push(t.span);
                        }
                        AssocBoundKind::Effects(_) => unreachable!("an effect's, above"),
                        AssocBoundKind::Bounds(traits) => {
                            if !on_projections {
                                return Err(Error::ty(
                                    a.name.span,
                                    format!(
                                        "a bound on an associated type, like `{}: {}`, can only \
                                         be on a function's type parameter: proving an impl's or \
                                         a type's bounds would then be about what `{lhs}` \
                                         stands for, which can be a bigger type",
                                        a.name.name, traits[0].name
                                    ),
                                ));
                            }
                            for t in traits {
                                let t = self.trait_named(t)?;
                                push(
                                    &mut out,
                                    Pred {
                                        ty: lhs.clone(),
                                        trait_name: t,
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
        // With the impls known so far: those still to come are looked at
        // with them (`Checker::bounds_end`).
        self.eqs_end(&out, &eqs, |k| spans[k])?;
        Ok((out, eqs, effects))
    }

    /// The type of projection `<s as tr>::name`, written at `span`, or
    /// `s::name` if `tr` isn't written: what it normalises to, or the
    /// projection itself, *rigid*, if it doesn't, as on a type parameter.
    /// `s` must implement the trait, and the shorthand is only for type
    /// parameters (and projections), whose bounds say which trait it means.
    pub(in crate::check) fn projection(
        &self,
        s: Type,
        tr: Option<&Ident>,
        name: &Ident,
        t: &TypeExpr,
        kind: crate::check::Kind,
    ) -> Result<Type, Error> {
        let (n, span) = (&name.name, t.span);
        // What the bounds in scope, and the trait's own for a projection,
        // say `s` implements.
        let traits_of = |s: &Type| -> Vec<String> {
            let mut out: Vec<String> = Vec::new();
            let mut bounds: Vec<String> = self
                .adts
                .proj
                .env
                .iter()
                .filter(|p| p.ty == *s)
                .map(|p| p.trait_name.clone())
                .collect();
            if let Type::Proj(_, of, a) = s
                && let Some(d) = self.traits.traits[of].assoc.iter().find(|d| d.name == *a)
            {
                bounds.extend(d.bounds.iter().cloned());
            }
            for b in bounds {
                for t in self.traits.implied(&b) {
                    if !out.contains(&t) {
                        out.push(t);
                    }
                }
            }
            out
        };
        let hole = matches!(&s, Type::Param(p, _) if p.starts_with('?'));
        let tr = match tr {
            Some(tr) => {
                let Some(def) = self.traits.traits.get(&tr.name) else {
                    return Err(Error::ty(tr.span, format!("unknown trait `{}`", tr.name)));
                };
                let owner = self.traits.assoc_owner(&tr.name, n);
                match owner.first() {
                    Some(o) if def.assoc.iter().any(|a| a.name == *n) || owner.len() == 1 => {
                        o.clone()
                    }
                    _ => {
                        return Err(Error::ty(
                            name.span,
                            format!("trait `{}` has no associated type `{n}`", tr.name),
                        ));
                    }
                }
            }
            None if !matches!(s, Type::Param(_, _) | Type::Proj(..)) || hole => {
                let mut with: Vec<&String> = self
                    .traits
                    .traits
                    .iter()
                    .filter(|(_, d)| d.assoc.iter().any(|a| a.name == *n))
                    .map(|(t, _)| t)
                    .collect();
                with.sort();
                let tr = with.first().map_or("Trait", |t| t.as_str());
                return Err(Error::ty(
                    span,
                    format!(
                        "`{s}::{n}` is short for a projection on a type parameter; on `{s}`, \
                         say which trait's `{n}` it is: write `<{s} as {tr}>::{n}`"
                    ),
                ));
            }
            None => {
                let mut owners: Vec<String> = Vec::new();
                for t in traits_of(&s) {
                    if self.traits.traits[&t].assoc.iter().any(|a| a.name == *n) {
                        owners.push(t);
                    }
                }
                owners.sort();
                match &owners[..] {
                    [o] => o.clone(),
                    [] => {
                        return Err(Error::ty(
                            span,
                            format!("none of `{s}`'s traits has an associated type `{n}`"),
                        ));
                    }
                    more => {
                        let all: Vec<String> = more
                            .iter()
                            .map(|t| format!("`<{s} as {t}>::{n}`"))
                            .collect();
                        return Err(Error::ty(
                            span,
                            format!("`{s}::{n}` could be {}; write which", all.join(" or ")),
                        ));
                    }
                }
            }
        };
        // What it's declared as says what it is, as for a parameter.
        let effect = self.traits.traits[&tr]
            .assoc
            .iter()
            .find(|a| a.name == *n)
            .is_some_and(|a| a.effect);
        match (effect, kind) {
            (true, crate::check::Kind::Type) => {
                return Err(Error::ty(
                    span,
                    format!("`{n}` is an associated effect of `{tr}`, not a type"),
                ));
            }
            (false, crate::check::Kind::Effects) => {
                return Err(Error::ty(
                    span,
                    format!("`{n}` is an associated type of `{tr}`, not an effect"),
                ));
            }
            _ => {}
        }
        if !hole {
            // A parameter's bounds say what it implements, or else a
            // blanket impl whose bounds they meet (rule R of
            // docs/73-for-over-collections.md), once the impls are known.
            let by_impl = |s: &Type| {
                let local = &self.adts.proj.local;
                !self.collecting
                    && (self.traits.implements(s, &tr, &self.adts.proj.env, local)).is_ok()
            };
            let known = match &s {
                Type::Param(_, _) | Type::Proj(..) => traits_of(&s).contains(&tr) || by_impl(&s),
                s => {
                    let local = &self.adts.proj.local;
                    self.collecting
                        || crate::check::unify::has_vars(s)
                        || self
                            .traits
                            .implements(s, &tr, &self.adts.proj.env, local)
                            .is_ok()
                }
            };
            if !known {
                let fix = match &s {
                    Type::Param(p, _) => format!("; add a bound: `{p}: {tr}`"),
                    _ => String::new(),
                };
                return Err(Error::ty(
                    span,
                    format!(
                        "`{s}` doesn't implement `{tr}`, so `<{s} as {tr}>::{n}` means nothing{fix}"
                    ),
                ));
            }
        }
        self.proj_traits.borrow_mut().insert(t.id, tr.clone());
        if tr == FN_ONCE && *n == crate::traits::CALLS {
            let calls = self.written_calls(s);
            self.written_calls.borrow_mut().insert(t.id, calls.clone());
            return Ok(calls);
        }
        Ok(self.adts.normalise(&Type::Proj(Box::new(s), tr, n.clone())))
    }

    /// What `F::e` written means, `<s as FnOnce>::e`: what the bounds in
    /// scope say calls of `s` may do, its signature's effects. That's an
    /// open bound's effect parameter, or the `X` of `F: Fn() with X`, so it
    /// is what it says in every copy, whatever the copy's `F` does: lemma
    /// O2 of docs/104-open-fn-bounds.md. Of a type's or an impl's open
    /// bound, it's the projection itself, which nothing says more of.
    fn written_calls(&self, s: Type) -> Type {
        let sig = Type::Proj(
            Box::new(s.clone()),
            FN_ONCE.into(),
            crate::traits::SIG.into(),
        );
        match self.adts.normalise(&sig) {
            Type::Fn(f) => self.adts.normalise(&f.effects),
            _ => self.adts.normalise(&Type::Proj(
                Box::new(s),
                FN_ONCE.into(),
                crate::traits::CALLS.into(),
            )),
        }
    }
}

/// What an equality bound says: projection `.0` is type `.1`.
pub(in crate::check) type Equality = (Type, Type);

/// What an associated effect may be at most: `(I::e, {alloc})` for `I:
/// Iterator<e = {alloc}>` (docs/68.1-effect-bindings.md).
pub(in crate::check) type EffectBound = (Type, Type);

/// What bounds say: what traits types implement, what projections are,
/// and what associated effects are at most.
pub(in crate::check) type Bounded = (Vec<Pred>, Vec<Equality>, Vec<EffectBound>);

/// The effect `t`, written where a type would be, as `e = panic` or `e =
/// I::e` in a bound: a name, or a projection.
fn as_effect(t: &TypeExpr) -> Option<Effect> {
    let kind = match &t.kind {
        TypeExprKind::Named(name, args) if args.is_empty() && !name.contains("::") => {
            EffectKind::Named(Ident {
                name: name.clone(),
                span: t.span,
                id: t.id,
            })
        }
        TypeExprKind::Proj(base, tr, name) => {
            EffectKind::Proj(base.clone(), tr.clone(), name.clone())
        }
        _ => return None,
    };
    Some(Effect {
        kind,
        span: t.span,
        id: t.id,
        cond: None,
        unless: None,
    })
}

/// Can a `where` clause bound `t`: a type parameter, `Self`, or a
/// projection on one? Others' bounds are already true or false.
fn bounded(t: &Type) -> bool {
    match t {
        Type::Param(_, _) => true,
        Type::Proj(s, ..) => bounded(s),
        _ => false,
    }
}

/// Does `t` have a projection in it?
pub(in crate::check) fn has_proj(t: &Type) -> bool {
    matches!(t, Type::Proj(..)) || t.parts().any(has_proj)
}
