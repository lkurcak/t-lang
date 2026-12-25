//! Type parameters: resolving the names in written types against them, and
//! the rules that keep generic code monomorphisable (see
//! docs/04-generics.md).

use super::scope::source_name;
use crate::ast::*;
use crate::error::{Error, Span};
use crate::types::{FnType, Params, Region, Type};
use std::collections::HashMap;
use std::sync::Arc;

/// "1 type argument", "2 type arguments".
fn type_args(n: usize) -> String {
    format!("{n} type argument{}", if n == 1 { "" } else { "s" })
}

/// `what` takes `arity` type arguments, but `given` were written at `span`.
pub(super) fn arity_error(what: &str, arity: usize, given: usize, span: Span) -> Error {
    let message = match arity {
        0 => format!("{what} takes no type arguments"),
        n => format!(
            "{what} takes {} but {given} {} supplied",
            type_args(n),
            if given == 1 { "was" } else { "were" }
        ),
    };
    Error::ty(span, message)
}

/// What a name in a type refers to, if it isn't a type parameter of what
/// it's written in, or `i64` or `bool`.
pub(crate) enum TypeName {
    /// A struct or enum, by its symbol (see `check/names.rs`), with how
    /// many lifetime arguments it takes, and for each type argument
    /// what it is: a type, maybe unsized, or a length.
    Adt(String, usize, Vec<ArgKind>),
    /// A type parameter of a function that what it's written in is nested
    /// in, which it can't use. With the keyword and name of what it's
    /// written in: `("fn", "helper")`.
    OuterParam(&'static str, String),
    /// An opaque type, `impl Tr`, in a function's return type: by its
    /// symbol, with the function's lifetime and type parameters, which
    /// are its arguments there.
    Opaque(String, Vec<String>, Params),
    /// A type alias, which a use of means what it stands for.
    Alias(Arc<AliasDef>),
    /// A parameter of a type alias, in what it stands for, as resolved for
    /// a use of it: the argument written for it there, resolved.
    Arg(Type),
    /// A const item, by symbol, which can only be a length.
    Const(String),
    /// `Self`, written in a method of an impl: the impl's type.
    This(Type),
}

/// What a type alias stands for, and what of it a use must give.
#[derive(Debug)]
pub(crate) struct AliasDef {
    /// Its name, for messages.
    pub(crate) name: String,
    /// The module it's declared in, where the names in its refinements'
    /// predicates mean what they do, and how far it's seen.
    pub(crate) module: usize,
    pub(crate) vis: Vis,
    pub(crate) lifetimes: Vec<String>,
    /// Its type and const parameters, in order.
    pub(crate) params: Vec<String>,
    /// Where each of `params` is declared.
    pub(crate) param_spans: Vec<Span>,
    /// For each of `params`, what its argument is.
    pub(crate) kinds: Vec<ArgKind>,
    /// What it stands for, as written. Its names are looked up by their
    /// nodes, so they mean what they do where the alias is declared.
    pub(crate) body: TypeExpr,
    /// Is there a refinement in it where one can be (`At::refined`), or
    /// in an alias it names there? Then it's a *refinement alias*, and a
    /// use of it can only be where a refinement can be.
    pub(crate) refined: bool,
    /// For each of `params`, is it a type parameter that's only where a
    /// refinement can be in what it stands for? Then its argument can
    /// have one, which goes where it is.
    pub(crate) refinable: Vec<bool>,
}

impl AliasDef {
    pub(crate) fn new(d: &AliasDecl) -> AliasDef {
        AliasDef {
            name: d.name.name.clone(),
            module: d.module,
            vis: d.vis,
            lifetimes: d
                .generics
                .lifetimes
                .iter()
                .map(|l| l.name.clone())
                .collect(),
            params: d.generics.types.iter().map(|p| p.name.clone()).collect(),
            param_spans: d.generics.types.iter().map(|p| p.span).collect(),
            kinds: d.generics.arg_kinds(),
            body: d.ty.clone(),
            refined: false,
            refinable: Vec::new(),
        }
    }

    /// Its parameters, as in scope in what it stands for.
    pub(crate) fn params(&self) -> Params {
        let of = |kind: ArgKind| {
            (self.params.iter().zip(&self.kinds))
                .filter(|(_, k)| **k == kind)
                .map(|(p, _)| p.clone())
                .collect()
        };
        (Params::new(self.params.clone(), Vec::new()).with_consts(of(ArgKind::Length)))
            .with_unsized(of(ArgKind::Unsized))
    }

