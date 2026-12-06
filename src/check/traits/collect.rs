//! Collecting traits and impls: their names, signatures and associated
//! types, and the rules each impl header must keep.

use super::termination::terminates;
use super::{law_symbol, mentions, occurrences, trait_method_symbol};
use crate::ast::*;
use crate::check::generics::{self, Lifetimes};
use crate::check::{Checker, plural};
use crate::error::{Edit, Error, Fix, Span};
use crate::traits::{AssocDecl, ImplDef, LawDef, MethodDef, Pred, TraitDef};
use crate::traits::{COPY, DISCARD, FN_ONCE, SEND, SIGNED, SYNC, UNSIGNED};
use crate::types::{AdtKind, Bound, Region, Scheme, Subst, Type};

/// An impl's associated types and effects, by name, and the atoms of its
/// associated effects that hang on bounds.
type AssocDefs = (Vec<(String, Type)>, Vec<crate::traits::AssocUnless>);

impl Checker {
    /// Pass 0: the names of the traits, so that anything can mention any
    /// of them.
    pub(in crate::check) fn trait_names(&mut self, prog: &Program) -> Result<(), Error> {
        for t in &prog.traits[self.from.traits..] {
            let name = &t.name;
            if self.traits.traits.contains_key(&name.name) {
                let message = format!("trait `{}` is already defined", name.name);
                return Err(Error::ty(name.span, message));
            }
            let intrinsic = crate::traits::BUILTIN_TRAITS.contains(&name.name.as_str());
            match t.intrinsic {
                Some(at) if !self.modules.in_library(t.module) => {
                    return Err(crate::check::not_library(at));
                }
                Some(_) if !intrinsic => {
                    let message = format!("there's no intrinsic trait `{}`", name.name);
                    return Err(Error::ty(name.span, message));
                }
                None if intrinsic => {
                    let message = format!("`{}` must be `#[intrinsic]`", name.name);
                    return Err(Error::ty(name.span, message));
                }
                _ => {}
            }
            // The checker gives the integer types these, and nothing else
            // has them: so they're sealed, and must say so.
            let sealed = crate::traits::SEALED_TRAITS.contains(&name.name.as_str());
            if sealed && t.sealed.is_none() {
                let message = format!("`{}` must be `sealed`", name.name);
                return Err(Error::ty(name.span, message));
            }
            if t.sealed.is_some() {
                self.traits.sealed.insert(name.name.clone());
            }
            // `FnOnce`'s signature: what a bound like `Fn(i64) -> i64`
            // says it is. Its name can't be written, so nothing else can.
            // And what its calls do, `F::e`: the effects of its signature
            // (`traits::binding`).
            let assoc = match name.name == FN_ONCE {
                true => vec![
                    AssocDecl {
                        name: crate::traits::SIG.into(),
                        effect: false,
                        bounds: Vec::new(),
                        span: name.span,
                    },
                    AssocDecl {
                        name: crate::traits::CALLS.into(),
                        effect: true,
                        bounds: Vec::new(),
                        span: name.span,
                    },
                ],
                false => Vec::new(),
            };
            let def = TraitDef {
                span: Some(name.span),
                supers: Vec::new(),
                assoc,
                methods: Vec::new(),
                laws: Vec::new(),
            };
            self.traits.traits.insert(name.name.clone(), def);
            self.info.symbols.insert(name.id, name.name.clone());
        }
        // Each trait's supertraits and associated types, which a type
        // anywhere can mention, as `T::Item`.
        for t in &prog.traits[self.from.traits..] {
            let mut supers = Vec::new();
            for s in &t.supers {
                let s = self.trait_named(s)?;
                if !supers.contains(&s) {
                    supers.push(s);
                }
            }
            let mut assoc = std::mem::take(
                &mut self
                    .traits
                    .traits
                    .get_mut(&t.name.name)
                    .expect("named")
                    .assoc,
            );
            for a in &t.assoc {
                if assoc.iter().any(|b| b.name == a.name.name) {
                    return Err(Error::ty(
                        a.name.span,
                        format!("associated type `{}` is declared twice", a.name.name),
                    ));
                }
                let mut bounds = Vec::new();
                for b in &a.bounds {
                    let b = self.trait_named(b)?;
                    if !bounds.contains(&b) {
                        bounds.push(b);
                    }
                }
                assoc.push(AssocDecl {
                    name: a.name.name.clone(),
                    effect: false,
                    bounds,
                    span: a.name.span,
                });
            }
            // An associated effect is an associated type of the kind of
            // effects: it's projected and normalised as one is.
            for e in &t.effects {
                if assoc.iter().any(|b| b.name == e.name.name) {
                    return Err(Error::ty(
                        e.name.span,
                        format!("associated effect `{}` is declared twice", e.name.name),
                    ));
                }
                assoc.push(AssocDecl {
                    name: e.name.name.clone(),
                    effect: true,
                    bounds: Vec::new(),
                    span: e.name.span,
                });
            }
            let def = self.traits.traits.get_mut(&t.name.name).expect("named");
            def.supers = supers;
            def.assoc = assoc;
        }
        Ok(())
    }

    /// The trait `name` written at `span` names, which must be one.
    pub(in crate::check) fn trait_named(&mut self, name: &Ident) -> Result<String, Error> {
        match self.traits.traits.get(&name.name) {
            Some(t) => {
                let kind = crate::check::NoteKind::Trait(name.name.clone());
                let def = t.span;
                self.note(name.span, kind, None, def);
                Ok(name.name.clone())
            }
            None => Err(Error::ty(
                name.span,
                format!("unknown trait `{}`", name.name),
            )),
        }
    }

