//! Traits and impls as the checker understands them, and *trait
//! resolution*: working out whether a type implements a trait, and if so
//! with which impl. The checker uses it to check bounds, and
//! monomorphisation to find the method each call runs (see
//! docs/06-traits.md).
//!
//! A trait is a *predicate on types*: `T: Show` says that `T` is one of the
//! types with a `show`. An impl is a rule for proving it, maybe from other
//! predicates: `impl<T: Show> Show for Option<T>` says `Option<T>: Show` if
//! `T: Show`. That's Horn clauses, with types for terms, and resolution is
//! the search Prolog does: find the impl whose type matches, then prove what
//! it needs. Two rules keep that search simple, both checked where impls
//! are collected (see `check/traits.rs`):
//!
//! - *Coherence*: at most one impl can match any type, so there's never a
//!   choice to make, or to get wrong. Which impl a call runs doesn't depend
//!   on what else is in scope.
//! - *Termination*: what an impl needs is about smaller types than what it
//!   proves, or about the same type for a trait that can't lead back to it,
//!   so the search always ends.

use crate::error::Span;
use crate::types::{Bound, Region, Scheme, Subst, Type};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

/// `T: Show`: type `ty` implements trait `trait_name`. A bound says it's
/// so; an *obligation* is one the checker has to prove.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Pred {
    pub ty: Type,
    pub trait_name: String,
}

impl fmt::Display for Pred {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}: {}", self.ty, self.trait_name)
    }
}

/// `core::mem::Discard`: a type's values may be thrown away rather than
/// used up (see docs/06a.1-linear-types.md).
pub const DISCARD: &str = "core::mem::Discard";
/// `core::mem::DiscardWhen`: what `impl Discard for { v: T | .. }` is an
/// impl of. Its values that the refinement holds of may be dropped where
/// that's proved (see docs/80-discard-when.md). Never a bound.
pub const DISCARD_WHEN: &str = "core::mem::DiscardWhen";

/// Trait `tr` as messages name it: `DiscardWhen`, which no program can
/// write, is `Discard`, of a refined type.
pub fn shown_trait(tr: &str) -> &str {
    match tr == DISCARD_WHEN {
        true => DISCARD,
        false => tr,
    }
}
/// `core::mem::Copy`: a type's values are copied rather than moved, which
/// needs `Discard`.
pub const COPY: &str = "core::mem::Copy";
/// `core::mem::Plain`: a type's values are its bytes, every pattern of
/// them one, so C may be lent memory of it (see docs/113-plain.md). The
/// integers, the floats, and arrays of what's `Plain`; sealed.
pub const PLAIN: &str = "core::mem::Plain";
/// `core::sync::Send`: a type's values may be handed to another thread
/// (see docs/38-statics.md).
pub const SEND: &str = "core::sync::Send";
/// `core::sync::Sync`: a type's values may be shared with another thread,
/// by `&`: nothing in one changes through a `&` but atomically.
pub const SYNC: &str = "core::sync::Sync";
/// `core::cmp::Eq`, behind `==` and `!=`.
pub const EQ: &str = "core::cmp::Eq";
/// `core::cmp::Ord`, behind `<`, `<=`, `>` and `>=`. It isn't intrinsic:
/// core implements it, for the integers too.
pub const ORD: &str = "core::cmp::Ord";
/// `core::fmt::Debug`: a value written as text for whoever debugs the
/// program. Not built in: core implements it; `#[derive(Debug)]` has no
/// methods, and monomorphisation writes its `fmt` as glue (`mono::glue`).
pub const DEBUG: &str = "core::fmt::Debug";
/// `core::fmt::Write`, where `Debug::fmt` writes.
pub const WRITE: &str = "core::fmt::Write";
/// `core::num::Int`: only the integer types implement it, and it says the
/// arithmetic operators work on a type (see docs/11-integers.md).
pub const INT: &str = "core::num::Int";
/// `core::num::Float`: only `f32` and `f64` implement it, and it says the
/// arithmetic operators work on a type, as IEEE 754 says (see
/// docs/101-floats.md). Not intrinsic: core implements it, sealed.
pub const FLOAT: &str = "core::num::Float";
/// `core::num::Signed`, `Int`'s signed half.
pub const SIGNED: &str = "core::num::Signed";
/// `core::num::Unsigned`, `Int`'s unsigned half.
pub const UNSIGNED: &str = "core::num::Unsigned";
/// `core::ops::Fn`.
pub const FN: &str = "core::ops::Fn";
/// `core::ops::FnMut`.
pub const FN_MUT: &str = "core::ops::FnMut";
/// `core::ops::FnOnce`.
pub const FN_ONCE: &str = "core::ops::FnOnce";

/// The intrinsic traits: declared in core with `#[intrinsic]`, which the
/// checker gives impls of its own, as `Eq` to `i64`, and rules of its own,
/// as `Discard` to linear values. A program's trait of the same name is
/// another trait, with none of them.
pub const BUILTIN_TRAITS: &[&str] = &[
    COPY, DISCARD, EQ, FN, FN_MUT, FN_ONCE, INT, SIGNED, UNSIGNED, SEND, SYNC, PLAIN,
];

/// The traits `#[derive(..)]` can write an impl of. `Discard`, `Copy`,
/// `Send` and `Sync` can only be derived, never written, so whether a
/// type has one follows from its fields alone (the *markers*, `MARKERS`).
pub const DERIVABLE: &[&str] = &[COPY, DEBUG, DISCARD, EQ, ORD, SEND, SYNC];

/// Does trait `tr` have impls no program wrote a body of: the checker's
/// own (`BUILTIN_TRAITS`, and every derivable trait of a tuple), or one
/// `#[derive]` wrote? Their methods are glue, which monomorphisation
/// makes (`Mono::target`, which asserts it never makes any for another
/// trait); so what a law says of one of their methods couldn't be checked
/// of every body that runs (lemma L1 of docs/88-iterator-laws.md, H1 of
/// retrospective 16). Every trait `builtin_arm` has a rule for is one.
pub fn has_glue(tr: &str) -> bool {
    BUILTIN_TRAITS.contains(&tr) || DERIVABLE.contains(&tr)
}

/// The traits that are only ever derived or built in: what a proof of one
/// needs is only more of them, of the parts of the type (lemma D1 of
/// docs/17-retrospective-1.md, Y2 of docs/38-statics.md).
pub const MARKERS: &[&str] = &[COPY, DISCARD, SEND, SYNC];

/// The built-in traits no impl can add to: the integer types are all
/// there are, and generic code may count on what they have in common
/// (see docs/11-integers.md).
pub const SEALED_TRAITS: &[&str] = &[INT, SIGNED, UNSIGNED, PLAIN];

/// The *closed* traits: proving that a type implements one only ever
/// needs more of them, of its parts, never another trait. `Discard` and
/// `Copy` impls need only the same of their type parameters (a written
/// `Discard` is checked to, `Copy` is derived), the `Fn` traits are the
/// checker's, the integer traits need nothing, and `Plain` needs only
/// `Plain` of an array's values. So an impl's bound on
/// what isn't a part of its type may be of one of these, and no other (see
/// `Checker::closed_bounds` and docs/29-closed-and-sealed-traits.md).
pub const CLOSED_TRAITS: &[&str] = &[
    DISCARD, COPY, SEND, SYNC, FN, FN_MUT, FN_ONCE, INT, SIGNED, UNSIGNED, PLAIN,
];

/// The traits of what can be called: `F: Fn(i64) -> i64` says a value of
/// type `F` can be called with an `i64`, giving an `i64`. Functions and
/// closures implement them, and nothing else can (see
/// docs/06c-closures.md). Each is stronger than the next: `trait Fn:
/// FnMut` and `trait FnMut: FnOnce`.
pub const FN_TRAITS: &[&str] = &[FN, FN_MUT, FN_ONCE];

/// The associated type of `FnOnce` that a bound like `Fn(i64) -> i64`
/// says is `fn(i64) -> i64`: what a call takes and gives. Its name can't
/// be written, so only such bounds can say what it is.
pub const SIG: &str = "(signature)";

/// The associated effect of `FnOnce`, `F::e`: what a call of an `F` does,
/// the effects of its `SIG`. A bound with no `with` leaves it open, so a
/// function generic in `F` has it where it calls one (see
/// docs/104-open-fn-bounds.md).
pub const CALLS: &str = "e";

/// The traits `core::prelude` brings in, which messages name by their
/// names alone (see `Traits::shorten`).
const PRELUDE_TRAITS: &[&str] = &[
    "core::iter::Iterator",
    "core::iter::IntoIterator",
    COPY,
    DISCARD,
    EQ,
    FN_MUT,
    FN_ONCE,
    FN,
    INT,
    ORD,
    SEND,
    SIGNED,
    SYNC,
    UNSIGNED,
];

/// How a call of a callable value gets at it: `Fn` borrows it, `FnMut`
/// borrows it mutably, and `FnOnce` takes it. In that order, each allows
/// fewer calls than the one before, and needs less of the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FnKind {
    Fn,
    FnMut,
    FnOnce,
}

impl FnKind {
    pub fn name(self) -> &'static str {
        match self {
            FnKind::Fn => FN,
            FnKind::FnMut => FN_MUT,
            FnKind::FnOnce => FN_ONCE,
        }
    }

    pub fn of(trait_name: &str) -> Option<FnKind> {
        match trait_name {
            FN => Some(FnKind::Fn),
            FN_MUT => Some(FnKind::FnMut),
            FN_ONCE => Some(FnKind::FnOnce),
            _ => None,
        }
    }
}

/// What a closure that captures is, as a type: a struct of what it
/// captures, with an impl of the `Fn` traits whose body is the closure's.
/// Its type is `Type::Adt` of its symbol, with every type parameter in
/// scope where it's written for type arguments, and a lifetime for each
/// region in its captures' types and its signature, which are its
/// lifetime parameters. It's the same type each time the closure
/// expression runs, as a struct is, but for those regions.
#[derive(Debug, Clone)]
pub struct ClosureDef {
    /// The type and effect parameters in scope where it's written.
    pub params: crate::types::Params,
    /// Its lifetime parameters: none until its captures are worked out,
    /// at the end of the function it's in.
    pub lifetimes: Vec<String>,
    /// What it takes and gives, mentioning `params` and `lifetimes`.
    pub sig: crate::types::FnType,
    /// Which of the `Fn` traits it implements, the strongest: worked out
    /// with its captures.
    pub kind: Option<FnKind>,
    /// What it captures, in order: each variable's name, and the type of
    /// the field it's in, a reference to it or its value.
    pub fields: Vec<(String, Type)>,
    /// The lambda that makes it.
    pub lambda: crate::ast::NodeId,
}

impl ClosureDef {
    /// Its fields' types at type `t`, which is it.
    pub fn fields_at(&self, t: &Type) -> Vec<Type> {
        let s = self.subst(t);
        self.fields.iter().map(|(_, f)| s.apply(f)).collect()
    }

    /// Its signature at type `t`, which is it.
    pub fn sig_at(&self, t: &Type) -> Type {
        self.subst(t).apply(&Type::Fn(self.sig.clone()))
    }

    fn subst(&self, t: &Type) -> Subst {
        let Type::Adt(_, regions, args) = t else {
            unreachable!("a closure type is a struct's")
        };
        let s = Subst::new(&self.params, args);
        match regions.len() == self.lifetimes.len() {
            true => s.with_regions(&self.lifetimes, regions),
            false => s,
        }
    }
}

/// What an opaque type, `impl Fn(i64) -> i64` in a function's return type,
/// is (see `Type::Opaque`). Its type is generic over every lifetime and type
/// parameter of the function, as the hidden type it stands for may mention
/// any of them; it's *invariant* in each, as how the hidden type uses them
/// isn't for the rest of the program to know.
///
/// Everywhere but in the function, it's like a type parameter whose bounds
/// are its `preds` and `eqs`: it implements what they say, and the impls
/// that apply to any type that does (blanket impls), and nothing else. Its
/// hidden type was checked to implement what they say, under the
/// function's bounds, so monomorphisation, which replaces it with that,
/// finds the same impls: by coherence, a blanket impl that applies to it is
/// the only impl of its trait.
#[derive(Debug, Clone)]
pub struct OpaqueDef {
    /// The function it's the return type of, by symbol, and by name.
    pub owner: String,
    pub owner_name: String,
    /// The function's type and lifetime parameters, the elided ones too.
    pub params: crate::types::Params,
    pub lifetimes: Vec<String>,
    /// What it implements, on itself as `generic` or on projections of
    /// that, mentioning `params` and `lifetimes`.
    pub preds: Vec<Pred>,
    /// What its equality bounds say, like `(<Self as Iter>::Item, i64)`,
    /// with `generic` for `Self`.
    pub eqs: Vec<(Type, Type)>,
    /// What its bounds say its associated effects are at most, like
    /// `(<Self as Iterator>::e, {})`, with `generic` for `Self`: what's
    /// known of them outside (see `Scheme::effect_bounds`).
    pub effect_bounds: Vec<(Type, Type)>,
    /// The type it stands for, mentioning `params`, once the function's
    /// body is checked. Its regions don't matter: monomorphisation
    /// ignores them, and the borrow checker of the function's body makes
    /// its own.
    pub hidden: Option<Type>,
    /// Where it's written.
    pub span: Span,
}

impl OpaqueDef {
    /// Its type with the function's parameters as arguments, as the
    /// function sees it.
    pub fn generic(&self, symbol: &str) -> Type {
        Type::Opaque(
            symbol.to_string(),
            self.lifetimes.iter().cloned().map(Region::Named).collect(),
            self.params.iter().map(|p| self.params.ty(p)).collect(),
        )
    }

