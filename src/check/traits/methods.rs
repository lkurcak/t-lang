//! Finding the method a call `x.m()` or a path `T::m` names.

use super::Why;
use crate::ast::*;
use crate::check::Checker;
use crate::error::{Edit, Error, Fix, Span};
use crate::traits::Pred;
use crate::traits::{Arm, BUILTIN_TRAITS, DERIVABLE, DISCARD, builtin_arm};
use crate::types::{Subst, Type};
use std::collections::HashMap;

impl Checker {
    /// The method `name` of values of type `ty`, which must be known, for
    /// `x.name(..)`. See `lookup_method`.
    pub(in crate::check) fn method_of(
        &mut self,
        ty: &Type,
        name: &Ident,
        targs: &[TypeExpr],
    ) -> Result<Found, Refused> {
        self.lookup_method(ty, None, name, targs, "value")
    }

    /// The symbol of the method `name` of the one inherent impl that could
    /// be for `ty`, if there's one: for a refinement's `x.len()`, which can
    /// only call a measure, which is one (see `refine::find_measure`).
    pub(in crate::check) fn inherent_named(&self, ty: &Type, name: &str) -> Option<String> {
        let ty = self.solved(ty);
        let mut found = self
            .traits
            .impls
            .iter()
            .filter(|d| d.trait_name.is_none() && could_match(&d.self_ty, &ty, &d.params))
            .filter_map(|d| d.methods.iter().find(|(n, _)| n == name));
        match (found.next(), found.next()) {
            (Some((_, symbol)), None) => Some(symbol.clone()),
            _ => None,
        }
    }