    /// Pass 1: each trait's supertraits and the signatures of its methods.
    /// No trait can be its own supertrait, even through others: then
    /// implementing it would need it implemented already.
    pub(in crate::check) fn collect_traits(&mut self, prog: &Program) -> Result<(), Error> {
        for t in &prog.traits[self.from.traits..] {
            if let Some(i) = t
                .supers
                .iter()
                .position(|s| self.traits.implied(&s.name).contains(&t.name.name))
            {
                return Err(Error::ty(
                    t.supers[i].span,
                    format!(
                        "`{}` can't be a supertrait of `{}`: it is `{}` itself, or needs it, so \
                         implementing either would need the other done first",
                        t.supers[i].name, t.name.name, t.name.name
                    ),
                ));
            }
        }
        for t in &prog.traits[self.from.traits..] {
            let mut methods: Vec<MethodDef> = Vec::new();
            for m in &t.methods {
                let f = &m.decl;
                if methods.iter().any(|d| d.name == f.name.name) {
                    return Err(Error::ty(
                        f.name.span,
                        format!("method `{}` is declared twice", f.name.name),
                    ));
                }
                let this = Pred {
                    ty: Type::Param("Self".into(), false),
                    trait_name: t.name.name.clone(),
                };
                let symbol = trait_method_symbol(&t.name.name, &f.name.name);
                self.sig_owner = (symbol, f.name.name.clone());
                self.sig_trait = Some((t.name.name.clone(), t.vis, m.provided));
                let scheme = self.method_scheme(f, &Outer::default(), Some(this), None);
                self.sig_trait = None;
                let mut scheme = scheme?;
                scheme.params.insert_type("Self".into());
                scheme.preds.insert(
                    0,
                    Pred {
                        ty: Type::Param("Self".into(), false),
                        trait_name: t.name.name.clone(),
                    },
                );
                methods.push(MethodDef {
                    name: f.name.name.clone(),
                    symbol: trait_method_symbol(&t.name.name, &f.name.name),
                    scheme,
                    provided: m.provided,
                    receiver: f.receiver().is_some(),
                    span: Some(f.name.span),
                    effects_at: Some(crate::check::effects::written_at(f)),
                });
            }
            self.traits
                .traits
                .get_mut(&t.name.name)
                .expect("named")
                .methods = methods;
        }
        // Laws, once every trait's methods are known.
        for t in &prog.traits[self.from.traits..] {
            let mut laws: Vec<LawDef> = Vec::new();
            for l in &t.laws {
                let law = self.law(t, l)?;
                if laws.iter().any(|d| d.method == law.method) {
                    return Err(Error::ty(
                        l.decl.name.span,
                        format!(
                            "trait `{}` states a law of `{}` twice: say it all in one",
                            t.name.name, l.decl.name.name
                        ),
                    ));
                }
                laws.push(law);
            }
            self.traits
                .traits
                .get_mut(&t.name.name)
                .expect("named")
                .laws = laws;
        }
        Ok(())
    }

    /// Law `l` of trait `t`: which trait's method it's of, its signature,
    /// which must be the method's (lemma L1 of docs/88-iterator-laws.md:
    /// it's a contract on that method, which calls of the method learn).
    fn law(&mut self, t: &TraitDecl, l: &Law) -> Result<LawDef, Error> {
        let f = &l.decl;
        let (tr, name) = (&t.name.name, &f.name.name);
        let this_ty = Type::Param("Self".into(), false);
        let this = Pred {
            ty: this_ty.clone(),
            trait_name: tr.clone(),
        };
        let symbol = law_symbol(tr, name);
        self.sig_owner = (symbol.clone(), name.clone());
        self.sig_trait = Some((tr.clone(), t.vis, false));
        let scheme = self.method_scheme(f, &Outer::default(), Some(this.clone()), None);
        self.sig_trait = None;
        let mut scheme = scheme?;
        scheme.params.insert_type("Self".into());
        scheme.preds.insert(0, this);
        let err = |what: String| Err(Error::ty(f.name.span, what));
        // Which trait's method it's of: one its `where` says `Self`
        // implements, or else one of the trait's supertraits.
        let conds: Vec<String> = (scheme.preds[1..].iter())
            .filter(|p| p.ty == this_ty)
            .map(|p| p.trait_name.clone())
            .collect();
        let implied = self.traits.implied(tr);
        if self.traits.method(tr, name).is_some() {
            return err(format!(
                "`{name}` is `{tr}`'s own method: say what it promises where it's declared; a \
                 law is of another trait's method"
            ));
        }
        // A supertrait's method, whose own `where` may say `Self` is more,
        // as `rev`'s does; or else one of the trait its `where` names.
        let found: Vec<&String> = (implied[1..].iter())
            .filter(|s| self.traits.method(s, name).is_some())
            .collect();
        let (of, conditional) = match (found.as_slice(), conds.as_slice()) {
            ([one], _) => ((*one).clone(), false),
            ([a, b, ..], _) => {
                return err(format!(
                    "`{name}` is a method of both `{a}` and `{b}`: a law can't say which yet"
                ));
            }
            ([], []) => {
                return err(format!(
                    "no supertrait of `{tr}` has a method `{name}`; a law of another trait's \
                     method says `where Self: Trait`, and holds where `Self` is both"
                ));
            }
            ([], [p]) => {
                if self.traits.method(p, name).is_none() {
                    return err(format!(
                        "`{p}` has no method `{name}` of its own for a law to be of"
                    ));
                }
                (p.clone(), true)
            }
            ([], [_, _, ..]) => {
                return err(
                    "a law can be of one other trait's method: its `where` can say `Self` is \
                     one trait"
                        .to_string(),
                );
            }
        };
        // Every body that runs for the method must be walked to keep it:
        // a trait with glue has impls with none (lemma L1 of
        // docs/88-iterator-laws.md, H1 of retrospective 16).
        if crate::traits::has_glue(&of) {
            let shown = of.rsplit("::").next().unwrap_or(&of);
            return err(format!(
                "a law can't be of `{shown}`'s `{name}`: some impls of `{shown}` are the \
                 compiler's, derived or built in, with no body to check what it says of"
            ));
        }
        let m = self.traits.method(&of, name).expect("found").clone();
        self.same_law_signature(f, &scheme, &m, conditional, &of)?;
        Ok(LawDef {
            name: name.clone(),
            symbol,
            of,
            method: m.symbol.clone(),
            conditional,
            scheme,
            span: f.name.span,
            package: self.package,
        })
    }