    /// What its parameters are at type `t`, which is it.
    pub fn subst(&self, t: &Type) -> Subst {
        let Type::Opaque(_, regions, args) = t else {
            unreachable!("`{t}` isn't an opaque type")
        };
        let s = Subst::new(&self.params, args);
        match regions.len() == self.lifetimes.len() {
            true => s.with_regions(&self.lifetimes, regions),
            false => s,
        }
    }

    /// Its hidden type at type `t`, which is it.
    pub fn hidden_at(&self, t: &Type) -> Type {
        let hidden = self
            .hidden
            .as_ref()
            .expect("the hidden type is known by now");
        self.subst(t).apply(hidden)
    }
}

/// A trait.
#[derive(Debug, Clone)]
pub struct TraitDef {
    /// Where its name is declared, unless it's built in.
    pub span: Option<Span>,
    /// Its supertraits, as written.
    pub supers: Vec<String>,
    /// Its associated types.
    pub assoc: Vec<AssocDecl>,
    pub methods: Vec<MethodDef>,
    /// What it says of its supertraits' methods, and of others' it's
    /// written with (docs/88-iterator-laws.md).
    pub laws: Vec<LawDef>,
}

/// `law fn next(&mut self) -> ..;` in trait `S`: a contract on method
/// `name` of trait `of`, a supertrait of `S`'s, or, if it's `conditional`,
/// one its `where Self: P` names. Every type implementing `S` (and `of`)
/// keeps it: each impl of `S` is checked to, against the body of the
/// type's impl of `of`'s method, under both impls' bounds (lemma L1 of
/// docs/88-iterator-laws.md), and every call of that method where its
/// `Self` implements `S` learns it.
#[derive(Debug, Clone)]
pub struct LawDef {
    pub name: String,
    /// Its own symbol, `<S>::law::next`, under which its contract is kept,
    /// as a method's is under the method's.
    pub symbol: String,
    /// The trait whose method it's of.
    pub of: String,
    /// That method's symbol, `<Iterator>::next`.
    pub method: String,
    /// Is `of` written in its `where`, not one of the trait's supertraits?
    pub conditional: bool,
    /// Generic over `Self` first, then the method's own type parameters,
    /// with `Self: S` first among its bounds, then `Self: of` if it's
    /// conditional: the method's, at those.
    pub scheme: Scheme,
    pub span: Span,
    /// The package it's in, by its root module: its impls' obligations
    /// are checked there, and later ones' where they are.
    pub package: usize,
}

/// An associated type of a trait: `type Item: Discard;`.
#[derive(Debug, Clone)]
pub struct AssocDecl {
    pub name: String,
    /// Is it an associated effect, declared `effect e;`, rather than a
    /// type?
    pub effect: bool,
    /// The traits every impl's type for it must implement, as written:
    /// generic code may assume it does.
    pub bounds: Vec<String>,
    pub span: Span,
}

/// A method of a trait.
#[derive(Debug, Clone)]
pub struct MethodDef {
    pub name: String,
    /// What a call of it names, whichever type it's for: `<Show>::show`.
    /// Monomorphisation finds the impl's method from it.
    pub symbol: String,
    /// Generic over `Self` first, then the method's own type parameters,
    /// with `Self: Trait` among its bounds: `∀Self. Self: Show ⇒ fn(&Self)`.
    pub scheme: Scheme,
    /// Does it have a default body?
    pub provided: bool,
    /// Does it take `self`, `&self` or `&mut self`?
    pub receiver: bool,
    /// Where its name is declared, unless it's built in.
    pub span: Option<Span>,
    /// Where its effects are, or would be, written, `with ..`, with each
    /// effect as written, unless it's built in: for a fix that adds more.
    pub effects_at: Option<(Span, Vec<String>)>,
}

/// How many projections deep `Projections::guarded_set` takes a set apart.
const GUARDED_DEPTH: usize = 8;

/// A set of effects as each copy where it's said has it
/// (`Projections::guarded_set`).
#[derive(Debug, Clone, Default)]
pub struct GuardedSet {
    /// What it may have at some copy: each of its items, and what each
    /// projection in it that hangs on a bound may be.
    pub upper: Vec<Type>,
    /// The atoms it has at every copy.
    pub always: Vec<Type>,
    /// Each atom it has only where some of these bounds don't hold: a copy
    /// whose types meet all of them hasn't.
    pub guarded: Vec<(Type, Vec<Pred>)>,
}

/// An atom of an impl's associated effect that it has only where a bound
/// doesn't hold: `panic unless I: BoundedIterator` in `effect e = {I::e,
/// panic unless I: BoundedIterator}` (docs/96-associated-effects-unless.md).
#[derive(Debug, Clone, PartialEq)]
pub struct AssocUnless {
    /// The associated effect's name.
    pub name: String,
    /// `panic`, `alloc` or `global`.
    pub atom: Type,
    /// The bound, on the impl's parameters.
    pub pred: Pred,
}

/// An impl, of a trait or inherent.
#[derive(Debug, Clone)]
pub struct ImplDef {
    /// From the `impl` to the type it's for: where to point at it. For a
    /// derived impl, the `derive`.
    pub span: Span,
    pub trait_name: Option<String>,
    /// Its type and lifetime parameters, and the lifetime bounds on them.
    pub params: crate::types::Params,
    pub lifetimes: Vec<String>,
    pub bounds: Vec<Bound>,
    /// The type it's for, which mentions `params`.
    pub self_ty: Type,
    /// What it needs, on `params`: `T: Show` in `impl<T: Show> ..`.
    pub preds: Vec<Pred>,
    /// What its equality bounds say, like `(T::Item, i64)`.
    pub eqs: Vec<(Type, Type)>,
    /// What its bounds say associated effects are at most, like `(I::e,
    /// {})` (see `Scheme::effect_bounds`).
    pub effect_bounds: Vec<(Type, Type)>,
    /// What it says each of the trait's associated types is, by name, as
    /// written, mentioning `params` and `lifetimes`. An associated effect
    /// with an atom it has `unless` a bound holds has that atom here, as
    /// it does where the bound doesn't: `assoc_unless` says which.
    pub assoc: Vec<(String, Type)>,
    /// The atoms of its associated effects it has only where a bound
    /// doesn't hold, `effect e = {I::e, panic unless I: BoundedIterator}`
    /// (docs/96-associated-effects-unless.md): `project` decides each.
    pub assoc_unless: Vec<AssocUnless>,
    /// The methods it defines, by name, with their symbols.
    pub methods: Vec<(String, String)>,
    /// Made by a `#[derive(..)]`, rather than written?
    pub derived: bool,
    /// For an inherent impl of a type built into the language that a
    /// library other than core writes, as alloc's `impl str` with
    /// `replace`: that library's root module. Its methods are found only
    /// after the type's own, core's, and the traits in scope, and only in a
    /// package that lists the library (docs/126-strings.md).
    pub library: Option<usize>,
}

impl ImplDef {
    /// `Show for Option<T>`, or `Option<T>` for an inherent impl.
    pub fn header(&self) -> String {
        match &self.trait_name {
            Some(t) => format!("{t} for {}", self.self_ty),
            None => self.self_ty.to_string(),
        }
    }

    /// What holds inside it, its methods' bodies and signatures: its
    /// equality bounds, and that its trait's associated types of its own
    /// type are what it says, `<Self as Tr>::A = ..` with `Self` its type.
    /// That's news only when the type is a type parameter, as in `impl<T:
    /// Int> Tr for T`, whose projections `normalise` leaves rigid.
    ///
    /// Sound: the impl's methods are checked assuming its bounds, and at
    /// every type arguments that meet them, coherence makes it the one impl
    /// of the trait for its type, so `normalise` after monomorphisation
    /// gives the same type.
    ///
    /// Not an associated effect with an atom it has `unless` a bound holds:
    /// that's its binding only where the bound is decided, which `project`
    /// does. Inside the impl the bound may hold of some copies and not
    /// others, so there `<Self as Tr>::e` stays itself (lemma A3 of
    /// docs/96-associated-effects-unless.md): were it its binding with
    /// every atom, `with Self::e` would let a body panic in a copy whose
    /// `Self::e` has no `panic`.
    pub fn local_eqs(&self) -> Vec<(Type, Type)> {
        let mut eqs = self.eqs.clone();
        if let Some(tr) = &self.trait_name {
            for (name, rhs) in &self.assoc {
                if self.assoc_unless.iter().any(|g| g.name == *name) {
                    continue;
                }
                let lhs = Type::Proj(Box::new(self.self_ty.clone()), tr.clone(), name.clone());
                eqs.push((lhs, rhs.clone()));
            }
        }
        eqs
    }
}

/// Impls, in order, and which of them are of each trait, once that's
/// asked: forgotten whenever they change, which goes through `deref_mut`.
#[derive(Debug, Clone, Default)]
pub struct Impls {
    list: Vec<ImplDef>,
    by_trait: std::sync::OnceLock<ByTrait>,
}

/// The indices of the impls of each trait, in order, and of the inherent
/// ones.
#[derive(Debug, Clone, Default)]
struct ByTrait {
    of: HashMap<String, Vec<usize>>,
    inherent: Vec<usize>,
}

impl Impls {
    /// The indices of the impls of `tr`, or of the inherent ones for
    /// `None`, in order.
    pub fn of(&self, tr: Option<&str>) -> &[usize] {
        let by_trait = self.by_trait.get_or_init(|| {
            let mut by = ByTrait::default();
            for (i, d) in self.list.iter().enumerate() {
                match &d.trait_name {
                    Some(t) => by.of.entry(t.clone()).or_default().push(i),
                    None => by.inherent.push(i),
                }
            }
            by
        });
        match tr {
            Some(t) => by_trait.of.get(t).map_or(&[], Vec::as_slice),
            None => &by_trait.inherent,
        }
    }

    /// The impls of `tr`, or the inherent ones for `None`, in order, with
    /// their indices.
    pub fn of_trait<'a>(
        &'a self,
        tr: Option<&str>,
    ) -> impl Iterator<Item = (usize, &'a ImplDef)> + 'a {
        self.of(tr).iter().map(|&i| (i, &self.list[i]))
    }
}

impl std::ops::Deref for Impls {
    type Target = Vec<ImplDef>;

    fn deref(&self) -> &Vec<ImplDef> {
        &self.list
    }
}

impl std::ops::DerefMut for Impls {
    fn deref_mut(&mut self) -> &mut Vec<ImplDef> {
        self.by_trait.take();
        &mut self.list
    }
}

impl<'a> IntoIterator for &'a Impls {
    type Item = &'a ImplDef;
    type IntoIter = std::slice::Iter<'a, ImplDef>;

    fn into_iter(self) -> Self::IntoIter {
        self.list.iter()
    }
}

impl FromIterator<ImplDef> for Impls {
    fn from_iter<I: IntoIterator<Item = ImplDef>>(iter: I) -> Impls {
        Impls {
            list: iter.into_iter().collect(),
            by_trait: std::sync::OnceLock::new(),
        }
    }
}

/// Every trait and impl in a program, the built-in ones too.
#[derive(Debug, Clone, Default)]
pub struct Traits {
    pub traits: HashMap<String, TraitDef>,
    pub impls: Impls,
    /// Every closure that captures, by its symbol.
    pub closures: HashMap<String, ClosureDef>,
    /// Every opaque type, by its symbol.
    pub opaques: HashMap<String, OpaqueDef>,
    /// The sealed traits: only their own packages implement them, so
    /// their impls, all known wherever they can be named, are all there
    /// will ever be (see `refuted`).
    pub sealed: HashSet<String>,
}

/// How a type implements a trait.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// It's built into the language, like `i64: Eq`.
    Builtin,
    /// By the impl at this index in `Traits::impls`, at these type
    /// arguments.
    Impl(usize, Vec<Type>),
    /// A bound says so: `T: Show` in `fn f<T: Show>`.
    Assumed,
}

impl Traits {
    /// Does struct or enum `symbol` have a `discard` of its own: an impl of
    /// `Discard` that's written, not derived? Then dropping a value of it
    /// calls that, which may do anything a total function may, so only its
    /// module may skip it, by taking a value apart (lemma D4 of
    /// docs/20-destructors.md).
    pub fn own_discard(&self, symbol: &str) -> bool {
        self.impls.iter().any(|d| {
            !d.derived
                && d.trait_name.as_deref() == Some(DISCARD)
                && matches!(&d.self_ty, Type::Adt(s, ..) if s == symbol)
        })
    }

    /// Does struct or enum `symbol` have an impl of `Discard` for a
    /// refined type (`DiscardWhen`)? Then dropping a value of it may call
    /// that impl's `discard`, which may do what any of its own may: read
    /// what its references point to, or write behind a `&mut` in it
    /// (lemma W6 of docs/80-discard-when.md).
    pub fn when_discard(&self, symbol: &str) -> bool {
        self.impls
            .of_trait(Some(DISCARD_WHEN))
            .any(|(_, d)| matches!(&d.self_ty, Type::Adt(s, ..) if s == symbol))
    }

    /// `text`, a message, with each trait the prelude brings in named by
    /// its name, as a program writes it, rather than by its symbol:
    /// `Discard`, not `core::mem::Discard`. Not if another trait has that
    /// name, as a program's own `Eq` does: then the two need telling apart.
    pub fn shorten(&self, text: &str) -> String {
        let mut text = text.to_string();
        for symbol in PRELUDE_TRAITS {
            let name = symbol.rsplit("::").next().expect("a path");
            let clash =
                (self.traits.keys()).any(|k| k != symbol && k.rsplit("::").next() == Some(name));
            if clash {
                continue;
            }
            // Not where a longer name starts with it: `core::cmp::Ord`, and
            // not the start of `core::cmp::Ordering`.
            let mut parts = text.split(symbol);
            let mut short = parts.next().expect("a part").to_string();
            for part in parts {
                let ends = !part.starts_with(|c: char| c.is_alphanumeric() || c == '_');
                short.push_str(if ends { name } else { symbol });
                short.push_str(part);
            }
            text = short;
        }
        text
    }