    /// The method `name` of type `ty`, or of trait `tr` at `Self` = `ty`.
    ///
    /// An inherent method comes first: one in an `impl` of the type itself.
    /// Then a trait's: for a type parameter, of a trait its bounds say it
    /// implements; for any other type, of a trait some impl could be for
    /// it. Two traits with a method of that name are ambiguous, and the
    /// path `Trait::name(x)` says which. Which impl of the trait it is
    /// isn't decided here: the obligation that `ty` implements the trait
    /// is, and monomorphisation finds the impl.
    pub(in crate::check) fn lookup_method(
        &mut self,
        ty: &Type,
        tr: Option<&str>,
        name: &Ident,
        targs: &[TypeExpr],
        what: &str,
    ) -> Result<Found, Refused> {
        let ty = self.solved(ty);
        let m = &name.name;
        // What a library other than core adds to a type built into the
        // language, as alloc's `str::replace`: looked at only if neither
        // the type's own methods nor a trait in scope has one of the name,
        // so listing the library never changes what a call that checked
        // already means (docs/126-strings.md).
        let mut added: Vec<usize> = Vec::new();
        if tr.is_none() {
            let (later, inherent): (Vec<usize>, Vec<usize>) = self
                .traits
                .impls
                .iter()
                .enumerate()
                .filter(|(_, d)| d.trait_name.is_none() && d.methods.iter().any(|(n, _)| n == m))
                .filter(|(_, d)| could_match(&d.self_ty, &ty, &d.params))
                .map(|(i, _)| i)
                .partition(|&i| self.traits.impls[i].library.is_some());
            added = later;
            match inherent[..] {
                [i] => return Ok(self.inherent_method(i, &ty, name, targs)?),
                [] => {}
                _ => {
                    return Err(Error::ty(
                        name.span,
                        format!(
                            "several impls of `{ty}` have a method `{m}`, so which one this is \
                             depends on what `{ty}` is; annotate it"
                        ),
                    )
                    .into());
                }
            }
        }
        // The traits it's looked for in, and those it isn't, as they aren't
        // in scope.
        let (traits, hidden) = match tr {
            Some(tr) => (vec![tr.to_string()], Vec::new()),
            None => self.traits_of(&ty),
        };
        let mut having: Vec<&str> = traits
            .iter()
            .filter(|t| self.traits.method(t, m).is_some())
            .map(String::as_str)
            .collect();
        having.sort();
        let tr = match having[..] {
            [tr] => tr.to_string(),
            [] if !added.is_empty() => return Ok(self.added_method(&added, &ty, name, targs)?),
            [] if hidden.iter().any(|h| self.traits.method(h, m).is_some()) => {
                // Every trait that has one, each with its import: which
                // is meant is the programmer's to say.
                let with: Vec<(&String, String)> = (hidden.iter())
                    .filter(|h| self.traits.method(h, m).is_some())
                    .map(|h| (h, self.modules.path_to_trait(self.module, h)))
                    .collect();
                let message = match &with[..] {
                    [(h, path)] => format!(
                        "`{ty}` has no method `{m}` in scope; trait `{h}` has one: import it \
                         with `use {path};`"
                    ),
                    _ => {
                        let names: Vec<String> =
                            with.iter().map(|(h, _)| format!("`{h}`")).collect();
                        let (last, rest) = names.split_last().expect("several");
                        format!(
                            "`{ty}` has no method `{m}` in scope; traits {} and {last} have one: \
                             import the one meant",
                            rest.join(", ")
                        )
                    }
                };
                let mut e = Error::ty(name.span, message);
                for (h, path) in &with {
                    e = e.with_fix(Fix::new(
                        format!("import `{h}`"),
                        vec![Edit::insert(
                            self.modules.ends[self.module],
                            format!("\nuse {path};\n"),
                        )],
                    ));
                }
                return Err(e.into());
            }
            [] => {
                // One in scope first, `Ord` before `alloc::map::Probe`.
                let with = (self.traits.traits.iter())
                    .filter(|(_, d)| d.methods.iter().any(|x| x.name == *m))
                    .map(|(t, _)| (!self.modules.trait_in_scope(self.module, t), t))
                    .min()
                    .map(|(_, t)| t);
                let (said, or) = match (tr, &ty) {
                    (Some(tr), _) => (format!("trait `{tr}` has no method `{m}`"), None),
                    (None, Type::Param(p, _)) => (
                        format!("`{p}` has no method `{m}`"),
                        with.map(|t| {
                            format!(
                                ": its bounds don't give it one; `{t}` has one, so a bound `{p}: \
                                 {t}` would"
                            )
                        }),
                    ),
                    (None, t) => (
                        format!("`{t}` has no method `{m}`"),
                        with.map(|tr| {
                            format!("; trait `{tr}` has one, but `{t}` doesn't implement it")
                        }),
                    ),
                };
                return Err(Refused::Missing(Missing {
                    at: name.span,
                    said,
                    or,
                }));
            }
            _ => {
                let all: Vec<String> = having.iter().map(|t| format!("`{t}`")).collect();
                return Err(Error::ty(
                    name.span,
                    format!(
                        "method `{m}` of this {what} is ambiguous: traits {} both have one; say \
                         which, as in `{}::{m}(..)`",
                        all.join(" and "),
                        having[0]
                    ),
                )
                .into());
            }
        };
        self.modules.use_trait(self.module, &tr);
        self.only_impl(&ty, &tr, name.span);
        let ty = self.solved(&ty);
        let def = self.traits.method(&tr, m).expect("it has it").clone();
        let own = def.scheme.params.skip(1);
        let mut args = vec![ty.clone()];
        args.extend(self.type_args(m, &own, targs, name.span, "(..)")?);
        let fn_ty = Subst::new(&def.scheme.params, &args).apply(&def.scheme.ty);
        // Its own bounds, besides `Self: Trait`.
        let s = Subst::new(&def.scheme.params, &args);
        for p in &def.scheme.preds[1..] {
            let why = Why::Bound(m.clone(), p.ty.to_string());
            let pred = Pred {
                ty: self.adts.normalise(&s.apply(&p.ty)),
                trait_name: p.trait_name.clone(),
            };
            self.oblige(pred, name.span, why)?;
        }
        for (lhs, rhs) in &def.scheme.eqs {
            self.require_eq(s.apply(lhs), s.apply(rhs), name.span, m)?;
        }
        let bounds = def.scheme.effect_bounds.clone();
        self.effect_bounds_hold(&bounds, &s, name.span, m);
        Ok(Found {
            symbol: def.symbol.clone(),
            ty: fn_ty,
            args,
            of_trait: Some(Pred { ty, trait_name: tr }),
            def: def.span,
            receiver: def.receiver,
        })
    }