    /// The type of method `f`, in an impl with parameters, bounds and so
    /// on `outer`, for type `self_ty`, or in a trait if that's `None`,
    /// where `Self` is a type parameter. Generic over the impl's parameters
    /// and then its own. `this` is `Self: Trait`, which holds in it, if
    /// it's of a trait or an impl of one, so that `Self::Item` means
    /// something.
    pub(in crate::check) fn method_scheme(
        &mut self,
        f: &FnDecl,
        outer: &Outer,
        this: Option<Pred>,
        self_ty: Option<&Type>,
    ) -> Result<Scheme, Error> {
        let Outer {
            params: impl_params,
            lifetimes: impl_lifetimes,
            bounds: impl_bounds,
            preds: impl_preds,
            eqs: impl_eqs,
            effect_bounds: impl_effects,
        } = outer;
        let own = generics::declare(&f.generics)?;
        if let Some(p) = f
            .generics
            .types
            .iter()
            .find(|p| impl_params.contains(&p.name))
        {
            return Err(Error::ty(
                p.span,
                format!(
                    "type parameter `{}` is the impl's already; give this one another name",
                    p.name
                ),
            ));
        }
        let declared = generics::declare_lifetimes(&f.generics.lifetimes)?;
        let params = impl_params.concat(&own);
        let mut lifetimes: Vec<String> = impl_lifetimes.to_vec();
        lifetimes.extend(declared.iter().cloned());
        let mut bounds = impl_bounds.to_vec();
        bounds.extend(generics::bounds(&f.generics, &lifetimes, &params)?);
        let mut preds = impl_preds.to_vec();
        let mut eqs = impl_eqs.to_vec();
        // `Self` resolves as a type parameter, and in an impl is then
        // replaced by the impl's type. A `where` clause can bound it, or
        // its associated types, which the trait's bound on it says.
        let mut with_self = params.clone();
        with_self.push_type("Self".into());
        self.adts.proj.env = preds.iter().cloned().chain(this.clone()).collect();
        self.adts.proj.local = eqs.clone();
        let (mut own_preds, mut own_eqs, mut own_effects) =
            self.preds(&f.generics, &with_self, &lifetimes, true)?;
        if let Some(s) = self_ty {
            let s = Subst::new(&["Self".to_string()], std::slice::from_ref(s));
            for (l, r) in &mut own_effects {
                (*l, *r) = (s.apply(l), s.apply(r));
            }
            for p in &mut own_preds {
                p.ty = self.adts.normalise(&s.apply(&p.ty));
            }
            for (l, r) in &mut own_eqs {
                (*l, *r) = (s.apply(l), s.apply(r));
            }
        }
        preds.extend(own_preds);
        eqs.extend(own_eqs);
        let mut effect_bounds = impl_effects.to_vec();
        effect_bounds.extend(own_effects);
        let opaques = this.is_none();
        self.sig_discard_when = (this.as_ref())
            .is_some_and(|p| p.trait_name == crate::traits::DISCARD_WHEN && self_ty.is_some());
        self.adts.proj.env = preds.iter().cloned().chain(this).collect();
        self.adts.proj.local = eqs.clone();
        self.sig_self = self_ty.cloned();
        let signature = self.signature(f, &with_self, &lifetimes, opaques);
        self.sig_self = None;
        self.sig_discard_when = false;
        let (param_tys, ret, effects, lts) = signature?;
        let mut ty = Type::func_with(param_tys, ret, effects);
        if let Some(s) = self_ty {
            let s = Subst::new(&["Self".to_string()], std::slice::from_ref(s));
            ty = self.adts.normalise(&s.apply(&ty));
            // `Self` is `[T]` in a slice's own methods, which take it by
            // reference.
            let adts = &self.adts;
            let unsized_arg = |symbol: &str, i: usize| {
                (adts.get(symbol))
                    .is_some_and(|d| d.params.get(i).is_some_and(|p| d.params.is_unsized(p)))
            };
            if let Some(u) = ty.unsized_part(&unsized_arg) {
                return Err(generics::unsized_slice(f.name.span, u));
            }
            // What its opaque types' bounds say of `Self` is of the impl's
            // type too.
            for o in crate::check::opaques_of(&ty) {
                for d in [
                    self.traits.opaques.get_mut(&o),
                    self.adts.proj.opaques.get_mut(&o),
                ]
                .into_iter()
                .flatten()
                {
                    for p in &mut d.preds {
                        p.ty = s.apply(&p.ty);
                    }
                    for (l, r) in &mut d.eqs {
                        (*l, *r) = (s.apply(l), s.apply(r));
                    }
                    for (l, r) in &mut d.effect_bounds {
                        (*l, *r) = (s.apply(l), s.apply(r));
                    }
                }
            }
        }
        self.adts.proj.env.clear();
        self.adts.proj.local.clear();
        Ok(Scheme {
            params,
            lifetimes: lts,
            bounds,
            preds,
            eqs,
            effect_bounds,
            ty,
        })
    }

    /// Pass 2: every impl's parameters, type and bounds, and that it's for
    /// something it can be.
    pub(in crate::check) fn collect_impls(&mut self, prog: &Program) -> Result<(), Error> {
        self.collecting = true;
        let result = self.collect_impls_in(prog);
        self.collecting = false;
        result
    }

