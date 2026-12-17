//! Checking impls against their traits: signatures, associated types,
//! the orphan rule, and that no two impls overlap (*coherence*).

use super::fields;
use crate::ast::*;
use crate::check::generics;
use crate::check::{BOX, Checker, plural};
use crate::error::{Edit, Error, Fix, Span};
use crate::traits::{COPY, DISCARD};
use crate::traits::{ImplDef, Knowable, MethodDef, Pred, refuted, unified, unifier};
use crate::types::{Bound, Region, Scheme, Subst, Type};

impl Checker {
    /// Pass 4, once every impl and method signature is known: the rules
    /// for impls. Each impl of a trait has the trait's methods at the
    /// trait's types, and the trait's supertraits; an impl of `Copy` or
    /// `Discard` is for a type whose fields all are; no two impls overlap;
    /// and proving
    /// that a type implements a trait always ends.
    /// Checks, in the package that declares them, that what the checker
    /// gives an intrinsic trait has its supertraits too (lemma L4 of
    /// docs/17.1-library-items.md): each integer type is `Int`, so must be
    /// `Ord`, which core's impls say. Otherwise `T: Int` would promise an
    /// `Ord` that monomorphisation can't find. Each built-in rule is tried
    /// at a type it covers.
    fn builtin_supertraits(&self, prog: &Program) -> Result<(), Error> {
        use crate::types::{IntTy, Region};
        let declared = |tr: &str| {
            prog.traits[self.from.traits..]
                .iter()
                .find(|t| t.name.name == tr)
                .map(|t| t.name.span)
        };
        let reference = |m| Type::Ref(Region::Static, m, Box::new(Type::Int(IntTy::I64)));
        let witnesses: Vec<Type> = (IntTy::ALL.iter().map(|&t| Type::Int(t)))
            .chain(crate::types::FloatTy::ALL.iter().map(|&t| Type::Float(t)))
            .chain([Type::Bool, Type::Char, Type::Unit, Type::Never, Type::Str])
            .chain([reference(false), reference(true)])
            .chain([Type::Box(Box::new(Type::Int(IntTy::I64)))])
            .chain([Type::Slice(Box::new(Type::Int(IntTy::I64)))])
            .chain([Type::func(Vec::new(), Type::Unit)])
            .collect();
        for &tr in crate::traits::BUILTIN_TRAITS {
            let Some(at) = declared(tr) else {
                continue;
            };
            for w in &witnesses {
                if self.traits.implements(w, tr, &[], &[]).is_err() {
                    continue;
                }
                for s in self.traits.implied(tr) {
                    if self.traits.implements(w, &s, &[], &[]).is_err() {
                        return Err(Error::ty(
                            at,
                            format!("`{w}` is `{tr}`, built in, but not `{s}`, which `{tr}` needs"),
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// Checks an impl of `Discard` with a `discard` of its own. It may need
    /// no more of the type's parameters than that they're `Discard`, as a
    /// derived one does, so that proving a type `Discard` needs only more
    /// of the same (see `derive`). And the type can't be `Copy`: a copy is
    /// made and dropped where nothing says so, so dropping one must be
    /// nothing (lemma D5 of docs/20-destructors.md).
    fn written_discard(&self, def: &ImplDef) -> Result<(), Error> {
        for p in &def.preds {
            if p.trait_name != DISCARD || !matches!(p.ty, Type::Param(_, _)) {
                return Err(Error::ty(
                    def.span,
                    format!(
                        "an impl of `{DISCARD}` may only need its type parameters to be \
                         `{DISCARD}`, not `{}` of `{}`: a derived one needs no more",
                        p.trait_name, p.ty
                    ),
                ));
            }
        }
        if self
            .traits
            .implements(&def.self_ty, COPY, &def.preds, &def.eqs)
            .is_ok()
        {
            return Err(Error::ty(
                def.span,
                format!(
                    "`{}` is `{COPY}`, so it can't have a `discard` of its own: it's copied \
                     and dropped where nothing says so, so dropping one must be nothing",
                    def.self_ty
                ),
            ));
        }
        Ok(())
    }

    pub(in crate::check) fn check_impls(&mut self, prog: &Program) -> Result<(), Error> {
        self.builtin_supertraits(prog)?;
        for (k, d) in prog.impls.iter().enumerate().skip(self.from.impls) {
            let def = self.traits.impls[self.impl_ids[k]].clone();
            self.adts.proj.env = def.preds.clone();
            self.adts.proj.local = def.eqs.clone();
            self.well_formed_now(&def.self_ty, d.self_ty.span)?;
            let Some(tr) = &def.trait_name else {
                continue;
            };
            for f in &d.methods {
                let id = self.method_ids[&f.name.id];
                let got = self.fns[id.0].scheme.clone();
                let want = self
                    .traits
                    .method(tr, &f.name.name)
                    .expect("checked")
                    .clone();
                let symbol = self.fns[id.0].symbol.clone();
                self.same_signature(f, &symbol, &got, &want, &def)?;
            }
            for s in self.traits.traits[tr].supers.clone() {
                if self
                    .traits
                    .implements(&def.self_ty, &s, &def.preds, &def.eqs)
                    .is_err()
                {
                    return Err(Error::ty(
                        def.span,
                        format!(
                            "`{}` doesn't implement `{s}`, which `{tr}` needs, as it's \
                             `trait {tr}: {}`",
                            def.self_ty,
                            self.traits.traits[tr].supers.join(" + ")
                        ),
                    ));
                }
            }
            self.assoc_bounds(&def, d)?;
            if tr == DISCARD {
                self.written_discard(&def)?;
            }
            if tr == COPY {
                let Type::Adt(symbol, ..) = &def.self_ty else {
                    unreachable!("checked")
                };
                let adt = &self.adts[symbol];
                let s = Subst::new(&adt.params, &args_of(&def.self_ty));
                for (what, t) in fields(&adt.kind) {
                    let t = self.adts.normalise(&s.apply(&t));
                    if self
                        .traits
                        .implements(&t, tr, &def.preds, &def.eqs)
                        .is_err()
                    {
                        return Err(Error::ty(
                            def.span,
                            format!(
                                "`{}` can't be `{tr}`: its {what} holds {}, which isn't",
                                def.self_ty,
                                crate::types::a_value_of(&t)
                            ),
                        ));
                    }
                }
            }
        }
        self.adts.proj.env.clear();
        self.adts.proj.local.clear();
        self.coherence(prog)?;
        self.termination()?;
        self.closed_bounds()?;
        self.assoc_termination()?;
        self.assoc_sizes()?;
        self.assoc_regular()
    }

    /// Monomorphisation makes a copy of every struct and enum type a copy
    /// mentions, even through a box, and a field's projection is what an
    /// impl says it is, which can mention more: `struct S<T: Tr> { b:
    /// Box<T::Out> }` with `type Out = S<W<W<U>>>` for `W<U>` makes
    /// `S<W<i64>>` need `S<W<W<i64>>>`, and so on, with no end. So that's
    /// polymorphic recursion too (`generics::polymorphic_recursion`), with
    /// each impl's associated type a node of its own, generic over the
    /// impl's parameters, reached from the impl's dictionary for types,
    /// from wherever a proof picks the impl (`traits/dicts.rs`), and which
    /// uses the types and projections in what it says. It's checked here
    /// already, before any body, and again with the functions in
    /// `no_polymorphic_recursion`.
    ///
    /// What the libraries add to the graph, which their checking found
    /// (`keep_library_graphs`), is only gone through as far as a program's
    /// uses reach it (`generics::polymorphic_recursion_after`).
    fn assoc_regular(&self) -> Result<(), Error> {
        let nodes = self.assoc_nodes();
        if nodes.is_empty() {
            return Ok(());
        }
        let (dicts, type_dicts) = super::dict_names(&self.traits.impls);
        let derived_eq = vec![None; self.traits.impls.len()];
        let ix = self.index((&dicts, &type_dicts), &derived_eq);
        let params = self.graph_params(&ix, &nodes);
        let current = |s| self.current(s);
        let kept = self.library_graphs.as_deref();
        let uses = self.assoc_uses(&ix, &nodes, super::After(kept));
        let Some(g) = kept else {
            return generics::polymorphic_recursion(&uses, &params, &current);
        };
        let found = generics::polymorphic_recursion_after(&g.types, &uses, &params, &current);
        #[cfg(test)]
        {
            let all = self.assoc_uses(&ix, &nodes, super::After(None));
            let full = generics::polymorphic_recursion(&all, &params, &current);
            generics::compare_kept("types", &g.types, &uses, &all, &found, &full);
        }
        found
    }

    /// The uses of the graph `assoc_regular` goes through, of what's after
    /// `after`, in source order.
    pub(in crate::check) fn assoc_uses<'a>(
        &'a self,
        ix: &super::Index<'a>,
        nodes: &'a [(usize, String, String)],
        after: super::After,
    ) -> Vec<generics::Use<'a>> {
        let mut uses = self.type_graph(ix, nodes, after);
        uses.sort_by_key(|u| u.span.start);
        uses
    }

    /// What impl `def` (written as `d`) says its trait's associated types
    /// are must make sense where it's used: what's in them implements what
    /// it must, projections in them are worked out, and they implement what
    /// the trait declares of them, which generic code assumes.
    fn assoc_bounds(&mut self, def: &ImplDef, d: &ImplDecl) -> Result<(), Error> {
        let Some(tr) = &def.trait_name else {
            return Ok(());
        };
        self.adts.proj.env = def.preds.clone();
        self.adts.proj.local = def.eqs.clone();
        for (name, rhs) in &def.assoc {
            let span = d
                .assoc
                .iter()
                .find(|a| a.name.name == *name)
                .map_or(def.span, |a| a.ty.span);
            let t = self.adts.normalise(rhs);
            if let Some(p) = rigid_on_type(&t) {
                let Type::Proj(s, of, _) = &p else {
                    unreachable!("a projection")
                };
                return Err(Error::ty(
                    span,
                    format!("`{s}` doesn't implement `{of}`, so `{p}` means nothing"),
                ));
            }
            self.well_formed_now(&t, span)?;
            let decl = self.traits.traits[tr]
                .assoc
                .iter()
                .find(|a| a.name == *name)
                .expect("checked")
                .clone();
            for b in &decl.bounds {
                let local = &self.adts.proj.local;
                if let Err(bad) = self.traits.implements(&t, b, &self.adts.proj.env, local) {
                    let needs = match bad.ty == t {
                        true => String::new(),
                        false => format!(" (that needs `{bad}`)"),
                    };
                    return Err(Error::ty(
                        span,
                        format!(
                            "`{t}` doesn't implement `{b}`, which `{tr}` needs of `{name}`, as \
                             it declares `type {name}: {}`{needs}",
                            decl.bounds.join(" + ")
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    /// The orphan rule (lemma C2 of docs/06e-core.md): an impl of trait `tr`
    /// for `self_ty`, `d`, must be in the package of the trait, or of the
    /// type's head, its outermost constructor. Built-in types are the core
    /// library's, but for a box, which is alloc's, where `Box` is declared.
    /// So a library's impls are all there are for
    /// its own traits and types, whatever program it's in, and no program
    /// (nor the other library) can add one that overlaps them, or give a
    /// different one to another program: coherence holds for each package
    /// on its own. Looking only at the head is the strictest form of the
    /// rule, and can be relaxed.
    pub(super) fn orphan(
        &self,
        prog: &Program,
        d: &ImplDecl,
        tr: &str,
        self_ty: &Type,
    ) -> Result<(), Error> {
        let m = &self.modules;
        let package = m.package_root(d.module);
        let trait_package = self.trait_package(prog, tr);
        let tr = crate::traits::shown_trait(tr);
        let head_package = self.head_package(self_ty, package);
        let tr_name = tr.rsplit("::").next().unwrap_or(tr);
        if self.traits.sealed.contains(tr) && trait_package != package {
            let owner = &m.mods[trait_package].path;
            return Err(Error::ty(
                Span::new(d.span.start, d.self_ty.span.end),
                format!(
                    "`{tr_name}` is sealed: only its own package, `{owner}`, can implement it, so \
                     that what has no impl of it never will (see \
                     docs/29-closed-and-sealed-traits.md)"
                ),
            ));
        }
        if trait_package == package || head_package == package {
            return Ok(());
        }
        let head = match head_of(self_ty) {
            Type::Adt(symbol, ..) => symbol.rsplit("::").next().unwrap_or(symbol).to_string(),
            t => t.to_string(),
        };
        let tr = tr.rsplit("::").next().unwrap_or(tr);
        let (a, b) = (&m.mods[trait_package].path, &m.mods[head_package].path);
        // A type parameter is no package's: it's every type, so the impl
        // is the trait's package's to write.
        if let Type::Param(..) = head_of(self_ty) {
            return Err(Error::ty(
                Span::new(d.span.start, d.self_ty.span.end),
                format!(
                    "`{tr}` is `{a}`'s, and `{head}` is any type, so only `{a}` can implement it \
                     for them all; implement it for each type of your own instead"
                ),
            ));
        }
        let message = match a == b {
            true => format!("`{tr}` and `{head}` are both `{a}`'s, so only `{a}` can"),
            false => {
                format!("`{tr}` is `{a}`'s and `{head}` is `{b}`'s, so only `{a}` or `{b}` can")
            }
        };
        Err(Error::ty(
            Span::new(d.span.start, d.self_ty.span.end),
            format!(
                "{message} implement one for the other; to implement it for a type of your own, \
                 wrap it in a struct"
            ),
        ))
    }

    /// The root module of the package trait `tr` is declared in. The
    /// intrinsic traits are core's.
    fn trait_package(&self, prog: &Program, tr: &str) -> usize {
        let m = &self.modules;
        let core = m.core.unwrap_or(self.package);
        (prog.traits.iter())
            .find(|t| t.name.name == tr)
            .map_or(core, |t| m.package_root(t.module))
    }

    /// The root module of the package type `t`'s head is declared in, under
    /// any references (`head_of`): built-in types are core's, but a box is
    /// alloc's, where `Box` is declared. A type not declared anywhere is a
    /// closure's, which is its function's package's, `closures`'.
    fn head_package(&self, t: &Type, closures: usize) -> usize {
        let m = &self.modules;
        let core = m.core.unwrap_or(self.package);
        let declared = |symbol: &str, or| {
            (self.types.iter())
                .find(|t| t.symbol == symbol)
                .map_or(or, |t| m.package_root(t.module))
        };
        match head_of(t) {
            Type::Adt(symbol, ..) => declared(symbol, closures),
            Type::Box(_) => declared(BOX, core),
            _ => core,
        }
    }

    /// Checks that method `f`, of type `got`, of impl `d`, is method
    /// `want` of its trait, at the impl's type. Up to the names of their
    /// own type parameters and lifetimes: the impl's method can't take less
    /// or more than the trait says, or need more of its type parameters,
    /// or callers going by the trait's signature would be wrong (lemma I1
    /// of docs/70-bounds-in-impls.md).
    ///
    /// Every part of the two schemes is compared, so each is taken apart
    /// whole: a part added to `Scheme` doesn't compile here until it's
    /// compared too. Retrospective 8 found two that never were.
    fn same_signature(
        &self,
        f: &FnDecl,
        symbol: &str,
        got: &Scheme,
        want: &MethodDef,
        d: &ImplDef,
    ) -> Result<(), Error> {
        // Their own lifetimes are compared where they're named, in the
        // types and bounds, up to their names (`Canon`).
        let Scheme {
            params: got_params,
            lifetimes: _,
            bounds: got_bounds,
            preds: got_preds,
            eqs: got_eqs,
            effect_bounds: got_effect_bounds,
            ty: got_ty,
        } = got;
        let Scheme {
            params: want_params,
            lifetimes: _,
            bounds: want_bounds,
            preds: want_preds,
            eqs: want_eqs,
            effect_bounds: want_effect_bounds,
            ty: want_ty,
        } = &want.scheme;
        let tr = d.trait_name.as_deref().expect("a trait's impl");
        let mismatch = |what: String| {
            let decl = want.span;
            let e = Error::ty(
                f.name.span,
                format!(
                    "method `{}` doesn't match its declaration in trait `{tr}`: {what}",
                    f.name.name
                ),
            );
            match decl {
                Some(span) => e.with_note(span, "declared here".to_string()),
                None => e,
            }
        };
        let own = &got_params[d.params.len()..];
        let theirs = &want_params[1..];
        // As many written, but an `Fn` bound with no `with` in one, which
        // leaves what its calls do open, where the other's says a `with`:
        // callers going by the trait's give one what the other doesn't
        // take, or ask for none where it may do anything.
        let implicit = |ps: &[String], params: &crate::types::Params| {
            ps.iter().filter(|p| params.is_implicit(p)).count()
        };
        let (mine, trait_s) = (implicit(own, got_params), implicit(theirs, want_params));
        if mine != trait_s {
            return Err(mismatch(match mine < trait_s {
                true => "an `Fn` bound in the trait's says no `with`, which leaves what its calls \
                         do open, and this one says what they may do: say no `with` in it, as \
                         the trait does, and no effect parameter for it; what its calls do is \
                         then `F::e`, after its type parameter"
                    .to_string(),
                false => "an `Fn` bound in this one says no `with`, which leaves what its calls \
                          do open, but the trait's says what they may do: say it here too"
                    .to_string(),
            }));
        }
        if own.len() != theirs.len() {
            return Err(mismatch(format!(
                "it has {} but should have {}",
                plural(own.len(), "type parameter"),
                theirs.len()
            )));
        }
        // Each of the same kind, as the trait's callers give it a type
        // argument of the trait's kind.
        let kind = |params: &crate::types::Params, p: &str| {
            if params.is_effect(p) {
                "an effect parameter"
            } else if params.is_const(p) {
                "a const parameter"
            } else {
                "a type parameter"
            }
        };
        for (p, q) in own.iter().zip(theirs) {
            let (a, b) = (kind(got_params, p), kind(want_params, q));
            if a != b {
                return Err(mismatch(format!(
                    "its `{p}` is {a}, where the trait's `{q}` is {b}"
                )));
            }
            // An `unsized` one may stand for `str` where the trait's
            // callers make it so, and one that isn't may be a value in the
            // body: so neither can be the other (lemma U7 of
            // docs/57-unsized-parameters.md).
            let (a, b) = (got_params.is_unsized(p), want_params.is_unsized(q));
            if a != b {
                let (is, isnt) = match b {
                    true => ("is", "isn't"),
                    false => ("isn't", "is"),
                };
                return Err(mismatch(format!(
                    "its `{p}` {isnt} `unsized`, where the trait's `{q}` {is}"
                )));
            }
        }
        // The trait's, at `Self` = the impl's type and with this one's
        // type parameter names.
        let mut args = vec![d.self_ty.clone()];
        args.extend(own.iter().map(|p| got_params.arg(p)));
        let s = Subst::new(want_params, &args);
        // `Self::Item` in the trait's is what this impl says it is, with
        // what its bounds say, which decide its effect parameters.
        let mut proj = self.adts.proj.clone();
        proj.local = d.local_eqs();
        let wanted = proj.normalise(&s.apply(want_ty));
        let (Type::Fn(g), Type::Fn(w)) = (got_ty, &wanted) else {
            unreachable!("methods have function types")
        };
        if g.params.len() != w.params.len() {
            return Err(mismatch(format!(
                "it takes {} but should take {}",
                plural(g.params.len(), "parameter"),
                w.params.len()
            )));
        }
        let fixed = &d.lifetimes;
        let mut a = Canon::new(fixed);
        let mut b = Canon::new(fixed);
        for (i, (x, y)) in g.params.iter().zip(&w.params).enumerate() {
            if a.ty(x) != b.ty(y) {
                let which = match (i, want.receiver) {
                    (0, true) => "its receiver".to_string(),
                    (i, true) => format!("parameter {i}"),
                    (i, false) => format!("parameter {}", i + 1),
                };
                return Err(mismatch(format!("{which} should be `{y}`, not `{x}`")));
            }
        }
        if a.ty(&g.ret) != b.ty(&w.ret) {
            return Err(mismatch(format!(
                "it should return `{}`, not `{}`",
                w.ret, g.ret
            )));
        }
        // Its effects, at most the trait's: callers going by the trait's
        // signature may count on its calls having no others. As each copy
        // has them: an atom the trait's has only where some bounds don't
        // hold, as the impl's associated effect says, it may have only
        // where some of those don't, by an `unless` of its own (lemma A5
        // of docs/96-associated-effects-unless.md).
        let own: Vec<(Type, Pred)> = (self.unless.get(symbol).into_iter().flatten())
            .map(|u| (u.atom.clone(), u.pred.clone()))
            .collect();
        let got_set = proj.guarded_set(&g.effects, &own);
        let want_set = proj.guarded_set(&w.effects, &[]);
        let mut more = Vec::new();
        for e in &got_set.upper {
            let guards = |set: &crate::traits::GuardedSet| -> Option<Option<Vec<Pred>>> {
                if set.always.contains(e) {
                    return Some(None);
                }
                let (_, ps) = set.guarded.iter().find(|(a, _)| a == e)?;
                Some(Some(ps.clone()))
            };
            let atom = matches!(e, Type::Panic | Type::Alloc | Type::Global | Type::Unsafe);
            if !atom {
                if !want_set.upper.contains(e) {
                    more.push(e.clone());
                }
                continue;
            }
            match (guards(&got_set), guards(&want_set)) {
                (_, None) => more.push(e.clone()),
                (_, Some(None)) => {}
                (Some(Some(gp)), Some(Some(wp))) if gp.iter().all(|p| wp.contains(p)) => {}
                (_, Some(Some(wp))) => {
                    let bounds = (wp.iter())
                        .map(|p| format!("{}: {}", p.ty, crate::check::source_name(&p.trait_name)))
                        .collect::<Vec<_>>();
                    let atom = Type::effects([e.clone()]);
                    return Err(Error::ty(
                        f.name.span,
                        format!(
                            "`{0}` {1} where `{2}`, but `{3}`'s `{0}` can't there, as this impl's \
                             associated effect says; so it can't either: say `with {4} unless {2}`",
                            f.name.name,
                            crate::check::effects::does(&atom),
                            bounds.join("` and `"),
                            crate::check::source_name(crate::traits::shown_trait(tr)),
                            crate::types::effects_text(&atom),
                        ),
                    ));
                }
            }
        }
        let more = Type::effects(more);
        if !more.is_no_effects() {
            let e = Error::ty(
                f.name.span,
                format!(
                    "`{0}` {1}, but `{2}`'s `{0}` can't, so its impls can't either",
                    f.name.name,
                    crate::check::effects::does(&more),
                    crate::check::source_name(crate::traits::shown_trait(tr)),
                ),
            );
            // Unless what's more is the impl's own, the trait's can say it;
            // or rather the impl's associated effect, if the trait says one.
            // Only if the trait is this package's: a library's is as it is.
            let own = more
                .effect_items()
                .iter()
                .all(|e| matches!(e, Type::Alloc | Type::Panic | Type::Global | Type::Unsafe))
                && !(want.effects_at.iter())
                    .flat_map(|(_, w)| w)
                    .any(|w| w.starts_with("Self::"));
            return Err(match (&want.effects_at, own) {
                (Some((span, written)), true) if self.current(*span) => {
                    let mut items = written.clone();
                    items.extend(more.effect_items().iter().map(Type::to_string));
                    let text = crate::check::effects::set_text(&items);
                    e.with_fix(Fix::new(
                        format!("say `with {text}` in `{}`", crate::check::source_name(tr)),
                        vec![Edit {
                            span: *span,
                            text: format!(" with {text}"),
                        }],
                    ))
                }
                _ => e,
            });
        }
        // Its own lifetime bounds, the same as the trait's.
        let show = |bounds: &[Bound], c: &mut Canon| -> Vec<String> {
            let mut v: Vec<String> = bounds
                .iter()
                .map(|b| match b {
                    Bound::Region(x, y) => format!("{}: {}", c.region(x), c.region(y)),
                    Bound::Param(p, y) => {
                        let p = s.apply(p);
                        format!("{p}: {}", c.region(y))
                    }
                    Bound::Proj(p, y) => format!("{}: {}", s.apply(p), c.region(y)),
                })
                .collect();
            v.sort();
            v
        };
        let gb = show(&got_bounds[d.bounds.len()..], &mut a);
        let wb = show(want_bounds, &mut b);
        if gb != wb {
            return Err(mismatch(format!(
                "its lifetime bounds should be {}",
                match wb.is_empty() {
                    true => "none".to_string(),
                    false => format!("`{}`", wb.join(", ")),
                }
            )));
        }
        // Its own trait bounds, which can't be more than the trait's.
        let mut gp: Vec<String> = got_preds[d.preds.len()..]
            .iter()
            .map(|p| p.to_string())
            .collect();
        let mut wp: Vec<String> = want_preds[1..]
            .iter()
            .map(|p| Pred {
                ty: self.adts.normalise(&s.apply(&p.ty)),
                trait_name: p.trait_name.clone(),
            })
            .map(|p| p.to_string())
            .collect();
        gp.sort();
        wp.sort();
        if gp != wp {
            return Err(mismatch(format!(
                "its bounds should be {}",
                match wp.is_empty() {
                    true => "none".to_string(),
                    false => format!("`{}`", wp.join(", ")),
                }
            )));
        }
        // What its own bounds say projections are (`I: Iterator<Item =
        // u8>`, a closure's `-> u8` and `with {}`), and what they say
        // associated effects are at most (`e = {}`): the same as the
        // trait's. The body counts on each, and a call through the trait
        // shows only the trait's hold (lemma I1).
        let own_preds = &got_preds[d.preds.len()..];
        let pairs = |list: &[(Type, Type)], s: Option<&Subst>, fns: &[Pred], c: &mut Canon| {
            let side = |t: &Type| {
                let t = proj.normalise(&s.map_or_else(|| t.clone(), |s| s.apply(t)));
                match t {
                    Type::Effects(_) => Type::effects([t]),
                    t => t,
                }
            };
            // In an order that doesn't depend on how they're written, so
            // that a lifetime named only here is given the same name in
            // both (`Canon` names them as it meets them).
            let erased = |t: &Type| {
                t.map_regions(&mut |_| Region::Named("'_".into()))
                    .to_string()
            };
            let mut sides: Vec<(Type, Type)> =
                list.iter().map(|(l, r)| (side(l), side(r))).collect();
            sides.sort_by_key(|(l, r)| (erased(l), erased(r)));
            let mut v: Vec<Said> = (sides.iter())
                .map(|(l, r)| {
                    let (l, r) = (c.ty(l), c.ty(r));
                    let fns = fns.iter().map(|p| match s {
                        Some(s) => (s.apply(&p.ty), p.trait_name.as_str()),
                        None => (p.ty.clone(), p.trait_name.as_str()),
                    });
                    let text = bound_text(&l, &r, fns);
                    Said {
                        lhs: l.to_string(),
                        both: format!("{l} = {r}"),
                        text,
                    }
                })
                .collect();
            v.sort_by(|x, y| x.both.cmp(&y.both));
            v
        };
        let ge = pairs(&got_eqs[d.local_eqs().len()..], None, own_preds, &mut a);
        let we = pairs(want_eqs, Some(&s), &want_preds[1..], &mut b);
        if let Some(what) = differs(&ge, &we) {
            return Err(mismatch(what));
        }
        let ge = pairs(
            &got_effect_bounds[d.effect_bounds.len()..],
            None,
            &[],
            &mut a,
        );
        let we = pairs(want_effect_bounds, Some(&s), &[], &mut b);
        if let Some(what) = differs(&ge, &we) {
            return Err(mismatch(what));
        }
        Ok(())
    }

    /// No two impls of a trait can be for the same type, whatever their
    /// type parameters are: then which one a use means would be a choice.
    /// Their bounds don't count. `impl<T: Show> Print for T` and `impl
    /// Print for i64` overlap even if `i64` isn't `Show`, because someone
    /// might make it so, and then an impl far away would change meaning.
    ///
    /// Inherent impls can overlap, as long as they don't both define a
    /// method of the same name.
    fn coherence(&self, prog: &Program) -> Result<(), Error> {
        let impls = &self.traits.impls;
        // What may be taken as known here: goals of this package's own,
        // by their trait or their type's head (lemma N3 of
        // docs/73-for-over-collections.md).
        let own = |tr: &str, head: &Type| {
            self.trait_package(prog, tr) == self.package
                || self.head_package(head, usize::MAX) == self.package
        };
        let knowable = Knowable::Owned(&own);
        // Two impls of the packages before were checked by them.
        for (i, a) in impls.iter().enumerate().skip(self.impls_from) {
            for (j, b) in impls[..i].iter().enumerate() {
                if a.trait_name != b.trait_name {
                    continue;
                }
                // `b`'s parameters, renamed apart from `a`'s.
                let renamed: Vec<Type> = b.params.tys_renamed(|p| format!("{p}'"));
                let b_ty = Subst::new(&b.params, &renamed).apply(&b.self_ty);
                let mut params = a.params.to_vec();
                params.extend(b.params.iter().map(|p| format!("{p}'")));
                let Some(mgu) = unifier(&a.self_ty, &b_ty, &params) else {
                    continue;
                };
                // Where they'd overlap, one may need what no impl could
                // give there, of a sealed trait (lemma S2) or a goal of
                // this package's own (lemma N1): then they don't.
                let b_preds = b.preds.iter().map(|p| Pred {
                    ty: Subst::new(&b.params, &renamed).apply(&p.ty),
                    trait_name: p.trait_name.clone(),
                });
                let refutes = |p: &Pred| {
                    let t = unified(&p.ty, &mgu);
                    refuted(impls, &self.traits.sealed, &knowable, &t, &p.trait_name, 0)
                };
                if a.preds.iter().any(refutes) || b_preds.into_iter().any(|p| refutes(&p)) {
                    continue;
                }
                let Some(tr) = &a.trait_name else {
                    if let Some((m, _)) = a
                        .methods
                        .iter()
                        .find(|(m, _)| b.methods.iter().any(|(n, _)| n == m))
                    {
                        return Err(Error::ty(
                            a.span,
                            format!(
                                "method `{m}` is defined for `{}` here, and for `{}` in another \
                                 impl, and those can be the same type",
                                a.self_ty, b.self_ty
                            ),
                        )
                        .with_note(b.span, "the other impl".to_string()));
                    }
                    continue;
                };
                // Point at the one written, rather than a derive, if it's
                // this package's.
                let (a, b) = match a.derived && !b.derived && j >= self.impls_from {
                    true => (b, a),
                    false => (a, b),
                };
                // An impl of `Discard` for a refined type is written as one.
                let when = tr == crate::traits::DISCARD_WHEN;
                let what = |d: &ImplDef| match (d.derived, when) {
                    (true, _) => format!("the `#[derive({tr})]`"),
                    (false, true) => "the other".to_string(),
                    (false, false) => format!("`impl {}`", d.header()),
                };
                let same = a.self_ty.erased() == b.self_ty.erased();
                let message = match same {
                    true if when => format!(
                        "`{}` implements `Discard` for a refined type twice: here and in {}; say \
                         both in one refinement, with `||`",
                        a.self_ty,
                        what(b)
                    ),
                    true => format!(
                        "`{}` implements `{tr}` twice: here and in {}",
                        a.self_ty,
                        what(b)
                    ),
                    false => format!(
                        "this impl of `{tr}` overlaps {}: a type can be both `{}` and `{}`, and \
                         then which impl it uses would be a choice",
                        what(b),
                        a.self_ty,
                        b.self_ty
                    ),
                };
                let note = "the other impl".to_string();
                return Err(Error::ty(a.span, message).with_note(b.span, note));
            }
        }
        Ok(())
    }
}

/// The type arguments of struct or enum type `t`.
fn args_of(t: &Type) -> Vec<Type> {
    match t {
        Type::Adt(_, _, args) => args.clone(),
        _ => Vec::new(),
    }
}

/// Renames the lifetimes a method has of its own to `'0`, `'1`, .. in the
/// order they come up, for comparing two signatures up to their names.
/// Those in `fixed`, the impl's, keep theirs.
impl Checker {
    /// Checks that law `f`, of type `got`, of trait `tr`'s, is written as
    /// method `want` of trait `of` is declared, up to the names of their
    /// own type parameters and lifetimes: it's a contract on that method,
    /// so it says nothing of its types, effects or bounds that the method
    /// doesn't (lemma L1 of docs/88-iterator-laws.md). `got`'s bounds are
    /// `Self: tr` first, then `Self: of` if it's `conditional`.
    pub(in crate::check) fn same_law_signature(
        &self,
        f: &FnDecl,
        got: &Scheme,
        want: &MethodDef,
        conditional: bool,
        of: &str,
    ) -> Result<(), Error> {
        let Scheme {
            params: got_params,
            lifetimes: _,
            bounds: got_bounds,
            preds: got_preds,
            eqs: got_eqs,
            effect_bounds: got_effect_bounds,
            ty: got_ty,
        } = got;
        let Scheme {
            params: want_params,
            lifetimes: _,
            bounds: want_bounds,
            preds: want_preds,
            eqs: want_eqs,
            effect_bounds: want_effect_bounds,
            ty: want_ty,
        } = &want.scheme;
        let mismatch = |what: String| {
            let e = Error::ty(
                f.name.span,
                format!(
                    "law `{}` isn't written as `{of}` declares `{}`: {what}",
                    f.name.name, want.name
                ),
            );
            match want.span {
                Some(span) => e.with_note(span, "declared here".to_string()),
                None => e,
            }
        };
        let (own, theirs) = (&got_params[1..], &want_params[1..]);
        if own.len() != theirs.len() {
            return Err(mismatch(format!(
                "it has {} but should have {}",
                plural(own.len(), "type parameter"),
                theirs.len()
            )));
        }
        let kind = |params: &crate::types::Params, p: &str| {
            (
                params.is_effect(p),
                params.is_const(p),
                params.is_unsized(p),
            )
        };
        if let Some((p, _)) =
            (own.iter().zip(theirs)).find(|(p, q)| kind(got_params, p) != kind(want_params, q))
        {
            return Err(mismatch(format!(
                "its `{p}` isn't the same kind of parameter as the method's"
            )));
        }
        // The method's, with `Self` the law's and its own type parameters
        // named as the law's are.
        let mut args = vec![Type::Param("Self".into(), false)];
        args.extend(own.iter().map(|p| got_params.arg(p)));
        let s = Subst::new(want_params, &args);
        let wanted = self.adts.normalise(&s.apply(want_ty));
        let (Type::Fn(g), Type::Fn(w)) = (got_ty, &wanted) else {
            unreachable!("methods have function types")
        };
        let mut a = Canon::new(&[]);
        let mut b = Canon::new(&[]);
        let same = g.params.len() == w.params.len()
            && (g.params.iter().zip(&w.params)).all(|(x, y)| a.ty(x) == b.ty(y))
            && a.ty(&g.ret) == b.ty(&w.ret);
        if !same {
            return Err(mismatch(format!(
                "its type should be `{}`",
                Type::Fn(w.clone())
            )));
        }
        let effects = |t: &Type| {
            let mut v: Vec<String> = t.effect_items().iter().map(Type::to_string).collect();
            v.sort();
            v
        };
        if effects(&g.effects) != effects(&w.effects) {
            return Err(mismatch(format!(
                "its effects should be `{}`, as the method's are",
                w.effects
            )));
        }
        // Its bounds, but for `Self`'s, the method's.
        let shown = |c: &mut Canon, bounds: &[Bound], s: Option<&Subst>| -> Vec<String> {
            let ap = |t: &Type| s.map_or(t.clone(), |s| s.apply(t));
            let mut v: Vec<String> = (bounds.iter())
                .map(|b| match b {
                    Bound::Region(x, y) => format!("{}: {}", c.region(x), c.region(y)),
                    Bound::Param(p, y) => format!("{}: {}", ap(p), c.region(y)),
                    Bound::Proj(p, y) => format!("{}: {}", ap(p), c.region(y)),
                })
                .collect();
            v.sort();
            v
        };
        // `Self: tr`, and `Self: of` if it's conditional, are the law's:
        // the method's own `Self: of` is first among its.
        let this = Type::Param("Self".into(), false);
        let tr = &got_preds[0].trait_name;
        let own_preds: Vec<Pred> = (got_preds.iter())
            .filter(|p| {
                !(p.ty == this && (&p.trait_name == tr || conditional && p.trait_name == of))
            })
            .cloned()
            .collect();
        let preds = |ps: &[Pred], s: Option<&Subst>| -> Vec<String> {
            let mut v: Vec<String> = (ps.iter())
                .map(|p| Pred {
                    ty: match s {
                        Some(s) => self.adts.normalise(&s.apply(&p.ty)),
                        None => p.ty.clone(),
                    },
                    trait_name: p.trait_name.clone(),
                })
                .map(|p| p.to_string())
                .collect();
            v.sort();
            v
        };
        let pairs = |v: &[(Type, Type)], s: Option<&Subst>| -> Vec<String> {
            let ap = |t: &Type| s.map_or(t.clone(), |s| self.adts.normalise(&s.apply(t)));
            let mut v: Vec<String> = v
                .iter()
                .map(|(l, r)| format!("{} = {}", ap(l), ap(r)))
                .collect();
            v.sort();
            v
        };
        let same = shown(&mut a, got_bounds, None) == shown(&mut b, want_bounds, Some(&s))
            && preds(&own_preds, None) == preds(&want_preds[1..], Some(&s))
            && pairs(got_eqs, None) == pairs(want_eqs, Some(&s))
            && pairs(got_effect_bounds, None) == pairs(want_effect_bounds, Some(&s));
        if !same {
            return Err(mismatch(
                "its bounds should be the method's: a law says only what it promises".to_string(),
            ));
        }
        Ok(())
    }
}

struct Canon<'a> {
    fixed: &'a [String],
    seen: Vec<Region>,
}

impl<'a> Canon<'a> {
    fn new(fixed: &'a [String]) -> Canon<'a> {
        Canon {
            fixed,
            seen: Vec::new(),
        }
    }

    fn region(&mut self, r: &Region) -> Region {
        match r {
            Region::Named(n) if self.fixed.contains(n) => r.clone(),
            Region::Named(n) if n.starts_with("'^") => r.clone(),
            Region::Named(_) | Region::Result(..) => {
                let i = match self.seen.iter().position(|s| s == r) {
                    Some(i) => i,
                    None => {
                        self.seen.push(r.clone());
                        self.seen.len() - 1
                    }
                };
                Region::Named(format!("'#{i}"))
            }
            r => r.clone(),
        }
    }

    fn ty(&mut self, t: &Type) -> Type {
        t.map_regions(&mut |r| self.region(r))
    }
}

/// What a method's bound says a projection is, as `same_signature`
/// compares it: its two sides with lifetimes canonical (`both`), and as
/// it's written (`text`).
struct Said {
    lhs: String,
    both: String,
    text: String,
}

/// Bound `l = r`, as it's written in a bound: `I: Iterator<Item = u8>`,
/// `I: Iterator<e = {}>`, a closure's `F: FnMut() -> u8 with {}` (the
/// trait `fns` says `F` has, of `Fn`, `FnMut` and `FnOnce`).
fn bound_text<'a>(l: &Type, r: &Type, fns: impl Iterator<Item = (Type, &'a str)>) -> String {
    fn short(tr: &str) -> &str {
        tr.rsplit("::").next().unwrap_or(tr)
    }
    match l {
        Type::Proj(p, _, name) if name == crate::traits::SIG => {
            let tr = (fns.filter(|(t, _)| t == &**p))
                .map(|(_, tr)| short(tr))
                .find(|tr| ["Fn", "FnMut", "FnOnce"].contains(tr))
                .unwrap_or("FnOnce");
            let sig = r.to_string();
            format!("`{p}: {tr}{}`", sig.strip_prefix("fn").unwrap_or(&sig))
        }
        Type::Proj(p, tr, name) => format!("`{p}: {}<{name} = {r}>`", short(tr)),
        _ => format!("`{l} = {r}`"),
    }
}

/// How what an impl's method's bounds say, `got`, differs from what its
/// trait's say, `want`, if it does: what it says that the trait's don't,
/// first, as that's what a call through the trait doesn't show.
fn differs(got: &[Said], want: &[Said]) -> Option<String> {
    let has = |v: &[Said], x: &Said| v.iter().any(|y| y.both == x.both);
    if let Some(x) = got.iter().find(|x| !has(want, x)) {
        return Some(match want.iter().find(|y| y.lhs == x.lhs) {
            Some(y) => format!(
                "its bound says {}, where the trait's says {}",
                x.text, y.text
            ),
            None => format!(
                "its bound says {}, and the trait's doesn't: a call through the trait wouldn't \
                 show it holds",
                x.text
            ),
        });
    }
    let y = want.iter().find(|y| !has(got, y))?;
    Some(format!(
        "its bounds should say {} too, as the trait's do",
        y.text
    ))
}

/// A projection in `t` on a type that isn't a parameter, or a projection
/// on one: one with no impl to work it out by.
fn rigid_on_type(t: &Type) -> Option<Type> {
    match t {
        Type::Proj(s, ..) if !matches!(**s, Type::Param(_, _) | Type::Proj(..)) => Some(t.clone()),
        t => t.parts().find_map(rigid_on_type),
    }
}

/// What decides which package may implement a trait for `t`, by the
/// orphan rule: its head, under any references, which belong to whoever
/// what they point to does, as Rust's `#[fundamental]` ones do (lemma O'
/// of docs/73-for-over-collections.md). So `impl IntoIterator for &'a
/// List<T>` is alloc's to write.
pub(crate) fn head_of(t: &Type) -> &Type {
    match t {
        Type::Ref(_, _, inner) => head_of(inner),
        t => t,
    }
}