    /// No traits yet: even the intrinsic ones are core's, declared
    /// there.
    pub fn new() -> Traits {
        let traits = HashMap::new();
        Traits {
            traits,
            impls: Impls::default(),
            closures: HashMap::new(),
            opaques: HashMap::new(),
            sealed: HashSet::new(),
        }
    }

    /// The traits that `T: name` implies, `name` first: it, its
    /// supertraits, theirs, and so on. A bound `T: Ord` gives `T` the
    /// methods of `Eq` too, if `Ord: Eq`.
    pub fn implied(&self, name: &str) -> Vec<String> {
        implied(&self.traits, name)
    }

    /// The trait among `tr` and its supertraits with an associated type
    /// `name`, if exactly one has: `T::Item` for `T: tr` means it's that
    /// one's. More than one, all of them, for saying so.
    pub fn assoc_owner(&self, tr: &str, name: &str) -> Vec<String> {
        self.implied(tr)
            .into_iter()
            .filter(|t| self.traits[t].assoc.iter().any(|a| a.name == name))
            .collect()
    }

    /// The method `name` of trait `tr`, if it has one.
    pub fn method(&self, tr: &str, name: &str) -> Option<&MethodDef> {
        self.traits.get(tr)?.methods.iter().find(|m| m.name == name)
    }

    /// The impl of `tr` (or an inherent one, for `None`) whose type matches
    /// `ty`, and that isn't ruled out there, with what its type parameters
    /// are for it to (see `select`).
    ///
    /// At a type that may yet become another, with a type parameter, a
    /// projection or an opaque type in it, an impl whose type matches is
    /// the one there only if no other impl's type could match what it
    /// becomes (`alone`), or else if its bounds hold, with no bounds in
    /// scope (lemma R1 of docs/73-for-over-collections.md): otherwise none
    /// is said to be.
    pub fn select(
        &self,
        ty: &Type,
        tr: Option<&str>,
        local: &[(Type, Type)],
    ) -> Option<(usize, Vec<Type>)> {
        let anon = self.anon();
        let (i, args) = select(&self.impls, &anon, ty, tr, local)?;
        match tr {
            Some(_) if !alone(&self.impls, &anon, i, ty) && has_var(ty) => None,
            Some(tr) if !alone(&self.impls, &anon, i, ty) => {
                match implements_at(&self.impls, &anon, local, ty, tr, 0) {
                    Ok(Source::Impl(i, args)) => Some((i, args)),
                    _ => None,
                }
            }
            _ => Some((i, args)),
        }
    }

    /// As `select`, of a type that may have effects still to come in it
    /// (`Type::Inferred`, of a function whose effects are being inferred
    /// with those of the function this is asked in): what `select` says of
    /// it at whatever they turn out to be, an impl with its type arguments
    /// as they are until then, or none; or `ToCome`, if that's known only
    /// once they are.
    ///
    /// An impl for a function's type is found by its effects
    /// (docs/81-contradictions-and-fn-types.md), so what `select` says of
    /// such a type now may not be what it says then: an impl whose type
    /// says which effects, or the same ones twice, matches only once
    /// they're known. A set with some still to come may be any set, which
    /// `unify` takes it for (lemma F2b there): so what `select` finds now
    /// is the impl then if no other impl's type could match what the type
    /// becomes, and it has none then if no impl's could (lemma E1 of
    /// docs/82-item-invariants.md).
    pub fn select_ahead(
        &self,
        ty: &Type,
        tr: &str,
        local: &[(Type, Type)],
    ) -> Result<Option<(usize, Vec<Type>)>, ToCome> {
        let found = self.select(ty, Some(tr), local);
        if !to_come(ty) {
            return Ok(found);
        }
        let anon = self.anon();
        let mut vars = Vec::new();
        let general = generalised(ty, &mut vars);
        let but = found.as_ref().map(|(i, _)| *i);
        match no_other(&self.impls, &anon, Some(tr), but, &general, &vars) {
            true => Ok(found),
            false => Err(ToCome),
        }
    }

    /// Does `ty` implement `tr`, given that the bounds `env` hold? `ty`
    /// must have no type variables in it. `env` is bounds on type
    /// parameters and projections, and, in an impl's method with a `where`
    /// clause, on the impl's type: those hold there even if they're false,
    /// as no call of the method can then prove them, and it never runs, so
    /// monomorphisation never asks.
    ///
    /// Monomorphisation asks it again, with no bounds, of the types each
    /// copy is at (`mono::Cx::target`), and expects the same answer as the
    /// checker got with bounds. That holds as every obligation was proved
    /// with the bounds in scope, and every impl, derived ones too, needs
    /// exactly its `preds`: a derived impl that needed less than its
    /// fields do (`Checker::derive`) would pass here and fail there. One
    /// whose bounds are written, `#[derive(Discard where T: Discard)]`,
    /// needs those, which were checked to give what its fields need. Which
    /// module anything is in doesn't matter here: modules decide which
    /// names are in scope, never which impl applies (lemma M3 of
    /// docs/06d-modules.md). If it doesn't, the obligation
    /// that fails, at the bottom of the search: for `Option<fn()>: Eq`,
    /// `fn(): Eq`.
    ///
    /// A rigid projection, like `T::Item`, implements what a bound in
    /// `env` says it does, and what the trait declares of it: `type Item:
    /// Discard;` says every impl's `Item` does, which each impl was checked
    /// for (`Checker::assoc_bounds`). Monomorphisation, where it's what it
    /// stands for, gets the same answer: a bound on it was proved of that
    /// by each caller, and the declaration of every impl's. `eqs` are the
    /// equality bounds in scope, for an impl that has some of its own,
    /// which hold by normalising, the same before and after substitution
    /// (see `Projections`). `ty` must be normalised as far as it goes.
    ///
    /// A type parameter or a rigid projection also implements what a
    /// blanket impl gives it, where that impl's bounds hold of it (rule R
    /// of docs/73-for-over-collections.md): at every type it's used at,
    /// they hold, so by coherence that impl is the one monomorphisation
    /// finds (lemma R1). What a bound says comes first, giving `Assumed`
    /// (lemma R2).
    ///
    /// An opaque type implements what its bounds say, and what blanket
    /// impls give that, as a rigid projection does; monomorphisation asks
    /// of its hidden type, which was checked to implement its bounds with
    /// the bounds of the function it's from, and gets the same answer (see
    /// `matches`).
    pub fn implements(
        &self,
        ty: &Type,
        tr: &str,
        env: &[Pred],
        eqs: &[(Type, Type)],
    ) -> Result<Source, Pred> {
        implements_at(&self.impls, &self.anon_in(env), eqs, ty, tr, 0)
    }

    /// Can `ty` never implement `tr`, whatever the types and the effects in
    /// it that aren't known yet turn out to be? No closure is an
    /// `Iterator`, nothing but a function, a closure or a reference to one
    /// is an `Fn`, and of any other trait no impl could be for it
    /// (`refuted`). So that's said before what a closure captures or does
    /// is known, as what comes next takes it to hold.
    pub fn never(&self, ty: &Type, tr: &str) -> bool {
        let mut head = ty;
        while let Type::Ref(_, _, inner) = head {
            head = inner;
        }
        match head {
            Type::Param(..) | Type::Var(_) | Type::Proj(..) | Type::Opaque(..) => false,
            Type::Adt(symbol, ..) if crate::types::is_closure(symbol) => {
                matches!(ty, Type::Adt(..)) && !closures_may(tr)
            }
            head if FnKind::of(tr).is_some() => !matches!(head, Type::Fn(_)),
            _ => {
                let general = generalised(ty, &mut Vec::new());
                refuted(
                    &self.impls,
                    &self.sealed,
                    &Knowable::Closed,
                    &general,
                    tr,
                    0,
                )
            }
        }
    }

    /// The closures, opaque types and traits, for normalising, with no
    /// bounds in scope.
    pub fn anon(&self) -> Anon<'_> {
        self.anon_in(&[])
    }

    /// The same, with bounds `env` in scope.
    pub fn anon_in<'a>(&'a self, env: &'a [Pred]) -> Anon<'a> {
        Anon {
            closures: &self.closures,
            opaques: &self.opaques,
            sealed: &self.sealed,
            defs: &self.traits,
            env,
        }
    }
}

/// The traits that `T: name` implies, `name` first, by the traits `defs`
/// (see `Traits::implied`).
pub fn implied(defs: &HashMap<String, TraitDef>, name: &str) -> Vec<String> {
    let mut out = vec![name.to_string()];
    let mut i = 0;
    while i < out.len() {
        if let Some(t) = defs.get(&out[i]) {
            for s in &t.supers {
                if !out.contains(s) {
                    out.push(s.clone());
                }
            }
        }
        i += 1;
    }
    out
}

/// The impl of `tr` (or an inherent one, for `None`) whose type matches
/// `ty`, and that isn't ruled out there, with what its type parameters are
/// for it to. Coherence makes that at most one: where two impls' types
/// could be the same, one of them needs, there, what no impl could give
/// (`refuted`), and that stays so of every type the matched one becomes
/// (lemma N2 of docs/73-for-over-collections.md). So with two headers
/// matching, the one ruled out is passed over. That's only looked for
/// when two do, as it costs: one that's the only match is the impl, if
/// any is, and proving its bounds says whether it is. A bound of a sealed
/// trait is looked at anyway, being cheap (lemma S2 of
/// docs/29-closed-and-sealed-traits.md). Inherent impls may overlap: the
/// first that matches.
///
/// A type parameter, a projection or an opaque type matches only a header
/// that's a bare parameter, a blanket impl's, of which a trait has one at
/// most: two always overlap, at a parameter, which nothing is known of.
pub fn select(
    impls: &Impls,
    anon: &Anon,
    ty: &Type,
    tr: Option<&str>,
    local: &[(Type, Type)],
) -> Option<(usize, Vec<Type>)> {
    let mut found: Vec<(usize, Vec<Type>)> = (impls.of_trait(tr))
        .filter_map(|(i, d)| {
            let mut found = HashMap::new();
            if !matches(&d.self_ty, ty, &d.params, &mut found) {
                return None;
            }
            let args = impl_args(d, &found, impls, anon, local)?;
            (!sealed_refutes(d, &args, impls, anon.sealed)).then_some((i, args))
        })
        .collect();
    if tr.is_some() && found.len() > 1 {
        found.retain(|(i, args)| !refutes(&impls[*i], args, impls, anon, local));
        // Coherence leaves one; if it didn't, none is chosen.
        if found.len() > 1 {
            return None;
        }
    }
    found.into_iter().next()
}

/// Is impl `i`, whose type matches `ty`, the only impl of its trait whose
/// type could match any type `ty` becomes? So when `ty` has no type
/// parameter, projection or opaque type in it, which monomorphisation
/// replaces, or when no other impl's type unifies with it, those taken as
/// variables, but for one that needs, there, what no impl could give
/// (`refuted`). Then it's the impl at every type `ty` becomes, whether its
/// bounds hold or not; else only where they hold (lemma R1 of
/// docs/73-for-over-collections.md): before step 73, when bounds never
/// kept two impls apart but for sealed ones, a match was always alone.
fn alone(impls: &Impls, anon: &Anon, i: usize, ty: &Type) -> bool {
    let mut vars = Vec::new();
    let general = generalised(ty, &mut vars);
    let tr = impls[i].trait_name.as_deref();
    vars.is_empty() || no_other(impls, anon, tr, Some(i), &general, &vars)
}

/// Could no impl of `tr`, other than `but`, be for a type `general`
/// becomes, with `vars` in it any types: is each one's type apart from it,
/// or does each need, where they meet, what no impl could give (`refuted`)?
fn no_other(
    impls: &Impls,
    anon: &Anon,
    tr: Option<&str>,
    but: Option<usize>,
    general: &Type,
    vars: &[String],
) -> bool {
    (impls.of_trait(tr))
        .filter(|(j, _)| Some(*j) != but)
        .all(|(_, d)| {
            // Most impls' types are apart from it at a glance, which spares
            // renaming them to see.
            if !may_unify(&d.self_ty, general) {
                return true;
            }
            let renamed: Vec<Type> = d.params.tys_renamed(|p| format!("{p}~"));
            let sub = Subst::new(&d.params, &renamed);
            let header = sub.apply(&d.self_ty);
            let mut params = vars.to_vec();
            params.extend(d.params.iter().map(|p| format!("{p}~")));
            let Some(mgu) = unifier(&header, general, &params) else {
                return true;
            };
            d.preds.iter().any(|p| {
                let t = unified(&sub.apply(&p.ty), &mgu);
                refuted(impls, anon.sealed, &Knowable::Closed, &t, &p.trait_name, 0)
            })
        })
}

/// Has `t` a type variable in it, of the checker's, not yet worked out?
fn has_var(t: &Type) -> bool {
    matches!(t, Type::Var(_)) || t.parts().any(has_var)
}

/// Has `t` effects still to come in it: those of a function whose effects
/// are being inferred (`Type::Inferred`)?
fn to_come(t: &Type) -> bool {
    matches!(t, Type::Inferred(..)) || t.parts().any(to_come)
}

/// What a type is isn't known until the effects still to come in it are
/// (`Traits::select_ahead`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToCome;

/// `t` with each projection, opaque type and type variable in it made a
/// type parameter of its own, `?0`, `?1`, ..: what it may become, with each
/// of those and each of its type parameters in `vars`.
fn generalised(t: &Type, vars: &mut Vec<String>) -> Type {
    match t {
        Type::Param(p, _) => {
            if !vars.contains(p) {
                vars.push(p.clone());
            }
            t.clone()
        }
        Type::Proj(..) | Type::Opaque(..) | Type::Var(_) => {
            let name = format!("?{}", vars.len());
            vars.push(name.clone());
            Type::Param(name, t.is_unsized())
        }
        t => t.map(|p| generalised(p, vars)),
    }
}