    fn collect_impls_in(&mut self, prog: &Program) -> Result<(), Error> {
        for d in &prog.impls[self.from.impls..] {
            let params = generics::declare(&d.generics)?;
            let declared = generics::declare_lifetimes(&d.generics.lifetimes)?;
            let mut lts = Lifetimes::Params {
                declared: &declared,
                elided: Vec::new(),
            };
            if let Some(s) = mentions_self(&d.self_ty) {
                return Err(Error::ty(
                    s,
                    "`Self` is the type an impl is for, so it can't be used to say what that is",
                ));
            }
            if let Some(s) = proj_in(&d.self_ty) {
                return Err(Error::ty(
                    s,
                    "an impl can't be for a projection: what type it's for would depend on \
                     other impls, and two impls could then be for the same type",
                ));
            }
            let self_ty = match &d.self_ty.kind {
                // `impl<T> [T]`: a slice's own methods, which only the
                // built-in libraries give it, each taking it by reference;
                // and there, `impl<T: Ord> Ord for [T]`, which takes care
                // as `impl Ord for str` does, below.
                TypeExprKind::Slice(elem)
                    if d.trait_name.is_none() || self.modules.in_library(d.module) =>
                {
                    Type::Slice(Box::new(self.resolve_with(elem, &params, &mut lts)?))
                }
                // `impl str`, and in the built-in libraries, `impl Ord for
                // str`: they take care that each method of the trait has
                // `Self` behind a reference, or a bound no `str` meets.
                TypeExprKind::Named(n, args)
                    if n == "str"
                        && args.is_empty()
                        && (d.trait_name.is_none() || self.modules.in_library(d.module)) =>
                {
                    Type::Str
                }
                _ => self.resolve_with(&d.self_ty, &params, &mut lts)?,
            };
            let mut lifetimes = declared.clone();
            if let Lifetimes::Params { elided, .. } = lts {
                lifetimes.extend(elided);
            }
            let bounds = generics::bounds(&d.generics, &lifetimes, &params)?;
            // What an impl is for is in its type, so a `where` clause can't
            // bound that.
            if let Some(s) = d.generics.wheres.iter().find_map(|(t, _)| mentions_self(t)) {
                return Err(Error::ty(
                    s,
                    "an impl's `where` clause can only bound a type parameter, or an associated \
                     type of one, not `Self`",
                ));
            }
            let (preds, eqs, effect_bounds) = self.preds(&d.generics, &params, &lifetimes, true)?;
            if !effect_bounds.is_empty() {
                return Err(Error::ty(
                    d.generics.span.unwrap_or(d.self_ty.span),
                    "an impl's bound on an associated effect, `e = {..}`, isn't supported yet: \
                     which impl a type has would depend on effects; give the trait an \
                     associated effect and say `effect e = I::e;` in the impl",
                ));
            }
            let trait_name = match &d.trait_name {
                Some(t) => Some(self.trait_named(t)?),
                None => None,
            };
            let header = Span::new(d.span.start, d.self_ty.span.end);
            if let Some(at) = d.unsafe_ {
                self.unsafe_impl(prog, d, at, trait_name.as_deref(), &self_ty)?;
            }
            let mut library = None;
            match (&trait_name, &self_ty) {
                // So all of a type's own methods are where its private
                // fields can be seen.
                (None, Type::Adt(symbol, ..)) => {
                    let def = self.types.iter().find(|t| t.symbol == *symbol);
                    if let Some(def) = def
                        && def.module != d.module
                    {
                        return Err(Error::ty(
                            d.self_ty.span,
                            format!(
                                "an inherent impl of `{self_ty}` must be in its module, {}",
                                self.modules.describe(def.module)
                            ),
                        ));
                    }
                }
                // A type built into the language has core's methods, and
                // those another library adds, which are found after them.
                (
                    None,
                    Type::Slice(_) | Type::Array(..) | Type::Str | Type::Char | Type::Float(_),
                ) if self.modules.in_library(d.module) => {
                    let root = self.modules.package_root(d.module);
                    if !self.modules.in_core(d.module) {
                        library = Some(root);
                    }
                }
                (None, t) => {
                    return Err(Error::ty(
                        d.self_ty.span,
                        format!(
                            "an inherent impl can only be for a struct or enum, not `{t}`; to \
                             give `{t}` methods, declare a trait and implement that"
                        ),
                    ));
                }
                (Some(tr), _) if crate::traits::SEALED_TRAITS.contains(&tr.as_str()) => {
                    let which = match tr.as_str() {
                        SIGNED => "the signed integer types",
                        UNSIGNED => "the unsigned integer types",
                        crate::traits::PLAIN => "the integer and float types, and arrays of them,",
                        _ => "the integer types",
                    };
                    return Err(Error::ty(
                        header,
                        format!(
                            "`{tr}` is built in: only {which} implement it, so generic code over \
                             it may count on what they have in common"
                        ),
                    ));
                }
                (Some(tr), _) if crate::traits::FN_TRAITS.contains(&tr.as_str()) => {
                    return Err(Error::ty(
                        header,
                        format!(
                            "`{tr}` is built in: only functions and closures implement it, and \
                             references to them"
                        ),
                    ));
                }
                // A `discard` of its own: its module's to write, as only its
                // module may take its values apart, skipping it (lemma D4
                // of docs/20-destructors.md). With none, it says no more
                // than deriving it.
                (Some(tr), Type::Adt(symbol, ..)) if tr == DISCARD && !d.methods.is_empty() => {
                    let def = self.types.iter().find(|t| t.symbol == *symbol);
                    if let Some(def) = def
                        && def.module != d.module
                    {
                        return Err(Error::ty(
                            header,
                            format!(
                                "`{self_ty}`'s `discard` must be written in {}, where it's \
                                 declared: only there may its values be taken apart",
                                self.modules.describe(def.module)
                            ),
                        ));
                    }
                }
                (Some(tr), t @ Type::Adt(..)) if tr == DISCARD => {
                    let e = Error::ty(
                        header,
                        format!(
                            "an impl of `{tr}` gives a `discard` of its own; for one that drops \
                             each field, derive it, with `#[derive({tr})]`"
                        ),
                    );
                    return Err(match self.derive_fix(prog, d, tr, t) {
                        Some(fix) => e.with_fix(fix),
                        None => e,
                    });
                }
                // Only derived, so whether a type is one follows from its
                // fields alone: a proof of it needs only more of the same,
                // never another trait (see `derive`).
                (Some(tr), _) if (tr == SEND || tr == SYNC) && d.unsafe_.is_some() => {}
                (Some(tr), t) if tr == COPY || tr == SEND || tr == SYNC => {
                    let promised = match tr == COPY {
                        true => "",
                        false => ", or promised with `unsafe impl`",
                    };
                    let e = Error::ty(
                        header,
                        format!(
                            "`{tr}` can only be derived, with `#[derive({tr})]` on a struct or \
                             enum, so that whether a type is `{tr}` follows from its fields \
                             alone{promised}"
                        ),
                    );
                    return Err(match self.derive_fix(prog, d, tr, t) {
                        Some(fix) => e.with_fix(fix),
                        None => e,
                    });
                }
                (Some(tr), t)
                    if (crate::traits::BUILTIN_TRAITS.contains(&tr.as_str())
                        || tr == crate::traits::DISCARD_WHEN)
                        && !matches!(t, Type::Adt(..)) =>
                {
                    let tr = crate::traits::shown_trait(tr);
                    return Err(Error::ty(
                        d.self_ty.span,
                        format!(
                            "`{tr}` can only be implemented for a struct or enum: it's built \
                             into `{t}` already, or can't be"
                        ),
                    ));
                }
                _ => {}
            }
            if let Some(tr) = &trait_name {
                self.orphan(prog, d, tr, &self_ty)?;
            }
            // Each parameter must be decided by the type: otherwise nothing
            // could say what it is when the impl is used. Or by an equality
            // bound on a parameter that is, as what that's a function of
            // the type. Not an effect parameter by an `Fn` bound: at a type
            // parameter, a bound says only what its calls may do, and the
            // copy, made for the type, has what they do (lemma O6 of
            // docs/104-open-fn-bounds.md; retrospective 21).
            for (p, decl) in params.iter().zip(&d.generics.types) {
                if mentions(&self_ty, p) {
                    continue;
                }
                if params.is_effect(p) {
                    let hint = match fn_bound_of(&d.generics, p) {
                        Some(f) => format!(
                            "; to leave what calls of `{f}` do open, take out `{p}` and the \
                             `with` of `{f}`'s bound, and say `{f}::e`"
                        ),
                        None => String::new(),
                    };
                    return Err(Error::ty(
                        decl.span,
                        format!(
                            "effect parameter `{p}` isn't in `{self_ty}`, so nothing says what \
                             it is where the impl is used{hint}"
                        ),
                    ));
                }
                match crate::traits::decider(&self_ty, &params, &eqs, p) {
                    Some(k) => terminates(&eqs[k].0, &self_ty, &params, decl.span)?,
                    None => {
                        return Err(Error::ty(
                            decl.span,
                            format!(
                                "type parameter `{p}` isn't in `{self_ty}`, nor decided by a \
                                 bound, so nothing could say what it is where the impl is used; \
                                 remove it, or say what it is with a bound on a parameter that \
                                 is, like `I: Iterator<Item = {p}>`"
                            ),
                        ));
                    }
                }
            }
            if let Some(bad) = mixed_effects(&self_ty, &params) {
                return Err(Error::ty(
                    d.self_ty.span,
                    format!(
                        "a set of effects in an impl's type is written out in full, or is one \
                         effect parameter alone, not `{bad}`: so that matching a type to it \
                         says what each parameter is (see docs/81-contradictions-and-fn-types.md)"
                    ),
                ));
            }
            if trait_name.is_some() {
                parametric(d, &self_ty, &params, &bounds)?;
            }
            let mut methods: Vec<(String, String)> = Vec::new();
            for f in &d.methods {
                if methods.iter().any(|(m, _)| *m == f.name.name) {
                    return Err(Error::ty(
                        f.name.span,
                        format!("method `{}` is defined twice", f.name.name),
                    ));
                }
                let symbol = self.fn_symbols[self.method_ids[&f.name.id].0].clone();
                methods.push((f.name.name.clone(), symbol));
            }
            if let Some(tr) = &trait_name {
                let def = &self.traits.traits[tr];
                for f in &d.methods {
                    if !def.methods.iter().any(|m| m.name == f.name.name) {
                        return Err(Error::ty(
                            f.name.span,
                            format!("`{}` isn't a method of trait `{tr}`", f.name.name),
                        ));
                    }
                }
                let missing: Vec<String> = def
                    .methods
                    .iter()
                    .filter(|m| !m.provided && !methods.iter().any(|(n, _)| *n == m.name))
                    .map(|m| format!("`{}`", m.name))
                    .collect();
                if !missing.is_empty() {
                    return Err(Error::ty(
                        header,
                        format!(
                            "this impl of `{tr}` for `{self_ty}` is missing {}: {}",
                            match missing.len() {
                                1 => "a method".to_string(),
                                n => plural(n, "method"),
                            },
                            missing.join(", ")
                        ),
                    ));
                }
            }
            let (assoc, assoc_unless) = self.assoc_defs(
                d,
                trait_name.as_deref(),
                &self_ty,
                &params,
                &lifetimes,
                &preds,
                &eqs,
                header,
            )?;
            // A library adds only what a type built into the language
            // hasn't got, so which method a name means never hangs on the
            // order impls are looked at in.
            if library.is_some()
                && let Some((n, d)) = methods.iter().find_map(|(n, _)| {
                    let has = |d: &&ImplDef| {
                        d.trait_name.is_none()
                            && same_head(&d.self_ty, &self_ty)
                            && d.methods.iter().any(|(m, _)| m == n)
                    };
                    self.traits.impls.iter().find(has).map(|d| (n, d))
                })
            {
                let whose = match d.library {
                    Some(l) => format!("the `{}` library's", self.modules.mods[l].path),
                    None => "core's".to_string(),
                };
                return Err(Error::ty(
                    header,
                    format!(
                        "`{self_ty}` already has a method `{n}`, {whose}: a library can only add \
                         a method a type built into the language hasn't got"
                    ),
                ));
            }
            self.impl_ids.push(self.traits.impls.len());
            self.traits.impls.push(ImplDef {
                span: header,
                trait_name,
                params,
                lifetimes,
                bounds,
                self_ty,
                preds,
                eqs,
                effect_bounds,
                assoc,
                assoc_unless,
                methods,
                derived: false,
                library,
            });
        }
        Ok(())
    }