    /// The traits a method of `ty`, which is solved, may be of: those in
    /// scope here, and the rest. For a type parameter, those its bounds say
    /// it implements; for any other type, those some impl could be for it.
    pub(in crate::check) fn traits_of(&self, ty: &Type) -> (Vec<String>, Vec<String>) {
        match ty {
            Type::Param(_, _) | Type::Proj(..) => {
                let mut bounds: Vec<String> = self
                    .adts
                    .proj
                    .env
                    .iter()
                    .filter(|p| p.ty == *ty)
                    .map(|p| p.trait_name.clone())
                    .collect();
                // What the trait says of its associated type, for a
                // projection.
                if let Type::Proj(_, of, a) = ty
                    && let Some(d) = self.traits.traits[of].assoc.iter().find(|d| d.name == *a)
                {
                    bounds.extend(d.bounds.iter().cloned());
                }
                let mut out = Vec::new();
                for b in bounds {
                    for t in self.traits.implied(&b) {
                        if !out.contains(&t) {
                            out.push(t);
                        }
                    }
                }
                (out, Vec::new())
            }
            _ => {
                let mut out: Vec<String> = self
                    .traits
                    .impls
                    .iter()
                    .filter_map(|d| {
                        d.trait_name
                            .clone()
                            .filter(|_| could_match(&d.self_ty, ty, &d.params))
                    })
                    .collect();
                // What the language's own rules give a type of its own,
                // by the table `implements` reads (`builtin_arm`): whether
                // its parts implement what the rule asks of them is the
                // obligation's to say. A closure may be thrown away, if
                // what it captures may.
                let glue = BUILTIN_TRAITS.iter().chain(DERIVABLE);
                for tr in glue {
                    match builtin_arm(tr, ty) {
                        None | Some(Arm::Fails) => {}
                        Some(_) => out.push(tr.to_string()),
                    }
                }
                if let Type::Adt(symbol, ..) = ty
                    && crate::types::is_closure(symbol)
                {
                    out.push(DISCARD.into());
                }
                // What an opaque type's bounds say it implements.
                if let Type::Opaque(symbol, ..) = ty {
                    for p in &self.traits.opaques[symbol].preds {
                        if let Type::Opaque(..) = p.ty {
                            out.extend(self.traits.implied(&p.trait_name));
                        }
                    }
                }
                out.sort();
                out.dedup();
                // Only a trait in scope here: what one in another module
                // says can't change what a call here means.
                out.into_iter()
                    .partition(|t| self.modules.trait_in_scope(self.module, t))
            }
        }
    }

    /// `ty`, a method's receiver whose type isn't known whole yet, is of
    /// the one impl of trait `tr` whose head it could be, if there's one:
    /// what the impl's head says of it is then known (`List<_>` and
    /// `io::Write` make it `List<u8>`). Every impl of `tr` for `ty`'s head
    /// is seen wherever both are named, as an impl is in the package of
    /// its trait or of its head (lemma O of
    /// docs/29-closed-and-sealed-traits.md), so a dependency can't add
    /// another; and the obligation that `ty` implements `tr` stays, which
    /// that impl then meets.
    fn only_impl(&mut self, ty: &Type, tr: &str, span: Span) {
        // A struct's or an enum's, whose impls are all written: the
        // language's own types and closures have built-in ones.
        let Type::Adt(symbol, ..) = ty else {
            return;
        };
        if crate::types::is_closure(symbol) || !crate::check::unify::has_vars(ty) {
            return;
        }
        // A bound in scope may be what it implements it by.
        if (self.adts.proj.env.iter()).any(|p| p.trait_name == tr && could_match(&p.ty, ty, &[])) {
            return;
        }
        let mut found = (self.traits.impls.iter())
            .filter(|d| d.trait_name.as_deref() == Some(tr))
            .filter(|d| could_match(&d.self_ty, ty, &d.params));
        let (Some(d), None) = (found.next(), found.next()) else {
            return;
        };
        let d = d.clone();
        // Each of the impl's parameters in its head is what `ty` has
        // there, or, where that isn't known yet, a new variable. One that
        // isn't in the head isn't decided by it, so it's left alone.
        let mut found = HashMap::new();
        bind_params(&d.self_ty, ty, &d.params, &mut found);
        let mut names = Vec::new();
        let mut types = Vec::new();
        for p in d.params.iter().filter(|p| mentions(&d.self_ty, p)) {
            let t = match found.remove(p.as_str()) {
                Some(t) => t,
                None if d.params.is_effect(p) => {
                    self.fresh_effects(span, format!("`{p}` of the impl of `{tr}`"))
                }
                None => self.fresh(
                    span,
                    format!("`{p}` of the impl of `{tr}` for `{}`", d.self_ty),
                    "annotate the type".into(),
                ),
            };
            names.push(p.clone());
            types.push(t);
        }
        let head = Subst::new(&names, &types).apply(&d.self_ty);
        self.unify(&head, ty)
            .unwrap_or_else(|_| unreachable!("it could match"));
    }