    /// What a use of it with `regions` and `args` means: what it stands
    /// for, with each parameter replaced by its argument. That's resolved
    /// as if written at the use, but with its names meaning what they do
    /// at the alias (lemma A1 of docs/25-type-aliases.md).
    fn expand(
        &self,
        regions: &[Region],
        args: &[Type],
        names: &dyn Fn(&str, &TypeExpr) -> Option<TypeName>,
        proj: &ProjNames,
        refined: bool,
    ) -> Result<Type, Error> {
        let names = |n: &str, t: &TypeExpr| match &t.kind {
            TypeExprKind::Named(_, a) if a.is_empty() => {
                match self.params.iter().position(|p| p == n) {
                    Some(i) => Some(TypeName::Arg(args[i].clone())),
                    None => names(n, t),
                }
            }
            _ => names(n, t),
        };
        // Which trait a projection without one is of depends on the bounds
        // where it's written, so it isn't one thing at every use.
        let proj = |s: Type, tr: Option<&Ident>, name: &Ident, t: &TypeExpr, k: Kind| match tr {
            Some(_) => proj(s, tr, name, t, k),
            None => Err(bare_projection(t.span)),
        };
        let mut lts = Lifetimes::Alias {
            name: &self.name,
            declared: &self.lifetimes,
            args: Some(regions),
        };
        let at = At {
            unsized_ok: false,
            refined,
        };
        resolve_in(
            &self.body,
            &names,
            &proj,
            &Params::new(Vec::new(), Vec::new()),
            &mut lts,
            None,
            at,
        )
    }
}

/// That a projection in what a type alias stands for, at `span`, doesn't
/// name its trait.
pub(crate) fn bare_projection(span: Span) -> Error {
    Error::ty(
        span,
        "in a type alias, a projection names its trait, as in `<I as Trait>::Item`",
    )
}

/// What the lifetimes written in a type mean, which depends on where it's
/// written.
pub(crate) enum Lifetimes<'a> {
    /// In a function's parameters, where `declared` are its lifetime
    /// parameters. Each lifetime left out gets a parameter of its own,
    /// named `'_0`, `'_1` and so on, added to `elided`. That's *lifetime
    /// elision*.
    Params {
        declared: &'a [String],
        elided: Vec<String>,
    },
    /// In a function's return type. A lifetime left out is `input`'s, if
    /// it's there: the one lifetime the parameters have.
    Return {
        declared: &'a [String],
        input: Result<Region, usize>,
    },
    /// In a function's body: one left out is for the borrow checker to work
    /// out.
    Body { declared: &'a [String] },
    /// In a closure's parameters, as for a function type's: each lifetime
    /// left out is one the closure is generic over, named `'^0`, `'^1` and
    /// so on, added to `bound`, which each call picks.
    ClosureParams {
        declared: &'a [String],
        bound: Vec<String>,
    },
    /// In the fields of a struct or enum, where none can be left out.
    Fields { declared: &'a [String] },
    /// In what an impl says an associated type is, or an equality bound
    /// does, where none can be left out either.
    Assoc { declared: &'a [String] },
    /// In what type alias `name` stands for, where none can be left out.
    /// Resolved for a use, `args` are the regions its lifetimes are there.
    Alias {
        name: &'a str,
        declared: &'a [String],
        args: Option<&'a [Region]>,
    },
    /// Anywhere, as written: in what monomorphisation made, and where types
    /// are only being shown.
    Any,
}

impl Lifetimes<'_> {
    /// The region lifetime `l` names, or the one it stands for if it's left
    /// out (`None`), in a type written at `span`.
    pub(crate) fn region(&mut self, l: Option<&str>, span: Span) -> Result<Region, Error> {
        let declared = match self {
            Lifetimes::Params { declared, .. }
            | Lifetimes::Return { declared, .. }
            | Lifetimes::Body { declared }
            | Lifetimes::ClosureParams { declared, .. }
            | Lifetimes::Fields { declared }
            | Lifetimes::Assoc { declared }
            | Lifetimes::Alias { declared, .. } => *declared,
            Lifetimes::Any => &[],
        };
        match l {
            Some("'static") => return Ok(Region::Static),
            Some(name) if name != "'_" => {
                let i = declared.iter().position(|d| d == name);
                match (&*self, i) {
                    (Lifetimes::Alias { args: Some(r), .. }, Some(i)) => return Ok(r[i].clone()),
                    (Lifetimes::Any, _) | (_, Some(_)) => {
                        return Ok(Region::Named(name.to_string()));
                    }
                    _ => {}
                }
                let example = match self {
                    Lifetimes::Alias { name: alias, .. } => format!("type {alias}<{name}>"),
                    _ => format!("fn f<{name}>"),
                };
                return Err(Error::ty(
                    span,
                    format!("use of undeclared lifetime `{name}`; declare it, as in `{example}`"),
                ));
            }
            _ => {}
        }
        match self {
            Lifetimes::Params { elided, .. } => {
                let name = format!("'_{}", elided.len());
                elided.push(name.clone());
                Ok(Region::Named(name))
            }
            Lifetimes::Return { input: Ok(r), .. } => Ok(r.clone()),
            Lifetimes::Return { input: Err(0), .. } => Err(Error::ty(
                span,
                "missing lifetime: this returns a reference, but there's nothing it could \
                 borrow from, as no parameter holds one",
            )),
            Lifetimes::Return { input: Err(n), .. } => Err(Error::ty(
                span,
                format!(
                    "missing lifetime: this returns a reference, but the parameters have {n} \
                     lifetimes, so it's not clear which it borrows from; name the one it \
                     does, as in `fn f<'a>(x: &'a i64, y: &i64) -> &'a i64`"
                ),
            )),
            Lifetimes::ClosureParams { bound, .. } => {
                let name = format!("'^{}", bound.len());
                bound.push(name.clone());
                Ok(Region::Named(name))
            }
            Lifetimes::Body { .. } | Lifetimes::Any => Ok(Region::Erased),
            Lifetimes::Fields { .. } => Err(Error::ty(
                span,
                "missing lifetime: a reference in a struct or enum needs one, as in \
                 `struct S<'a> { r: &'a i64 }`",
            )),
            Lifetimes::Assoc { .. } => Err(Error::ty(
                span,
                "missing lifetime: a reference here needs one, a lifetime of the type the impl \
                 is for, as in `impl<'a> Tr for &'a i64 { type Out = &'a i64; }`, or \
                 `'static`",
            )),
            Lifetimes::Alias { .. } => Err(Error::ty(
                span,
                "a type alias names each lifetime in what it stands for, as in \
                 `type R<'a> = &'a i64`",
            )),
        }
    }
}

/// What a projection `<T as Tr>::Item` or `T::Item`, written as the type
/// given last, is, given what's before the `as` (`T`), the trait if it's
/// written, and the associated type's name.
pub(crate) type ProjNames<'a> =
    dyn Fn(Type, Option<&Ident>, &Ident, &TypeExpr, Kind) -> Result<Type, Error> + 'a;

/// What a name written must be: a type, or effects (`with e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Type,
    Effects,
}

/// That slice `t` is written somewhere other than right after `&` or
/// `&mut`, where it would be a value of its own.
pub(crate) fn unsized_slice(span: Span, t: impl std::fmt::Display) -> Error {
    match t.to_string().as_str() {
        "str" => Error::ty(
            span,
            "`str` can only be behind a shared reference, as in `&str`",
        ),
        t if t.starts_with('[') => Error::ty(
            span,
            format!("a slice `{t}` can only be behind a reference, as in `&{t}`"),
        ),
        // An `unsized` parameter.
        t => Error::ty(
            span,
            format!("`{t}` is `unsized`, so it can only be behind a reference, as in `&{t}`"),
        ),
    }
}

/// Is `t` the built-in `str`, written as `name`, which `names` says no
/// declared type is?
fn is_str(t: &TypeExpr, names: &dyn Fn(&str, &TypeExpr) -> Option<TypeName>) -> bool {
    matches!(&t.kind, TypeExprKind::Named(n, args) if n == "str" && args.is_empty())
        && names("str", t).is_none()
}

/// Turns a type as written (`TypeExpr`) into a type as understood (`Type`).
/// `names` says what the name of a type written refers to, and `params` are the type
/// parameters in scope, for names it says nothing about. `proj` says what a
/// projection is. `lifetimes` says what lifetimes mean.
pub(crate) fn resolve(
    t: &TypeExpr,
    names: &dyn Fn(&str, &TypeExpr) -> Option<TypeName>,
    proj: &ProjNames,
    params: &Params,
    lifetimes: &mut Lifetimes,
) -> Result<Type, Error> {
    resolve_in(t, names, proj, params, lifetimes, None, At::PLAIN)
}

/// As `resolve`, but of a type where a refinement can be: a function's
/// parameter's or result's, a `let`'s or a field's. It's the type without
/// its refinements, which `check/refine.rs` reads (`At::refined`).
pub(crate) fn resolve_refined(
    t: &TypeExpr,
    names: &dyn Fn(&str, &TypeExpr) -> Option<TypeName>,
    proj: &ProjNames,
    params: &Params,
    lifetimes: &mut Lifetimes,
) -> Result<Type, Error> {
    let at = At {
        unsized_ok: false,
        refined: true,
    };
    resolve_in(t, names, proj, params, lifetimes, None, at)
}

/// What a refinement can only be in.
const REFINABLE_IN: &str = "the type of a function's parameter or result, a `let` or a field";

impl At {
    /// Where values are: a type with a size, no refinement.
    const PLAIN: At = At {
        unsized_ok: false,
        refined: false,
    };
    /// Where any type may be, but no refinement.
    const ANY: At = At {
        unsized_ok: true,
        refined: false,
    };
}

/// As `resolve`, but where any type may be, sized or not: the subject of a
/// bound, as in `where D: Display` for an `unsized D`.
pub(crate) fn resolve_unsized(
    t: &TypeExpr,
    names: &dyn Fn(&str, &TypeExpr) -> Option<TypeName>,
    proj: &ProjNames,
    params: &Params,
    lifetimes: &mut Lifetimes,
) -> Result<Type, Error> {
    resolve_in(t, names, proj, params, lifetimes, None, At::ANY)
}

/// The lifetimes a function type being resolved is generic over: those
/// left out in its parameters. In its result, one left out is the one
/// lifetime its parameters have, if they have exactly one.
struct Binder {
    bound: Vec<String>,
    /// Once its parameters are resolved, their lifetime, or how many they
    /// have if it isn't one.
    ret: Option<Result<Region, usize>>,
}

/// The region lifetime `l` names, written at `span` in a type, or the one
/// it stands for if it's left out, inside the function type `binder` is
/// for, if it's in one.
fn region(
    l: Option<&str>,
    span: Span,
    lifetimes: &mut Lifetimes,
    binder: Option<&mut Binder>,
) -> Result<Region, Error> {
    match (l, binder) {
        (Some(name), _) if name != "'_" => lifetimes.region(Some(name), span),
        (_, Some(b)) => match &b.ret {
            None => {
                let name = format!("'^{}", b.bound.len());
                b.bound.push(name.clone());
                Ok(Region::Named(name))
            }
            Some(Ok(r)) => Ok(r.clone()),
            Some(Err(n)) => Err(Error::ty(
                span,
                format!(
                    "missing lifetime: this function type returns a reference, but its \
                     parameters have {n} lifetimes, so it's not clear which it borrows from"
                ),
            )),
        },
        (_, None) => lifetimes.region(l, span),
    }
}

/// Where a type being resolved is: whether any type may be there, sized or
/// not (`unsized_ok`), and whether a refinement may be (`refined`), which
/// resolving leaves out, as what it refines is the type.
#[derive(Clone, Copy)]
struct At {
    unsized_ok: bool,
    refined: bool,
}

/// Resolves `t` (see `resolve`). `at.unsized_ok` says whether it's where
/// any type may be, sized or not: right behind a reference, as the argument
/// for an `unsized` parameter, or as what a projection is of. Anywhere else
/// a type is that of values, so it has a size: not `str`, a slice or an
/// `unsized` parameter (the kinding rule, lemma U1 of
/// docs/57-unsized-parameters.md).
///
/// `at.refined` says whether a refinement can be there: in the type of a
/// function's parameter or result, a `let` or a field, at the top or in
/// the types in it a refinement can be (`TypeExpr::refinable`), what
/// `check/refine.rs` reads them from. Through an alias, too: in what it
/// stands for, and in an argument for a parameter that's only where one
/// can be in that (`AliasDef::refinable`).
fn resolve_in(
    t: &TypeExpr,
    names: &dyn Fn(&str, &TypeExpr) -> Option<TypeName>,
    proj: &ProjNames,
    params: &Params,
    lifetimes: &mut Lifetimes,
    mut binder: Option<&mut Binder>,
    at: At,
) -> Result<Type, Error> {
    let unsized_ok = at.unsized_ok;
    let go = |t: &TypeExpr, lifetimes: &mut Lifetimes, binder: Option<&mut Binder>| {
        resolve_in(t, names, proj, params, lifetimes, binder, At::PLAIN)
    };
    // Where any type may be.
    let go_any = |t: &TypeExpr, lifetimes: &mut Lifetimes, binder: Option<&mut Binder>| {
        resolve_in(t, names, proj, params, lifetimes, binder, At::ANY)
    };
    // A type in it a refinement can be, if it can be here.
    let part = |t: &TypeExpr, lifetimes: &mut Lifetimes, binder: Option<&mut Binder>, any| {
        let at = At {
            unsized_ok: any,
            refined: at.refined,
        };
        resolve_in(t, names, proj, params, lifetimes, binder, at)
    };
    if unsized_ok {
        match &t.kind {
            TypeExprKind::Slice(elem) => {
                return Ok(Type::Slice(Box::new(part(elem, lifetimes, binder, false)?)));
            }
            _ if is_str(t, names) => return Ok(Type::Str),
            _ => {}
        }
    }
    // A length: in what an alias stands for, maybe one of its arguments.
    let arg = |t: &TypeExpr| match &t.kind {
        TypeExprKind::Named(n, a) if a.is_empty() => match names(n, t) {
            Some(TypeName::Arg(ty)) => Some(ty),
            Some(TypeName::Const(symbol)) => Some(Type::Const(symbol)),
            _ => None,
        },
        _ => None,
    };
    let len = |t: &TypeExpr| match arg(t) {
        Some(ty) => Ok(ty),
        None => len(t, params),
    };
    match &t.kind {
        TypeExprKind::Proj(inner, tr, name) => {
            let inner = go_any(inner, lifetimes, binder).map_err(|mut e| {
                if let TypeExprKind::Named(start, _) = &inner.kind
                    && e.message == format!("unknown type `{start}`")
                {
                    e.message = super::meant::unknown_start(start);
                }
                e
            })?;
            proj(inner, tr.as_ref(), name, t, Kind::Type)
        }
        // Where a refinement can be, it's of the type it refines (see
        // `check/refine.rs`).
        TypeExprKind::Refined(_, base, _) if at.refined => {
            resolve_in(base, names, proj, params, lifetimes, binder, at)
        }
        TypeExprKind::Refined(..) => Err(Error::ty(
            t.span,
            format!("a refinement can only be in {REFINABLE_IN}"),
        )),
        TypeExprKind::Named(name, _) if name == "_" => Err(Error::ty(
            t.span,
            "`_` can only stand for a type in type arguments, like `id::<_>`",
        )),
        TypeExprKind::Lifetime(name) => Err(Error::ty(
            t.span,
            format!("expected a type, found lifetime `{name}`"),
        )),
        TypeExprKind::Ref(l, mutable, inner) => {
            let span = Span::new(t.span.start, t.span.start + 1);
            let l = l.as_ref().map(|l| l.name.as_str());
            let region = region(l, span, lifetimes, binder.as_deref_mut())?;
            // Where a slice or an `unsized` parameter can be, and, if it's
            // shared, a `str`.
            let inner = match &inner.kind {
                _ if is_str(inner, names) && *mutable => part(inner, lifetimes, binder, false)?,
                _ => part(inner, lifetimes, binder, true)?,
            };
            Ok(Type::Ref(region, *mutable, Box::new(inner)))
        }
        TypeExprKind::Slice(_) => Err(unsized_slice(t.span, t)),
        TypeExprKind::Array(elem, n) => {
            // Of a size, as `go` resolves where values are.
            let elem = part(elem, lifetimes, binder, false)?;
            Ok(Type::Array(Box::new(elem), Box::new(len(n)?)))
        }
        // Each of a size too (lemma T2 of docs/58-tuples.md).
        TypeExprKind::Tuple(ts) => {
            let mut out = Vec::new();
            for e in ts {
                out.push(part(e, lifetimes, binder.as_deref_mut(), false)?);
            }
            Ok(Type::Tuple(out))
        }
        TypeExprKind::Nat(n) => Err(Error::ty(t.span, format!("`{n}` is a length, not a type"))),
        TypeExprKind::Named(name, args) => {
            // Lifetime arguments come first.
            let lts = args
                .iter()
                .take_while(|a| matches!(a.kind, TypeExprKind::Lifetime(_)))
                .count();
            let (lt_args, args) = args.split_at(lts);
            if let Some(l) = args
                .iter()
                .find(|a| matches!(a.kind, TypeExprKind::Lifetime(_)))
            {
                return Err(Error::ty(
                    l.span,
                    "lifetime arguments must come before type arguments",
                ));
            }
            let mut alias = None;
            let (ty, lt_arity, kinds) = match names(name, t) {
                // An alias's argument, in what it stands for: where any
                // type may be, or else one with a size.
                Some(TypeName::Arg(ty)) if !unsized_ok && ty.is_unsized() => {
                    return Err(unsized_slice(t.span, ty));
                }
                Some(TypeName::Arg(ty)) => return Ok(ty),
                Some(TypeName::This(_)) if !args.is_empty() => {
                    return Err(arity_error("`Self`", 0, args.len(), t.span));
                }
                Some(TypeName::This(ty)) if !unsized_ok && ty.is_unsized() => {
                    return Err(unsized_slice(t.span, ty));
                }
                Some(TypeName::This(ty)) => return Ok(ty),
                Some(TypeName::Const(_)) => {
                    return Err(Error::ty(
                        t.span,
                        format!("`{name}` is a const: it can be a length, not a type"),
                    ));
                }
                Some(TypeName::Alias(def)) => {
                    let arity = (def.lifetimes.len(), def.kinds.clone());
                    alias = Some(def);
                    (Type::Unit, arity.0, arity.1)
                }
                // The alloc library's `Box`, which the checker knows.
                Some(TypeName::Adt(symbol, ..)) if symbol == super::BOX => {
                    (Type::Box(Box::new(Type::Unit)), 0, vec![ArgKind::Sized])
                }
                Some(TypeName::Adt(symbol, l, n)) => {
                    (Type::Adt(symbol, Vec::new(), Vec::new()), l, n)
                }
                Some(TypeName::OuterParam(keyword, item)) => {
                    let nested = if keyword == "fn" { "nested" } else { "local" };
                    return Err(Error::ty(
                        t.span,
                        format!(
                            "can't use type parameter `{name}` of the enclosing function in a \
                             {nested} `{keyword}`; declare it on this one too, as in \
                             `{keyword} {item}<{name}>`"
                        ),
                    ));
                }
                Some(TypeName::Opaque(..)) => unreachable!("an opaque type is written `impl`"),
                None if params.is_effect(name) => {
                    return Err(Error::ty(
                        t.span,
                        format!("`{name}` is an effect parameter, not a type"),
                    ));
                }
                None if params.is_const(name) => {
                    return Err(Error::ty(
                        t.span,
                        format!("`{name}` is a const parameter, not a type"),
                    ));
                }
                None if params.is_unsized(name) && !unsized_ok => {
                    return Err(unsized_slice(t.span, name));
                }
                None if params.contains(name) => (params.ty(name), 0, Vec::new()),
                None if let Some(t) = crate::types::IntTy::named(name) => {
                    (Type::Int(t), 0, Vec::new())
                }
                None if let Some(t) = crate::types::FloatTy::named(name) => {
                    (Type::Float(t), 0, Vec::new())
                }
                None if name == "bool" => (Type::Bool, 0, Vec::new()),
                None if name == "char" => (Type::Char, 0, Vec::new()),
                None if name == "str" => return Err(unsized_slice(t.span, "str")),
                // Not in a function nested in a method either, which is a
                // function of its own.
                None if name == "Self" => {
                    return Err(Error::ty(
                        t.span,
                        "`Self` is a type only in a trait or an impl, and in their methods: \
                         here, write the type",
                    ));
                }
                None => return Err(Error::ty(t.span, format!("unknown type `{name}`"))),
            };
            let arity = kinds.len();
            if args.len() != arity {
                let what = match ty {
                    Type::Param(_, _) => format!("type parameter `{name}`"),
                    _ => format!("`{name}`"),
                };
                return Err(arity_error(&what, arity, args.len(), t.span));
            }
            // Left out, they're all elided, as in `fn f(h: Holder) -> i64`.
            let regions = match lt_args.len() {
                0 => (0..lt_arity)
                    .map(|_| region(None, t.span, lifetimes, binder.as_deref_mut()))
                    .collect::<Result<Vec<_>, _>>()?,
                n if n == lt_arity => lt_args
                    .iter()
                    .map(|a| match &a.kind {
                        TypeExprKind::Lifetime(l) => {
                            region(Some(l), a.span, lifetimes, binder.as_deref_mut())
                        }
                        _ => unreachable!("only lifetimes"),
                    })
                    .collect::<Result<Vec<_>, _>>()?,
                n => {
                    let message = match lt_arity {
                        0 => format!("`{name}` takes no lifetime arguments"),
                        1 => format!("`{name}` takes 1 lifetime argument but {n} were supplied"),
                        l => format!("`{name}` takes {l} lifetime arguments but {n} were supplied"),
                    };
                    return Err(Error::ty(t.span, message));
                }
            };
            // A refinement can't be what an alias stands for, or in it,
            // where it can't be written.
            if let Some(def) = &alias
                && !at.refined
                && def.refined
            {
                return Err(Error::ty(
                    t.span,
                    format!(
                        "`{name}` stands for a refinement, which can only be in {REFINABLE_IN}"
                    ),
                ));
            }
            let mut resolved = Vec::new();
            for (k, (a, &kind)) in args.iter().zip(&kinds).enumerate() {
                // An argument can have one if its parameter is only where
                // one can be in what the alias stands for.
                let refined = match &alias {
                    Some(def) => def.refinable.get(k).copied().unwrap_or(false),
                    None => true,
                };
                let lengthy = |a: &TypeExpr| match &a.kind {
                    TypeExprKind::Nat(_) => true,
                    TypeExprKind::Named(n, args) => {
                        args.is_empty() && (params.is_const(n) || arg(a).is_some())
                    }
                    _ => false,
                };
                resolved.push(match kind {
                    ArgKind::Length
                        if !lengthy(a)
                            && !matches!(&a.kind, TypeExprKind::Named(n, _) if n.starts_with('?')) =>
                    {
                        return Err(length_arg(name, a.span));
                    }
                    ArgKind::Length => len(a)?,
                    _ if matches!(a.kind, TypeExprKind::Nat(_)) => {
                        return Err(type_arg_not_length(name, a.span));
                    }
                    ArgKind::Unsized if refined => part(a, lifetimes, binder.as_deref_mut(), true)?,
                    ArgKind::Unsized => go_any(a, lifetimes, binder.as_deref_mut())?,
                    ArgKind::Sized if refined => part(a, lifetimes, binder.as_deref_mut(), false)?,
                    ArgKind::Sized => go(a, lifetimes, binder.as_deref_mut())?,
                });
            }
            let args = resolved;
            if let Some(def) = alias {
                return def.expand(&regions, &args, names, proj, at.refined);
            }
            Ok(match ty {
                Type::Adt(symbol, ..) => Type::Adt(symbol, regions, args),
                Type::Box(_) => Type::Box(Box::new(args.into_iter().next().expect("one"))),
                ty => ty,
            })
        }
        TypeExprKind::Unit => Ok(Type::Unit),
        TypeExprKind::Never => Ok(Type::Never),
        // Where it can be, its symbol is known by its node.
        TypeExprKind::Impl(_) => match names("impl", t) {
            Some(TypeName::Opaque(symbol, lifetimes, params)) => Ok(Type::Opaque(
                symbol,
                lifetimes.into_iter().map(Region::Named).collect(),
                params.iter().map(|p| params.ty(p)).collect(),
            )),
            _ => Err(Error::ty(
                t.span,
                "`impl` types can only be written in a function's return type",
            )),
        },
        // A function type of its own, generic over what it leaves out.
        TypeExprKind::Fn(params_, ret, effects) => {
            let mut b = Binder {
                bound: Vec::new(),
                ret: None,
            };
            let params_ = params_
                .iter()
                .map(|p| go(p, lifetimes, Some(&mut b)))
                .collect::<Result<Vec<_>, _>>()?;
            let mut inputs: Vec<&Region> = Vec::new();
            for r in params_.iter().flat_map(Type::regions) {
                if !inputs.contains(&r) {
                    inputs.push(r);
                }
            }
            b.ret = Some(match inputs[..] {
                [r] => Ok(r.clone()),
                _ => Err(inputs.len()),
            });
            let ret = go(ret, lifetimes, Some(&mut b))?;
            let effects = match effects {
                Some(e) => resolve_effects(e, names, proj, params, lifetimes)?,
                None => Type::no_effects(),
            };
            Ok(Type::Fn(FnType {
                params: params_,
                ret: Box::new(ret),
                bound: b.bound,
                effects: Box::new(effects),
            }))
        }
    }
}

/// Turns effects as written (`with {alloc, e}`) into the set they are, as
/// `resolve` does a type: `params` are the type and effect parameters in
/// scope.
pub(crate) fn resolve_effects(
    e: &EffectSet,
    names: &dyn Fn(&str, &TypeExpr) -> Option<TypeName>,
    proj: &ProjNames,
    params: &Params,
    lifetimes: &mut Lifetimes,
) -> Result<Type, Error> {
    let mut items = Vec::new();
    for item in &e.items {
        items.push(match &item.kind {
            EffectKind::Named(n) => match n.name.as_str() {
                "panic" => Type::Panic,
                "alloc" => Type::Alloc,
                "unsafe" => Type::Unsafe,
                "global" => Type::Global,
                name if params.is_effect(name) => params.ty(name),
                name if params.contains(&name.to_string()) => {
                    return Err(Error::ty(
                        n.span,
                        format!(
                            "`{name}` is a type parameter, not an effect; declare it as \
                             `effect {name}`"
                        ),
                    ));
                }
                name => {
                    return Err(Error::ty(n.span, format!("there's no effect `{name}`")));
                }
            },
            // As the projection it is, which is how `proj` knows it.
            EffectKind::Proj(base, tr, name) => {
                let written = TypeExpr {
                    kind: TypeExprKind::Proj(base.clone(), tr.clone(), name.clone()),
                    span: item.span,
                    id: item.id,
                };
                let base = resolve_in(base, names, proj, params, lifetimes, None, At::ANY)?;
                proj(base, tr.as_ref(), name, &written, Kind::Effects)?
            }
        });
    }
    Ok(Type::effects(items))
}

/// That the argument at `span` for a const parameter of `name` isn't a
/// length.
pub(super) fn length_arg(name: &str, span: Span) -> Error {
    Error::ty(
        span,
        format!("this argument of `{name}` is a length, not a type"),
    )
}

/// That the argument at `span` for a type parameter of `name` is a length.
pub(super) fn type_arg_not_length(name: &str, span: Span) -> Error {
    Error::ty(
        span,
        format!("this argument of `{name}` is a type, not a length"),
    )
}

/// A length as written: in an array type, `[T; N]`, or as the type
/// argument for a const parameter. An integer literal, or the name of a
/// const parameter in `params`, or `_` for one to infer, which
/// `name_holes` has named.
fn len(t: &TypeExpr, params: &Params) -> Result<Type, Error> {
    match &t.kind {
        TypeExprKind::Nat(n) => written_length(*n, t.span),
        TypeExprKind::Named(name, args) if args.is_empty() && params.is_const(name) => {
            Ok(params.ty(name))
        }
        TypeExprKind::Named(name, args) if args.is_empty() && name.starts_with('?') => {
            Ok(Type::Param(name.clone(), false))
        }
        TypeExprKind::Named(name, args) if args.is_empty() && params.is_type(name) => {
            Err(Error::ty(
                t.span,
                format!(
                    "`{name}` is a type parameter, not a const; declare it as `const {name}: \
                     usize`"
                ),
            ))
        }
        _ => Err(Error::ty(
            t.span,
            "an array's length must be an integer literal, a const parameter or a const",
        )),
    }
}

/// Length `n`, written at `span`: a `usize`, which as any written in the
/// program must fit in one on every machine, so in 32 bits (lemma A7 of
/// docs/22-arrays.md).
pub(super) fn written_length(n: u64, span: Span) -> Result<Type, Error> {
    match u32::try_from(n) {
        Ok(_) => Ok(Type::Nat(n)),
        Err(_) => Err(Error::ty(
            span,
            super::ints::may_not_fit(n, crate::types::IntTy::Usize),
        )),
    }
}

/// `t`, with each `_` in it renamed to a type parameter no program can
/// name (`?0`, `?1`, ..), which are added to `holes` with where they were.
pub(super) fn name_holes(t: &TypeExpr, holes: &mut Vec<(String, Span)>) -> TypeExpr {
    let kind = match &t.kind {
        TypeExprKind::Named(name, args) if name == "_" && args.is_empty() => {
            let name = format!("?{}", holes.len());
            holes.push((name.clone(), t.span));
            TypeExprKind::Named(name, Vec::new())
        }
        TypeExprKind::Named(name, args) => TypeExprKind::Named(
            name.clone(),
            args.iter().map(|a| name_holes(a, holes)).collect(),
        ),
        TypeExprKind::Unit | TypeExprKind::Never | TypeExprKind::Lifetime(_) => t.kind.clone(),
        TypeExprKind::Tuple(ts) => {
            TypeExprKind::Tuple(ts.iter().map(|t| name_holes(t, holes)).collect())
        }
        TypeExprKind::Fn(params, ret, effects) => TypeExprKind::Fn(
            params.iter().map(|p| name_holes(p, holes)).collect(),
            Box::new(name_holes(ret, holes)),
            effects.clone(),
        ),
        TypeExprKind::Ref(l, m, inner) => {
            TypeExprKind::Ref(l.clone(), *m, Box::new(name_holes(inner, holes)))
        }
        TypeExprKind::Slice(inner) => TypeExprKind::Slice(Box::new(name_holes(inner, holes))),
        TypeExprKind::Array(inner, n) => TypeExprKind::Array(
            Box::new(name_holes(inner, holes)),
            Box::new(name_holes(n, holes)),
        ),
        TypeExprKind::Nat(_) => t.kind.clone(),
        TypeExprKind::Proj(inner, tr, name) => {
            TypeExprKind::Proj(Box::new(name_holes(inner, holes)), tr.clone(), name.clone())
        }
        // Rejected wherever there can be holes.
        TypeExprKind::Impl(_) | TypeExprKind::Refined(..) => t.kind.clone(),
    };
    TypeExpr {
        kind,
        span: t.span,
        id: t.id,
    }
}

/// Checks the type and effect parameters declared by a function, impl,
/// struct or enum, and returns them.
pub(super) fn declare(g: &Generics) -> Result<Params, Error> {
    let mut names: Vec<String> = Vec::new();
    for p in &g.types {
        if g.is_effect(p) && ["panic", "alloc"].contains(&p.name.as_str()) {
            return Err(Error::ty(
                p.span,
                format!(
                    "`{}` is a built-in effect, so it can't be an effect parameter's name",
                    p.name
                ),
            ));
        }
        if p.name == "_" {
            return Err(Error::ty(
                p.span,
                "a type parameter needs a name; `_` means \"infer this\" in type arguments",
            ));
        }
        if crate::types::is_builtin_type(&p.name) {
            return Err(Error::ty(
                p.span,
                format!("`{}` is a built-in type", p.name),
            ));
        }
        if p.name == "Self" {
            return Err(Error::ty(
                p.span,
                "`Self` means the type of the impl or trait it's in, so it can't be a type \
                 parameter's name",
            ));
        }
        if names.contains(&p.name) {
            return Err(Error::ty(
                p.span,
                format!("type parameter `{}` is declared twice", p.name),
            ));
        }
        names.push(p.name.clone());
    }
    for (id, ty) in &g.consts {
        let p = g
            .types
            .iter()
            .find(|p| p.id == *id)
            .expect("one of the parameters");
        if !matches!(&ty.kind, TypeExprKind::Named(n, a) if n == "usize" && a.is_empty()) {
            return Err(Error::ty(ty.span, "a const parameter must be a `usize`"));
        }
        if p.name == "_" {
            return Err(Error::ty(p.span, "a const parameter needs a name"));
        }
    }
    Ok(
        (Params::new(names, g.effect_names()).with_consts(g.const_names()))
            .with_unsized(g.unsized_names()),
    )
}

/// Checks the lifetime parameters declared by a function, struct or enum,
/// and returns their names.
pub(super) fn declare_lifetimes(params: &[Ident]) -> Result<Vec<String>, Error> {
    let mut names: Vec<String> = Vec::new();
    for p in params {
        if p.name == "'static" || p.name == "'_" {
            return Err(Error::ty(
                p.span,
                format!("`{}` is a reserved lifetime name", p.name),
            ));
        }
        if names.contains(&p.name) {
            return Err(Error::ty(
                p.span,
                format!("lifetime `{}` is declared twice", p.name),
            ));
        }
        names.push(p.name.clone());
    }
    Ok(names)
}

/// The lifetime bounds in `g`, whose lifetime parameters are `lifetimes`
/// and type parameters `params`.
pub(super) fn bounds(
    g: &Generics,
    lifetimes: &[String],
    params: &Params,
) -> Result<Vec<crate::types::Bound>, Error> {
    use crate::types::Bound;
    let mut l = Lifetimes::Body {
        declared: lifetimes,
    };
    let mut out = Vec::new();
    for (subject, after) in &g.bounds {
        // The traits are for `Checker::preds`.
        for b in after
            .iter()
            .map(|b| &b.name)
            .filter(|b| b.name.starts_with('\''))
        {
            let r = l.region(Some(&b.name), b.span)?;
            if subject.name.starts_with('\'') {
                let s = l.region(Some(&subject.name), subject.span)?;
                out.push(Bound::Region(s, r));
            } else if params.contains(&subject.name) {
                out.push(Bound::Param(params.ty(&subject.name), r));
            }
        }
    }
    Ok(out)
}

/// How deep type parameter `p` is in `t`, at its deepest, if it's there:
/// 0 for `p` itself, 1 in `Option<p>`. `UNBOUNDED` if it's in a projection:
/// `T::Out` can be a bigger type than `T` by any amount (`W<W<T>>`, say),
/// which only the impls say, and what a copy of a generic function needs
/// mustn't depend on which impls there are.
fn depth_of(t: &Type, p: &str) -> Option<i64> {
    match t {
        Type::Param(q, _) if q == p => Some(0),
        Type::Proj(s, ..) => depth_of(s, p).map(|_| UNBOUNDED),
        // A set of effects is flat: one in another is its effects
        // (`Type::effects`), so `{e}` for `e` is no deeper, and a set's
        // atoms are only so many. Passing an effect parameter on, as an
        // argument for one, is always `{e}` (`Params::arg`).
        Type::Effects(items) => items.iter().filter_map(|t| depth_of(t, p)).max(),
        t => t
            .parts()
            .filter_map(|t| depth_of(t, p))
            .max()
            .map(|d| if d == UNBOUNDED { d } else { d + 1 }),
    }
}

/// The weight of an edge that can make types deeper by any amount; see
/// `polymorphic_recursion`.
const UNBOUNDED: i64 = i64::MAX / 4;

/// One generic thing using another: function `from` calls or names
/// function `to`, or struct or enum `from` has a field that mentions `to`,
/// with type arguments `args`, which may mention `from`'s own parameters.
/// Functions are named by their symbols.
pub(super) struct Use<'a> {
    pub(super) from: &'a str,
    pub(super) to: &'a str,
    pub(super) args: Vec<Type>,
    /// The method of a trait, called on a type with no head, whose own
    /// type arguments this use passes to `UNKNOWN`, if it is one.
    pub(super) via: Option<String>,
    pub(super) span: Span,
}