    /// The fix for impl `d` of `tr`, which can only be derived, for type
    /// `t`: derive it instead, if `t` is a struct or enum of this package.
    /// `unsafe impl<T: Send> Sync for Mutex<T> {}`: a type's writer's
    /// promise that it's `Send` or `Sync`, against what its fields say, as
    /// a lock guards them (lemma Z5 of docs/41-threads.md). Only of those
    /// two, which have no methods; only in the package that declares the
    /// type, which alone sees its fields and keeps the promise; for the
    /// type with any parameters, as a derive is, never beside one; and
    /// needing only `Send` or `Sync` of them, so that a proof of either
    /// still needs nothing but the two (lemma D1 of
    /// docs/17-retrospective-1.md).
    fn unsafe_impl(
        &self,
        prog: &Program,
        d: &ImplDecl,
        at: Span,
        tr: Option<&str>,
        self_ty: &Type,
    ) -> Result<(), Error> {
        let only = "only `Send` and `Sync` can be implemented with `unsafe impl`: a promise that \
                    a type may go to, or be shared with, another thread, which its fields don't \
                    show";
        let Some(tr) = tr.filter(|t| *t == SEND || *t == SYNC) else {
            return Err(Error::ty(at, only));
        };
        let short = tr.rsplit("::").next().unwrap_or(tr);
        let Type::Adt(symbol, regions, args) = self_ty else {
            return Err(Error::ty(
                d.self_ty.span,
                format!("`unsafe impl` of `{short}` can only be for a struct or enum"),
            ));
        };
        let Some(i) = self.types.iter().position(|t| t.symbol == *symbol) else {
            return Err(Error::ty(
                d.self_ty.span,
                format!("`unsafe impl` of `{short}` can only be for a struct or enum"),
            ));
        };
        let def = &self.types[i];
        let name = symbol.rsplit("::").next().unwrap_or(symbol);
        if self.modules.package_root(def.module) != self.modules.package_root(d.module) {
            return Err(Error::ty(
                d.self_ty.span,
                format!(
                    "`unsafe impl` of `{short}` must be in the package that declares `{name}`: \
                     only there can its fields be seen, and the promise kept"
                ),
            ));
        }
        if let Some((decl, _)) = prog.all_types().get(i)
            && decl.derive_of(tr).is_some()
        {
            return Err(Error::ty(
                at,
                format!(
                    "`{name}` derives `{short}` already: a type is `{short}` by its fields, or by \
                     a promise, not both"
                ),
            ));
        }
        // `L<T>`, each parameter its own, as the type declares them.
        let adt = &self.adts[symbol];
        let mut seen: Vec<&Type> = Vec::new();
        let generic = args.len() == adt.params.len()
            && regions.len() == adt.lifetimes.len()
            && args.iter().all(|a| {
                let fresh = matches!(a, Type::Param(_, _)) && !seen.contains(&a);
                seen.push(a);
                fresh
            })
            && {
                let mut rs: Vec<&Region> = Vec::new();
                regions.iter().all(|r| {
                    let fresh = matches!(r, Region::Named(_)) && !rs.contains(&r);
                    rs.push(r);
                    fresh
                })
            };
        if !generic {
            let ty = adt.generic(symbol);
            return Err(Error::ty(
                d.self_ty.span,
                format!(
                    "`unsafe impl` must be for `{ty}`, whatever its parameters are, with bounds \
                     on them, as a derive is"
                ),
            ));
        }
        let markers = |b: &str| b == SEND || b == SYNC || b.starts_with('\'');
        // A bound the type declares of the parameter is no condition: every
        // `L<..>` meets it, as `Atomic<T>` needs `T: Atom`.
        let declared = |param: &str, b: &str| {
            let at = args
                .iter()
                .position(|a| matches!(a, Type::Param(p, _) if p == param));
            at.is_some_and(|j| {
                let own = adt.params.ty(&adt.params[j]);
                (adt.preds.iter()).any(|p| p.ty == own && p.trait_name == b)
            })
        };
        let bad = (d.generics.bounds.iter())
            .flat_map(|(p, bs)| bs.iter().map(move |b| (Some(p), b)))
            .chain(
                d.generics
                    .wheres
                    .iter()
                    .flat_map(|(_, bs)| bs.iter().map(|b| (None, b))),
            )
            .find(|(p, b)| {
                !markers(&b.name.name) && !p.is_some_and(|p| declared(&p.name, &b.name.name))
            })
            .map(|(_, b)| b);
        if let Some(b) = bad {
            return Err(Error::ty(
                b.span,
                format!(
                    "`unsafe impl` of `{short}` can only need `Send` or `Sync` of its parameters, \
                     and what `{name}` needs of them: a proof of either needs nothing else"
                ),
            ));
        }
        Ok(())
    }