/// Does impl `d` at type arguments `args` need what no impl could give
/// (`refuted`)? Then it's not for that type.
fn refutes(d: &ImplDef, args: &[Type], impls: &Impls, anon: &Anon, local: &[(Type, Type)]) -> bool {
    let s = Subst::new(&d.params, args);
    d.preds.iter().any(|p| {
        let t = normalise(impls, anon, local, &s.apply(&p.ty));
        refuted(impls, anon.sealed, &Knowable::Closed, &t, &p.trait_name, 0)
    })
}

/// Does a bound say `ty: tr`: one in scope (`anon.env`), on a type
/// parameter or a projection; one a trait declares of its associated
/// type, `type Item: Discard;`; or an opaque type's own? Those come first:
/// a projection on a type a bound says implements its trait stays rigid,
/// though a blanket impl may apply (lemma R2 of
/// docs/73-for-over-collections.md), as in Rust.
fn assumed(anon: &Anon, ty: &Type, tr: &str) -> bool {
    if opaque_implements(anon, ty, tr).is_some() {
        return true;
    }
    let says = |t: &str| implied(anon.defs, t).iter().any(|t| t == tr);
    let in_scope = (anon.env.iter()).any(|p| p.ty == *ty && says(&p.trait_name));
    let declared = match ty {
        Type::Proj(_, of, name) => (anon.defs.get(of))
            .and_then(|d| d.assoc.iter().find(|a| a.name == *name))
            .is_some_and(|a| a.bounds.iter().any(|b| says(b))),
        _ => false,
    };
    in_scope || declared
}

/// What a built-in impl of a trait for a type of the language's needs
/// (`builtin_arm`).
pub enum Arm<'t> {
    /// Nothing: it holds.
    Holds,
    /// That each of these parts implements the same trait.
    Parts(Vec<&'t Type>),
    /// That this part implements that trait.
    Part(&'t Type, &'static str),
    /// It doesn't hold, whatever the parts.
    Fails,
}

/// The language's own rule for whether `ty` implements `tr`, if it has
/// one: the impls no program writes. `implements_at` asks this first, and
/// method lookup asks it which traits a type of the language's may have a
/// method of, so the two read one table (retrospective 16 found method
/// lookup's own list of the types with `Eq` four types short). Each trait
/// with a rule here has glue (`has_glue`).
///
/// Plain values may be thrown away, and so may references, whatever they
/// point to: dropping one doesn't drop that. A box holds what it points
/// to, so it may be if that may, and an array its values.
pub fn builtin_arm<'t>(tr: &str, ty: &'t Type) -> Option<Arm<'t>> {
    let arm = match (tr, ty) {
        // A tuple is a struct that derives every trait that can be
        // (lemma T4 of docs/58-tuples.md): it implements one if all its
        // values do, the fixed point of the derive with fields that
        // are exactly its parameters.
        (DISCARD | COPY | EQ | ORD | DEBUG | SEND | SYNC, Type::Tuple(ts)) => {
            Arm::Parts(ts.iter().collect())
        }
        (
            DISCARD,
            Type::Int(_)
            | Type::Float(_)
            | Type::Bool
            | Type::Char
            | Type::Unit
            | Type::Never
            | Type::Fn(_)
            | Type::Ref(..),
        ) => Arm::Holds,
        (DISCARD, Type::Box(inner)) => Arm::Parts(vec![inner]),
        (
            COPY,
            Type::Int(_)
            | Type::Float(_)
            | Type::Bool
            | Type::Char
            | Type::Unit
            | Type::Never
            | Type::Fn(_),
        ) => Arm::Holds,
        (COPY, Type::Ref(_, false, _)) => Arm::Holds,
        (COPY, Type::Ref(_, true, _) | Type::Box(_)) => Arm::Fails,
        (EQ, Type::Int(_) | Type::Bool | Type::Char | Type::Unit | Type::Never) => Arm::Holds,
        // IEEE's `==` isn't an equivalence: NaN isn't equal to itself, so
        // a float isn't `Eq`, and `==` of floats is IEEE's own, not `eq`
        // (lemma F3 of docs/101-floats.md).
        (EQ, Type::Float(_)) => Arm::Fails,
        // A string compares by its bytes, and a slice value by value,
        // if its values compare: the same length, and equal values at
        // each index.
        (EQ, Type::Str) => Arm::Holds,
        (EQ, Type::Slice(inner)) => Arm::Parts(vec![inner]),
        // An array is its values: it may be thrown away, copied or
        // compared if they may.
        (DISCARD | COPY | EQ, Type::Array(inner, _)) => Arm::Parts(vec![inner]),
        (INT, Type::Int(_)) => Arm::Holds,
        // Every pattern of an integer's or a float's bytes is one of its
        // values, and none is padding; an array's values are one after
        // another, with nothing between. Nothing else is: a `bool` has two
        // values of its 256 patterns, a reference or a `Ptr` is an address
        // C could make up, and a struct's, an enum's or a tuple's layout
        // isn't promised (lemma P1 of docs/113-plain.md).
        (PLAIN, Type::Int(_) | Type::Float(_)) => Arm::Holds,
        (PLAIN, Type::Array(inner, _)) => Arm::Parts(vec![inner]),
        (
            PLAIN,
            Type::Bool
            | Type::Char
            | Type::Unit
            | Type::Never
            | Type::Str
            | Type::Fn(_)
            | Type::Ref(..)
            | Type::Box(_)
            | Type::Slice(_)
            | Type::Tuple(_),
        ) => Arm::Fails,
        (SIGNED, Type::Int(t)) if t.signed() => Arm::Holds,
        (UNSIGNED, Type::Int(t)) if !t.signed() => Arm::Holds,
        (SIGNED | UNSIGNED, Type::Int(_)) => Arm::Fails,
        // References and boxes compare what they point to.
        (EQ, Type::Ref(_, _, inner) | Type::Box(inner)) => Arm::Parts(vec![inner]),
        (EQ, Type::Fn(_)) => Arm::Fails,
        // Functions can be called any number of times. A reference to
        // what can be called through a shared reference can be too, and
        // one to what can be through a mutable one, as long as it's
        // mutable: calling `&F` calls `F` by `&`.
        (FN | FN_MUT | FN_ONCE, Type::Fn(_)) => Arm::Holds,
        (FN | FN_MUT | FN_ONCE, Type::Ref(_, false, inner)) => Arm::Part(inner, FN),
        (FN_MUT | FN_ONCE, Type::Ref(_, true, inner)) => Arm::Part(inner, FN_MUT),
        (FN, Type::Ref(_, true, _)) => Arm::Fails,
        // What has no parts, or only plain bytes, may go to another
        // thread or be shared with one: nothing in it changes through a
        // `&`. A function holds nothing; what it reaches of statics is
        // `Sync` (lemma Y3 of docs/38-statics.md).
        (
            SEND | SYNC,
            Type::Int(_)
            | Type::Float(_)
            | Type::Bool
            | Type::Char
            | Type::Unit
            | Type::Never
            | Type::Str
            | Type::Fn(_),
        ) => Arm::Holds,
        // A box owns what it points to, and an array or slice its
        // values: they are what's handed over or shared.
        (SEND | SYNC, Type::Box(inner) | Type::Array(inner, _) | Type::Slice(inner)) => {
            Arm::Parts(vec![inner])
        }
        // A `&T` handed to another thread shares the `T` with it, so it
        // needs `T: Sync`, as does sharing it. A `&mut T` is the only
        // way to the `T` while it lives, so handing it over is as
        // handing over the `T`; sharing it shares the `T`, by `&`.
        (SEND | SYNC, Type::Ref(_, false, inner)) | (SYNC, Type::Ref(_, true, inner)) => {
            Arm::Part(inner, SYNC)
        }
        (SEND, Type::Ref(_, true, inner)) => Arm::Parts(vec![inner]),
        _ => return None,
    };
    Some(arm)
}

/// May a closure implement trait `tr`, by what it captures? No other is
/// implemented by any.
pub(crate) fn closures_may(tr: &str) -> bool {
    matches!(tr, DISCARD | COPY | SEND | SYNC) || FnKind::of(tr).is_some()
}

/// `Traits::implements`, with the bounds in scope in `anon.env`: also
/// what `project` asks of a blanket impl's bounds at a rigid type.
pub(crate) fn implements_at(
    impls: &Impls,
    anon: &Anon,
    eqs: &[(Type, Type)],
    ty: &Type,
    tr: &str,
    depth: usize,
) -> Result<Source, Pred> {
    // Termination is checked when impls are collected, so this can only
    // go this deep on a bug.
    assert!(depth < 1000, "trait resolution of `{ty}: {tr}` doesn't end");
    let fail = || Pred {
        ty: ty.clone(),
        trait_name: tr.to_string(),
    };
    let all = |ts: &[&Type]| -> Result<Source, Pred> {
        for t in ts {
            implements_at(impls, anon, eqs, t, tr, depth + 1)?;
        }
        Ok(Source::Builtin)
    };
    match builtin_arm(tr, ty) {
        Some(Arm::Holds) => return Ok(Source::Builtin),
        Some(Arm::Parts(parts)) => return all(&parts),
        Some(Arm::Part(part, other)) => {
            implements_at(impls, anon, eqs, part, other, depth + 1)?;
            return Ok(Source::Builtin);
        }
        Some(Arm::Fails) => return Err(fail()),
        None => {}
    }
    // A closure is what it captures: it may be thrown away, copied,
    // handed to another thread or shared with one, if all of that may
    // be. A reference it holds always may be thrown
    // away, and copied unless it's `&mut`.
    if let Type::Adt(symbol, ..) = ty
        && let Some(c) = anon.closures.get(symbol)
    {
        // Nothing else, whatever it captures: `for x in f`, of an `f`
        // that nobody called, asks before that's known.
        if !closures_may(tr) {
            return Err(fail());
        }
        let Some(kind) = c.kind else {
            unreachable!("`{ty}: {tr}` asked before the closure's captures were known")
        };
        return match FnKind::of(tr) {
            // Each as it is at `ty`: a capture of type `I::Item` is a `u8`
            // where `I` gives those, as a bound of an impl's is, below.
            None => {
                for f in c.fields_at(ty) {
                    let f = normalise(impls, anon, eqs, &f);
                    implements_at(impls, anon, eqs, &f, tr, depth + 1)?;
                }
                Ok(Source::Builtin)
            }
            Some(wanted) if kind <= wanted => Ok(Source::Builtin),
            Some(_) => Err(fail()),
        };
    }
    // What an opaque type's bounds say it implements, it does; or it
    // might by a blanket impl, below. An opaque type has no impls of
    // its own: nothing can name it. So does a projection on it that
    // they say does.
    if let Some(Source::Assumed) = opaque_implements(anon, ty, tr) {
        return Ok(Source::Assumed);
    }
    // A type parameter or a rigid projection implements what a bound in
    // scope says it does, and what its trait declares of it; or else what
    // a blanket impl gives it, where that impl's bounds hold of it (rule R
    // of docs/73-for-over-collections.md), below: a header that's a bare
    // parameter is the only kind that matches it. If none does, it's the
    // goal itself that fails, for saying which bound to add.
    let rigid = matches!(ty, Type::Param(_, _) | Type::Proj(..));
    if rigid && assumed(anon, ty, tr) {
        return Ok(Source::Assumed);
    }
    // A bound on a type that isn't a parameter, from an impl's method's
    // `where` clause at the impl's type, holds in the method: if it's
    // false, no call can prove it, and the method never runs.
    if (anon.env.iter())
        .any(|p| p.ty == *ty && implied(anon.defs, &p.trait_name).iter().any(|t| t == tr))
    {
        return Ok(Source::Assumed);
    }
    let Some((i, args)) = select(impls, anon, ty, Some(tr), eqs) else {
        return Err(fail());
    };
    let d = &impls[i];
    let s = Subst::new(&d.params, &args);
    for p in &d.preds {
        let t = normalise(impls, anon, eqs, &s.apply(&p.ty));
        implements_at(impls, anon, eqs, &t, &p.trait_name, depth + 1)
            .map_err(|bad| if rigid { fail() } else { bad })?;
    }
    // A derived marker's equality bounds are its type's, which hold of
    // every type that's well-formed, wherever it's made: so they're
    // taken for granted, and it needs nothing but more of the same
    // trait (lemma D1 of docs/17-retrospective-1.md). They'd say what
    // a closure's calls are, effects and all, `F: Fn() -> i64`, and
    // whether a value is copied or thrown away mustn't wait for its
    // effects, which proofs decide (lemma P2 of docs/64-phase-order.md).
    let implied = d.derived && MARKERS.contains(&tr);
    for (lhs, rhs) in d.eqs.iter().filter(|_| !implied) {
        let (l, r) = (s.apply(lhs), s.apply(rhs));
        let normal = |t: &Type| normalise(impls, anon, eqs, t).erased();
        let (l, r) = match &r {
            // A bound that says its calls do what they do holds of whatever
            // it's of: only what they take and give is left to fit.
            Type::Fn(f) if is_sig(lhs) && own_calls(&l, &f.effects) => {
                let bare = |t: Type| match t {
                    Type::Fn(f) => Type::Fn(f.with_effects(Type::no_effects())),
                    t => t,
                };
                (bare(normal(&l)), bare(normal(&r)))
            }
            _ => (normal(&l), normal(&r)),
        };
        if !fits(&l, &r, is_sig(lhs)) {
            return Err(fail());
        }
    }
    Ok(Source::Impl(i, args))
}

