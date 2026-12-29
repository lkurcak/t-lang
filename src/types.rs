//! Types as the checker understands them.

use crate::borrowck::regions::AdtInfo;
use crate::check::source_name;
use crate::traits::{Pred, Projections};
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, OnceLock};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    /// An integer type: `i8` to `i64`, `u8` to `u64`, `isize` or `usize`
    /// (see docs/11-integers.md).
    Int(IntTy),
    /// A floating-point type, `f32` or `f64`: IEEE 754's binary32 and
    /// binary64 (see docs/101-floats.md). Not in the refinement logic.
    Float(FloatTy),
    Bool,
    /// A *character*: a Unicode scalar value, a number in 0 to `D7FF` or
    /// `E000` to `10FFFF` (see docs/13-strings.md). Not an integer: it has
    /// no arithmetic, and `as` converts it to and from one.
    Char,
    /// The type with exactly one value, `()`. "Nothing interesting to return."
    /// It's the tuple with no values.
    Unit,
    /// `(A, B)`: a *tuple*, two or more values side by side, of these
    /// types, in order: the product `A × B` of type theory (see
    /// docs/58-tuples.md). Compared by what's inside (*structural*), unlike
    /// a struct: every judgment treats one as a struct declared in core
    /// with exported fields `0`, `1`, .. of these types, that derives
    /// every trait that can be (lemma T1), so what holds of structs holds
    /// of tuples. `struct_fields` gives its fields so.
    Tuple(Vec<Type>),
    /// `!`, the type with no values at all: *never*. It's the type of what
    /// never finishes, like `return x` or a `loop` with no `break`, so a
    /// value of it can be used as any type, since there won't be one (see
    /// docs/05.1-control-flow.md).
    Never,
    /// `fn(A, B) -> R`. The arrow type `A × B → R` of the lambda calculus.
    Fn(FnType),
    /// A struct or enum, by its symbol, with its type arguments: `Shape`,
    /// or `Option<i64>`. Its definition lives in an `Adts` table. The
    /// symbol is its name, unless it's a local type (see `check/names.rs`).
    /// `Display` shows the name, as written.
    ///
    /// Types are compared by *name* (nominal typing): `struct A { x: i64 }`
    /// and `struct B { x: i64 }` are different types even though they look
    /// the same. The alternative, structural typing, would compare what's
    /// inside instead.
    Adt(String, Vec<Region>, Vec<Type>),
    /// A type parameter, like the `T` in `fn id<T>(x: T) -> T`, inside the
    /// function or type that declares it. There it stands for a type the
    /// caller picks, so nothing is known about it: it's equal only to itself
    /// (see docs/04-generics.md).
    ///
    /// The `bool` says whether it was declared `unsized` (`unsized D`): then
    /// it may stand for a type with no size known when compiled, `str` or a
    /// slice, so like those it's only ever behind a reference, and never a
    /// value (see docs/57-unsized-parameters.md). Its kind is part of it, so
    /// every check that keeps `str` out of values keeps it out too
    /// (`is_unsized`).
    Param(String, bool),
    /// A type not known yet: a *type variable*, standing for some type the
    /// checker will work out from how the value is used (see docs/03-inference.md).
    /// The number indexes the checker's table of what each one has turned out
    /// to be. Variables only ever exist while a function body is checked.
    Var(u32),
    /// `&'a T` or `&'a mut T` (the `bool`): a *reference*, borrowing a `T`
    /// that lives somewhere else, for as long as region `'a` says. See
    /// docs/05-ownership.md.
    Ref(Region, bool, Box<Type>),
    /// `Box<T>`: a `T` on the heap, which the box *owns*: it's freed when
    /// the box is.
    Box(Box<Type>),
    /// `[T]`: a *slice*, some number of `T`s one after another in memory,
    /// how many known only as the program runs. So it's never a value of
    /// its own, only what a reference points to, `&'a [T]` or `&'a mut
    /// [T]`, which carries the length (see docs/10-slices.md): nor is it
    /// what a type parameter stands for, unless it's `unsized`, which is
    /// only behind references itself, so generic code never has one by
    /// value either (`is_unsized`, docs/57-unsized-parameters.md).
    Slice(Box<Type>),
    /// `[T; N]`: an *array*, exactly `N` values of type `T`, one after
    /// another, inline: unlike a slice, a value of its own (see
    /// docs/22-arrays.md). The length is a type of a kind of its own, as
    /// effects are: a `Nat`, a const parameter (`Param`) or a variable.
    Array(Box<Type>, Box<Type>),
    /// `3`, as a length: a type-level natural number, the length of an
    /// array or a type argument for a const parameter. Never the type of a
    /// value. Lengths are equal only when they're the same `Nat` or the
    /// same parameter: there's no arithmetic on them.
    Nat(u64),
    /// A const item, by symbol, as a length: `[u8; SIZE]`. Equal only to
    /// itself, not to its value, as a const parameter is, so that what a
    /// type is doesn't depend on what a const's initializer works out to
    /// (lemma C6 of docs/36-consts.md). Monomorphisation replaces it with
    /// its value, a `Nat`, once that's worked out.
    Const(String),
    /// `str`: a *string*, bytes that are UTF-8, how many known only as the
    /// program runs. Like a slice, it's only ever what a reference points
    /// to, and only a shared one, `&'a str`: changing its bytes could make
    /// them not UTF-8 (see docs/13-strings.md). An `unsized` parameter `D`
    /// may stand for it, and `&mut D` is then a type with no values (lemma
    /// U6 of docs/57-unsized-parameters.md).
    Str,
    /// `<T as Iter>::Item`: a *projection*, the type that the impl of trait
    /// `.1` for type `.0` picks for its associated type `.2` (see
    /// docs/06b-associated-types.md). Once the type's outermost shape is
    /// known, an impl is found, and the projection *normalises* to what it
    /// says (`Projections::normalise`). What's left is *rigid*: on a type
    /// parameter, in generic code, where it's a type that's equal only to
    /// itself, like the parameter; or on a type variable, until it's known.
    Proj(Box<Type>, String, String),
    /// `impl Fn(i64) -> i64`, as a function's return type: an *opaque*
    /// type, standing for one type the function picks, its *hidden* type,
    /// of which the rest of the program knows only what the bounds say
    /// (see docs/06c.1-opaque-types.md). By its symbol, with every lifetime
    /// and type parameter in scope where it's written, which its hidden
    /// type may mention: it's equal only to itself at the same ones. Its
    /// definition is a `traits::OpaqueDef`. Monomorphisation replaces it
    /// with the hidden type.
    Opaque(String, Vec<Region>, Vec<Type>),
    /// `{alloc, e}`: a set of *effects*, what a call may do besides give
    /// its result (see docs/07-effects.md). A type of a kind of its own,
    /// as in Koka: it's only ever a function type's effects, or a type
    /// argument for an effect parameter, never the type of a value. Its
    /// elements are `Alloc`, `Panic`, `Unsafe`, effect parameters (`Param`),
    /// associated effects (`Proj`) and variables; `Type::effects` keeps
    /// them flat, sorted and without repeats, so equal sets are equal
    /// types.
    Effects(Vec<Type>),
    /// `alloc`, in an `Effects`: may allocate memory.
    Alloc,
    /// `panic`, in an `Effects`: may abort the program.
    Panic,
    /// `global`, in an `Effects`: may use a static, state that every
    /// function can reach, not only what its arguments do (see
    /// docs/38-statics.md).
    Global,
    /// `unsafe`, in an `Effects`: has obligations its caller must keep,
    /// which the checker doesn't check (see docs/09-unsafe.md). Only an
    /// `unsafe` block takes it away.
    Unsafe,
    /// In an `Effects`: the effects inferred for the function with symbol
    /// `.0`, at type arguments `.1` for its type parameters, effect
    /// parameters among them (see docs/24-visibility.md). A function that
    /// isn't exported and doesn't say `with` has these, until its body and
    /// those of the functions it's in a recursive group with are checked,
    /// which says what they are. No program can write one, and none is
    /// left once its package is checked.
    Inferred(String, Vec<Type>),
}