    fn derive_fix(&self, prog: &Program, d: &ImplDecl, tr: &str, t: &Type) -> Option<Fix> {
        let Type::Adt(symbol, ..) = t else {
            return None;
        };
        let i = self.types.iter().position(|t| t.symbol == *symbol)?;
        let (decl, _) = *prog.all_types().get(i)?;
        if i < self.from.all_types {
            return None;
        }
        let add = match decl.derives().first() {
            Some(derive) => {
                let last = derive.names.last()?;
                Edit::insert(last.span.end, format!(", {tr}"))
            }
            None => {
                let span = match decl {
                    TypeDecl::Struct(s) => s.vis.span().unwrap_or(s.span),
                    TypeDecl::Enum(e) => e.vis.span().unwrap_or(e.span),
                    TypeDecl::Alias(_) => return None,
                };
                Edit::insert(span.start, format!("#[derive({tr})]\n"))
            }
        };
        let title = format!("derive `{tr}` instead");
        Some(Fix::new(title, vec![add, Edit::delete(d.span)]))
    }

    /// What impl `d`, of trait `tr` (if it's of one) for `self_ty`, says
    /// the trait's associated types are, with the rules that keep working
    /// them out sound (see `traits::Projections`):
    ///
    /// - One for each of the trait's, and no others.
    /// - Every lifetime, as anywhere in an impl, is one of the impl's or
    ///   `'static`, and none is left out. So its regions are those of the
    ///   type the impl is for, or `'static`, and the borrow checker can
    ///   say `T: 'r` makes `T::Out: 'r`.
    /// - *Constrained*: each parameter it mentions is in `self_ty` outside
    ///   every function type, where matching the type decides it. Not in it
    ///   at all, `<S as Tr>::Out` could be a reference of any lifetime, a
    ///   new one each time it's mentioned. Only inside a function type, it
    ///   would be decided as a region only that function type means, as
    ///   finding an impl doesn't look at what function types are generic
    ///   over: `impl<A, B> Tr for fn(A) -> B` is found for `fn(&i64) ->
    ///   &int`, with `B` the result's `&int`, of whatever lifetime a call
    ///   picks.
    /// - It *terminates*: each projection in it is on a type smaller than
    ///   `self_ty`, with no type parameter more often, and no projection in
    ///   that, or, in a blanket impl, on its parameter itself (see
    ///   `assoc_termination`). Then working out a projection ends.
    #[allow(clippy::too_many_arguments)]
    fn assoc_defs(
        &mut self,
        d: &ImplDecl,
        tr: Option<&str>,
        self_ty: &Type,
        params: &crate::types::Params,
        lifetimes: &[String],
        preds: &[Pred],
        eqs: &[(Type, Type)],
        header: Span,
    ) -> Result<AssocDefs, Error> {
        let mut unless = Vec::new();
        let Some(tr) = tr else {
            if let Some(e) = d.effects.first() {
                return Err(Error::ty(
                    e.name.span,
                    "only an impl of a trait can have associated effects",
                ));
            }
            return match d.assoc.first() {
                Some(a) => Err(Error::ty(
                    a.name.span,
                    "only an impl of a trait can have associated types",
                )),
                None => Ok((Vec::new(), unless)),
            };
        };
        let decls = self.traits.traits[tr].assoc.clone();
        let mut out: Vec<(String, Type)> = Vec::new();
        for a in &d.assoc {
            let n = &a.name.name;
            if !decls.iter().any(|x| x.name == *n && !x.effect) {
                return Err(Error::ty(
                    a.name.span,
                    format!("`{n}` isn't an associated type of trait `{tr}`"),
                ));
            }
            if out.iter().any(|(m, _)| m == n) {
                return Err(Error::ty(
                    a.name.span,
                    format!("associated type `{n}` is defined twice"),
                ));
            }
            let mut with_self = params.clone();
            with_self.push_type("Self".into());
            let mut lts = Lifetimes::Assoc {
                declared: lifetimes,
            };
            self.adts.proj.env = preds.to_vec();
            self.adts.proj.env.push(Pred {
                ty: Type::Param("Self".into(), false),
                trait_name: tr.to_string(),
            });
            self.adts.proj.local = eqs.to_vec();
            let resolved = self.resolve_with(&a.ty, &with_self, &mut lts);
            self.adts.proj.env.clear();
            self.adts.proj.local.clear();
            let t =
                Subst::new(&["Self".to_string()], std::slice::from_ref(self_ty)).apply(&resolved?);
            // A parameter a bound decides is a type that means something
            // anywhere (see `traits::impl_args`).
            let header: Vec<String> = params
                .iter()
                .filter(|p| mentions(self_ty, p))
                .cloned()
                .collect();
            constrained(&t, self_ty, &header, a.ty.span)?;
            terminates(&t, self_ty, params, a.ty.span)?;
            out.push((n.clone(), t));
        }
        for e in &d.effects {
            let n = &e.name.name;
            if !decls.iter().any(|x| x.name == *n && x.effect) {
                return Err(Error::ty(
                    e.name.span,
                    format!(
                        "`{}` has no associated effect `{n}`",
                        crate::check::source_name(tr)
                    ),
                ));
            }
            if out.iter().any(|(m, _)| m == n) {
                return Err(Error::ty(
                    e.name.span,
                    format!("associated effect `{n}` is defined twice"),
                ));
            }
            let mut with_self = params.clone();
            with_self.push_type("Self".into());
            let mut lts = Lifetimes::Assoc {
                declared: lifetimes,
            };
            self.adts.proj.env = preds.to_vec();
            self.adts.proj.env.push(Pred {
                ty: Type::Param("Self".into(), false),
                trait_name: tr.to_string(),
            });
            self.adts.proj.local = eqs.to_vec();
            let resolved = self.resolve_effects_with(&e.effects, &with_self, &mut lts);
            let guards = self.binding_guards(n, &e.effects, &with_self, self_ty);
            self.adts.proj.env.clear();
            self.adts.proj.local.clear();
            unless.extend(guards?);
            let t =
                Subst::new(&["Self".to_string()], std::slice::from_ref(self_ty)).apply(&resolved?);
            terminates(&t, self_ty, params, e.effects.span)?;
            out.push((n.clone(), t));
        }
        let missing: Vec<&AssocDecl> = decls
            .iter()
            .filter(|x| !out.iter().any(|(n, _)| *n == x.name))
            .collect();
        let (effects, types): (Vec<&AssocDecl>, Vec<&AssocDecl>) =
            missing.into_iter().partition(|x| x.effect);
        for (missing, what) in [(types, "associated type"), (effects, "associated effect")] {
            if missing.is_empty() {
                continue;
            }
            let names: Vec<String> = missing.iter().map(|x| format!("`{}`", x.name)).collect();
            return Err(Error::ty(
                header,
                format!(
                    "this impl of `{}` for `{self_ty}` is missing {}: {}",
                    crate::check::source_name(tr),
                    match names.len() {
                        1 => format!("an {what}"),
                        n => plural(n, what),
                    },
                    names.join(", ")
                ),
            ));
        }
        Ok((out, unless))
    }