/// `Some(Assumed)` if `ty` is an opaque type, or a projection on one,
/// that the opaque type's bounds say implements `tr`.
fn opaque_implements(anon: &Anon, ty: &Type, tr: &str) -> Option<Source> {
    let mut root = ty;
    while let Type::Proj(inner, ..) = root {
        root = inner;
    }
    let Type::Opaque(symbol, ..) = root else {
        return None;
    };
    let d = anon.opaques.get(symbol)?;
    let s = d.subst(root);
    let erased = ty.erased();
    d.preds
        .iter()
        .any(|p| {
            s.apply(&p.ty).erased() == erased
                && implied(anon.defs, &p.trait_name).iter().any(|t| t == tr)
        })
        .then_some(Source::Assumed)
}

/// Does effects `want`, which bound `<F as FnOnce>::(signature) = fn(..)
/// with want` says calls of `F` may have, say what they do, `<F as
/// FnOnce>::e`? Then any `F` meets it, its calls doing just that: as an
/// open bound of a type's or an impl's parameter says (lemmas O4 and O6
/// of docs/104-open-fn-bounds.md). Where `F` is a type parameter, what its
/// own bound says is only what its calls may do, which needn't be within
/// what they do, rigid there.
pub fn own_calls(sig: &Type, want: &Type) -> bool {
    let Type::Proj(f, _, n) = sig else {
        return false;
    };
    let own = Type::Proj(f.clone(), FN_ONCE.into(), CALLS.into());
    n == SIG && want.effect_items().contains(&own)
}

/// Is `lhs`, of an equality bound, what an `Fn` bound says calls take and
/// give, `<F as FnOnce>::(signature)`?
pub fn is_sig(lhs: &Type) -> bool {
    matches!(lhs, Type::Proj(_, _, n) if n == SIG)
}

/// Does `t` meet an equality bound that says it's `want`? For an `Fn`
/// bound's signature (`sig`), the effects `want` says are the most its
/// calls may have, so a function that has fewer meets it: it can be
/// called wherever one that may do more can. Otherwise only `want`
/// itself does.
pub fn fits(t: &Type, want: &Type, sig: bool) -> bool {
    match (t, want) {
        (Type::Fn(f), Type::Fn(g)) if sig => {
            f.with_effects(Type::no_effects()) == g.with_effects(Type::no_effects())
                && subset(&f.effects, &g.effects)
        }
        _ => t == want,
    }
}

/// Is every effect of `a` one of `b`'s?
pub fn subset(a: &Type, b: &Type) -> bool {
    a.effect_items()
        .iter()
        .all(|e| b.effect_items().contains(e))
}

/// The arguments of impl `d`, at a type its header matched with `found`,
/// or `None` if a parameter its type doesn't have can't be decided there.
///
/// Each type parameter in the header is from the match. One that isn't is
/// *decided* by an equality bound (`decider`): it's the part of the
/// bound's type where the parameter is, in what the bound's projection is
/// at the matched type, as `U` is `i64` in `impl<U, F: Fn() -> U> Get for
/// Thunk<F>` at `Thunk<fn() -> i64>`. That's a function of the type too,
/// as normalising is, and none if the projection's still rigid there, or
/// what it is has no such part, or the part has a region of a function
/// type it's in (`'^0` of `fn(&i64) -> &i64` is no region outside it).
///
/// An effect parameter is always in the header (`check::traits::collect`).
/// Until 0.112.1 one could be decided by an `Fn` bound instead, as the
/// least effects that make it hold, worked out from the bound's subject's
/// signature: at a type parameter that's what its own bound says calls may
/// do, which the type it stands for in a copy may not, so the arguments
/// didn't commute with substitution (retrospective 21).
///
/// So an impl found for a type has one meaning there, as for any of its
/// parameters (coherence), and the arguments commute with substitution.
fn impl_args(
    d: &ImplDef,
    found: &HashMap<String, Type>,
    impls: &Impls,
    anon: &Anon,
    local: &[(Type, Type)],
) -> Option<Vec<Type>> {
    let unfound = |p: &String| match d.params.is_effect(p) {
        true => Type::no_effects(),
        false => Type::Unit,
    };
    let mut args: Vec<Type> = d
        .params
        .iter()
        .map(|p| found.get(p).cloned().unwrap_or_else(|| unfound(p)))
        .collect();
    // The header's parameters are all known, so each bound that decides
    // one can be worked out now: its projection is on one of them.
    let s = Subst::new(&d.params, &args);
    for (i, p) in d.params.iter().enumerate() {
        if found.contains_key(p) || d.params.is_effect(p) {
            continue;
        }
        let k = decider(&d.self_ty, &d.params, &d.eqs, p)?;
        let (lhs, rhs) = &d.eqs[k];
        let at = normalise(impls, anon, local, &s.apply(lhs));
        let value = part_at(rhs, &at, p, is_sig(lhs))?;
        let bound = |r: &&Region| matches!(r, Region::Named(n) if n.starts_with("'^"));
        if value.regions().iter().any(bound) {
            return None;
        }
        args[i] = value;
    }
    Some(args)
}

/// Which of equality bounds `eqs` decides type parameter `p` of an impl
/// for `self_ty` with parameters `params`, which `self_ty` doesn't have,
/// if one does: the first whose projection is on a parameter `self_ty`
/// has outside function types (where matching it decides it as a type
/// that means something anywhere), with `p` where matching can find it
/// (`decidable`). Not one on a parameter decided itself: that might not
/// end, and isn't needed yet.
pub fn decider(self_ty: &Type, params: &[String], eqs: &[(Type, Type)], p: &str) -> Option<usize> {
    let header = outside_fns(self_ty);
    eqs.iter().position(|(lhs, rhs)| {
        matches!(lhs, Type::Proj(s, ..)
            if matches!(&**s, Type::Param(q, _) if params.contains(q) && header.contains(q)))
            && decidable(rhs, p, is_sig(lhs))
    })
}

/// The type parameters `t` has outside function types.
pub fn outside_fns(t: &Type) -> Vec<String> {
    match t {
        Type::Fn(_) => Vec::new(),
        Type::Param(p, _) => vec![p.clone()],
        t => t.parts().flat_map(outside_fns).collect(),
    }
}

/// Is type parameter `p` in `pat` where matching `pat` to a type finds
/// what it is? Not inside a projection, which says nothing of what it's
/// on, nor in effects, which bounds give the most of, nor inside a
/// function type, but for a signature's (`sig`) parameters and result.
fn decidable(pat: &Type, p: &str, sig: bool) -> bool {
    match pat {
        Type::Param(q, _) => q == p,
        Type::Proj(..) | Type::Effects(_) => false,
        Type::Fn(f) if sig => f
            .params
            .iter()
            .chain([&*f.ret])
            .any(|t| decidable(t, p, false)),
        Type::Fn(_) => false,
        t => t.parts().any(|t| decidable(t, p, false)),
    }
}

/// The part of `t` where `pat` has type parameter `p`, if `t` has the
/// shape `pat` has on the way there (see `decidable`).
fn part_at(pat: &Type, t: &Type, p: &str, sig: bool) -> Option<Type> {
    match (pat, t) {
        (Type::Param(q, _), t) if q == p => Some(t.clone()),
        (Type::Proj(..) | Type::Effects(_), _) => None,
        (Type::Fn(f), Type::Fn(g)) if sig && pat.same_shape(t) => {
            let pairs = f.params.iter().zip(&g.params).chain([(&*f.ret, &*g.ret)]);
            pairs.into_iter().find_map(|(a, b)| part_at(a, b, p, false))
        }
        (Type::Fn(_), _) => None,
        (pat, t) if pat.same_shape(t) => pat
            .parts()
            .zip(t.parts())
            .find_map(|(a, b)| part_at(a, b, p, false)),
        _ => None,
    }
}

/// What resolution needs besides the impls: the types with no names a
/// program can write, closures' and opaque types, what a projection on
/// one is being in their definitions rather than impls; the traits; and
/// the bounds in scope, for what a blanket impl gives a type parameter, a
/// projection or an opaque type (rule R of
/// docs/73-for-over-collections.md).
#[derive(Clone, Copy)]
pub struct Anon<'a> {
    pub closures: &'a HashMap<String, ClosureDef>,
    pub opaques: &'a HashMap<String, OpaqueDef>,
    pub sealed: &'a HashSet<String>,
    /// Every trait, by its symbol: its supertraits, and what it declares
    /// of its associated types.
    pub defs: &'a HashMap<String, TraitDef>,
    /// The bounds in scope: none after monomorphisation, where there are
    /// no type parameters.
    pub env: &'a [Pred],
}

/// What the projections in types stand for: the associated types of every
/// impl, and what the equality bounds in scope say.
///
/// Working one out is *normalising* it, and it's a function of the type
/// it's on, regions and all, that commutes with substitution, which is what
/// makes it sound for generic code, the borrow checker and
/// monomorphisation to each do it at their own time (see
/// docs/06b-associated-types.md):
///
/// - At most one impl applies to a type (coherence), found by *matching*
///   its header to the type, never unifying: more known of a type can't
///   pick another impl, or none. Where two headers match, one is ruled
///   out there by a bound no impl could meet (`select`), and stays so at
///   every instance (lemma N2 of docs/73-for-over-collections.md). At a
///   type parameter, a projection or an opaque type, only a blanket impl
///   matches, and it's used only where its bounds hold and no bound in
///   scope says the trait (`project`, rules R and R2): else the
///   projection stays rigid, as another impl may be the one at the type it
///   stands for (hole O1).
/// - The header is parametric (`check::traits::collect`'s `parametric`): each
///   lifetime and type parameter once, no `'static`. So matching gives each
///   of them exactly one region or type, with the regions where the type
///   has them, and the associated type is what the impl says with those.
///   It may only mention parameters that are in the header outside every
///   function type (`check::traits::collect`'s `constrained`): matching doesn't
///   decide those, or decides them as regions that only mean something
///   inside a function type. Or type parameters an equality bound decides,
///   from a projection on a parameter in the header outside function types
///   (`decider`), as the part of what that is where the bound says, with
///   no region of a function type it's in. The projections that decide
///   them end as an associated type's do.
/// - It's never cached by type with regions erased: `<&'x i64 as Tr>::Out`
///   and `<&'y i64 as Tr>::Out` are different types.
/// - It ends: the projections in an impl's associated type are on smaller
///   types than its header, or on the same type parameter, for a blanket
///   impl, to a trait that can't lead back (`Checker::assoc_termination`).
#[derive(Debug, Clone, Default)]
pub struct Projections {
    /// Every trait impl.
    impls: Arc<Impls>,
    /// Every closure that captures, by symbol: what it takes and gives is
    /// what `<C as FnOnce>::(signature)` is.
    pub closures: HashMap<String, ClosureDef>,
    /// Every opaque type, by symbol: what its equality bounds say a
    /// projection on it is.
    pub opaques: HashMap<String, OpaqueDef>,
    /// What the equality bounds in scope say: `(T::Item, i64)` for
    /// `T: Iter<Item = i64>`.
    pub local: Vec<(Type, Type)>,
    /// The other bounds in scope, `T: Iterator`: a blanket impl gives a
    /// projection on a type parameter what it says only if its bounds
    /// hold there. Set with `local`, as the checker goes into a function,
    /// an impl or a type, and cleared after.
    pub env: Vec<Pred>,
    /// The sealed traits, as `Traits::sealed`.
    sealed: HashSet<String>,
    /// The traits, as `Traits::traits`.
    defs: Arc<HashMap<String, TraitDef>>,
}

impl Projections {
    pub fn new(traits: &Traits) -> Projections {
        let impls = traits.impls.iter().filter(|d| d.trait_name.is_some());
        Projections {
            impls: Arc::new(impls.cloned().collect()),
            closures: traits.closures.clone(),
            opaques: traits.opaques.clone(),
            local: Vec::new(),
            env: Vec::new(),
            sealed: traits.sealed.clone(),
            defs: Arc::new(traits.traits.clone()),
        }
    }

    /// The impls again, from `traits`, once `derive` has added its: these
    /// are a copy, made when the impls a package writes were collected, and
    /// what a bound decides must be what monomorphisation and every later
    /// package decide, which see the derived impls too (H1 of
    /// retrospective 19: a derived `Ord` refuted here, proved there).
    pub fn refresh_impls(&mut self, traits: &Traits) {
        let impls = traits.impls.iter().filter(|d| d.trait_name.is_some());
        self.impls = Arc::new(impls.cloned().collect());
    }

    /// Are these impls `traits`' trait impls, each in its place? So that no
    /// impl was added to one copy and not the other.
    pub fn same_impls(&self, traits: &Traits) -> bool {
        let theirs = traits.impls.iter().filter(|d| d.trait_name.is_some());
        self.impls.len() == theirs.clone().count()
            && (self.impls.iter().zip(theirs))
                .all(|(a, b)| a.span == b.span && a.self_ty == b.self_ty)
    }

    /// These, outside any function, impl or type: with no bounds in scope.
    pub fn outside(&self) -> Projections {
        Projections {
            local: Vec::new(),
            env: Vec::new(),
            ..self.clone()
        }
    }