/// A *region*, or *lifetime*: the stretch of the program during which a
/// reference may be used. Type checking ignores them; the borrow checker
/// (`borrowck`) works them out.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Region {
    /// A lifetime parameter, like `'a` in `fn first<'a>(..)`, with its `'`.
    /// Elision gives each elided lifetime in a signature a name of its own,
    /// which no program can write: `'_0`, `'_1`, and so on.
    Named(String),
    /// `'static`: the whole run of the program.
    Static,
    /// A lifetime nobody wrote, in a function body. The borrow checker
    /// works out what it must be.
    Erased,
    /// One of the borrow checker's region variables.
    Var(usize),
    /// The `.1`th lifetime of the result of closure `.0`, until it's worked
    /// out from its body (see `check/closures.rs`). No program can write
    /// one.
    Result(crate::ast::NodeId, usize),
}

impl Region {
    /// Was it made up by elision, rather than written?
    pub fn is_elided(&self) -> bool {
        matches!(self, Region::Named(n) if n.starts_with("'_"))
    }
}

impl fmt::Display for Region {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Region::Named(n) if self.is_elided() => write!(f, "'{}", &n[2..]),
            Region::Named(n) => f.write_str(n),
            Region::Static => f.write_str("'static"),
            Region::Erased => f.write_str("'_"),
            Region::Var(v) => write!(f, "'?{v}"),
            Region::Result(l, i) => write!(f, "'?r{}.{i}", l.0),
        }
    }
}

/// `'a: 'b` or `T: 'b`: what's before the `:` *outlives* the region after
/// it. For a type, that means every region in it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bound {
    Region(Region, Region),
    /// `T: 'b`, of a type parameter: the `Type::Param`, with its kind.
    Param(Type, Region),
    /// `T::Item: 'b`, of a rigid projection.
    Proj(Type, Region),
}

/// A function type's parts. A struct rather than fields of `Type::Fn`, so
/// that a function type can grow more parts without touching everything
/// that only looks at these: step 7 adds the effects a call may have, like
/// panicking.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FnType {
    pub params: Vec<Type>,
    pub ret: Box<Type>,
    /// The lifetimes it's generic over, named `'^0`, `'^1` and so on in it:
    /// those left out where it's written. `fn(&i64) -> i64` takes a
    /// reference of *any* lifetime, as `for<'x> fn(&'x i64) -> i64` would
    /// say in Rust: it's *higher-ranked*. Each call picks the lifetimes.
    pub bound: Vec<String>,
    /// What its calls may do: always a `Type::Effects`, empty if they can
    /// do nothing but give their result.
    pub effects: Box<Type>,
}

impl Type {
    /// `fn(params) -> ret`, whose calls do nothing else.
    pub fn func(params: Vec<Type>, ret: Type) -> Type {
        Type::func_with(params, ret, Type::no_effects())
    }

    /// `fn(params) -> ret with effects`.
    pub fn func_with(params: Vec<Type>, ret: Type, effects: Type) -> Type {
        Type::Fn(FnType {
            params,
            ret: Box::new(ret),
            bound: Vec::new(),
            effects: Box::new(effects),
        })
    }

    /// `{}`: no effects.
    pub fn no_effects() -> Type {
        Type::Effects(Vec::new())
    }

    /// The set of `items`, each an effect or a set of them: flat, sorted
    /// and without repeats.
    pub fn effects(items: impl IntoIterator<Item = Type>) -> Type {
        fn flatten(t: Type, out: &mut Vec<Type>) {
            match t {
                Type::Effects(items) => items.into_iter().for_each(|i| flatten(i, out)),
                t => out.push(t),
            }
        }
        let mut out = Vec::new();
        items.into_iter().for_each(|i| flatten(i, &mut out));
        out.sort_by_cached_key(effect_key);
        out.dedup();
        Type::Effects(out)
    }

    /// The elements of an effect set: none if this isn't one.
    pub fn effect_items(&self) -> &[Type] {
        match self {
            Type::Effects(items) => items,
            _ => &[],
        }
    }

    /// Is this an effect set with nothing in it?
    pub fn is_no_effects(&self) -> bool {
        matches!(self, Type::Effects(items) if items.is_empty())
    }
}

/// Where an effect goes in a set: `alloc`, `global`, `panic`, `unsafe`, then parameters,
/// associated effects and variables, each in an order of their own.
fn effect_key(t: &Type) -> (u8, String) {
    match t {
        Type::Alloc => (0, String::new()),
        Type::Global => (1, String::new()),
        Type::Panic => (2, String::new()),
        Type::Unsafe => (3, String::new()),
        Type::Param(p, _) => (4, p.clone()),
        Type::Proj(..) => (5, format!("{t:?}")),
        Type::Var(v) => (6, format!("{v:010}")),
        t => (7, format!("{t:?}")),
    }
}

/// `panic`, or `{alloc, panic}`: an effect set as it's written after `with`.
pub fn effects_text(t: &Type) -> String {
    match t.effect_items() {
        [one] => one.to_string(),
        items => format!("{{{}}}", comma_list(items)),
    }
}

impl FnType {
    /// Its parameters and result, with its lifetimes `regions`.
    pub fn instantiate(&self, regions: &[Region]) -> (Vec<Type>, Type) {
        let mut f = |r: &Region| match r {
            Region::Named(n) => match self.bound.iter().position(|b| b == n) {
                Some(i) => regions[i].clone(),
                None => r.clone(),
            },
            r => r.clone(),
        };
        let params = self.params.iter().map(|p| p.map_regions(&mut f)).collect();
        (params, self.ret.map_regions(&mut f))
    }

    /// The same signature, with these effects.
    pub fn with_effects(&self, effects: Type) -> FnType {
        FnType {
            effects: Box::new(effects),
            ..self.clone()
        }
    }
}

/// What a struct or enum is made of.
#[derive(Debug, Clone)]
pub struct AdtDef {
    /// Its type parameters: `["T"]` for `enum Option<T>`. Field types use
    /// them as `Type::Param`. None is an effect parameter.
    pub params: Params,
    /// Its lifetime parameters, with their `'`. Field types use them as
    /// `Region::Named`.
    pub lifetimes: Vec<String>,
    /// The bounds it declares, like `T: 'a`.
    pub bounds: Vec<Bound>,
    /// The traits it needs its type parameters to implement, like
    /// `T: Show`: every use of it must show they do.
    pub preds: Vec<Pred>,
    /// What its equality bounds say, like `(T::Item, i64)`: every use
    /// must show that too.
    pub eqs: Vec<(Type, Type)>,
    pub kind: AdtKind,
}