    /// Method `name` of `ty`, a type built into the language, that a
    /// library other than core adds by impls `added`: found only in a
    /// package that lists the library, as a path into it is (lemma L3 of
    /// docs/35-libraries.md).
    fn added_method(
        &mut self,
        added: &[usize],
        ty: &Type,
        name: &Ident,
        targs: &[TypeExpr],
    ) -> Result<Found, Error> {
        let m = &name.name;
        let [i] = added[..] else {
            return Err(Error::ty(
                name.span,
                format!(
                    "several impls of `{ty}` have a method `{m}`, so which one this is depends on \
                     what `{ty}` is; annotate it"
                ),
            ));
        };
        let library = self.traits.impls[i].library.expect("a library's");
        let own = self.modules.package_root(self.module) == library;
        if let Some(lib) = self.modules.unlisted(self.module, library).filter(|_| !own) {
            let lib = lib.to_string();
            // Listing it wouldn't help: the target hasn't got it.
            if !self.modules.target.has(&lib) {
                return Err(Error::ty(name.span, self.modules.target.lacks(&lib)));
            }
            let manifest = (self.modules.manifests).get(&self.modules.package_root(self.module));
            let mut e = crate::check::modules::unlisted(&lib, name.span, manifest);
            e.message = format!(
                "`{ty}` has a method `{m}` from the `{lib}` library, which this package's \
                 `t.toml` doesn't list in its `libraries`"
            );
            return Err(e);
        }
        self.inherent_method(i, ty, name, targs)
    }

    /// Method `name` of inherent impl `i`, for type `ty`.
    fn inherent_method(
        &mut self,
        i: usize,
        ty: &Type,
        name: &Ident,
        targs: &[TypeExpr],
    ) -> Result<Found, Error> {
        let d = self.traits.impls[i].clone();
        let symbol = d
            .methods
            .iter()
            .find(|(n, _)| *n == name.name)
            .expect("it has it")
            .1
            .clone();
        let id = self
            .fns
            .iter()
            .position(|f| f.symbol == symbol)
            .expect("a method");
        self.uses().fns.insert(crate::check::scope::FnId(id));
        let f = &self.fns[id];
        if !self.modules.visible(f.module, f.level, self.module) {
            return Err(Error::ty(
                name.span,
                format!(
                    "method `{}` of `{}` {}",
                    name.name,
                    d.self_ty,
                    self.modules.hidden_by(f.module, f.level)
                ),
            ));
        }
        let (scheme, def) = (f.scheme.clone(), f.name.span);
        let receiver = self.receivers[id];
        // The impl's parameters are worked out from the type; the method's
        // own are written or inferred.
        let mut args: Vec<Type> = d
            .params
            .iter()
            .map(|p| {
                self.fresh_param(
                    &d.params,
                    p,
                    name.span,
                    format!("`{p}` of the impl of `{}`", d.self_ty),
                    "annotate the type".into(),
                )
            })
            .collect();
        let own = scheme.params.skip(d.params.len());
        args.extend(self.type_args(&name.name, &own, targs, name.span, "(..)")?);
        let s = Subst::new(&scheme.params, &args);
        let self_ty = s.apply(&d.self_ty);
        self.unify(&self_ty, ty)
            .unwrap_or_else(|_| unreachable!("it could match"));
        let who = format!("{}::{}", d.self_ty, name.name);
        for p in &scheme.preds {
            let why = Why::Bound(who.clone(), p.ty.to_string());
            let pred = Pred {
                ty: self.adts.normalise(&s.apply(&p.ty)),
                trait_name: p.trait_name.clone(),
            };
            self.oblige(pred, name.span, why)?;
        }
        for (lhs, rhs) in &scheme.eqs {
            self.require_eq(s.apply(lhs), s.apply(rhs), name.span, &who)?;
        }
        self.effect_bounds_hold(&scheme.effect_bounds, &s, name.span, &who);
        Ok(Found {
            symbol,
            ty: s.apply(&scheme.ty),
            args,
            of_trait: None,
            def: Some(def),
            receiver,
        })
    }
}