    fn anon(&self) -> Anon<'_> {
        Anon {
            closures: &self.closures,
            opaques: &self.opaques,
            sealed: &self.sealed,
            defs: &self.defs,
            env: &self.env,
        }
    }

    /// `t`, with every projection in it that can be worked out, worked out.
    pub fn normalise(&self, t: &Type) -> Type {
        normalise(&self.impls, &self.anon(), &self.local, t)
    }

    /// What projection `t` is at most, by the binding of the impl that's
    /// for its type, with every atom it has `unless` a bound holds
    /// (`traits::upper`), and the rest worked out: for a projection that
    /// stays itself where such a bound isn't decided, in a set that must
    /// be within another (lemma A2 of docs/96-associated-effects-unless.md).
    pub fn upper(&self, t: &Type) -> Option<Type> {
        let Type::Proj(s, tr, name) = t else {
            return None;
        };
        let u = upper(&self.impls, &self.anon(), &self.local, s, tr, name)?;
        Some(self.normalise(&u))
    }

    /// Effects `set`, normalised, as each copy where it's said has it: its
    /// items, with each projection in it that stays itself because an atom
    /// of its binding hangs on a bound that isn't decided (`guarded`) taken
    /// apart into that binding; and each atom with the bounds it hangs on,
    /// those `own` says the set has `unless` one holds among them, a
    /// function's own `unless` (docs/96-associated-effects-unless.md).
    ///
    /// Of each copy, an atom is in the set unless every bound it hangs on
    /// holds there: it's there by each place it's from, a projection's
    /// binding or the set itself, unless that place's bound holds (lemma
    /// A4). So a body that has only `upper` where some bound doesn't hold,
    /// and no atom where all of its do, has only what the set is at every
    /// copy.
    pub fn guarded_set(&self, set: &Type, own: &[(Type, Pred)]) -> GuardedSet {
        let mut out = GuardedSet::default();
        let mut sources: Vec<(Type, Option<Pred>)> = Vec::new();
        let set = self.normalise(set);
        self.guarded_items(set.effect_items(), own, &mut out.upper, &mut sources, 0);
        for (atom, _) in &sources {
            if out.always.contains(atom) || out.guarded.iter().any(|(a, _)| a == atom) {
                continue;
            }
            let mut preds = Vec::new();
            let mut always = false;
            for (_, p) in sources.iter().filter(|(a, _)| a == atom) {
                match p {
                    None => always = true,
                    Some(p) if !preds.contains(p) => preds.push(p.clone()),
                    Some(_) => {}
                }
            }
            match always {
                true => out.always.push(atom.clone()),
                false => out.guarded.push((atom.clone(), preds)),
            }
        }
        out
    }

    /// `guarded_set`'s walk of `items`, `depth` projections down.
    fn guarded_items(
        &self,
        items: &[Type],
        own: &[(Type, Pred)],
        upper: &mut Vec<Type>,
        sources: &mut Vec<(Type, Option<Pred>)>,
        depth: usize,
    ) {
        for e in items {
            if !upper.contains(e) {
                upper.push(e.clone());
            }
            match e {
                Type::Panic | Type::Alloc | Type::Global | Type::Unsafe => {
                    let p = own.iter().find(|(a, _)| a == e).map(|(_, p)| p.clone());
                    sources.push((e.clone(), p));
                }
                // How deep a set can be taken apart is a precision limit:
                // past it, a projection is only itself, which as what a
                // function says allows less, and as what's said of a site,
                // nothing is taken from it.
                Type::Proj(base, tr, name) if depth < GUARDED_DEPTH => {
                    let found = guarded(&self.impls, &self.anon(), &self.local, base, tr, name);
                    let Some((binding, open)) = found else {
                        continue;
                    };
                    // The binding's own atoms, before the rest is worked
                    // out: an associated effect in it that's `panic` has
                    // that always, whatever the binding's `panic` hangs on.
                    for x in binding.effect_items() {
                        match open.iter().find(|(a, _)| a == x) {
                            Some((_, p)) => {
                                if !upper.contains(x) {
                                    upper.push(x.clone());
                                }
                                sources.push((x.clone(), Some(p.clone())));
                            }
                            None => self.guarded_items(
                                Type::effects([self.normalise(x)]).effect_items(),
                                &[],
                                upper,
                                sources,
                                depth + 1,
                            ),
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// `t`, with every opaque type in it replaced by the type it stands
    /// for, as far down as that goes, and every projection worked out, in
    /// what one is too: for monomorphisation, once every function's body is
    /// checked. It ends (lemmas V1 to V3 of docs/06c.1-opaque-types.md).
    pub fn reveal(&self, t: &Type) -> Type {
        (self.revealed(t))
            .unwrap_or_else(|p| unreachable!("`{p}`, made of itself, in a program that checked"))
    }

    /// `reveal`, or a projection to a type that's made of itself, which no
    /// finite type is (`Checker::opaque_assoc_cycles`).
    ///
    /// What a closure takes, gives and does may name an opaque type, or a
    /// projection on one, that its own type doesn't: `|h| h(8)`, of an `h`
    /// that's an `impl Fn`, does what calls of that do. So what a projection
    /// is worked out as is revealed in its turn.
    ///
    /// An effect may lead back to itself, as what a closure does that calls
    /// the function that returned it, and has nothing more by that: it's the
    /// least set that holds the rest (lemma V3 of docs/06c.1-opaque-types.md).
    /// So one that's asked for on the way to itself is what was found of it
    /// the last time round, none the first; and it all goes round again
    /// until there's no more to find.
    pub fn revealed(&self, t: &Type) -> Result<Type, Type> {
        let mut found = Found::default();
        loop {
            let out = self.reveal_by(t, &mut found)?;
            if !(found.early && found.more) {
                return Ok(out);
            }
            found.round.clear();
            (found.early, found.more) = (false, false);
        }
    }

    /// `t` revealed, once round, by what's `found`. Each projection that
    /// leads to an opaque type is gone through once a round, however many
    /// ways there are to it: they may double with each.
    fn reveal_by(&self, t: &Type, found: &mut Found) -> Result<Type, Type> {
        let t = t.try_map(|p| self.reveal_by(p, found))?;
        match &t {
            // No hidden type holds its own opaque type, through others or
            // not (`Checker::opaque_cycles`).
            Type::Opaque(symbol, ..) => self.reveal_by(&self.opaques[symbol].hidden_at(&t), found),
            Type::Proj(..) => {
                let is = self.normalise(&t);
                if !has_opaque(&is) {
                    return Ok(is);
                }
                let this = t.erased();
                let effect = matches!(is, Type::Effects(_));
                match found.round.get(&this) {
                    Some(Some(out)) => return Ok(out.clone()),
                    Some(None) if effect => {
                        found.early = true;
                        return Ok(found.effect(&this));
                    }
                    Some(None) => return Err(t),
                    None => {}
                }
                found.round.insert(this.clone(), None);
                let mut out = self.reveal_by(&is, found)?;
                if effect {
                    let last = found.effect(&this);
                    out = Type::effects([last.clone(), out]);
                    if out != last {
                        found.more = true;
                        found.effects.insert(this.clone(), out.clone());
                    }
                }
                found.round.insert(this, Some(out.clone()));
                Ok(out)
            }
            _ => Ok(t),
        }
    }
}

/// What `Projections::revealed` has found of the projections it's gone
/// through, each by itself with its regions erased.
#[derive(Default)]
struct Found {
    /// What each is, this time round, or `None` while that's being worked
    /// out. Of one asked for again at other regions, the first's: no one
    /// reads those once every body is checked.
    round: HashMap<Type, Option<Type>>,
    /// What each effect has at least.
    effects: HashMap<Type, Type>,
    /// Whether one was asked for this time round while it was being worked
    /// out, and whether more was found of any.
    early: bool,
    more: bool,
}

impl Found {
    /// What effect `this` has at least, as far as that's known.
    fn effect(&self, this: &Type) -> Type {
        let found = self.effects.get(this).cloned();
        found.unwrap_or(Type::no_effects())
    }
}

/// Is there an opaque type in `t`?
fn has_opaque(t: &Type) -> bool {
    matches!(t, Type::Opaque(..)) || t.parts().any(has_opaque)
}

/// `t`, with every projection in it worked out that can be: by the impl of
/// `impls` its type matches, or what `local` says of a rigid one.
pub fn normalise(impls: &Impls, anon: &Anon, local: &[(Type, Type)], t: &Type) -> Type {
    let t = t.map(|p| normalise(impls, anon, local, p));
    let Type::Proj(s, tr, name) = &t else {
        return t;
    };
    // What a bound says it is, itself worked out with the others: `F::SIG
    // = fn(X::Item)` beside `X::Item = usize` is `fn(usize)`. Each bound is
    // used once on the way, so bounds that say it of each other (`X::Item
    // = Y::Item`, `Y::Item = X::Item`) end.
    if let Some((_, u)) = local.iter().find(|(p, _)| *p == t) {
        let rest: Vec<(Type, Type)> = (local.iter()).filter(|(p, _)| *p != t).cloned().collect();
        return normalise(impls, anon, &rest, u);
    }
    match project(impls, anon, local, s, tr, name) {
        Some(u) => normalise(impls, anon, local, &u),
        None => t,
    }
}

/// The projections equality bound `local[k]`'s right side comes back to,
/// worked out as `normalise` works it out, if it does: `(A::X, B::X)` of
/// `A::X = B::X` beside `B::X = A::X`, or `T::X` alone of `T::X = Box<<W<T>
/// as Tr>::Y>` where `W<U>`'s `Y` is `U::X`. Each bound is used once on the
/// way, so `normalise` ends anyway, at a projection its bound was used on
/// the way to; but what it gives is then no normal form: it gives
/// `Box<T::X>` for `T::X`, and then `Box<Box<T::X>>` for that (lemma N2 of
/// docs/127-collect.md). So bounds that come back are refused where
/// they're said (`Checker::bounds_end`).
pub fn comes_back(
    impls: &Impls,
    anon: &Anon,
    local: &[(Type, Type)],
    k: usize,
) -> Option<Vec<Type>> {
    /// `normalise`, but that a projection whose bound is being worked out,
    /// one of `on_the_way`, is where it came back.
    fn go(
        impls: &Impls,
        anon: &Anon,
        local: &[(Type, Type)],
        on_the_way: &mut Vec<Type>,
        t: &Type,
    ) -> Result<Type, Vec<Type>> {
        let t = t.try_map(|p| go(impls, anon, local, on_the_way, p))?;
        let Type::Proj(s, tr, name) = &t else {
            return Ok(t);
        };
        if let Some(i) = on_the_way.iter().position(|p| *p == t) {
            return Err(on_the_way[i..].to_vec());
        }
        if let Some((_, u)) = local.iter().find(|(p, _)| *p == t) {
            let rest: Vec<(Type, Type)> =
                (local.iter()).filter(|(p, _)| *p != t).cloned().collect();
            on_the_way.push(t.clone());
            let out = go(impls, anon, &rest, on_the_way, u);
            on_the_way.pop();
            return out;
        }
        match project(impls, anon, local, s, tr, name) {
            Some(u) => go(impls, anon, local, on_the_way, &u),
            None => Ok(t),
        }
    }
    let (lhs, rhs) = &local[k];
    let rest: Vec<(Type, Type)> = (local.iter()).filter(|(p, _)| p != lhs).cloned().collect();
    go(impls, anon, &rest, &mut vec![lhs.clone()], rhs).err()
}

/// What `<s as tr>::name` is by the impl of `impls` that's for `s`, if one
/// is: the type it says, with the parts of `s` its parameters match, and
/// the regions of `s` where its lifetimes are.
pub fn project(
    impls: &Impls,
    anon: &Anon,
    local: &[(Type, Type)],
    s: &Type,
    tr: &str,
    name: &str,
) -> Option<Type> {
    projected(impls, anon, local, s, tr, name, true)
}

/// What `<s as tr>::name` is at most, by the impl of `impls` that's for
/// `s`, if one is: its binding with every atom it has `unless` a bound
/// holds, decided or not. That's more than the projection is only where
/// such a bound holds; so it's what the projection may be replaced by in
/// a set within another, never in the bigger one (lemma A2 of
/// docs/96-associated-effects-unless.md).
pub fn upper(
    impls: &Impls,
    anon: &Anon,
    local: &[(Type, Type)],
    s: &Type,
    tr: &str,
    name: &str,
) -> Option<Type> {
    projected(impls, anon, local, s, tr, name, false)
}

/// What `<s as tr>::name` is by the impl of `impls` that's for `s`, if one
/// is, with every atom of it that it has `unless` a bound holds, and those
/// atoms, each with its bound, at `s`: what `project`, `upper` and
/// `guarded` decide of.
#[allow(clippy::type_complexity)]
fn binding(
    impls: &Impls,
    anon: &Anon,
    local: &[(Type, Type)],
    s: &Type,
    tr: &str,
    name: &str,
) -> Option<(Type, Vec<(Type, Pred)>)> {
    if let Type::Var(_) = s {
        return None;
    }
    // What an opaque type's equality bounds say; or else what a blanket
    // impl does, below, or nothing: then it's rigid.
    if let Type::Opaque(symbol, ..) = s
        && let Some(d) = anon.opaques.get(symbol)
    {
        let sub = d.subst(s);
        let proj = Type::Proj(Box::new(s.clone()), tr.to_string(), name.to_string()).erased();
        if let Some((_, rhs)) = d
            .eqs
            .iter()
            .find(|(lhs, _)| sub.apply(lhs).erased() == proj)
        {
            return Some((sub.apply(rhs), Vec::new()));
        }
    }
    // What a call of a function, a closure, or a reference to one takes
    // and gives: its signature, with the closure's regions where its
    // lifetimes are.
    if name == SIG {
        let sig = match s {
            Type::Fn(_) => Some(s.clone()),
            Type::Adt(symbol, ..) => Some(anon.closures.get(symbol)?.sig_at(s)),
            Type::Ref(_, _, inner) => match &**inner {
                Type::Param(_, _) | Type::Var(_) | Type::Proj(..) => {
                    Some(Type::Proj(inner.clone(), FN_ONCE.into(), SIG.into()))
                }
                inner => return binding(impls, anon, local, inner, tr, name),
            },
            _ => None,
        };
        return sig.map(|t| (t, Vec::new()));
    }
    // What a call of it does, where its type says: the effects of a
    // function type's or a closure's signature (`calls`).
    if name == CALLS && tr == FN_ONCE {
        return calls(anon, local, s, impls, true).map(|t| (t, Vec::new()));
    }
    // A type parameter, a projection or an opaque type: if a bound says it
    // implements `tr`, the projection is rigid (lemma R2); or else it's a
    // blanket impl's, if that impl's bounds hold of it (rule R of
    // docs/73-for-over-collections.md). Whoever uses the function proved
    // the bounds in scope, so they hold of what it's used at, and of that
    // the blanket impl is the only impl there is (coherence, lemma R1).
    // Unless they hold, another impl may be the one there (hole O1).
    //
    // So too at any type with one of those in it, `Wrap<T>`: its instances
    // may match another impl's type, told apart from this one by a bound
    // no impl could meet there (hole W1), unless none can (`alone`).
    let rigid = matches!(s, Type::Param(_, _) | Type::Proj(..) | Type::Opaque(..));
    if rigid && assumed(anon, s, tr) {
        return None;
    }
    let (i, args) = match select(impls, anon, s, Some(tr), local) {
        Some((i, args)) if !rigid && alone(impls, anon, i, s) => (i, args),
        // Proving needs the type worked out: until it is, it waits. But an
        // opaque type's bounds are of it whatever it's made of, as what
        // calls of the `F` it's given do, which is known only once its
        // function's proofs are done, after the borrow checker asks this.
        _ if has_var(s) && !matches!(s, Type::Opaque(..)) => return None,
        _ => match implements_at(impls, anon, local, s, tr, 0) {
            Ok(Source::Impl(i, args)) => (i, args),
            _ => return None,
        },
    };
    let d = &impls[i];
    let mut regions = HashMap::new();
    regions_at(&d.self_ty, s, &d.lifetimes, &mut regions);
    let (_, rhs) = d.assoc.iter().find(|(n, _)| n == name)?;
    let regions: Vec<Region> = d
        .lifetimes
        .iter()
        .map(|l| regions.get(l).cloned().unwrap_or(Region::Erased))
        .collect();
    let s = Subst::new(&d.params, &args).with_regions(&d.lifetimes, &regions);
    let guards = (d.assoc_unless.iter())
        .filter(|g| g.name == name)
        .map(|g| {
            // Of an associated type, `I::Item`, what it is there.
            let pred = Pred {
                ty: normalise(impls, anon, local, &s.apply(&g.pred.ty)),
                trait_name: g.pred.trait_name.clone(),
            };
            (g.atom.clone(), pred)
        })
        .collect();
    Some((s.apply(rhs), guards))
}

/// What calls of `s` do, `<s as FnOnce>::e`: of a function type, its
/// effects; of a closure, its signature's; through a reference, what calls
/// of what's behind it do. Of a type parameter, a projection or an opaque
/// type, a bound says only what its calls may do, and what it stands for
/// in a copy may do less: so there the projection stays itself, and what
/// the bound says is what it is at most (`exact` false), never what it is,
/// as lemma A2 of docs/96-associated-effects-unless.md has it. Where the
/// bound says no more than the projection itself, an opaque type's or a
/// type's parameter's open bound, nothing does (lemmas O3, O4 and O6 of
/// docs/104-open-fn-bounds.md).
///
/// Until 0.112.1 a type parameter's was its bound's set: an impl's effect
/// parameter decided through `F: Fn() with x` was then `{alloc}` at
/// `S<G>`, for `G: Fn() with alloc`, in the checker, and the effects of
/// the closure `G` stands for in the copy, which may be none
/// (retrospective 21). A written `F::e` is still what the bound says
/// (`check::traits::bounds`'s `projection`).
fn calls(
    anon: &Anon,
    local: &[(Type, Type)],
    s: &Type,
    impls: &Impls,
    exact: bool,
) -> Option<Type> {
    let this = Type::Proj(Box::new(s.clone()), FN_ONCE.into(), CALLS.into());
    match s {
        Type::Var(_) => None,
        Type::Fn(f) => Some(*f.effects.clone()),
        Type::Adt(symbol, ..) => match anon.closures.get(symbol)?.sig_at(s) {
            Type::Fn(f) => Some(*f.effects),
            _ => None,
        },
        Type::Ref(_, _, inner) => Some(Type::effects([Type::Proj(
            inner.clone(),
            FN_ONCE.into(),
            CALLS.into(),
        )])),
        _ if exact => None,
        _ => {
            let sig = Type::Proj(Box::new(s.clone()), FN_ONCE.into(), SIG.into());
            let raw = match local.iter().find(|(p, _)| *p == sig) {
                Some((_, u)) => Some(u.clone()),
                None => project(impls, anon, local, s, FN_ONCE, SIG),
            };
            match raw? {
                Type::Fn(f) if f.effects.effect_items().contains(&this) => None,
                Type::Fn(f) => Some(*f.effects),
                _ => None,
            }
        }
    }
}

/// `project`, or `upper` if not `exact`.
fn projected(
    impls: &Impls,
    anon: &Anon,
    local: &[(Type, Type)],
    s: &Type,
    tr: &str,
    name: &str,
    exact: bool,
) -> Option<Type> {
    if name == CALLS && tr == FN_ONCE {
        return calls(anon, local, s, impls, exact);
    }
    let (bound, guards) = binding(impls, anon, local, s, tr, name)?;
    if !exact {
        return Some(bound);
    }
    // Each atom it has `unless` a bound holds, where that's decided: out
    // where it holds, in where it can't. Where it may or may not, of some
    // copies, the projection stays itself (lemma A1 of
    // docs/96-associated-effects-unless.md).
    let mut out = bound;
    for (atom, pred) in guards {
        if decided(impls, anon, local, &pred.ty, &pred.trait_name)? {
            out = without(&out, &atom);
        }
    }
    Some(out)
}

/// What `<s as tr>::name` is where it stays itself because an atom of its
/// impl's binding hangs on a bound that isn't decided there: the binding,
/// without each atom whose bound holds, and the atoms whose bounds may or
/// may not, each with its bound. Of every copy, it's the binding with
/// those of the atoms whose bounds don't hold there (lemma A2 of
/// docs/96-associated-effects-unless.md). `None` if it isn't such a one.
#[allow(clippy::type_complexity)]
pub fn guarded(
    impls: &Impls,
    anon: &Anon,
    local: &[(Type, Type)],
    s: &Type,
    tr: &str,
    name: &str,
) -> Option<(Type, Vec<(Type, Pred)>)> {
    let (bound, guards) = binding(impls, anon, local, s, tr, name)?;
    let mut out = bound;
    let mut open = Vec::new();
    for (atom, pred) in guards {
        match decided(impls, anon, local, &pred.ty, &pred.trait_name) {
            Some(true) => out = without(&out, &atom),
            Some(false) => {}
            None => open.push((atom, pred)),
        }
    }
    match open.is_empty() {
        true => None,
        false => Some((out, open)),
    }
}

/// Effects `set` without `atom`.
fn without(set: &Type, atom: &Type) -> Type {
    Type::effects(set.effect_items().iter().filter(|e| *e != atom).cloned())
}

/// Whether `ty: tr` holds of every copy where it's asked (`true`), or of
/// none (`false`), if that's decided there: proved from the bounds in scope
/// (lemma B2 of docs/92-where-a-bound-holds.md); or not, of a type with
/// nothing in it that a copy could make another (`closed`), which is the
/// type in every copy, with all of its impls here, by the orphan rule,
/// derived ones too, and the checker's rules for the rest; or refuted, no
/// impl that could prove it of any instance of `ty` being there to find
/// (lemma N1 of docs/73-for-over-collections.md). `None` where some copies
/// may meet it and others not, or it's of a type not worked out yet, or of
/// a closure whose captures aren't.
///
/// Monomorphisation asks this too, of types that are all closed, so it's
/// decided there, as here (lemma A1 of docs/96-associated-effects-unless.md):
/// until 0.107.1 a bound refuted never, as of `Copy` or a closure, stayed
/// undecided in a copy (retrospective 19).
fn decided(
    impls: &Impls,
    anon: &Anon,
    local: &[(Type, Type)],
    ty: &Type,
    tr: &str,
) -> Option<bool> {
    if has_var(ty) || has_unsettled(anon, ty) {
        return None;
    }
    if implements_at(impls, anon, local, ty, tr, 0).is_ok() {
        return Some(true);
    }
    if closed(ty) || refuted(impls, anon.sealed, &Knowable::Closed, ty, tr, 0) {
        return Some(false);
    }
    None
}

/// Is there a closure in `t` whose captures aren't worked out yet, so
/// neither what it implements? They are once its function's types are
/// (`Checker::settle_closures`), and never of one with a mistake in it.
fn has_unsettled(anon: &Anon, t: &Type) -> bool {
    let this =
        matches!(t, Type::Adt(s, ..) if anon.closures.get(s).is_some_and(|c| c.kind.is_none()));
    this || t.parts().any(|p| has_unsettled(anon, p))
}

/// Is `t` the same type in every copy of the code it's in: nothing in it a
/// type parameter, a variable of the checker's, a projection or an opaque
/// type, which may stand for something else, nor a const item, which as a
/// length may one day be its value (lemma C6 of docs/36-consts.md)? Then
/// whether it implements a trait is what `implements_at` says, there and in
/// monomorphisation alike, with every impl that could be for it loaded.
fn closed(t: &Type) -> bool {
    match t {
        Type::Param(..)
        | Type::Var(_)
        | Type::Proj(..)
        | Type::Opaque(..)
        | Type::Const(_)
        | Type::Inferred(..) => false,
        t => t.parts().all(closed),
    }
}

/// The region `t` has where `pat`, which `t` matches, has each of
/// `lifetimes`, outside function types: a function type's regions may be
/// those it's generic over, which mean nothing outside it.
fn regions_at(pat: &Type, t: &Type, lifetimes: &[String], out: &mut HashMap<String, Region>) {
    let mut at = |p: &Region, r: &Region| {
        if let Region::Named(n) = p
            && lifetimes.contains(n)
        {
            out.insert(n.clone(), r.clone());
        }
    };
    match (pat, t) {
        // Nor has an effect set regions: it makes no values.
        (Type::Fn(_) | Type::Effects(_), _) => return,
        (Type::Ref(p, ..), Type::Ref(r, ..)) => at(p, r),
        (Type::Adt(_, ps, _), Type::Adt(_, rs, _)) => {
            for (p, r) in ps.iter().zip(rs) {
                at(p, r);
            }
        }
        _ => {}
    }
    // The parts of whatever it is, as `matches` pairs them.
    for (p, q) in pat.parts().zip(t.parts()) {
        regions_at(p, q, lifetimes, out);
    }
}

/// What `==` on values of type `t` compares: what any references and boxes
/// point to, as their built-in impls of `Eq` do.
pub(crate) fn eq_subject(t: &Type) -> &Type {
    match t {
        Type::Ref(_, _, inner) | Type::Box(inner) => eq_subject(inner),
        t => t,
    }
}

/// Does `pat`, a type mentioning type parameters `params`, match `t` for
/// some choice of them? Adds what they must be to `found`. Regions don't
/// matter: an impl is for a type at every lifetime.
///
/// Invariants this relies on, which anything that lets resolution decide
/// more (associated types, say) must keep or replace:
///
/// - Every trait impl is *parametric* in lifetimes (`check::traits::collect`'s
///   `parametric`): a lifetime or type parameter appears once in its type,
///   never `'static`, with no lifetime bounds. So the impl found for
///   `Pair<'x, 'y>` was checked for every two lifetimes, and what it gives
///   can't depend on which. An associated type is a type it gives:
///   `<Pair<'x, 'y> as Tr>::Out` is worked out with `'x` and `'y`, each
///   where the header has it (`project`), never with regions erased, and
///   only from what's outside function types.
/// - Nor does it look at what a function type is generic over: an impl for
///   `fn(&i64) -> &i64`, for every lifetime, is found for a `fn(&'a i64) ->
///   &'a i64`. That's sound only because every function value works at
///   every lifetime, and because an associated type can't mention a
///   parameter that's only inside a function type. A function value holds
///   no references: a closure that captures anything has a type of its own
///   (`ClosureDef`), never a function type, and the checker rejects one
///   where a function type is wanted. Anything that lets a function type
///   hold what it borrows must replace this.
/// - A closure's type is a struct's, parametric in its lifetimes like any,
///   and nothing can name it in an impl's header, so only blanket impls and
///   the built-in ones are found for it. What those need of its signature,
///   `F: Fn(&T) -> bool`, is an equality bound on its `SIG`, which
///   `implements_at` compares with what's bound and all, but for its
///   effects, of which the bound says the most (`fits`): a signature
///   generic over a lifetime isn't one at a lifetime fixed outside. That
///   compares names, so bound lifetimes must be named `'^0`, `'^1`, .. in
///   the order they're first written, wherever a function type is made
///   (`generics::region`, `Lifetimes::ClosureParams`).
/// - Matching decides only the parameters in the header. Those a bound
///   decides (`decider`) are worked out from what it matched, never by
///   matching: so they never make an impl apply to more or fewer types,
///   and overlap is still unifying headers (`overlap`), but for sealed
///   bounds, below. What they're
///   decided as is a function of the type, with no lifetime of a function
///   type in it (`impl_args`).
/// - Nor can anything name an opaque type, so only blanket impls are found
///   for it, and only by its bounds. Its hidden type implements those
///   bounds (`Checker::hide`), so the same blanket impl is found for that,
///   and, by coherence, no other impl of the trait exists: monomorphisation,
///   which only sees the hidden type, finds the impl the checker did.
/// - A parameter that isn't `unsized` never matches a slice, `[T]`, `str`
///   or an `unsized` parameter of where the impl is used, as it stands for
///   a type with a size (`Type::Param`): an impl's methods could have its
///   `T` by value. `overlap` agrees, so `impl<T> Tr for &T` and `impl Tr
///   for &[i64]` don't overlap, and the checker and monomorphisation find
///   the same one. An `unsized` parameter matches any type (lemma U5 of
///   docs/57-unsized-parameters.md).
/// - A set of effects matches one with the same effects, as sets
///   (`Type::effects` keeps them sorted, without repeats); an impl's
///   effect parameter alone matches any set, and an impl's type has no
///   other kind of set (`mixed_effects`), so what the parameter is is a
///   function of the type too (lemma F2a of
///   docs/81-contradictions-and-fn-types.md). A set in generic code with
///   one of its own parameters in it is matched only by such a parameter.
/// - A const parameter only ever meets a length, a `Type::Nat`, a const
///   item (`Type::Const`) or another const parameter, as kinds keep types
///   and lengths apart
///   (`generics::len`), and lengths are equal only syntactically: so
///   matching `[T; N]` decides `N` as matching decides `T`.
/// - A bound can rule an impl out where its type matches: one of a sealed
///   trait (`sealed_refutes`), or, where two headers match, any whose
///   impls are all in sight (`refuted`, `Knowable::Closed`): `select` and
///   `project` pass over an impl that needs what no impl could give there.
///   Two impls' types may unify only if one is ruled out so wherever both
///   match (coherence, lemma S2 of docs/29-closed-and-sealed-traits.md,
///   N1 of docs/73-for-over-collections.md), and being ruled out stays
///   true of every type the matched one becomes (N2): so one impl is found
///   at most, the same one by the checker as by monomorphisation.
pub fn matches(pat: &Type, t: &Type, params: &[String], found: &mut HashMap<String, Type>) -> bool {
    match pat {
        // A parameter stands for a slice, `str` or an `unsized` parameter
        // only if it's `unsized` itself (see `Type::Param`).
        Type::Param(p, unsized_) if params.contains(p) => match found.get(p) {
            Some(prev) => prev.erased() == t.erased(),
            None if t.is_unsized() && !unsized_ => false,
            None => {
                found.insert(p.clone(), t.clone());
                true
            }
        },
        // A set of effects is the same as another with the same effects,
        // whatever order they're written in: `Type::effects` sorts them.
        // One that's an impl's effect parameter alone stands for any set;
        // an impl's type has no others (`check_header_effects`), so which
        // set the parameter is is a function of the type (lemma F2a of
        // docs/81-contradictions-and-fn-types.md).
        Type::Effects(items) => match items.as_slice() {
            [p @ Type::Param(name, _)] if params.contains(name) => matches(p, t, params, found),
            _ => pat == t,
        },
        _ if !pat.same_shape(t) => false,
        _ => pat
            .parts()
            .zip(t.parts())
            .all(|(p, q)| matches(p, q, params, found)),
    }
}

/// Could `a` and `b`, which mention type parameters `params_a` and
/// `params_b` (different names, or renamed apart), be the same type, for
/// some choice of those? That's two impls *overlapping*. It's unification,
/// with the parameters for variables.
pub fn overlap(a: &Type, b: &Type, params: &[String]) -> bool {
    unifier(a, b, params).is_some()
}

/// The most general unifier of `a` and `b`, which may mention type
/// parameters `params`, as what each stands for, if there is one.
pub fn unifier(a: &Type, b: &Type, params: &[String]) -> Option<HashMap<String, Type>> {
    let mut s: HashMap<String, Type> = HashMap::new();
    unify(a, b, params, &mut s).then_some(s)
}

/// `t` with what `unifier` found each parameter stands for, all the way.
pub fn unified(t: &Type, s: &HashMap<String, Type>) -> Type {
    match t {
        Type::Param(p, _) => match s.get(p) {
            Some(u) => unified(u, s),
            None => t.clone(),
        },
        t => t.map(|p| unified(p, s)),
    }
}

/// Which goals `refuted` may take to be false for want of an impl that
/// says otherwise: those whose every impl, there will ever be, is known.
pub enum Knowable<'a> {
    /// Any whose type has a head, a struct, enum or built-in type, under
    /// any references: an impl for it is in the trait's package or the
    /// head's (the orphan rule), and whoever asks sees both (lemma N1 of
    /// docs/73-for-over-collections.md). For choosing between impls.
    Closed,
    /// Only those that are also one package's own, by the trait or the
    /// head (this takes both, in that order): so another package adding
    /// an impl, of its own trait or for its own type, never breaks this
    /// one's (lemma N3, Rust's *knowable* goals). For coherence.
    Owned(&'a dyn Fn(&str, &Type) -> bool),
}

/// How deep `refuted` looks through the impls that could prove a goal
/// before it gives up, saying it might hold.
const REFUTE_DEPTH: usize = 8;

/// Is `ty: tr` false however the type parameters in `ty` are chosen? So
/// when, of every impl of `tr` whose type could be `ty`'s, some bound is
/// itself refuted where they'd be the same, and no rule of the checker's
/// could prove it either. Only where every impl of `tr` that could be for
/// `ty` is known (`Knowable`), as it is for a sealed trait wherever it can
/// be named (lemma S2 of docs/29-closed-and-sealed-traits.md). On a type
/// with no head, a parameter, a projection or an opaque type, it never is:
/// anything could be what it stands for. Nor is anything about an
/// intrinsic trait, `Copy` or `Eq`, which the checker's rules prove of more
/// types than its impls do, but for the sealed integer ones; nor `Ord` or
/// `Debug` of a tuple, which a rule gives; nor of a closure's type, which
/// only rules do.
///
/// Sound (lemma N1): every impl that could prove an instance of `ty: tr`
/// is in `impls`, now and in every program with this package in it, and
/// each one's type unifies with `ty`'s if it's for an instance of it, at
/// an instance of the unifier, where the bound refuted there is still
/// refuted, by induction on how deep that is. And refuted stays refuted at
/// every instance of `ty` (lemma N2): the impls that could be for it are
/// fewer, and their bounds instances of these.
pub fn refuted(
    impls: &Impls,
    sealed: &HashSet<String>,
    knowable: &Knowable,
    ty: &Type,
    tr: &str,
    depth: usize,
) -> bool {
    match (tr, ty) {
        (_, Type::Param(_, _) | Type::Var(_) | Type::Proj(..) | Type::Opaque(..)) => return false,
        (INT, Type::Int(_)) => return false,
        (PLAIN, Type::Int(_) | Type::Float(_)) => return false,
        (PLAIN, Type::Array(inner, _)) => {
            return refuted(impls, sealed, knowable, inner, tr, depth + 1);
        }
        (SIGNED, Type::Int(t)) => return !t.signed(),
        (UNSIGNED, Type::Int(t)) => return t.signed(),
        _ => {}
    }
    if depth >= REFUTE_DEPTH {
        return false;
    }
    if !sealed.contains(tr) {
        let mut head = ty;
        while let Type::Ref(_, _, inner) = head {
            head = inner;
        }
        let headless = match head {
            Type::Param(_, _) | Type::Var(_) | Type::Proj(..) | Type::Opaque(..) => true,
            Type::Adt(symbol, ..) => crate::types::is_closure(symbol),
            _ => false,
        };
        let by_rule = BUILTIN_TRAITS.contains(&tr)
            || (matches!(ty, Type::Tuple(_)) && [ORD, DEBUG].contains(&tr));
        if headless || by_rule {
            return false;
        }
        if let Knowable::Owned(own) = knowable
            && !own(tr, head)
        {
            return false;
        }
    }
    let mut vars = Vec::new();
    params_in(ty, &mut vars);
    // Renamed apart from `ty`'s, which may be primed already, by
    // coherence, or renamed at a shallower depth: no written name has a
    // `~`.
    let rename = |p: &str| format!("{p}~{depth}");
    !(impls.of_trait(Some(tr))).any(|(_, d)| {
        // Most impls' types are apart from it at a glance, which spares
        // renaming them to see.
        if !may_unify(&d.self_ty, ty) {
            return false;
        }
        let renamed: Vec<Type> = d.params.tys_renamed(|p| rename(p));
        let sub = Subst::new(&d.params, &renamed);
        let header = sub.apply(&d.self_ty);
        let mut params = vars.clone();
        params.extend(d.params.iter().map(|p| rename(p)));
        let Some(mgu) = unifier(&header, ty, &params) else {
            return false;
        };
        // It could be for `ty`, unless what it needs can't hold there.
        !d.preds.iter().any(|p| {
            let t = unified(&sub.apply(&p.ty), &mgu);
            refuted(impls, sealed, knowable, &t, &p.trait_name, depth + 1)
        })
    })
}

/// Does impl `d` at type arguments `args` need a sealed trait of a type
/// that can't implement it (`refuted`)? Then it's not for that type.
pub fn sealed_refutes(d: &ImplDef, args: &[Type], impls: &Impls, sealed: &HashSet<String>) -> bool {
    let s = Subst::new(&d.params, args);
    (d.preds.iter())
        .filter(|p| sealed.contains(&p.trait_name))
        .any(|p| {
            refuted(
                impls,
                sealed,
                &Knowable::Closed,
                &s.apply(&p.ty),
                &p.trait_name,
                0,
            )
        })
}

/// Each type parameter `t` mentions, added to `out`.
fn params_in(t: &Type, out: &mut Vec<String>) {
    match t {
        Type::Param(p, _) if !out.contains(p) => out.push(p.clone()),
        t => t.parts().for_each(|p| params_in(p, out)),
    }
}

fn unify(a: &Type, b: &Type, params: &[String], s: &mut HashMap<String, Type>) -> bool {
    let walk = |t: &Type, s: &HashMap<String, Type>| {
        let mut t = t.clone();
        while let Type::Param(p, _) = &t {
            match s.get(p) {
                Some(u) => t = u.clone(),
                None => break,
            }
        }
        t
    };
    let (a, b) = (walk(a, s), walk(b, s));
    let var = |t: &Type| matches!(t, Type::Param(p, _) if params.contains(p));
    match (&a, &b) {
        (Type::Param(p, _), Type::Param(q, _)) if p == q => true,
        // A const item, as a length, is equal only to itself, but may one
        // day be equal to its value: so it could be any length, for two
        // impls not to overlap then either (lemma C6 of docs/36-consts.md).
        (Type::Const(_), Type::Nat(_) | Type::Const(_) | Type::Param(_, _))
        | (Type::Nat(_) | Type::Param(_, _), Type::Const(_)) => true,
        // A parameter that isn't `unsized` can't be a type that is; but it
        // can be the other impl's `unsized` parameter, which may be a sized
        // type too. Each parameter is in its impl's type once (headers are
        // linear, docs/06a), so it meets nothing else that could ask more.
        (v @ Type::Param(p, unsized_), t) | (t, v @ Type::Param(p, unsized_)) if var(v) => {
            if occurs(p, t, s) || (t.is_unsized() && !unsized_ && !var(t)) {
                return false;
            }
            s.insert(p.clone(), t.clone());
            true
        }
        (Type::Effects(xs), Type::Effects(ys)) => unify_effects(xs, ys, params, s),
        _ if a.same_shape(&b) => a
            .parts()
            .zip(b.parts())
            .all(|(p, q)| unify(p, q, params, s)),
        _ => false,
    }
}

/// `unify` of two sets of effects, `xs` and `ys`: one that's a variable
/// alone is the other set, and two sets of the effects there are, or of
/// parameters that aren't variables, are the same only if equal. Any other
/// two may be the same, as far as this says: so it never says two can't
/// be when they can (lemma F2b of docs/81-contradictions-and-fn-types.md), only fails
/// to say what each variable is then.
fn unify_effects(
    xs: &[Type],
    ys: &[Type],
    params: &[String],
    s: &mut HashMap<String, Type>,
) -> bool {
    let var = |t: &Type| matches!(t, Type::Param(p, _) if params.contains(p));
    match (xs, ys) {
        ([x], _) if var(x) => unify(x, &Type::Effects(ys.to_vec()), params, s),
        (_, [y]) if var(y) => unify(&Type::Effects(xs.to_vec()), y, params, s),
        _ if known_effects(xs, params) && known_effects(ys, params) => xs == ys,
        _ => true,
    }
}

/// Is each of `items` an effect, or a type parameter that isn't one of the
/// variables `params`: so a set of them is the same as another only if
/// they're equal?
fn known_effects(items: &[Type], params: &[String]) -> bool {
    items.iter().all(|t| match t {
        Type::Alloc | Type::Panic | Type::Global | Type::Unsafe => true,
        Type::Param(p, _) => !params.contains(p),
        _ => false,
    })
}

/// Could `a` and `b` be the same type, for some choice of the type
/// parameters in them, taking each to be a variable? Not if, where neither
/// is a parameter, a length or a const, they're of different shapes: so
/// `unify` fails, wherever this does. It may succeed where this doesn't
/// fail, as this sees neither what a parameter was already said to be, nor
/// whether it can be `unsized`.
fn may_unify(a: &Type, b: &Type) -> bool {
    let any = |t: &Type| matches!(t, Type::Param(..) | Type::Nat(_) | Type::Const(_));
    if any(a) || any(b) {
        return true;
    }
    if let (Type::Effects(xs), Type::Effects(ys)) = (a, b) {
        // As `unify_effects`, with every parameter a variable: only two
        // sets of effects alone are apart, if they differ.
        let concrete = |items: &[Type]| {
            (items.iter())
                .all(|t| matches!(t, Type::Alloc | Type::Panic | Type::Global | Type::Unsafe))
        };
        return !(concrete(xs) && concrete(ys)) || xs == ys;
    }
    a.same_shape(b) && a.parts().zip(b.parts()).all(|(p, q)| may_unify(p, q))
}

fn occurs(p: &str, t: &Type, s: &HashMap<String, Type>) -> bool {
    match t {
        Type::Param(q, _) if q == p => true,
        Type::Param(q, _) => s.get(q).is_some_and(|u| occurs(p, u, s)),
        t => t.parts().any(|u| occurs(p, u, s)),
    }
}