impl AdtDef {
    /// The type `symbol` names with its own parameters as arguments, as
    /// its fields see it: `Option<T>`, `Holder<'a, T>`.
    pub fn generic(&self, symbol: &str) -> Type {
        Type::Adt(
            symbol.to_string(),
            self.lifetimes.iter().cloned().map(Region::Named).collect(),
            self.params.iter().map(|p| self.params.ty(p)).collect(),
        )
    }
}

#[derive(Debug, Clone)]
pub enum AdtKind {
    /// A *product* type: a value has every field.
    Struct(Vec<(String, Type)>),
    /// A *sum* type: a value is exactly one of the variants, and also holds
    /// that variant's fields.
    Enum(Vec<(String, Vec<Type>)>),
}

/// Every struct and enum in the program, by name, and what the
/// projections their fields may have stand for.
#[derive(Debug, Clone, Default)]
pub struct Adts {
    /// Shared with the copies, until one changes them: each body the
    /// borrow checker checks has a copy of its own (`borrowck::local_adts`),
    /// and each program's checking a copy of the libraries'.
    defs: Arc<HashMap<String, AdtDef>>,
    pub proj: Projections,
    /// What the borrow checker needs to know of `defs` (`info`), once
    /// worked out, until they change.
    info: OnceLock<Arc<AdtInfo>>,
}

impl Adts {
    pub fn new() -> Adts {
        Adts::default()
    }

    /// `t` with every projection in it normalised, as far as it goes (see
    /// `Projections::normalise`).
    pub fn normalise(&self, t: &Type) -> Type {
        self.proj.normalise(t)
    }

    /// How each struct and enum varies with its parameters, and what they
    /// must outlive (`AdtInfo`), which only their declarations say: so
    /// it's worked out outside any function, with no bounds in scope, and
    /// once for as long as they stay as they are. A bound it gives on a
    /// projection is normalised where it's used (`wf_bounds`), with the
    /// bounds in scope there.
    pub(crate) fn info(&self) -> Arc<AdtInfo> {
        let worked_out = || {
            let outside = Adts {
                defs: self.defs.clone(),
                proj: self.proj.outside(),
                info: OnceLock::new(),
            };
            Arc::new(AdtInfo::new(&outside))
        };
        self.info.get_or_init(worked_out).clone()
    }
}

impl std::ops::Deref for Adts {
    type Target = HashMap<String, AdtDef>;

    fn deref(&self) -> &Self::Target {
        &self.defs
    }
}

impl std::ops::DerefMut for Adts {
    /// Every change to a struct or enum goes through here, so this is
    /// where what was worked out of them is forgotten.
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.info.take();
        Arc::make_mut(&mut self.defs)
    }
}

// Looking inside struct and enum values. Everything that needs a field's type
// goes through these instead of reading an `AdtDef`, because the types an
// `AdtDef` holds mention its type parameters, and these put the type's
// arguments in their place: the field of `Option<i64>::Some` is an `i64`.

/// What `name<regions, args>` is made of, with `regions` and `args`
/// substituted for the parameters.
///
/// A field's type can have a projection on a parameter in it, like `T::Item`,
/// which the arguments may let normalise: with the arguments' regions, each
/// where the impl puts it, so the borrow checker gets the regions the field
/// really has.
fn instantiate(adts: &Adts, name: &str, regions: &[Region], args: &[Type]) -> AdtKind {
    let def = &adts[name];
    let s = Subst::new(&def.params, args).with_regions(&def.lifetimes, regions);
    let field = |t: &Type| adts.normalise(&s.apply(t));
    match &def.kind {
        AdtKind::Struct(fields) => {
            AdtKind::Struct(fields.iter().map(|(f, t)| (f.clone(), field(t))).collect())
        }
        AdtKind::Enum(variants) => AdtKind::Enum(
            variants
                .iter()
                .map(|(v, ts)| (v.clone(), ts.iter().map(field).collect()))
                .collect(),
        ),
    }
}

/// The fields of `ty`, if it's a struct, or a tuple, whose are `0`, `1`,
/// .. (lemma T1 of docs/58-tuples.md).
pub fn struct_fields(adts: &Adts, ty: &Type) -> Option<Vec<(String, Type)>> {
    match ty {
        Type::Tuple(ts) => Some(tuple_fields(ts)),
        Type::Adt(name, regions, args) => match instantiate(adts, name, regions, args) {
            AdtKind::Struct(fields) => Some(fields),
            AdtKind::Enum(_) => None,
        },
        _ => None,
    }
}

/// A tuple's fields, of types `ts`: `0`, `1`, .., as a struct's.
pub fn tuple_fields(ts: &[Type]) -> Vec<(String, Type)> {
    ts.iter()
        .enumerate()
        .map(|(i, t)| (i.to_string(), t.clone()))
        .collect()
}

/// The fields of variant `i` of `ty`, which must be an enum.
pub fn variant_fields(adts: &Adts, ty: &Type, i: usize) -> Vec<Type> {
    match ty {
        Type::Adt(name, regions, args) => match instantiate(adts, name, regions, args) {
            AdtKind::Enum(mut variants) => variants.swap_remove(i).1,
            AdtKind::Struct(_) => unreachable!("variant of struct `{name}`"),
        },
        _ => unreachable!("variant of `{ty}`"),
    }
}

/// The fields of each variant of `ty`, which must be an enum: as
/// `variant_fields` gives each, worked out at once.
pub fn variants_fields(adts: &Adts, ty: &Type) -> Vec<Vec<Type>> {
    match ty {
        Type::Adt(name, regions, args) => match instantiate(adts, name, regions, args) {
            AdtKind::Enum(variants) => variants.into_iter().map(|(_, ts)| ts).collect(),
            AdtKind::Struct(_) => unreachable!("variants of struct `{name}`"),
        },
        _ => unreachable!("variants of `{ty}`"),
    }
}

/// The types of every field of every variant of `ty`. None, unless it's a
/// struct or enum.
pub fn all_fields(adts: &Adts, ty: &Type) -> Vec<Type> {
    match ty {
        Type::Tuple(ts) => ts.clone(),
        Type::Adt(name, regions, args) => match instantiate(adts, name, regions, args) {
            AdtKind::Struct(fields) => fields.into_iter().map(|(_, t)| t).collect(),
            AdtKind::Enum(variants) => variants.into_iter().flat_map(|(_, ts)| ts).collect(),
        },
        _ => Vec::new(),
    }
}