/// Rejects polymorphic recursion that would make monomorphisation go on
/// forever, like `fn f<T>(x: T) { f(Option::Some(x)) }`: `f<i64>` needs
/// `f<Option<i64>>`, which needs `f<Option<Option<i64>>>`, and so on.
///
/// Every copy monomorphisation makes is of some item with arguments built
/// from the arguments of the copy that needed it, or found inside them.
/// That's a graph problem: there's a node for each parameter of each item,
/// and a use of `to<.., A, ..>` in `from` gives an edge from each parameter
/// `p` of `from` that `A` mentions to `to`'s parameter, *weighed* by how
/// deep in `A` `p` is: how many type constructors it adds. A parameter
/// found inside another, as a call of a trait's method finds an impl's,
/// gives an edge of negative weight: it takes constructors away. Along a
/// path, the weights bound how much deeper the types get. So
/// monomorphisation finishes exactly when no cycle weighs more than 0:
/// then the types stay as deep as some bound, and there are only so many
/// of those. (This extends how .NET's ECMA-335 spec rules out "expansive"
/// generic types, where an edge only either grows or doesn't.)
///
/// `params` holds each item's type parameters. `current` says whether a
/// use is in the package being checked: those before it kept this on their
/// own, so a cycle that weighs more than 0 now has a use of its on it,
/// which is what's reported.
pub(super) fn polymorphic_recursion(
    uses: &[Use],
    params: &HashMap<&str, &[String]>,
    current: &dyn Fn(Span) -> bool,
) -> Result<(), Error> {
    let mut edges = Vec::new();
    for u in uses {
        use_edges(u, params, &mut |a, b, w| edges.push((a, b, w, u)));
    }
    growing(edges, params, current)
}