    /// The atoms associated effect `name` of an impl says, in `set`, that
    /// it has `unless` a bound holds, with the bound on the impl's type
    /// parameters `params` (and `Self`, its type `self_ty`): `panic`,
    /// `alloc` or `global`, each said once, of a type parameter or an
    /// associated type of one, as a function's `unless` is
    /// (docs/96-associated-effects-unless.md).
    fn binding_guards(
        &mut self,
        name: &str,
        set: &EffectSet,
        params: &crate::types::Params,
        self_ty: &Type,
    ) -> Result<Vec<crate::traits::AssocUnless>, Error> {
        let atom_of = |i: &Effect| match &i.kind {
            EffectKind::Named(n) => match n.name.as_str() {
                "panic" => Some(Type::Panic),
                "alloc" => Some(Type::Alloc),
                "global" => Some(Type::Global),
                _ => None,
            },
            EffectKind::Proj(..) => None,
        };
        let mut out = Vec::new();
        for item in &set.items {
            let Some(g) = &item.unless else {
                continue;
            };
            let Some(atom) = atom_of(item) else {
                return Err(Error::ty(
                    item.span,
                    "only `panic`, `alloc` and `global` can say `unless`: `unsafe` says what the caller must keep, and an effect parameter or an associated effect is what's given",
                ));
            };
            let said = (set.items.iter()).filter(|i| atom_of(i).as_ref() == Some(&atom));
            if said.count() > 1 {
                return Err(Error::ty(
                    item.span,
                    format!("`{atom}` is said twice: say it once"),
                ));
            }
            let pred = self.guard_pred_in(g, params, Some(self_ty))?;
            out.push(crate::traits::AssocUnless {
                name: name.to_string(),
                atom,
                pred,
            });
        }
        Ok(out)
    }

    /// Once every impl of the package is collected, what each projection
    /// stands for is known: the types already resolved, of its fields and
    /// of its traits' methods, get theirs worked out. Those of the packages
    /// before it are as they were: what a projection in them stands for
    /// can't change, as a later package's impls are of its own types or
    /// traits (see `orphan`).
    pub(in crate::check) fn projections_known(&mut self, prog: &Program) {
        let local = std::mem::take(&mut self.adts.proj.local);
        self.adts.proj = crate::traits::Projections::new(&self.traits);
        let proj = self.adts.proj.clone();
        let own: std::collections::HashSet<&str> = (self.types[self.from.all_types..].iter())
            .map(|t| t.symbol.as_str())
            .collect();
        let defs = self
            .adts
            .iter_mut()
            .filter(|(s, _)| own.contains(s.as_str()));
        for (_, def) in defs {
            let mut p = proj.clone();
            p.local = def.eqs.clone();
            match &mut def.kind {
                AdtKind::Struct(fields) => {
                    for (_, t) in fields {
                        *t = p.normalise(t);
                    }
                }
                AdtKind::Enum(variants) => {
                    for t in variants.iter_mut().flat_map(|(_, ts)| ts) {
                        *t = p.normalise(t);
                    }
                }
            }
        }
        for t in &prog.traits[self.from.traits..] {
            let def = self.traits.traits.get_mut(&t.name.name).expect("collected");
            for m in &mut def.methods {
                m.scheme.ty = proj.normalise(&m.scheme.ty);
            }
        }
        self.adts.proj.local = local;
    }
}

/// What a method of an impl is inside of: the impl's parameters, bounds
/// and equality bounds, which it's generic over too. Nothing, in a trait.
#[derive(Debug, Clone, Default)]
pub(in crate::check) struct Outer {
    pub(in crate::check) params: crate::types::Params,
    pub(in crate::check) lifetimes: Vec<String>,
    pub(in crate::check) bounds: Vec<Bound>,
    pub(in crate::check) preds: Vec<Pred>,
    pub(in crate::check) eqs: Vec<(Type, Type)>,
    pub(in crate::check) effect_bounds: Vec<(Type, Type)>,
}

/// A trait impl must be for its type at *every* lifetime, as resolution
/// ignores lifetimes: it finds `impl Tr for Pair<'a, 'a>` for a
/// `Pair<'x, 'y>`, and the impl's methods, checked knowing the two are the
/// same, would then mix up references that live for different times. So
/// each lifetime in the impl's type is a parameter of its own, unbounded
/// and written once, and so is each type parameter, which could stand for a
/// type with lifetimes in it (`impl<T> Tr for Pair<T, T>` at `Pair<&'x
/// i64, &'y i64>`). That's Haskell 98's rule for instance heads, distinct
/// variables, with lifetimes counted. Accepting more would need resolution
/// to say what it needs of lifetimes, for the borrow checker to check.
///
/// Inherent impls don't need it: a method call there instantiates the
/// impl's own signature, lifetimes and all.
fn parametric(
    d: &ImplDecl,
    self_ty: &Type,
    params: &[String],
    bounds: &[Bound],
) -> Result<(), Error> {
    let err = |what: String| {
        Err(Error::ty(
            d.self_ty.span,
            format!(
                "{what}, but an impl of a trait must hold at every lifetime, as finding the impl \
                 for a type doesn't look at lifetimes"
            ),
        ))
    };
    let mut seen: Vec<&Region> = Vec::new();
    for r in self_ty.regions() {
        match r {
            Region::Static => return err(format!("`{self_ty}` says a lifetime is `'static`")),
            _ if seen.contains(&r) => {
                return err(format!("`{self_ty}` says two lifetimes are the same"));
            }
            _ => seen.push(r),
        }
    }
    for p in params {
        if occurrences(self_ty, p) > 1 {
            return err(format!(
                "`{self_ty}` says two of its parts are the same type `{p}`, which could have \
                 lifetimes in it that differ"
            ));
        }
    }
    if let Some(b) = bounds.first() {
        let b = match b {
            Bound::Region(x, y) => format!("{x}: {y}"),
            Bound::Param(p, r) => format!("{p}: {r}"),
            Bound::Proj(p, r) => format!("{p}: {r}"),
        };
        return err(format!("`{b}` says how long something lives"));
    }
    Ok(())
}