/// Is `t` *frozen*: does nothing in a value of it change through a `&` to
/// it? Only what's in an `Unsafe` does (lemma U3 of
/// docs/46-unsafe-cell.md), so a type is frozen if no `Unsafe` is in it,
/// but behind a reference: what a `&` in it points to isn't part of the
/// value, as with Rust's `Freeze`. A box owns what it points to, so that's
/// part of it, as are the values of an intrinsic type's type arguments,
/// which it holds (a `RawBuf<T>` its `T`s). A type parameter might be an
/// `Unsafe`, so it isn't known to be frozen.
pub fn frozen(adts: &Adts, t: &Type) -> bool {
    fn go(adts: &Adts, t: &Type, seen: &mut Vec<Type>) -> bool {
        match t {
            Type::Adt(symbol, ..) if symbol == crate::check::UNSAFE => false,
            Type::Adt(symbol, _, args) if crate::intrinsic::is_intrinsic_type(symbol) => {
                (crate::intrinsic::held(symbol, args).iter()).all(|a| go(adts, a, seen))
            }
            Type::Adt(..) => {
                if seen.contains(t) {
                    return true;
                }
                seen.push(t.clone());
                all_fields(adts, t).iter().all(|f| go(adts, f, seen))
            }
            Type::Box(inner) => go(adts, inner, seen),
            Type::Param(_, _) => false,
            t => t.inline().iter().all(|t| go(adts, t, seen)),
        }
    }
    go(adts, t, &mut Vec::new())
}

/// A *substitution*: which type each type parameter stands for, and which
/// region each lifetime parameter does. Applying one to `fn(T) -> Option<T>`
/// with `T := i64` gives `fn(i64) -> Option<i64>`.
#[derive(Debug, Clone, Default)]
pub struct Subst {
    types: HashMap<String, Type>,
    regions: HashMap<String, Region>,
}

impl Subst {
    /// Parameter `params[i]` is `args[i]`.
    pub fn new(params: &[String], args: &[Type]) -> Subst {
        assert_eq!(params.len(), args.len(), "wrong number of type arguments");
        Subst {
            types: params.iter().cloned().zip(args.iter().cloned()).collect(),
            regions: HashMap::new(),
        }
    }

    /// This, and lifetime parameter `lifetimes[i]` is `regions[i]`. With no
    /// `regions`, each is `Region::Erased`: not known yet.
    pub fn with_regions(mut self, lifetimes: &[String], regions: &[Region]) -> Subst {
        for (i, l) in lifetimes.iter().enumerate() {
            let r = regions.get(i).cloned().unwrap_or(Region::Erased);
            self.regions.insert(l.clone(), r);
        }
        self
    }

    /// This, and type parameter `name` is `ty`.
    pub fn with_type(mut self, name: &str, ty: Type) -> Subst {
        self.types.insert(name.to_string(), ty);
        self
    }

    /// `t`, with every parameter this substitution knows replaced.
    pub fn apply(&self, t: &Type) -> Type {
        match t {
            Type::Param(p, _) => self.types.get(p).cloned().unwrap_or_else(|| t.clone()),
            Type::Ref(r, m, inner) => Type::Ref(self.region(r), *m, Box::new(self.apply(inner))),
            Type::Adt(name, regions, args) => Type::Adt(
                name.clone(),
                regions.iter().map(|r| self.region(r)).collect(),
                args.iter().map(|a| self.apply(a)).collect(),
            ),
            Type::Opaque(name, regions, args) => Type::Opaque(
                name.clone(),
                regions.iter().map(|r| self.region(r)).collect(),
                args.iter().map(|a| self.apply(a)).collect(),
            ),
            t => t.map(|p| self.apply(p)),
        }
    }

    /// Region `r`, replaced if it's a lifetime parameter this knows.
    pub fn region(&self, r: &Region) -> Region {
        match r {
            Region::Named(n) => self.regions.get(n).cloned().unwrap_or_else(|| r.clone()),
            r => r.clone(),
        }
    }
}

impl Type {
    /// The types directly inside this one: a function type's parameters and
    /// result, and a struct or enum's type arguments. Code that walks a type
    /// goes through this and `map`, so a new kind of type with parts only
    /// has to be taught to these two (and `same_shape`), and code that asks
    /// what a value holds goes through `inline`.
    pub fn parts(&self) -> impl Iterator<Item = &Type> {
        let (params, ret, effects): (&[Type], Option<&Type>, Option<&Type>) = match self {
            Type::Fn(f) => (&f.params, Some(&f.ret), Some(&f.effects)),
            Type::Adt(_, _, args)
            | Type::Opaque(_, _, args)
            | Type::Effects(args)
            | Type::Tuple(args)
            | Type::Inferred(_, args) => (args, None, None),
            Type::Ref(_, _, t) | Type::Box(t) | Type::Slice(t) | Type::Proj(t, ..) => {
                (&[], Some(t), None)
            }
            Type::Array(t, n) => (&[], Some(&**t), Some(&**n)),
            Type::Int(_)
            | Type::Float(_)
            | Type::Nat(_)
            | Type::Const(_)
            | Type::Bool
            | Type::Char
            | Type::Str
            | Type::Unit
            | Type::Never
            | Type::Param(_, _)
            | Type::Var(_)
            | Type::Alloc
            | Type::Panic
            | Type::Global
            | Type::Unsafe => (&[], None, None),
        };
        params.iter().chain(ret).chain(effects)
    }

    /// The types of the values a value of this type is, one after another,
    /// where the type itself says so: a tuple's, and an array's, once for
    /// them all. What holds of a struct if it does of its fields holds of
    /// these if it does of each. A walk through what a value holds names
    /// the kinds it has something of its own to say of, a struct or enum's
    /// fields (`all_fields`), a box, a type parameter, and ends in this
    /// rather than in a `_`: five that ended so forgot arrays, or tuples
    /// too, and one let safe code read freed memory
    /// (docs/20-destructors.md).
    pub fn inline(&self) -> &[Type] {
        match self {
            Type::Tuple(ts) => ts,
            Type::Array(t, _) => std::slice::from_ref(t),
            // A struct or enum's fields are its definition's to say. What a
            // reference or a box points to is elsewhere, and what a slice
            // has is only ever behind one.
            Type::Adt(..) | Type::Ref(..) | Type::Box(_) | Type::Slice(_) | Type::Str => &[],
            // One that might be anything: whoever asks says what then.
            Type::Param(..) | Type::Proj(..) | Type::Opaque(..) | Type::Var(_) => &[],
            Type::Int(_)
            | Type::Float(_)
            | Type::Bool
            | Type::Char
            | Type::Unit
            | Type::Never
            | Type::Fn(_) => &[],
            // No value's type.
            Type::Nat(_)
            | Type::Const(_)
            | Type::Effects(_)
            | Type::Alloc
            | Type::Panic
            | Type::Global
            | Type::Unsafe
            | Type::Inferred(..) => &[],
        }
    }

    /// Is it a slice, `str` or an `unsized` type parameter: a type whose
    /// values' size may be known only as the program runs, so it's only
    /// ever behind a reference?
    pub fn is_unsized(&self) -> bool {
        matches!(self, Type::Slice(_) | Type::Str | Type::Param(_, true))
    }