/// A node of the graph: an item, and the index of one of its parameters.
type Node<'a> = (&'a str, usize);

/// An edge of the graph: from, to, its weight, and the use it's of.
type Edge<'a, 'u> = (Node<'a>, Node<'a>, i64, &'u Use<'a>);

/// The edges of use `u` (see `polymorphic_recursion`), each given to `edge`
/// with its weight, `UNBOUNDED` through a projection.
fn use_edges<'a>(
    u: &Use<'a>,
    params: &HashMap<&str, &[String]>,
    edge: &mut dyn FnMut(Node<'a>, Node<'a>, i64),
) {
    let Some(from_params) = params.get(u.from) else {
        return;
    };
    for (j, arg) in u.args.iter().enumerate() {
        for (i, p) in from_params.iter().enumerate() {
            if let Some(d) = depth_of(arg, p) {
                edge((u.from, i), (u.to, j), d);
            }
        }
    }
}

/// Rejects a cycle of `edges` that weighs more than 0, as
/// `polymorphic_recursion` says, pointing at one of its edges.
fn growing(
    mut edges: Vec<Edge>,
    params: &HashMap<&str, &[String]>,
    current: &dyn Fn(Span) -> bool,
) -> Result<(), Error> {
    // An edge through a projection outweighs every edge that takes
    // constructors away put together, so any cycle through it weighs more
    // than 0: it can make types deeper by more than all of them can make
    // them shallower.
    let unbounded: i64 = 1 + edges.iter().map(|e| e.2.min(0).abs()).sum::<i64>();
    for e in &mut edges {
        if e.2 == UNBOUNDED {
            e.2 = unbounded;
        }
    }
    let mut nodes: Vec<Node> = edges.iter().flat_map(|e| [e.0, e.1]).collect();
    nodes.sort();
    nodes.dedup();
    let index = |n: &Node| nodes.binary_search(n).expect("a node");
    // The edges between the nodes' indices, found once.
    let indexed: Vec<(usize, usize, i64)> = (edges.iter())
        .map(|(a, b, w, _)| (index(a), index(b), *w))
        .collect();
    // The heaviest path from `start` to each node, or `None` if there's
    // none, by Bellman-Ford. `i64::MAX` if it can be as heavy as you like,
    // through a cycle that weighs more than 0.
    let heaviest = |start: Option<Node>| -> Vec<Option<i64>> {
        let mut dist: Vec<Option<i64>> = match start {
            Some(s) => (0..nodes.len())
                .map(|i| (i == index(&s)).then_some(0))
                .collect(),
            None => vec![Some(0); nodes.len()],
        };
        // After as many rounds as there are nodes, a path that still gets
        // heavier goes round such a cycle, and so does what it leads to.
        for round in 0..2 * nodes.len() + 1 {
            let mut changed = false;
            for &(a, b, w) in &indexed {
                let Some(da) = dist[a] else {
                    continue;
                };
                let new = match round >= nodes.len() || da == i64::MAX {
                    true => i64::MAX,
                    false => da + w,
                };
                if dist[b].is_none_or(|db| new > db) {
                    dist[b] = Some(new);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        dist
    };
    if !heaviest(None).contains(&Some(i64::MAX)) {
        return Ok(());
    }
    // An edge on a cycle that does, to point at: of the package being
    // checked, in the order of `uses`, and one that makes types deeper if
    // there's one.
    let on_cycle = |&&(a, b, w, _): &&Edge| {
        let back = heaviest(Some(b))[index(&a)];
        back.is_some_and(|back| back == i64::MAX || back + w > 0)
    };
    let own = |e: &&Edge| current(e.3.span);
    let found = (edges.iter().filter(own).filter(|e| e.2 > 0).find(on_cycle))
        .or_else(|| edges.iter().filter(own).find(on_cycle))
        .or_else(|| edges.iter().filter(|e| e.2 > 0).find(on_cycle));
    let Some(&(a, b, w, u)) = found else {
        unreachable!("a cycle that weighs more than 0 has an edge that does")
    };
    let arg = &u.args[b.1];
    let to_p = &params[u.to][b.1];
    let (from, to) = (source_name(u.from), source_name(u.to));
    let message = if let Some(m) = &u.via {
        // A method's own type argument, to whichever impl its `Self` has.
        let own = from.rsplit("::").next().unwrap_or(&from);
        let p = &params[u.from][a.1];
        format!(
            "polymorphic recursion: this call of `{m}` on a type parameter passes it `{arg}` \
             for `{own}`'s `{p}`, a bigger type, to whichever impl that is, and an impl in any \
             package could pass it back to `{own}`, so monomorphising them might never end: \
             pass a type argument of a method on as it is, not in a bigger type, to a method of \
             an impl that isn't known here (see docs/29-closed-and-sealed-traits.md)"
        )
    } else if w <= 0 {
        format!(
            "polymorphic recursion: this use of `{to}` leads back to `{from}` through uses \
             with a bigger type each time round, so monomorphising them would never end"
        )
    } else if u.from == u.to {
        format!(
            "polymorphic recursion: `{from}` uses itself with `{to_p}` = `{arg}`, a bigger \
                 type each time round, so monomorphising it would never end"
        )
    } else {
        format!(
            "polymorphic recursion: this use of `{to}` with `{to_p}` = `{arg}` leads \
                 back to `{from}`, with a bigger type each time round, so monomorphising \
                 them would never end"
        )
    };
    Err(Error::ty(u.span, message))
}

/// A use as `Use` is, owning what it names: one of a `Kept` graph's.
struct KeptUse {
    from: String,
    to: String,
    args: Vec<Type>,
    via: Option<String>,
    span: Span,
}

impl KeptUse {
    /// The use, as `polymorphic_recursion` takes them.
    fn lent(&self) -> Use<'_> {
        Use {
            from: &self.from,
            to: &self.to,
            args: self.args.clone(),
            via: self.via.clone(),
            span: self.span,
        }
    }
}

/// The graph of some uses with no cycle that weighs more than 0, kept for
/// checking uses added to them (`polymorphic_recursion_after`): the
/// libraries', which every program's uses are added to
/// (`Checker::library_graphs`).
pub(super) struct Kept {
    /// The uses, in order.
    uses: Vec<KeptUse>,
    /// The nodes of their edges, sorted.
    nodes: Vec<(String, usize)>,
    /// The edges, in order, between the nodes' indices, each with its
    /// weight and the index of its use.
    edges: Vec<(usize, usize, i64, usize)>,
    /// The indices of the edges from each node, and to it.
    out: Vec<Vec<usize>>,
    into: Vec<Vec<usize>>,
}

impl Kept {
    /// The graph of `uses`, which `polymorphic_recursion` takes with
    /// `params`.
    pub(super) fn new(uses: &[Use], params: &HashMap<&str, &[String]>) -> Kept {
        let mut found: Vec<(Node, Node, i64, usize)> = Vec::new();
        for (k, u) in uses.iter().enumerate() {
            use_edges(u, params, &mut |a, b, w| found.push((a, b, w, k)));
        }
        let mut nodes: Vec<Node> = found.iter().flat_map(|e| [e.0, e.1]).collect();
        nodes.sort();
        nodes.dedup();
        let index = |n: &Node| nodes.binary_search(n).expect("a node");
        let edges: Vec<(usize, usize, i64, usize)> = (found.iter())
            .map(|(a, b, w, k)| (index(a), index(b), *w, *k))
            .collect();
        let (mut out, mut into) = (vec![Vec::new(); nodes.len()], vec![Vec::new(); nodes.len()]);
        for (e, &(a, b, ..)) in edges.iter().enumerate() {
            out[a].push(e);
            into[b].push(e);
        }
        Kept {
            uses: (uses.iter())
                .map(|u| KeptUse {
                    from: u.from.to_string(),
                    to: u.to.to_string(),
                    args: u.args.clone(),
                    via: u.via.clone(),
                    span: u.span,
                })
                .collect(),
            nodes: (nodes.iter()).map(|&(n, i)| (n.to_string(), i)).collect(),
            edges,
            out,
            into,
        }
    }

    /// The index of node `n`, if it's one of the graph's.
    fn index(&self, (name, i): Node) -> Option<usize> {
        (self.nodes)
            .binary_search_by(|(m, j)| (m.as_str(), *j).cmp(&(name, i)))
            .ok()
    }
}

/// `polymorphic_recursion` of `kept`'s uses and `uses`, in that order: of
/// the part of the graph that the edges of `uses` reach and are reached
/// from. As `kept`'s uses alone make no cycle that weighs more than 0,
/// every such cycle has an edge of `uses`', and so is in that part, with
/// every path between two of its nodes. So what's found there is what's
/// found of the whole graph, and of an empty program, nothing of the
/// libraries' graph is gone through.
///
/// An edge through a projection outweighs, there, what every edge that
/// takes constructors away does there, which is all of those any cycle
/// there can have.
pub(super) fn polymorphic_recursion_after<'a>(
    kept: &'a Kept,
    uses: &[Use<'a>],
    params: &HashMap<&str, &[String]>,
    current: &dyn Fn(Span) -> bool,
) -> Result<(), Error> {
    let mut new: Vec<Edge<'a, '_>> = Vec::new();
    for u in uses {
        use_edges(u, params, &mut |a, b, w| new.push((a, b, w, u)));
    }
    if new.is_empty() {
        return Ok(());
    }
    // Each node of the new edges, by the index of `kept`'s it is, or one
    // after those.
    let mut more: HashMap<Node<'a>, usize> = HashMap::new();
    let mut index = |n: Node<'a>| match kept.index(n) {
        Some(i) => i,
        None => {
            let next = kept.nodes.len() + more.len();
            *more.entry(n).or_insert(next)
        }
    };
    let ends: Vec<(usize, usize)> = new.iter().map(|e| (index(e.0), index(e.1))).collect();
    let count = kept.nodes.len() + more.len();
    let (mut out, mut into) = (vec![Vec::new(); count], vec![Vec::new(); count]);
    for &(a, b) in &ends {
        out[a].push(b);
        into[b].push(a);
    }
    // What the new edges' nodes reach, and what reaches them, by `step`.
    let reach = |step: &dyn Fn(usize, &mut Vec<usize>)| {
        let mut seen = vec![false; count];
        let mut todo: Vec<usize> = ends.iter().flat_map(|&(a, b)| [a, b]).collect();
        while let Some(n) = todo.pop() {
            if !std::mem::replace(&mut seen[n], true) {
                step(n, &mut todo);
            }
        }
        seen
    };
    let forward = reach(&|n, todo| {
        let kept_out = (kept.out.get(n).into_iter().flatten()).map(|&e| kept.edges[e].1);
        todo.extend(kept_out.chain(out[n].iter().copied()));
    });
    let back = reach(&|n, todo| {
        let kept_into = (kept.into.get(n).into_iter().flatten()).map(|&e| kept.edges[e].0);
        todo.extend(kept_into.chain(into[n].iter().copied()));
    });
    let inside = |n: usize| forward[n] && back[n];
    // `kept`'s edges in that part, in order, and the uses they're of.
    let mut kept_edges: Vec<usize> = (0..kept.nodes.len())
        .filter(|&a| inside(a))
        .flat_map(|a| kept.out[a].iter().copied())
        .filter(|&e| inside(kept.edges[e].1))
        .collect();
    kept_edges.sort_unstable();
    let mut which: Vec<usize> = kept_edges.iter().map(|&e| kept.edges[e].3).collect();
    which.dedup();
    let lent: Vec<Use> = which.iter().map(|&k| kept.uses[k].lent()).collect();
    let node = |i: usize| -> Node { (&kept.nodes[i].0, kept.nodes[i].1) };
    let mut edges: Vec<Edge> = (kept_edges.iter())
        .map(|&e| {
            let (a, b, w, k) = kept.edges[e];
            let u = which.binary_search(&k).expect("its use");
            (node(a), node(b), w, &lent[u])
        })
        .collect();
    let new = new.into_iter().zip(&ends);
    let new = new.filter(|(_, (a, b))| inside(*a) && inside(*b));
    edges.extend(new.map(|(e, _)| e));
    growing(edges, params, current)
}

/// Where the test says to (`check::GRAPHS`), notes how what was found of
/// `kept`'s graph with `uses` added, `found`, differs from what's found of
/// `all`, every use worked out again, `full`: their results, or their uses,
/// as `kept`'s and `uses` together should be `all`'s.
#[cfg(test)]
pub(super) fn compare_kept(
    which: &str,
    kept: &Kept,
    uses: &[Use],
    all: &[Use],
    found: &Result<(), Error>,
    full: &Result<(), Error>,
) {
    super::GRAPHS.with_borrow_mut(|graphs| {
        let Some((compared, differences)) = graphs else {
            return;
        };
        *compared += 1;
        let shown = |r: &Result<(), Error>| r.as_ref().err().map(|e| (e.span, e.message.clone()));
        if shown(found) != shown(full) {
            differences.push(format!(
                "{which}: found {:?}, where all of it finds {:?}",
                shown(found),
                shown(full)
            ));
        }
        let key = |u: &Use| {
            format!(
                "{} -> {} {:?} {:?} {:?}",
                u.from, u.to, u.args, u.via, u.span
            )
        };
        let mut added: Vec<String> = kept.uses.iter().map(|u| key(&u.lent())).collect();
        added.extend(uses.iter().map(key));
        let mut all: Vec<String> = all.iter().map(key).collect();
        added.sort();
        all.sort();
        if added != all {
            // Where they first part, in order: what's there of each.
            let i = (added.iter().zip(&all)).take_while(|(a, b)| a == b).count();
            differences.push(format!(
                "{which}: the uses kept and found are {} where all of them are {}, the first \
                 that differs {:?} where all has {:?}",
                added.len(),
                all.len(),
                added.get(i),
                all.get(i)
            ));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A library's `g<T>` uses `h<Option<T>>`, and alone that's fine; a
    /// program's `h<U>` uses `g<U>`, which makes a cycle that gets bigger
    /// each time round, though only the library's use adds to it. The
    /// library checked on its own, so the program's use is the one at
    /// fault, and the error is there.
    #[test]
    fn a_cycle_through_a_library_is_the_programs_fault() {
        let t = |p: &str| Type::Param(p.into(), false);
        let option = |a: Type| Type::Adt("core::option::Option".into(), Vec::new(), vec![a]);
        let library = Use {
            from: "lib::g",
            to: "h",
            args: vec![option(t("T"))],
            via: None,
            span: Span::new(10, 11),
        };
        let program = Use {
            from: "h",
            to: "lib::g",
            args: vec![t("U")],
            via: None,
            span: Span::new(100, 101),
        };
        let (gt, hu) = (["T".to_string()], ["U".to_string()]);
        let params = HashMap::from([("lib::g", &gt[..]), ("h", &hu[..])]);
        let current = |s: Span| s.start >= 50;
        let alone = polymorphic_recursion(std::slice::from_ref(&library), &params, &current);
        assert!(alone.is_ok());
        let e = polymorphic_recursion(&[library, program], &params, &current).unwrap_err();
        assert_eq!(e.span, Span::new(100, 101), "{}", e.message);
        assert!(e.message.contains("leads back to `h`"), "{}", e.message);
    }
}