/// The method a call or path names.
pub(in crate::check) struct Found {
    /// What the call names: the method's symbol.
    pub(in crate::check) symbol: String,
    /// Its type, with its type parameters, all of them, replaced by `args`.
    pub(in crate::check) ty: Type,
    pub(in crate::check) args: Vec<Type>,
    /// The trait it's a method of, if it is, and the type that implements
    /// it, which must.
    pub(in crate::check) of_trait: Option<Pred>,
    /// Where it's declared, if anywhere.
    pub(in crate::check) def: Option<Span>,
    pub(in crate::check) receiver: bool,
}

/// Why no method was found.
pub(in crate::check) enum Refused {
    /// The type has none of that name, and no `use` would give it one.
    Missing(Missing),
    /// There's one, or several, that can't be meant here.
    Other(Error),
}

/// That a type, or a trait, has no method of a name.
pub(in crate::check) struct Missing {
    /// The name.
    pub(in crate::check) at: Span,
    pub(in crate::check) said: String,
    /// What to say after that if there's nothing better (`check/meant.rs`):
    /// a trait that has one, which the type doesn't implement.
    pub(in crate::check) or: Option<String>,
}

impl From<Error> for Refused {
    fn from(e: Error) -> Refused {
        Refused::Other(e)
    }
}

impl Missing {
    pub(in crate::check) fn error(self) -> Error {
        Error::ty(self.at, self.said + &self.or.unwrap_or_default())
    }
}

/// The symbol of method `m` of trait `tr`: `<Show>::show`.
pub(in crate::check) fn trait_method_symbol(tr: &str, m: &str) -> String {
    format!("<{tr}>::{m}")
}

/// The symbol trait `tr`'s law of method `m` is kept under: `law` is a
/// keyword, so no method of `tr` has its name.
pub(in crate::check) fn law_symbol(tr: &str, m: &str) -> String {
    format!("<{tr}>::law::{m}")
}

/// Could `pat`, which mentions type parameters `params`, be `t`, which may
/// have type variables in it, for some choice of the parameters and the
/// variables?
pub(in crate::check) fn could_match(pat: &Type, t: &Type, params: &[String]) -> bool {
    let mut found = HashMap::new();
    could_match_in(pat, t, params, &mut found)
}

fn could_match_in(
    pat: &Type,
    t: &Type,
    params: &[String],
    found: &mut HashMap<String, Type>,
) -> bool {
    match (pat, t) {
        (_, Type::Var(_)) => true,
        (Type::Param(p, _), _) if params.contains(p) => match found.get(p) {
            Some(prev) => {
                let prev = prev.clone();
                could_match_in(&prev, t, &[], &mut HashMap::new())
            }
            None => {
                found.insert(p.clone(), t.clone());
                true
            }
        },
        // As `traits::matches`: an impl's effect parameter alone is any
        // set, and other sets are the same if equal; one with a variable
        // or effects not inferred yet in it could be any.
        (Type::Effects(xs), Type::Effects(ys)) => match xs.as_slice() {
            [p @ Type::Param(name, _)] if params.contains(name) => {
                could_match_in(p, t, params, found)
            }
            _ => {
                xs == ys
                    || ys
                        .iter()
                        .any(|y| matches!(y, Type::Var(_) | Type::Inferred(..)))
            }
        },
        _ if pat.same_shape(t) => pat
            .parts()
            .zip(t.parts())
            .all(|(p, q)| could_match_in(p, q, params, found)),
        _ => false,
    }
}

/// What each of `params` is in `t`, where `pat`, which mentions them, has
/// it, and `t` is known there: `t` could be `pat` (`could_match`).
pub(in crate::check) fn bind_params(
    pat: &Type,
    t: &Type,
    params: &[String],
    found: &mut HashMap<String, Type>,
) {
    match (pat, t) {
        (Type::Param(p, _), _) if params.contains(p) => {
            found.entry(p.clone()).or_insert_with(|| t.clone());
        }
        (_, Type::Var(_)) => {}
        (Type::Effects(xs), Type::Effects(_)) => {
            if let [p @ Type::Param(..)] = xs.as_slice() {
                bind_params(p, t, params, found);
            }
        }
        _ if pat.same_shape(t) => {
            for (p, q) in pat.parts().zip(t.parts()) {
                bind_params(p, q, params, found);
            }
        }
        _ => {}
    }
}

/// Is type parameter `p` in `t`?
fn mentions(t: &Type, p: &str) -> bool {
    matches!(t, Type::Param(q, _) if q == p) || t.parts().any(|u| mentions(u, p))
}