    /// A slice, `str` or `unsized` parameter in this type where it would be
    /// a value of its own, if there's one: anywhere but right behind a
    /// reference (a shared one, for `str`), as the argument for an
    /// `unsized` parameter of a struct or enum (the `i`th of `symbol`'s, if
    /// `unsized_arg(symbol, i)`), or as what a projection is of.
    pub fn unsized_part(&self, unsized_arg: &dyn Fn(&str, usize) -> bool) -> Option<&Type> {
        // Where any type may be: only its parts must have sizes.
        fn any<'t>(t: &'t Type, unsized_arg: &dyn Fn(&str, usize) -> bool) -> Option<&'t Type> {
            match t.is_unsized() {
                true => t.parts().find_map(|p| p.unsized_part(unsized_arg)),
                false => t.unsized_part(unsized_arg),
            }
        }
        match self {
            t if t.is_unsized() => Some(self),
            Type::Ref(_, true, inner) if matches!(**inner, Type::Str) => Some(inner),
            Type::Ref(_, _, inner) => any(inner, unsized_arg),
            Type::Adt(symbol, _, args) => {
                (args.iter().enumerate()).find_map(|(i, a)| match unsized_arg(symbol, i) {
                    true => any(a, unsized_arg),
                    false => a.unsized_part(unsized_arg),
                })
            }
            // Its arguments are the function's own parameters, or what they
            // stand for, already of their kinds.
            Type::Opaque(_, _, args) => args.iter().find_map(|a| any(a, unsized_arg)),
            Type::Proj(base, ..) => any(base, unsized_arg),
            t => t.parts().find_map(|p| p.unsized_part(unsized_arg)),
        }
    }

    /// This type, with each of its parts replaced by `f(part)`. Its regions
    /// stay as they are.
    pub fn map(&self, mut f: impl FnMut(&Type) -> Type) -> Type {
        match self {
            Type::Fn(sig) => Type::Fn(FnType {
                params: sig.params.iter().map(&mut f).collect(),
                ret: Box::new(f(&sig.ret)),
                bound: sig.bound.clone(),
                effects: Box::new(Type::effects([f(&sig.effects)])),
            }),
            Type::Effects(items) => Type::effects(items.iter().map(f)),
            Type::Adt(name, regions, args) => {
                Type::Adt(name.clone(), regions.clone(), args.iter().map(f).collect())
            }
            Type::Opaque(name, regions, args) => {
                Type::Opaque(name.clone(), regions.clone(), args.iter().map(f).collect())
            }
            Type::Inferred(name, args) => {
                Type::Inferred(name.clone(), args.iter().map(f).collect())
            }
            Type::Ref(r, m, t) => Type::Ref(r.clone(), *m, Box::new(f(t))),
            Type::Box(t) => Type::Box(Box::new(f(t))),
            Type::Slice(t) => Type::Slice(Box::new(f(t))),
            Type::Array(t, n) => Type::Array(Box::new(f(t)), Box::new(f(n))),
            Type::Tuple(ts) => Type::Tuple(ts.iter().map(f).collect()),
            Type::Proj(t, tr, name) => Type::Proj(Box::new(f(t)), tr.clone(), name.clone()),
            Type::Int(_)
            | Type::Float(_)
            | Type::Nat(_)
            | Type::Const(_)
            | Type::Bool
            | Type::Char
            | Type::Str
            | Type::Unit
            | Type::Never
            | Type::Param(_, _)
            | Type::Var(_)
            | Type::Alloc
            | Type::Panic
            | Type::Global
            | Type::Unsafe => self.clone(),
        }
    }

    /// `map`, by an `f` that may fail: the first error it gives, if it does.
    pub fn try_map<E>(&self, mut f: impl FnMut(&Type) -> Result<Type, E>) -> Result<Type, E> {
        let mut failed = None;
        let t = self.map(|p| match failed {
            Some(_) => p.clone(),
            None => f(p).unwrap_or_else(|e| {
                failed = Some(e);
                p.clone()
            }),
        });
        failed.map_or(Ok(t), Err)
    }

    /// Do `self` and `other` have the same outermost shape, so that they're
    /// equal exactly when their `parts` are? `fn(A) -> B` and `fn(C) -> D`
    /// do, `Option<A>` and `Option<B>` do, `i64` and `bool` don't. Regions
    /// don't count: `&'a i64` and `&'b i64` have the same shape, and type
    /// checking treats them as the same type.
    pub fn same_shape(&self, other: &Type) -> bool {
        match (self, other) {
            (Type::Fn(f), Type::Fn(g)) => f.params.len() == g.params.len(),
            (Type::Adt(a, _, xs), Type::Adt(b, _, ys))
            | (Type::Opaque(a, _, xs), Type::Opaque(b, _, ys)) => a == b && xs.len() == ys.len(),
            (Type::Ref(_, m, _), Type::Ref(_, n, _)) => m == n,
            (Type::Tuple(xs), Type::Tuple(ys)) => xs.len() == ys.len(),
            (Type::Box(_), Type::Box(_))
            | (Type::Slice(_), Type::Slice(_))
            | (Type::Array(..), Type::Array(..)) => true,
            (Type::Proj(_, a, x), Type::Proj(_, b, y)) => a == b && x == y,
            (Type::Var(_), _) | (_, Type::Var(_)) => false,
            // Sets aren't equal element by element (see `unify`).
            (Type::Effects(_), _) | (_, Type::Effects(_)) => false,
            (a, b) => a == b,
        }
    }

    /// This type with every region in it replaced by `f(region)`, but for
    /// those a function type in it is generic over.
    pub fn map_regions(&self, f: &mut impl FnMut(&Region) -> Region) -> Type {
        self.map_free_regions(f, &mut Vec::new())
    }

    /// `map_regions`, inside function types that are generic over `bound`.
    fn map_free_regions(
        &self,
        f: &mut impl FnMut(&Region) -> Region,
        bound: &mut Vec<String>,
    ) -> Type {
        let free =
            |r: &Region, bound: &[String]| !matches!(r, Region::Named(n) if bound.contains(n));
        match self {
            Type::Ref(r, m, t) => {
                let r = if free(r, bound) { f(r) } else { r.clone() };
                Type::Ref(r, *m, Box::new(t.map_free_regions(f, bound)))
            }
            Type::Adt(name, regions, args) => {
                let regions = regions
                    .iter()
                    .map(|r| if free(r, bound) { f(r) } else { r.clone() })
                    .collect();
                let args = args.iter().map(|a| a.map_free_regions(f, bound)).collect();
                Type::Adt(name.clone(), regions, args)
            }
            Type::Opaque(name, regions, args) => {
                let regions = regions
                    .iter()
                    .map(|r| if free(r, bound) { f(r) } else { r.clone() })
                    .collect();
                let args = args.iter().map(|a| a.map_free_regions(f, bound)).collect();
                Type::Opaque(name.clone(), regions, args)
            }
            Type::Fn(sig) => {
                let outer = bound.len();
                bound.extend(sig.bound.iter().cloned());
                let params = sig
                    .params
                    .iter()
                    .map(|p| p.map_free_regions(f, bound))
                    .collect();
                let ret = sig.ret.map_free_regions(f, bound);
                let effects = sig.effects.map_free_regions(f, bound);
                bound.truncate(outer);
                Type::Fn(FnType {
                    params,
                    ret: Box::new(ret),
                    bound: sig.bound.clone(),
                    effects: Box::new(effects),
                })
            }
            t => t.map(|p| p.map_free_regions(f, bound)),
        }
    }

    /// This type with no regions in it: each is `Region::Erased`.
    pub fn erased(&self) -> Type {
        self.map_regions(&mut |_| Region::Erased)
    }

    /// Every region in this type, in order, at any depth, but for those a
    /// function type in it is generic over.
    pub fn regions(&self) -> Vec<&Region> {
        let mut out = Vec::new();
        self.each_region(&mut |r| out.push(r), &mut Vec::new());
        out
    }

    fn each_region<'t>(&'t self, f: &mut impl FnMut(&'t Region), bound: &mut Vec<&'t String>) {
        let mut free = |r: &'t Region| {
            if !matches!(r, Region::Named(n) if bound.contains(&n)) {
                f(r)
            }
        };
        match self {
            Type::Ref(r, _, _) => free(r),
            Type::Adt(_, regions, _) | Type::Opaque(_, regions, _) => regions.iter().for_each(free),
            _ => {}
        }
        let outer = bound.len();
        if let Type::Fn(sig) = self {
            bound.extend(&sig.bound);
        }
        for p in self.parts() {
            p.each_region(f, bound);
        }
        bound.truncate(outer);
    }

    /// Does this type mention a region, or a type parameter, which may
    /// stand for a type that does? Then a value of it may hold a reference,
    /// or be a function that's only good with references of a certain
    /// lifetime. Not if the regions are those a function type is generic
    /// over: `fn(&i64) -> i64` takes references of any lifetime.
    pub fn may_borrow(&self) -> bool {
        fn has_param(t: &Type) -> bool {
            matches!(t, Type::Param(_, _) | Type::Proj(..)) || t.parts().any(has_param)
        }
        !self.regions().is_empty() || has_param(self)
    }
}