/// Where `Self` is written in `t`, if it is.
fn mentions_self(t: &TypeExpr) -> Option<Span> {
    match &t.kind {
        TypeExprKind::Named(n, _) if n == "Self" => Some(t.span),
        TypeExprKind::Named(_, args) | TypeExprKind::Tuple(args) => {
            args.iter().find_map(mentions_self)
        }
        TypeExprKind::Fn(ps, r, e) => ps
            .iter()
            .find_map(mentions_self)
            .or_else(|| mentions_self(r))
            .or_else(|| e.iter().flat_map(EffectSet::types).find_map(mentions_self)),
        TypeExprKind::Ref(_, _, inner)
        | TypeExprKind::Slice(inner)
        | TypeExprKind::Proj(inner, ..)
        | TypeExprKind::Refined(_, inner, _) => mentions_self(inner),
        TypeExprKind::Array(inner, n) => mentions_self(inner).or_else(|| mentions_self(n)),
        TypeExprKind::Impl(bounds) => bounds
            .iter()
            .flat_map(BoundItem::types)
            .find_map(mentions_self),
        TypeExprKind::Unit
        | TypeExprKind::Never
        | TypeExprKind::Lifetime(_)
        | TypeExprKind::Nat(_) => None,
    }
}

/// What an `Fn` bound in `g` that says its calls may have effect
/// parameter `p` is of, if one does: `F` in `F: Fn() with p`.
fn fn_bound_of(g: &Generics, p: &str) -> Option<String> {
    let bounds = (g.bounds.iter().map(|(s, b)| (s.name.clone(), b)))
        .chain(g.wheres.iter().map(|(s, b)| (s.to_string(), b)));
    for (subject, items) in bounds {
        let says = (items.iter().flat_map(|b| &b.effects))
            .flat_map(|e| &e.items)
            .any(|e| matches!(&e.kind, EffectKind::Named(n) if n.name == p));
        if says {
            return Some(subject);
        }
    }
    None
}

/// A set of effects in impl type `t`, of parameters `params`, that's
/// neither effects alone nor one parameter alone, if there is one: one
/// with a parameter and more, as `{panic, e}`, could be a set at more than
/// one `e`, and `traits::matches` decides each parameter by the type (lemma
/// F2a of docs/81-contradictions-and-fn-types.md).
fn mixed_effects<'t>(t: &'t Type, params: &crate::types::Params) -> Option<&'t Type> {
    match t {
        Type::Effects(items) => {
            let concrete = (items.iter())
                .all(|e| matches!(e, Type::Alloc | Type::Panic | Type::Global | Type::Unsafe));
            let lone = matches!(items.as_slice(), [Type::Param(p, _)] if params.contains(p));
            (!concrete && !lone).then_some(t)
        }
        t => t.parts().find_map(|p| mixed_effects(p, params)),
    }
}

/// Where a projection is written in `t`, if one is.
fn proj_in(t: &TypeExpr) -> Option<Span> {
    match &t.kind {
        TypeExprKind::Proj(..) => Some(t.span),
        TypeExprKind::Named(_, args) | TypeExprKind::Tuple(args) => args.iter().find_map(proj_in),
        TypeExprKind::Fn(ps, r, e) => {
            ps.iter()
                .find_map(proj_in)
                .or_else(|| proj_in(r))
                .or_else(|| {
                    let mut items = e.iter().flat_map(|e| &e.items);
                    let proj = items.find(|i| matches!(i.kind, EffectKind::Proj(..)));
                    proj.map(|i| i.span)
                })
        }
        TypeExprKind::Ref(_, _, inner)
        | TypeExprKind::Slice(inner)
        | TypeExprKind::Array(inner, _)
        | TypeExprKind::Refined(_, inner, _) => proj_in(inner),
        TypeExprKind::Impl(bounds) => bounds.iter().flat_map(BoundItem::types).find_map(proj_in),
        TypeExprKind::Unit
        | TypeExprKind::Never
        | TypeExprKind::Lifetime(_)
        | TypeExprKind::Nat(_) => None,
    }
}

/// Checks that associated type `t`, written at `span` in an impl for
/// `self_ty` with type parameters `params`, only mentions parameters that
/// are in `self_ty` outside every function type (see `assoc_defs`).
fn constrained(t: &Type, self_ty: &Type, params: &[String], span: Span) -> Result<(), Error> {
    // The parameters and regions `self_ty` has outside function types.
    fn outside(t: &Type, types: &mut Vec<String>, regions: &mut Vec<Region>) {
        match t {
            Type::Fn(_) => {}
            Type::Param(p, _) => types.push(p.clone()),
            t => {
                match t {
                    Type::Ref(r, ..) => regions.push(r.clone()),
                    Type::Adt(_, rs, _) => regions.extend(rs.iter().cloned()),
                    _ => {}
                }
                t.parts().for_each(|p| outside(p, types, regions));
            }
        }
    }
    let (mut types, mut regions) = (Vec::new(), Vec::new());
    outside(self_ty, &mut types, &mut regions);
    let anywhere: Vec<&Region> = self_ty.regions();
    for r in t.regions() {
        match r {
            Region::Static => {}
            r if regions.contains(r) => {}
            r if anywhere.contains(&r) => {
                return Err(Error::ty(
                    span,
                    format!(
                        "`{r}` is only inside a function type in `{self_ty}`, so finding the \
                         impl doesn't say what it is: a function type's lifetimes can be any a \
                         call picks; an associated type can only use lifetimes that are in \
                         the type outside function types"
                    ),
                ));
            }
            r => {
                return Err(Error::ty(
                    span,
                    format!(
                        "`{r}` isn't in `{self_ty}`, so nothing would say what it is where \
                         this is used: `Out` would be a different type at each use; use a \
                         lifetime of the type, or `'static`"
                    ),
                ));
            }
        }
    }
    for p in params {
        if mentions(t, p) && !types.contains(p) {
            return Err(Error::ty(
                span,
                format!(
                    "`{p}` is only inside a function type in `{self_ty}`, and finding the impl \
                     doesn't look at what function types are generic over, so `{p}` may hold \
                     a lifetime that only means something inside it; an associated type can \
                     only use parameters that are in the type outside function types"
                ),
            ));
        }
    }
    Ok(())
}

/// Are `a` and `b` types built into the language of the same kind, two
/// slices or two `f64`s, whose inherent impls could both be a value's?
fn same_head(a: &Type, b: &Type) -> bool {
    match (a, b) {
        (Type::Float(x), Type::Float(y)) => x == y,
        (Type::Adt(..), _) | (_, Type::Adt(..)) => false,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}