impl Type {
    /// How many bytes a value of this type takes, if it's `Plain`, at its
    /// copy's types (lengths known): an integer's or a float's width, `usize`
    /// and `isize` `word` bytes, and an array its values' (lemma P1 of
    /// docs/113-plain.md).
    pub fn plain_size(&self, word: u64) -> Option<u64> {
        match self {
            Type::Int(t) => Some(t.bits().map_or(word, |b| u64::from(b / 8))),
            Type::Float(FloatTy::F32) => Some(4),
            Type::Float(FloatTy::F64) => Some(8),
            Type::Array(t, n) => match &**n {
                Type::Nat(n) => t.plain_size(word)?.checked_mul(*n),
                _ => None,
            },
            _ => None,
        }
    }

    /// Like `to_string`, but with the symbols of structs and enums rather
    /// than their names, so that two types of the same name show
    /// differently.
    ///
    /// Regions aren't shown: monomorphisation names copies with this, and
    /// a copy doesn't depend on them.
    pub fn symbols(&self) -> String {
        match self {
            Type::Fn(sig) => {
                let params: Vec<String> = sig.params.iter().map(Type::symbols).collect();
                let effects: Vec<String> = sig
                    .effects
                    .effect_items()
                    .iter()
                    .map(Type::symbols)
                    .collect();
                let effects = match &effects[..] {
                    [] => String::new(),
                    [one] => format!(" with {one}"),
                    all => format!(" with {{{}}}", all.join(", ")),
                };
                format!(
                    "fn({}) -> {}{effects}",
                    params.join(", "),
                    sig.ret.symbols()
                )
            }
            Type::Effects(items) => {
                let items: Vec<String> = items.iter().map(Type::symbols).collect();
                format!("{{{}}}", items.join(", "))
            }
            Type::Adt(name, _, args) if args.is_empty() => name.clone(),
            Type::Adt(name, _, args) => {
                let args: Vec<String> = args.iter().map(Type::symbols).collect();
                format!("{name}<{}>", args.join(", "))
            }
            Type::Ref(_, m, t) => format!("&{}{}", if *m { "mut " } else { "" }, t.symbols()),
            Type::Box(t) => format!("Box<{}>", t.symbols()),
            Type::Slice(t) => format!("[{}]", t.symbols()),
            Type::Array(t, n) => format!("[{}; {}]", t.symbols(), n.symbols()),
            Type::Tuple(ts) => {
                let ts: Vec<String> = ts.iter().map(Type::symbols).collect();
                format!("({})", ts.join(", "))
            }
            Type::Proj(t, tr, name) => format!("<{} as {tr}>::{name}", t.symbols()),
            Type::Opaque(name, _, args) => {
                let args: Vec<String> = args.iter().map(Type::symbols).collect();
                format!("{{{name}}}<{}>", args.join(", "))
            }
            t => t.to_string(),
        }
    }
}

/// An integer type: the integers from its least to its greatest. Every
/// operator on one gives the same number as in the integers, ℤ, or panics:
/// none wraps around (see docs/11-integers.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IntTy {
    I8,
    I16,
    I32,
    I64,
    Isize,
    U8,
    U16,
    U32,
    U64,
    Usize,
}

impl IntTy {
    pub const ALL: [IntTy; 10] = [
        IntTy::I8,
        IntTy::I16,
        IntTy::I32,
        IntTy::I64,
        IntTy::Isize,
        IntTy::U8,
        IntTy::U16,
        IntTy::U32,
        IntTy::U64,
        IntTy::Usize,
    ];

    pub fn name(self) -> &'static str {
        match self {
            IntTy::I8 => "i8",
            IntTy::I16 => "i16",
            IntTy::I32 => "i32",
            IntTy::I64 => "i64",
            IntTy::Isize => "isize",
            IntTy::U8 => "u8",
            IntTy::U16 => "u16",
            IntTy::U32 => "u32",
            IntTy::U64 => "u64",
            IntTy::Usize => "usize",
        }
    }

    /// The integer type called `name`, if there's one.
    pub fn named(name: &str) -> Option<IntTy> {
        IntTy::ALL.into_iter().find(|t| t.name() == name)
    }

    pub fn signed(self) -> bool {
        self < IntTy::U8
    }

    /// How many bits wide it is, unless it's `isize` or `usize`, whose
    /// size depends on the machine.
    pub fn bits(self) -> Option<u32> {
        Some(match self {
            IntTy::I8 | IntTy::U8 => 8,
            IntTy::I16 | IntTy::U16 => 16,
            IntTy::I32 | IntTy::U32 => 32,
            IntTy::I64 | IntTy::U64 => 64,
            IntTy::Isize | IntTy::Usize => return None,
        })
    }

    /// Its least and greatest values, unless it's `isize` or `usize`, whose
    /// size depends on the machine.
    pub fn range(self) -> Option<(i128, i128)> {
        let bits = self.bits()?;
        Some(match self.signed() {
            true => (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1),
            false => (0, (1i128 << bits) - 1),
        })
    }

    /// Its range on a 64-bit machine, which the interpreter is.
    pub fn range_64(self) -> (i128, i128) {
        self.range_at(64)
    }

    /// Its least and greatest values on a machine whose `usize` is `bits`
    /// bits, 32 or 64.
    pub fn range_at(self, bits: u32) -> (i128, i128) {
        match (self, bits) {
            (IntTy::Isize, 32) => IntTy::I32.range_at(bits),
            (IntTy::Usize, 32) => IntTy::U32.range_at(bits),
            (IntTy::Isize, _) => IntTy::I64.range_at(bits),
            (IntTy::Usize, _) => IntTy::U64.range_at(bits),
            (t, _) => t.range().expect("a fixed size"),
        }
    }

    /// "a `u8`", "an `i8`".
    pub fn a(self) -> String {
        match self.signed() {
            true => format!("an `{}`", self.name()),
            false => format!("a `{}`", self.name()),
        }
    }
}

/// A floating-point type: IEEE 754's binary32, `f32`, or binary64, `f64`.
/// Every operator rounds its exact result to the nearest value of the
/// type, ties to even, and none panics (see docs/101-floats.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FloatTy {
    F32,
    F64,
}

impl FloatTy {
    pub const ALL: [FloatTy; 2] = [FloatTy::F32, FloatTy::F64];

    pub fn name(self) -> &'static str {
        match self {
            FloatTy::F32 => "f32",
            FloatTy::F64 => "f64",
        }
    }

    /// The floating-point type called `name`, if there's one.
    pub fn named(name: &str) -> Option<FloatTy> {
        FloatTy::ALL.into_iter().find(|t| t.name() == name)
    }

    /// How many bits of its significand there are, the leading one
    /// included: every integer of at most this many bits is one of its
    /// values.
    pub fn precision(self) -> u32 {
        match self {
            FloatTy::F32 => 24,
            FloatTy::F64 => 53,
        }
    }

    /// "an `f32`".
    pub fn a(self) -> String {
        format!("an `{}`", self.name())
    }
}

/// Is `name` a built-in type's: an integer or floating-point type's,
/// `bool`, `char` or `str`?
pub fn is_builtin_type(name: &str) -> bool {
    IntTy::named(name).is_some()
        || FloatTy::named(name).is_some()
        || matches!(name, "bool" | "char" | "str")
}

/// "a `T`", or "an `i8`", "an `f64`": what a message says of a value of
/// type `t`.
pub fn a_value_of(t: &Type) -> String {
    match t {
        Type::Int(i) => i.a(),
        Type::Float(f) => f.a(),
        t => format!("a `{t}`"),
    }
}

/// `a, b, c`
pub fn comma_list<T: fmt::Display>(items: &[T]) -> String {
    let items: Vec<String> = items.iter().map(T::to_string).collect();
    items.join(", ")
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Type::Int(t) => f.write_str(t.name()),
            Type::Float(t) => f.write_str(t.name()),
            Type::Bool => f.write_str("bool"),
            Type::Char => f.write_str("char"),
            Type::Str => f.write_str("str"),
            Type::Unit => f.write_str("()"),
            Type::Never => f.write_str("!"),
            // Effects not worked out yet aren't shown: what's known is.
            Type::Fn(sig) => {
                write!(f, "fn({}) -> {}", comma_list(&sig.params), sig.ret)?;
                let known = Type::Effects(
                    (sig.effects.effect_items().iter())
                        .filter(|e| !matches!(e, Type::Var(_) | Type::Inferred(..)))
                        .cloned()
                        .collect(),
                );
                match known.is_no_effects() {
                    true => Ok(()),
                    false => write!(f, " with {}", effects_text(&known)),
                }
            }
            Type::Effects(items) => write!(f, "{{{}}}", comma_list(items)),
            // What it is isn't known yet, where this is shown: only in a
            // set of its own, as a function type shows only what's known.
            Type::Inferred(name, _) => write!(f, "{}'s effects", source_name(name)),
            Type::Alloc => f.write_str("alloc"),
            Type::Panic => f.write_str("panic"),
            Type::Unsafe => f.write_str("unsafe"),
            Type::Global => f.write_str("global"),
            // Its type parameters are those in scope where it's written,
            // which say nothing to a reader.
            Type::Adt(name, ..) if is_closure(name) => f.write_str("{closure}"),
            Type::Adt(name, regions, args) => {
                f.write_str(&source_name(name))?;
                // Lifetimes only if some were written.
                let mut all: Vec<String> = match regions.iter().all(hidden) {
                    true => Vec::new(),
                    false => regions.iter().map(Region::to_string).collect(),
                };
                all.extend(args.iter().map(Type::to_string));
                match all.is_empty() {
                    true => Ok(()),
                    false => write!(f, "<{}>", all.join(", ")),
                }
            }
            Type::Ref(r, m, t) => {
                f.write_str("&")?;
                if !hidden(r) {
                    write!(f, "{r} ")?;
                }
                if *m {
                    f.write_str("mut ")?;
                }
                write!(f, "{t}")
            }
            Type::Box(t) => write!(f, "Box<{t}>"),
            Type::Slice(t) => write!(f, "[{t}]"),
            Type::Array(t, n) => write!(f, "[{t}; {n}]"),
            Type::Tuple(ts) => write!(f, "({})", comma_list(ts)),
            Type::Nat(n) => write!(f, "{n}"),
            Type::Const(symbol) => f.write_str(&crate::check::source_name(symbol)),
            // `T::Item` is what's written, and says enough in a message.
            // Not `<F as FnOnce>::e`, what calls of `F` do: `F::e` written
            // is what `F`'s bound says they may do, which may be more
            // (docs/104-open-fn-bounds.md).
            Type::Proj(t, tr, name)
                if matches!(**t, Type::Param(_, _))
                    && !(tr == crate::traits::FN_ONCE && name == crate::traits::CALLS) =>
            {
                write!(f, "{t}::{name}")
            }
            Type::Proj(t, tr, name) => write!(f, "<{t} as {tr}>::{name}"),
            Type::Param(name, _) => f.write_str(name),
            // As written, which is where it's from: what it's at says little.
            Type::Opaque(name, ..) => f.write_str(opaque_text(name)),
            // Like Rust: "some type, not known yet".
            Type::Var(_) => f.write_str("_"),
        }
    }
}

/// The type and effect parameters of something generic, in order, as
/// type arguments for them are. Which kind each is was declared, with
/// `effect e` for an effect parameter, so it's known by the declaration,
/// never by how the name is spelled.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Params {
    names: Vec<String>,
    /// Which of `names` are effect parameters.
    effects: Vec<String>,
    /// Which of `names` are const parameters, standing for a length.
    consts: Vec<String>,
    /// Which of `names` are `unsized` type parameters, which may stand for
    /// `str` or a slice (see `Type::Param`).
    unsized_: Vec<String>,
}

impl Params {
    /// Type parameters `names`, of which `effects` are effect parameters.
    pub fn new(names: Vec<String>, effects: Vec<String>) -> Params {
        debug_assert!(effects.iter().all(|e| names.contains(e)));
        Params {
            names,
            effects,
            consts: Vec::new(),
            unsized_: Vec::new(),
        }
    }

    /// These, of which `consts` are const parameters too.
    pub fn with_consts(mut self, consts: Vec<String>) -> Params {
        debug_assert!(consts.iter().all(|c| self.names.contains(c)));
        self.consts = consts;
        self
    }

    /// These, of which `unsized_` are `unsized` type parameters too.
    pub fn with_unsized(mut self, unsized_: Vec<String>) -> Params {
        debug_assert!(unsized_.iter().all(|c| self.is_type(c)));
        self.unsized_ = unsized_;
        self
    }

    /// Only type parameters.
    pub fn types(names: Vec<String>) -> Params {
        Params::new(names, Vec::new())
    }

    /// Is `name` one of them, and an effect parameter?
    pub fn is_effect(&self, name: &str) -> bool {
        self.effects.iter().any(|e| e == name)
    }

    /// Is `name` one of them, and a const parameter?
    pub fn is_const(&self, name: &str) -> bool {
        self.consts.iter().any(|c| c == name)
    }

    /// Is `name` one of them, and an `unsized` type parameter?
    pub fn is_unsized(&self, name: &str) -> bool {
        self.unsized_.iter().any(|c| c == name)
    }

    /// Is `name` one of them, and the effect parameter of an `Fn` bound
    /// that says no `with`, `F::e`, which nothing writes, so no type
    /// arguments say (see `modules::Rewrite::open_effects`)? No name
    /// written can have a `::`.
    pub fn is_implicit(&self, name: &str) -> bool {
        self.is_effect(name) && name.contains("::")
    }

    /// How many type arguments written for them say: those that aren't
    /// `is_implicit`.
    pub fn written(&self) -> usize {
        self.names.iter().filter(|p| !self.is_implicit(p)).count()
    }

    /// Is `name` one of them, and a type parameter?
    pub fn is_type(&self, name: &str) -> bool {
        self.names.iter().any(|n| n == name) && !self.is_effect(name) && !self.is_const(name)
    }

    /// These, then `more`.
    pub fn concat(&self, more: &Params) -> Params {
        let mut p = self.clone();
        p.names.extend(more.names.iter().cloned());
        p.effects.extend(more.effects.iter().cloned());
        p.consts.extend(more.consts.iter().cloned());
        p.unsized_.extend(more.unsized_.iter().cloned());
        p
    }

    /// Adds a type parameter at the end.
    pub fn push_type(&mut self, name: String) {
        self.names.push(name);
    }

    /// Adds a type parameter at the front, as `Self` is for a trait's
    /// methods.
    pub fn insert_type(&mut self, name: String) {
        self.names.insert(0, name);
    }

    pub fn as_slice(&self) -> &[String] {
        &self.names
    }

    /// All but `name`.
    pub fn without(&self, name: &str) -> Params {
        let keep = |n: &&String| *n != name;
        Params {
            names: self.names.iter().filter(keep).cloned().collect(),
            effects: self.effects.iter().filter(keep).cloned().collect(),
            consts: self.consts.iter().filter(keep).cloned().collect(),
            unsized_: self.unsized_.iter().filter(keep).cloned().collect(),
        }
    }

    /// Those from the `n`th on.
    pub fn skip(&self, n: usize) -> Params {
        let names = self.names[n..].to_vec();
        let of = |kind: &[String]| kind.iter().filter(|e| names.contains(e)).cloned().collect();
        let (effects, consts, unsized_) = (of(&self.effects), of(&self.consts), of(&self.unsized_));
        Params {
            names,
            effects,
            consts,
            unsized_,
        }
    }

    /// Parameter `name` as a type argument: `Type::Param`, or, for an
    /// effect parameter, the set of just it, as effect arguments are always
    /// sets.
    pub fn arg(&self, name: &str) -> Type {
        match self.is_effect(name) {
            true => Type::Effects(vec![self.ty(name)]),
            false => self.ty(name),
        }
    }

    /// Parameter `name` as a type, `Type::Param`, of the kind it was
    /// declared: `unsized` or not.
    pub fn ty(&self, name: &str) -> Type {
        Type::Param(name.to_string(), self.is_unsized(name))
    }

    /// `ty` of each of them, renamed by `rename`, keeping its kind.
    pub fn tys_renamed(&self, rename: impl Fn(&str) -> String) -> Vec<Type> {
        (self.names.iter())
            .map(|p| Type::Param(rename(p), self.is_unsized(p)))
            .collect()
    }

    /// Each as a type argument, which makes something generic over them
    /// what it is.
    pub fn args(&self) -> Vec<Type> {
        self.names.iter().map(|p| self.arg(p)).collect()
    }
}

impl std::ops::Deref for Params {
    type Target = [String];

    fn deref(&self) -> &[String] {
        &self.names
    }
}

/// Is `symbol` a closure's type's? See `traits::ClosureDef`.
pub fn is_closure(symbol: &str) -> bool {
    symbol.starts_with("{closure#")
}

/// The symbol of the opaque type written as `text` at offset `at`: the
/// text, which is how it's shown, and where, which tells apart two written
/// the same.
pub fn opaque_symbol(text: &str, at: usize) -> String {
    format!("{text}#{at}")
}

/// How the opaque type of `symbol` is shown: as written.
pub fn opaque_text(symbol: &str) -> &str {
    symbol.rsplit_once('#').map_or(symbol, |(text, _)| text)
}

/// Is region `r` one that types are shown without? Those that nobody wrote.
fn hidden(r: &Region) -> bool {
    matches!(r, Region::Erased | Region::Var(_))
        || r.is_elided()
        || matches!(r, Region::Named(n) if n.starts_with("'^"))
}

/// The type of a function, which may be generic: `∀T. fn(T) -> T`
/// is `Scheme { params: ["T"], ty: fn(T) -> T }`. Each use of the function
/// *instantiates* it, picking a type for each parameter.
///
/// Only functions have schemes, and they're the only place a `∀` can be:
/// at the very front, around a whole function type. Everything else has a
/// plain `Type`, with no `∀` inside. That's *rank-1* (or *prenex*)
/// polymorphism (see docs/04-generics.md).
///
/// It's generic over lifetimes too: `fn first<'a>(x: &'a P) -> &'a i64`
/// has `lifetimes: ["'a"]`, as does `fn first(x: &P) -> &i64`, where
/// elision named it `'_0`. Type checking ignores those; the borrow checker
/// instantiates them at each use.
#[derive(Debug, Clone)]
pub struct Scheme {
    pub params: Params,
    pub lifetimes: Vec<String>,
    pub bounds: Vec<Bound>,
    /// The traits it needs its type parameters to implement: `T: Show` in
    /// `fn f<T: Show>`. Every use has to show they do, for the type
    /// arguments it picks.
    pub preds: Vec<Pred>,
    /// What its equality bounds say projections are: `(T::Item, i64)` for
    /// `fn f<T: Iter<Item = i64>>`. Every use has to show they are.
    pub eqs: Vec<(Type, Type)>,
    /// What its bounds say associated effects are at most: `(I::e,
    /// {alloc})` for `fn f<I: Iterator<e = {alloc}>>`. Every use has to
    /// show they are within it; inside, the projection stays itself, but
    /// it's within that (see docs/68.1-effect-bindings.md).
    pub effect_bounds: Vec<(Type, Type)>,
    pub ty: Type,
}

impl Scheme {
    /// A scheme with no parameters.
    pub fn mono(ty: Type) -> Scheme {
        Scheme {
            params: Params::default(),
            lifetimes: Vec::new(),
            bounds: Vec::new(),
            preds: Vec::new(),
            eqs: Vec::new(),
            effect_bounds: Vec::new(),
            ty,
        }
    }
}

/// The bits of the value of type `t` nearest to literal `text` (as the
/// lexer keeps it: digits, a fraction, an exponent), ties to even: IEEE
/// 754's rounding of a decimal, done once, from the decimal to `t`, never
/// through another type. `None` if that's an infinity: too big for `t`.
pub fn float_bits(text: &str, t: FloatTy) -> Option<u64> {
    match t {
        FloatTy::F32 => {
            let x: f32 = text.parse().expect("a float literal");
            x.is_finite().then(|| u64::from(x.to_bits()))
        }
        FloatTy::F64 => {
            let x: f64 = text.parse().expect("a float literal");
            x.is_finite().then(|| x.to_bits())
        }
    }
}
