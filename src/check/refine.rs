//! Refinement types: `{ d: i64 | d != 0 }`, the `i64`s that aren't 0 (see
//! docs/08-refinement-types.md, docs/08.1-field-refinements.md,
//! docs/53-refined-type-arguments.md, docs/55-free-theorems.md and
//! docs/60-refined-type-arguments.md).
//!
//! A refinement is the whole type of a parameter, a result, a `let` or a
//! struct's field, or a type argument there, at any depth: of an enum's
//! (`Option<{ d: u8 | d < 10 }>`: of each field of a variant whose type is
//! that parameter, if the value is that variant; `Checker::refined_arg`),
//! or of anything else, *carried*: what every value at that position is,
//! which code generic in the parameter keeps by parametricity (`targs`:
//! each value's objects and each place say it of their positions, and each
//! call works out what its type parameters are from its arguments). It's
//! never part of any other type. It isn't in `Type` at all: unification, traits and
//! monomorphisation never see one. What it says is checked by a pass of its
//! own over each body, once its types are known and the borrow checker has
//! checked it (`Checker::refine`, see docs/64-phase-order.md), which
//! keeps track of what's known at each point (*facts*) and proves from them
//! what each refinement needs, with the procedure in `refine/logic.rs`.
//! The pass walks the MIR the borrow checker built of the body
//! (`refine/mir.rs`, docs/65-refinements-on-mir.md and
//! docs/66-one-walk.md), where every place is a local and the fields,
//! variants' fields and `*`s from it:
//!
//! - an argument has its parameter's refinement, a result its function's,
//!   and a value given to a refined `let`, or assigned to one, its;
//! - a struct's literal has its fields' refinements, and so does it after
//!   an assignment to a field one of them is about;
//! - an operator can't overflow or divide by zero: one proved not to has
//!   no `panic`, which is how refinements make arithmetic total.
//!
//! Facts come from refined parameters and `let`s, from the refinements of
//! the fields of every struct value, from what calls of refined functions
//! return, from the conditions of `if`, `while`, `&&`, `||` and the
//! patterns of a `match` on an `i64`, from what a `let` or an assignment
//! gives a *place* (a variable, or a field or `*` of one: `self.start`),
//! and from operators that returned, as they'd have panicked otherwise.
//! What an operator gives is exact where it's linear (`+`, `-`, `!` of an
//! integer, `*`, `/`, `%`, `<<` and `>>` by a constant), and otherwise a
//! new value of which some lemmas say something (`bitwise`).
//! They're about *values*: each time a place gets a new one, it's a new
//! variable of the logic (*static single assignment*), so a fact, once
//! true, stays true, and only what a place stands for changes.
//!
//! Soundness: every fact in the context holds of the values the program
//! has at that point, which is an induction on how the program runs. A fact
//! is added only where it's been proved, where a condition is true, after
//! an operator returned, or of a struct value, which has its fields'
//! refinements (below). A place stands for a new variable of the logic
//! whenever it may change: when it, or what it's in, is assigned; at the
//! start of each time round a loop that assigns it, or lends it to a call
//! (though the measures the loop's frame keeps of it stay what they were:
//! `Walk::frames_of`);
//! after a branch that does, where it's whichever value the branch taken
//! gave it; and after a call it's lent to `&mut`, when nothing can keep
//! the reference after the call. Lent `&mut` any other way, by a `&mut`
//! that may outlive where it's made, a closure's capture or a pattern's
//! binding, it's forgotten where it's lent: nothing can read or write it
//! while the loan lives, so it's next read after, as a value nothing is
//! known of but its refinements, which every write through the loan,
//! inside a closure too, must keep, and the measures a closure's body
//! keeps of it (docs/69-loans.md). A `&` can't change what it
//! points to, as nothing in T can be changed through one, so `*r` for a
//! `let r = &p;` is `p` (`Walk::alias`). A refined variable, a field a
//! refinement is about, and what a refined reference points to can't be
//! borrowed `&mut` but straight to a call-scoped parameter (`call_scoped`),
//! after which their refinements, and the struct's about the field, are
//! proved again, of what the call left, before anything assumes them
//! (`Walk::post_now`, `Walk::reproving`); a place in a refined variable
//! (through fields and boxes) can't be at all. So the refinements of a
//! place hold of its value whenever it can be read: every way of making or
//! changing one checks them, a call lent one runs while nothing can read it
//! (and nothing unwinds), and anything else, generic code included, only
//! moves whole values.
//!
//! Postconditions (`ensures`, a result's refinement) are proved by the
//! callee at each return, of what's behind its call-scoped `&mut`s then,
//! and learned by the caller of the places it lent, once they're forgotten
//! (`Walk::post_now`): nothing made from such a parameter outlives the call, so
//! what's behind it at return is what's there when the caller next reads
//! it. An intrinsic's may be about a `&mut` whose borrow outlives the call,
//! its value when that ends (a prophecy, trusted), which is also when the
//! caller next reads the place. A refinement's predicate
//! names only what can't change. What a call returns has its function's
//! refinement by induction on how deep the calls go, as for effects: a call
//! that never returns gives nothing to count on. And what's called through
//! a value can't have refined parameters, nor a trait's method, nor an
//! impl's of one, so every call that skips a check is of a function with
//! nothing to check. An impl's method of a trait can refine its result and
//! ensure more, which a call learns only where it's known to be of that
//! impl (`Walk::callee_at`): monomorphisation picks the same one.
//!
//! A predicate can name a struct's field, of anything it names, at any
//! depth (`s.head.len()`; `Checker::pred_place`): to the logic a struct's
//! value is its fields' values, so a field is a function of the value, as a
//! measure is, read as the value it's of is. Behind a `&mut` it follows a
//! measure's rules (`Checker::pred_mutable`); in a signature or a field's
//! refinement it's seen as far as that is (`Checker::field_reach`), so no
//! proof outside a module hangs on what the module keeps to itself. Equal
//! values have equal measures (`Walk::same_measures`), where branches meet
//! and where a free theorem says which value a result is.
//!
//! An enum's value has *parts* (`Parts`): which variant it is and each
//! variant's fields, functions of the value as measures are; a refinement
//! of a type argument is a fact about a field under the condition that the
//! value is that variant (`Walk::part`), so one that can't hold of a
//! variant that isn't there says nothing.
//!
//! A call of a generic function says, of each of its *free* type
//! parameters (only markers bound one, and it's only whole or in enums'
//! fields in the signature: `refine/free.rs`), that each value of it in the
//! result is one of those in the arguments, of the variants they're of
//! (`Walk::free_theorems`): it can't make one (parametricity, lemma P1 of
//! docs/55-free-theorems.md), which the interpreter checks at each call.
//! More generally (`targs`), what a call gives back, and leaves behind a
//! `&mut`, of a type parameter only markers and consumers bound is one of
//! the cases of what it was given: what its arguments have, what's
//! declared of each place it's lent, the place's own refinement too, and
//! what each closure written in the call gives, by its summary
//! (`summary.rs`, docs/74-refined-instantiation.md).

mod diagnostics;
mod facts;
mod free;
mod going;
mod guesses;
mod items;
mod laws;
mod logic;
pub use logic::{Work, work};
mod mir;
mod sources;
mod summary;
mod targs;

use super::Checker;
use super::meant::Meant;
use super::typed::Res;
use crate::ast::*;
use crate::error::{Error, Span};
use crate::traits::{INT, SIGNED, UNSIGNED};
use crate::types::{IntTy, Subst, Type, all_fields, struct_fields};
use diagnostics::Invalidation;
pub(super) use diagnostics::ProofFailure;
use laws::LawInstance;
pub(super) use laws::{LawCheck, LawPost};
use logic::{Failure, Formula, Kind, Lin, Var};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The refinements written in a type that can have them, the whole
/// value's and those of its type arguments (see
/// docs/53-refined-type-arguments.md and docs/60-refined-type-arguments.md),
/// whose names are in `Checker::pred_names`.
#[derive(Debug, Clone)]
pub(super) struct Refinement {
    parts: Vec<Part>,
    /// The type it refines, without them, if it's of a value.
    base: Option<Type>,
}

/// The way to a part of a value: the variant and field of each enum on
/// the way to it.
type Way = Vec<(usize, usize)>;

/// For each parameter of a function, if it's lend-framed (`lend_framed`),
/// what its result can write.
pub(super) type Framed = Vec<Option<Writes>>;

/// Why a postcondition can't name a place of a lend-framed parameter at
/// return (`Checker::framed`): its measure isn't free in a type parameter
/// the result writes; what it reads isn't known; or it reads a place of a
/// type the result writes, or one that may be (`Is`), what's in one
/// (`In`), or a value with one in it (`Has`).
enum Unframed {
    Free,
    Unknown,
    Is(Type),
    In(Type),
    Has(Type),
}

/// A place a measure, or a postcondition, reads (`Checker::framed`): the
/// types of the places it's in, it last; and whether it reads the value
/// there, rather than which variant it is.
struct Read {
    path: Vec<Type>,
    whole: bool,
}

/// What the result of a function can write through what a lend-framed
/// parameter lent it (`lend_framed`): values of `types`, each a type
/// parameter or a type with no reference in it, in places of those types.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Writes {
    types: Vec<Type>,
    /// The function's type parameters a bound can make or change a value
    /// of: a place of one may be anything, a place of any of `types` too.
    bound: Vec<String>,
}

/// What a change to a place keeps: of each place in it, the measures it
/// leaves as they were (`Walk::frames_of`).
type Keeps = Vec<(Place, Vec<String>)>;

/// What a loop's frame keeps of a place, before it changes
/// (`Walk::measures_now`): a measure's value, or what it gives, if it's
/// an iterator (docs/82-item-invariants.md).
enum Was {
    Measure(Val),
    Items(std::rc::Rc<targs::Tree>),
}

/// One predicate of a refinement, and the parts of the value it's of.
#[derive(Debug, Clone)]
struct Part {
    pred: Expr,
    /// Its binder, as written: `""` for a postcondition's. For messages.
    binder: String,
    /// Where each part of the value it's of is, as the variant and field
    /// of each enum on the way to it: one way, `[]`, for the whole value;
    /// for the `T` of `Option<T>`, `[(1, 0)]`, the field of `Some`. None
    /// if it's `carried`.
    ways: Vec<Way>,
    /// Where it is in the type, as `TypeExpr::refinements` says, but with
    /// a type's lifetime arguments not counted: a position (`targs::Pos`).
    path: Vec<usize>,
    /// Is it somewhere a way through enums doesn't get to: in a struct's
    /// type arguments, a tuple's, behind a reference or a box, or a slice's
    /// or array's elements? Then it's what every value there has, which
    /// generic code keeps by parametricity (`targs`).
    carried: bool,
    /// Of a trait's method's refinement that an impl's has too: what the
    /// types its measures are of, written in the trait's, are in the
    /// impl's (`Checker::inherit`, docs/86-trait-contracts.md).
    scope: Option<std::sync::Arc<crate::types::Subst>>,
}

impl Part {
    fn text(&self) -> String {
        crate::pretty::expr_text(&self.pred)
    }
}

impl Refinement {
    /// One of the whole value: a postcondition's, say.
    fn whole(pred: Expr) -> Refinement {
        Refinement {
            parts: vec![Part {
                pred,
                binder: String::new(),
                ways: vec![Vec::new()],
                path: Vec::new(),
                carried: false,
                scope: None,
            }],
            base: None,
        }
    }

    /// Does it say anything a way through enums gets to: of the whole
    /// value, or a type argument of an enum's?
    fn has_ways(&self) -> bool {
        self.parts.iter().any(|p| !p.carried)
    }

    /// Does it say anything of what every value somewhere a way doesn't
    /// get to is (`Part::carried`)?
    fn has_carried(&self) -> bool {
        self.parts.iter().any(|p| p.carried)
    }

    /// It without its carried parts, if it has any others.
    fn ways_only(&self) -> Option<Refinement> {
        self.has_ways().then(|| Refinement {
            parts: self.parts.iter().filter(|p| !p.carried).cloned().collect(),
            base: self.base.clone(),
        })
    }

    /// Its predicates.
    fn preds(&self) -> impl Iterator<Item = &Expr> {
        self.parts.iter().map(|p| &p.pred)
    }
}

/// The expression a block of none but it is, as a branch of an `if` in a
/// measure's body is written: `{ a }`; or another `if`, an `else if`.
fn block_tail(e: &Expr) -> Option<&Expr> {
    match &e.kind {
        ExprKind::Block(stmts, Some(tail)) if stmts.is_empty() => Some(tail),
        ExprKind::If(..) => Some(e),
        _ => None,
    }
}

/// How many measures' bodies the walk unfolds, one inside another
/// (`Walk::unfolding`).
const UNFOLD_DEPTH: usize = 16;

/// Does `t` have a type parameter in it?
fn has_params(t: &Type) -> bool {
    matches!(t, Type::Param(..)) || t.parts().any(has_params)
}

/// The symbol of `str::len`, the measure.
const STR_LEN: &str = "<str>::len";

/// The symbol of a slice's `len`, the measure.
const SLICE_LEN: &str = "<[T]>::len";

/// What a predicate's part is, in the logic: an integer, of ℤ, whatever
/// the integer types of what it names, or a `bool`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    Int,
    Bool,
}

/// What a postcondition's side of an `==` is at return, which the call
/// defines (`Walk::definitions`): its result, or a place of the caller's.
enum Target {
    Result,
    Place(Place),
}

/// What a side of a predicate's `==` or `!=` is: of a sort of the logic,
/// or a whole value of a type that isn't in it (docs/85-values-in-predicates.md).
enum Operand {
    Sort(Sort),
    Value(Type),
}

impl std::fmt::Display for Sort {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Sort::Int => "an integer",
            Sort::Bool => "`bool`",
        })
    }
}

/// The refinements in a function's signature, by symbol (`Checker::refined`).
#[derive(Debug, Clone)]
pub(super) struct RefinedSig {
    name: String,
    /// Its parameters' names.
    names: Vec<String>,
    /// Its type parameters, and its impl's, in order, as its type arguments
    /// are: what its const parameters are at a call.
    type_params: Vec<String>,
    params: Vec<Option<Refinement>>,
    ret: Option<Refinement>,
    /// What it `ensures`, with names as in `ret`.
    ensures: Vec<Refinement>,
    /// Which parameters are call-scoped `&mut`s (`call_scoped`): a call
    /// lending a place to one can learn what `ensures` says of it, and a
    /// field a refinement is about can be lent to one. Lend-framed ones
    /// count, once the signature's checked: what they ensure is true when
    /// the borrow ends.
    scoped: Vec<bool>,
    /// The lend-framed parameters (`lend_framed`), each with what its
    /// result can write.
    framed: Framed,
    /// Of an impl's method that refines a parameter itself, so asks less
    /// than its trait's: the trait, what its method asks of each parameter,
    /// and which the impl's refines, which the walk of its body proves is
    /// enough for what it asks (D1 of docs/86-trait-contracts.md).
    asked: Option<Asked>,
    /// The effects it says when it has: `with panic if P` (lemma C2 of
    /// docs/90-conditional-effects.md).
    pub(super) conds: Vec<Cond>,
    /// What it `ends by`, each an integer of its parameters as they're
    /// given (docs/138-ends.md).
    ends: Vec<Expr>,
}

/// An effect a function has only where a bound doesn't hold: `panic
/// unless Self: BoundedIterator` (docs/92-where-a-bound-holds.md).
#[derive(Debug, Clone)]
pub(in crate::check) struct Unless {
    /// `panic`, `alloc` or `global`.
    pub(in crate::check) atom: Type,
    /// The bound, in the terms of the function's scheme.
    pub(in crate::check) pred: crate::traits::Pred,
    /// As written, for messages.
    pub(in crate::check) text: String,
}

/// An effect a function has only where some bounds don't all hold: by an
/// `unless` it says, `panic unless T: Small` (docs/92-where-a-bound-holds.md),
/// or by an associated effect it says, whose binding hangs on bounds where
/// it's said, `with Self::e` of `effect e = {I::e, panic unless I:
/// BoundedIterator}` (docs/96-associated-effects-unless.md); its body is
/// walked again under them all.
#[derive(Debug, Clone)]
pub(in crate::check) struct ScenarioGuard {
    /// `panic`, `alloc` or `global`.
    pub(in crate::check) atom: Type,
    /// The bounds, in the terms of the function's scheme.
    pub(in crate::check) preds: Vec<crate::traits::Pred>,
    /// The bounds, for messages: `I: BoundedIterator`.
    pub(in crate::check) text: String,
    /// What the function says that makes it so, for messages, quoted:
    /// "`with panic unless T: Small`", or "`with Self::e`, which has no
    /// `panic` there".
    pub(in crate::check) said: String,
}

/// What a walk of a function's body under the bound of one of its
/// `unless`es found: the operators that can't panic there, and the
/// effects that can't happen at its calls.
#[derive(Clone)]
pub(in crate::check) struct Scenario {
    pub(in crate::check) guard: ScenarioGuard,
    pub(in crate::check) proved: HashSet<NodeId>,
    pub(in crate::check) excused: HashMap<NodeId, Vec<Type>>,
}

/// An effect a function has only when its condition holds of what it's
/// given: `panic if x > 3`.
#[derive(Debug, Clone)]
pub(super) struct Cond {
    /// `panic`, `alloc` or `global`.
    pub(super) atom: Type,
    /// Of the parameters, as they're given.
    pub(super) pred: Refinement,
    /// As written, for messages.
    pub(super) text: String,
}

/// What a trait's method asks of an impl's that refines a parameter
/// itself (`RefinedSig::asked`).
#[derive(Debug, Clone)]
pub(super) struct Asked {
    /// The trait.
    tr: String,
    /// What it asks of each parameter.
    params: Vec<Option<Refinement>>,
    /// Which parameters the impl's method refines itself.
    own: Vec<bool>,
}

/// A trait's method's or law's contract, in another function's terms
/// (`Checker::translated`).
pub(super) struct Translated {
    params: Vec<Option<Refinement>>,
    ret: Option<Refinement>,
    ensures: Vec<Refinement>,
}

/// The refinements of a struct's fields, by the struct's symbol
/// (`Checker::field_refined`). They're kept by every value of it: but one
/// that hangs on a bound (`guards`), only by a value at types that meet
/// it. The walk reads them through `Walk::refined_fields`, which says
/// which a value has where the walk is; nothing else may read `refs`
/// to assume or to skip a proof.
#[derive(Debug, Clone)]
pub(super) struct RefinedFields {
    /// The struct's name.
    name: String,
    /// Its fields' names.
    names: Vec<String>,
    refs: Vec<Option<Refinement>>,
    /// The fields each field's refinement names, other than itself.
    named: Vec<Vec<usize>>,
    /// The bound each field's refinement hangs on, if it ends `where I:
    /// Trait`, in the struct's type parameters: only a value of the
    /// struct at types that meet it has the refinement
    /// (docs/93-invariants-where.md).
    guards: Vec<Option<crate::traits::Pred>>,
}

/// A bound a walk couldn't prove, which the refinement of field `field`
/// of struct `name` hangs on, at the types the walk met the struct at
/// (`Checker::field_asks`).
#[derive(Debug, Clone)]
pub(in crate::check) struct FieldAsk {
    pub(in crate::check) pred: crate::traits::Pred,
    pub(in crate::check) field: String,
    pub(in crate::check) name: String,
}

impl RefinedFields {
    /// The refined fields whose refinements are about field `i`: its own,
    /// and those that name it.
    fn about(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.refs.len())
            .filter(move |&j| self.refs[j].is_some() && (j == i || self.named[j].contains(&i)))
    }

    /// Is field `i`'s refinement about it alone: naming no other field,
    /// and named by no other's? Then it's what's declared of the field's
    /// place (`targs::field_decl`), which a `&mut` to it says, so what's
    /// written through that has it (D6 of docs/67-refinement-aliases.md).
    fn alone(&self, i: usize) -> bool {
        self.refs.get(i).is_some_and(Option::is_some)
            && self.named[i].is_empty()
            && self.about(i).all(|j| j == i)
    }

    /// A field a refinement relates field `i` to, if there's one: one that
    /// `i`'s refinement names, or one whose refinement names `i`. With none,
    /// `i` is apart: no refinement is about it and another field, so a
    /// closure may change it while the function changes the rest (K2 of
    /// docs/77-method-captures.md).
    pub(super) fn related(&self, i: usize) -> Option<usize> {
        if let Some(&j) = self.named.get(i).and_then(|n| n.first()) {
            return Some(j);
        }
        (0..self.refs.len()).find(|&j| j != i && self.named[j].contains(&i))
    }

    /// Why field `i` isn't apart, if it isn't (`related`).
    pub(super) fn relates(&self, i: usize) -> Option<String> {
        let j = self.related(i)?;
        Some(format!(
            "a refinement of `{}` relates `{}` to `{}`",
            self.name, self.names[i], self.names[j]
        ))
    }

    /// Why a place in field `i` isn't apart from the rest of the field, if
    /// it isn't: the field has a refinement of its own, which may relate
    /// the places in it.
    pub(super) fn own(&self, i: usize) -> Option<String> {
        self.refs.get(i)?.as_ref()?;
        Some(self.why(i, i))
    }

    /// Why field `i` would have to be proved again after a call it's
    /// lent to, if it would: a refinement is about it.
    fn constrained(&self, i: usize) -> Option<String> {
        let j = self.about(i).next()?;
        Some(self.why(i, j))
    }

    /// Why field `i` can't be borrowed `&mut` but straight to a call, if
    /// it can't: a refinement about it that isn't about it alone, which a
    /// reference to it couldn't say.
    fn refused(&self, i: usize) -> Option<String> {
        match self.alone(i) {
            true => None,
            false => self.constrained(i),
        }
    }

    fn why(&self, i: usize, j: usize) -> String {
        match j == i {
            true => format!(
                "field `{}` of `{}` has a refinement",
                self.names[i], self.name
            ),
            false => format!(
                "the refinement of field `{}` of `{}` names it",
                self.names[j], self.name
            ),
        }
    }
}

/// The refinements of an enum's variants' fields, by the enum's symbol
/// (`Checker::variant_refined`): every value of a variant has its
/// fields' (docs/67-refinement-aliases.md).
#[derive(Debug, Clone)]
pub(super) struct RefinedVariants {
    /// The enum's name.
    name: String,
    variants: Vec<RefinedVariant>,
}

impl RefinedVariants {
    /// The first field of variant `v` with a refinement, if it has one.
    pub(super) fn refined_field(&self, v: usize) -> Option<usize> {
        let refs = &self.variants.get(v)?.refs;
        refs.iter().position(Option::is_some)
    }
}

/// One variant's, of `RefinedVariants`.
#[derive(Debug, Clone)]
struct RefinedVariant {
    name: String,
    refs: Vec<Option<Refinement>>,
    /// The fields before it each field's refinement names, by their
    /// binders.
    named: Vec<Vec<usize>>,
}

impl RefinedVariant {
    /// Is field `j`'s refinement about it alone: naming no other field, and
    /// named by no other's? Then it's what's declared of the field's place
    /// (`targs::variant_decl`), which a `&mut` to it says.
    fn alone(&self, j: usize) -> bool {
        self.named.get(j).is_some_and(Vec::is_empty) && !self.named.iter().any(|n| n.contains(&j))
    }

    /// Why field `j` can't be borrowed `&mut`, if it can't: another
    /// field's refinement names it, or its own names another, which a
    /// write through the reference couldn't keep.
    fn constrained(&self, enum_name: &str, j: usize) -> Option<String> {
        if let Some(k) = (0..self.named.len()).find(|&k| self.named[k].contains(&j)) {
            return Some(format!(
                "the refinement of field {k} of `{enum_name}::{}` names it",
                self.name
            ));
        }
        (!self.named.get(j)?.is_empty()).then(|| {
            format!(
                "field {j} of `{enum_name}::{}` has a refinement that names another field",
                self.name
            )
        })
    }
}

/// A measure: a method of `&self` marked `#[measure]`, which a predicate
/// can call (see docs/21-measures.md). What it gives depends on the value
/// alone, and it always gives something: so it's a function of the value,
/// in the logic as in the program.
#[derive(Debug, Clone)]
pub(super) struct Measure {
    name: String,
    /// What it gives: an integer type or `bool`.
    ret: Type,
    /// The module it's in, where it's its body; elsewhere it's only what's
    /// been learned of it.
    module: usize,
    /// Its body, a term of the logic over `self`'s fields and measures, or
    /// `None` for an intrinsic.
    body: Option<Expr>,
    /// Is it of a slice or a string, so of the reference to one?
    unsized_self: bool,
    /// Is it an array's intrinsic, its length?
    of_array: bool,
    /// The measures its body uses, once it's been checked.
    uses: Vec<String>,
    /// Does its body read a field? If not, it's only other measures, so
    /// it can be its body anywhere, without seeing what its module hides.
    reads_fields: bool,
    /// The trait it's a method of, if it's a trait's: then its `body` is
    /// the trait's default, if it has one, and at a type that has an impl
    /// of the trait, it's the impl's (docs/86-trait-contracts.md).
    of_trait: Option<String>,
    /// The measures its body calls of `self` itself, not of a field of it:
    /// what a call of it can come back to on the same value, and so must
    /// not, for it to end (`Checker::measure_loops`).
    self_uses: Vec<String>,
}

/// A signature's or a struct's refinements, to be checked once every
/// impl is collected, as a predicate may call a measure of any.
#[derive(Debug, Clone)]
pub(super) enum Pending {
    Sig {
        f: Box<FnDecl>,
        params: Vec<Type>,
        ret: Type,
        kind: SigKind,
        owner: (String, String),
        /// Its const parameters, and its impl's, as declared.
        consts: Vec<Ident>,
        /// Its impl's type, if it's an impl's method: what `Self` is in a
        /// type its predicates write, `greatest::<Self>()`.
        this: Option<Box<Type>>,
    },
    Fields {
        s: Box<StructDecl>,
        symbol: String,
    },
    Variants {
        e: Box<EnumDecl>,
        symbol: String,
    },
    /// A refinement alias, by symbol: what it stands for is checked where
    /// it's declared, for any arguments (D1 of docs/67-refinement-aliases.md).
    Alias(String),
}

/// What a signature is of, which says how far its refinements are seen
/// (`Checker::pred_reach`).
#[derive(Debug, Clone, Copy)]
pub(super) enum SigKind {
    /// A function's, or an inherent method's: as far as it is.
    Own,
    /// A trait's method's: as far as the trait is, its visibility here, as
    /// each impl's method has them too (docs/86-trait-contracts.md).
    Trait(Vis),
    /// An impl's method of a trait: everywhere, as an impl is seen wherever
    /// its trait and type are. But one of `DiscardWhen`'s, whose `self` is
    /// refined, which each drop that calls it proves (lemma W1 of
    /// docs/80-discard-when.md): as far as it is, as no call through the
    /// trait is made.
    Impl { discard_when: bool },
}

/// What a name in a predicate is.
#[derive(Debug, Clone)]
pub(super) enum PredName {
    /// The refinement's own, the value refined.
    Binder,
    /// A field of the struct, by index, in a field's refinement.
    Field(usize),
    /// The function's parameter, by index.
    Param(usize),
    /// A local variable, by id.
    Local(NodeId),
    /// A const parameter of the function, or of the struct, in a field's
    /// refinement, by name.
    Const(String),
    /// A const item, by symbol: its value (see `Walk::const_item`).
    Item(String),
}

/// What a name a predicate is checked in names: a value, of this type,
/// declared there, or a `mut` variable.
enum Named {
    Value(Type, PredName, Span),
    Mut,
    /// One it can't name, and why.
    Not(String),
}

/// What a path in a predicate names (`Checker::pred_place`): of what type,
/// from which name, written `name`, and whether it's behind a `&mut` on
/// the way, so that what's there can change.
struct PredPlace {
    ty: Type,
    named: PredName,
    name: String,
    through_mut: bool,
    /// The types of the places it's in, from what the name points to, or
    /// its field, down to it, itself last: what a lend-framed parameter's
    /// result can't write, for it to be named at return (`Checker::framed`).
    path: Vec<Type>,
}

impl Checker {
    /// Checks the refinements in the signature of `f`, whose parameters
    /// and result have the types `params` and `ret` without them, and
    /// keeps them. `own` is false in a trait's methods and an impl's for a
    /// trait, whose are the trait's too (docs/86-trait-contracts.md).
    pub(super) fn refined_signature(
        &mut self,
        f: &FnDecl,
        params: &[Type],
        ret: &Type,
        own: bool,
    ) -> Result<(), Error> {
        // `Self` is the impl's type, in an impl's method.
        let (params, ret) = match &self.sig_self {
            Some(t) => {
                let s = crate::types::Subst::new(&["Self".to_string()], std::slice::from_ref(t));
                (params.iter().map(|p| s.apply(p)).collect(), s.apply(ret))
            }
            None => (params.to_vec(), ret.clone()),
        };
        let (params, ret) = (&params[..], &ret);
        if f.measure.is_some() {
            self.measure_signature(f, params, ret)?;
        }
        let written: Vec<TypeExpr> = (f.params.iter().map(|p| &p.ty).chain([&f.ret]))
            .map(|t| self.written_out(t))
            .collect();
        let conditional = (f.effects.iter()).any(|s| {
            s.items
                .iter()
                .any(|i| i.cond.is_some() || i.unless.is_some())
        });
        if written.iter().all(|t| t.refinements().is_empty())
            && f.ensures.is_empty()
            && !conditional
            && f.ends.as_ref().is_none_or(|e| e.by.is_empty())
        {
            return Ok(());
        }
        // Its predicates may call measures of impls not collected yet, so
        // they're checked once all are.
        let mut consts = self.const_decls.clone();
        consts.extend(
            f.generics
                .types
                .iter()
                .filter(|p| f.generics.is_const(p))
                .cloned(),
        );
        let kind = match (own, &self.sig_self, &self.sig_trait) {
            (true, ..) => SigKind::Own,
            (false, Some(_), _) => SigKind::Impl {
                discard_when: self.sig_discard_when,
            },
            (false, None, Some((_, vis, _))) => SigKind::Trait(*vis),
            (false, None, None) => unreachable!("a trait's method is checked with its trait's"),
        };
        self.pending_refined.push(Pending::Sig {
            f: Box::new(f.clone()),
            params: params.to_vec(),
            ret: ret.clone(),
            kind,
            owner: self.sig_owner.clone(),
            consts,
            this: self.sig_self.clone().map(Box::new),
        });
        Ok(())
    }

    /// Which parameters of function `symbol` are call-scoped `&mut`s
    /// (`call_scoped`); none, if it isn't one the checker knows. A trait's
    /// method's are what its signature says, as every impl's method's has
    /// the same types, lifetimes and lifetime bounds (`same_signature`):
    /// whichever runs, the reference can't outlive the call (lemma I7 of
    /// docs/93-invariants-where.md).
    pub(super) fn scoped_params(&self, symbol: &str) -> Vec<bool> {
        if let Some(sig) = self.refined.get(symbol) {
            return sig.scoped.clone();
        }
        let Some(scheme) = self.callee_scheme(symbol) else {
            return Vec::new();
        };
        match &scheme.ty {
            Type::Fn(sig) => call_scoped(&sig.params, &sig.ret, &scheme.bounds),
            _ => Vec::new(),
        }
    }

    /// The parameters of function `symbol` its refinements name, by index.
    pub(super) fn named_params(&self, symbol: &str) -> Vec<usize> {
        let mut out = Vec::new();
        let Some(sig) = self.refined.get(symbol) else {
            return out;
        };
        for r in sig
            .params
            .iter()
            .chain([&sig.ret])
            .flatten()
            .chain(&sig.ensures)
        {
            for pred in r.preds() {
                each_expr(pred, &mut |e| {
                    if let Some(PredName::Param(j)) = self.pred_names.get(&e.id) {
                        out.push(*j);
                    }
                });
            }
        }
        out
    }

    /// Checks the refinements whose checks waited for every impl to be
    /// collected (see `Pending`).
    pub(super) fn pending_refinements(&mut self) -> Result<(), Error> {
        for p in std::mem::take(&mut self.pending_refined) {
            match p {
                Pending::Sig {
                    f,
                    params,
                    ret,
                    kind,
                    owner,
                    consts,
                    this,
                } => {
                    let id = self.fns.iter().position(|d| d.symbol == owner.0);
                    self.pred_owner = id.map(super::scope::FnId);
                    self.module = f.module;
                    // What its type parameters implement: a `T: Int`'s
                    // values are integers to a predicate, and a trait's
                    // method's `Self` has the trait's measures. And its
                    // equalities, which decide whether an impl whose
                    // bounds say one holds: `W<F, T>`'s measures, of an
                    // `impl<F, T: Tr<N = F>> M for W<F, T>`, and the
                    // parameters an impl's bounds fix of a type a law's
                    // predicates measure, `Map<Self, F>`'s `U`, by `F`'s
                    // (docs/88-iterator-laws.md).
                    // And its type parameters are in scope, as in its
                    // body, for `greatest::<T>()`.
                    let (env, eqs, type_params) = match self.scheme_of(&owner.0) {
                        Some(scheme) => (
                            scheme.preds.clone(),
                            scheme.eqs.clone(),
                            scheme.params.clone(),
                        ),
                        None => Default::default(),
                    };
                    self.sig_owner = owner;
                    let outer = std::mem::replace(&mut self.adts.proj.env, env);
                    let outer_eqs = std::mem::replace(&mut self.adts.proj.local, eqs);
                    let outer_params = std::mem::replace(&mut self.type_params, type_params);
                    let outer_self = std::mem::replace(&mut self.self_ty, this.map(|t| *t));
                    let checked = self.sig_refinements(&f, &params, &ret, kind, &consts);
                    self.adts.proj.env = outer;
                    self.adts.proj.local = outer_eqs;
                    self.type_params = outer_params;
                    self.self_ty = outer_self;
                    checked?;
                }
                Pending::Fields { s, symbol } => {
                    self.pred_owner = None;
                    self.module = s.module;
                    // What its type parameters implement, and its
                    // equalities, as it says: a field of one has the
                    // trait's measures.
                    let (env, eqs) = match self.adts.get(&symbol) {
                        Some(d) => (d.preds.clone(), d.eqs.clone()),
                        None => (Vec::new(), Vec::new()),
                    };
                    let outer = std::mem::replace(&mut self.adts.proj.env, env);
                    let outer_eqs = std::mem::replace(&mut self.adts.proj.local, eqs);
                    let checked = self.fields_now(&s, &symbol);
                    self.adts.proj.env = outer;
                    self.adts.proj.local = outer_eqs;
                    checked?;
                }
                Pending::Variants { e, symbol } => {
                    self.pred_owner = None;
                    self.module = e.module;
                    self.variants_now(&e, &symbol)?;
                }
                Pending::Alias(symbol) => {
                    self.pred_owner = None;
                    self.alias_now(&symbol)?;
                }
            }
        }
        Ok(())
    }

    /// Gives each impl's method of a trait its trait's contract (D1 of
    /// docs/86-trait-contracts.md, lemma B1): a parameter it doesn't refine
    /// has the trait's refinement, and what its result and `ensures` say
    /// adds to what the trait's do. So its body is checked to keep the
    /// trait's promises, for every call through the trait, and a call
    /// known to be of it learns both. One that refines a parameter keeps
    /// what the trait asks (`RefinedSig::asked`), which must be enough.
    pub(super) fn inherit_contracts(&mut self) -> Result<(), Error> {
        let mut work = Vec::new();
        for d in &self.traits.impls {
            let Some(tr) = &d.trait_name else {
                continue;
            };
            // Its `discard`'s refined `self` is proved at each drop that
            // calls it (lemma W1 of docs/80-discard-when.md), never through
            // the trait.
            if tr == crate::traits::DISCARD_WHEN {
                continue;
            }
            for (name, symbol) in &d.methods {
                let Some(m) = self.traits.method(tr, name) else {
                    continue;
                };
                // One that asks something itself must be checked against
                // its trait's, even one that asks nothing.
                let asks = (self.refined.get(symbol))
                    .is_some_and(|sig| sig.params.iter().any(Option::is_some));
                if self.refined.contains_key(&m.symbol) || asks {
                    let impl_params = d.params.as_slice().len();
                    let ty = d.self_ty.clone();
                    work.push((
                        tr.clone(),
                        ty,
                        impl_params,
                        m.symbol.clone(),
                        symbol.clone(),
                    ));
                }
            }
        }
        for (tr, self_ty, impl_params, trait_symbol, symbol) in work {
            self.inherit(&tr, &self_ty, impl_params, &trait_symbol, &symbol)?;
        }
        Ok(())
    }

    /// Checks each impl's method of a trait's measure is a measure too, and
    /// only those are (D2 of docs/86-trait-contracts.md): a predicate that
    /// calls one through the trait is of the impl's, which must then be a
    /// function of the value, as a measure is (lemma B2). Not yet of a
    /// slice or a string, whose measures are of the reference to it.
    ///
    /// And that no impl gives its own of a measure its trait gives a body
    /// (a default is final, B2): generic code unfolds the default, as what
    /// the measure is of every type, which an impl's own would make untrue
    /// of its type, as monomorphisation would run its own.
    pub(super) fn impl_measures(&self) -> Result<(), Error> {
        for d in &self.traits.impls {
            let Some(tr) = &d.trait_name else {
                continue;
            };
            for (name, symbol) in &d.methods {
                let Some(m) = self.traits.method(tr, name) else {
                    continue;
                };
                let theirs = self.measures.contains_key(&m.symbol);
                let mine = self.measures.contains_key(symbol);
                let Some(f) = self.fn_def(symbol) else {
                    continue;
                };
                let ty = &d.self_ty;
                let err = |what: String| Err(Error::ty(f.name.span, what));
                match (theirs, mine) {
                    (true, _) if self.measures[&m.symbol].body.is_some() => {
                        return err(format!(
                            "`{name}` has a body in trait `{tr}`, which is what it is of every \
                             type: generic code counts on it, so `{ty}` can't give its own"
                        ));
                    }
                    (true, false) => {
                        return err(format!(
                            "`{name}` is a measure in trait `{tr}`, so `{ty}`'s must be one too: \
                             mark it `#[measure]`, and give it a measure's body"
                        ));
                    }
                    (false, true) => {
                        return err(format!(
                            "`{name}` isn't a measure in trait `{tr}`, so `{ty}`'s can't be one: \
                             a predicate couldn't call it through the trait"
                        ));
                    }
                    (true, true) if matches!(ty, Type::Slice(_) | Type::Str) => {
                        return err(format!(
                            "a trait's measure can't be implemented for `{ty}` yet: its measures \
                             are of the reference to it"
                        ));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Fills `Measures::of_trait` and `Measures::typed`, for
    /// monomorphisation.
    pub(super) fn measure_tables(&mut self) {
        let mut of_trait = HashMap::default();
        let mut typed = HashSet::default();
        for (symbol, m) in &self.measures {
            if let Some(tr) = &m.of_trait {
                of_trait.insert(symbol.clone(), (tr.clone(), m.name.clone()));
            }
            if self.depends_on_type(symbol) {
                typed.insert(symbol.clone());
            }
        }
        self.info.measures.of_trait = of_trait;
        self.info.measures.typed = typed;
    }

    /// Does what measure `symbol` is depend on the type it's of: is it a
    /// trait's, or does its body call one, of a field whose type is one of
    /// its impl's type parameters, say?
    pub(super) fn depends_on_type(&self, symbol: &str) -> bool {
        self.depends_on_type_past(symbol, &mut Vec::new())
    }

    /// `depends_on_type`, past the measures on `seen`: a program refused
    /// for a measure defined by itself (`measure_body`) may have a circle.
    fn depends_on_type_past<'s>(&'s self, symbol: &'s str, seen: &mut Vec<&'s str>) -> bool {
        let Some(m) = self.measures.get(symbol) else {
            return false;
        };
        if m.of_trait.is_some() {
            return true;
        }
        seen.push(symbol);
        (m.uses.iter()).any(|u| !seen.contains(&u.as_str()) && self.depends_on_type_past(u, seen))
    }

    /// Checks no measure of an impl of a trait comes back to itself on the
    /// same value: a call of a trait's measure of `self` is the impl's, at
    /// the impl's type, so `size` calling `self.empty()`, a default calling
    /// `self.size()`, would never end. Calls of a field's measures are of
    /// a smaller value, which do.
    pub(super) fn measure_loops(&self) -> Result<(), Error> {
        for d in &self.traits.impls {
            let Some(tr) = &d.trait_name else {
                continue;
            };
            let Some(t) = self.traits.traits.get(tr) else {
                continue;
            };
            for m in &t.methods {
                if !self.measures.contains_key(&m.symbol) {
                    continue;
                }
                let start = self.measure_at(&m.symbol, &d.self_ty);
                let mut path = vec![start.clone()];
                if let Some(back) = self.self_loop(&d.self_ty, &mut path) {
                    let span = (d.methods.iter().find(|(n, _)| *n == m.name))
                        .and_then(|(_, s)| self.fn_def(s))
                        .map(|f| f.name.span)
                        .or(m.span)
                        .unwrap_or(Span::new(0, 0));
                    return Err(Error::ty(
                        span,
                        format!(
                            "measure `{}` of `{}` calls itself on the same value, through `{}`: \
                             it would never end",
                            m.name, d.self_ty, self.measures[&back].name
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    /// Measure `symbol` of a value of type `ty`: the impl's, if it's a
    /// trait's and `ty` has an impl of the trait with its own, or else
    /// itself.
    fn measure_at(&self, symbol: &str, ty: &Type) -> String {
        let Some(tr) = self.measures.get(symbol).and_then(|m| m.of_trait.as_ref()) else {
            return symbol.to_string();
        };
        let name = &self.measures[symbol].name;
        match self.traits.select(ty, Some(tr), &[]) {
            Some((i, _)) => (self.traits.impls[i].methods.iter())
                .find(|(n, _)| n == name)
                .map_or(symbol.to_string(), |(_, s)| s.clone()),
            None => symbol.to_string(),
        }
    }

    /// A measure the last of `path`, of a value of type `ty`, calls of
    /// that value that's already on `path`, if there is one.
    fn self_loop(&self, ty: &Type, path: &mut Vec<String>) -> Option<String> {
        let last = path.last().expect("not empty").clone();
        let uses = self.measures.get(&last).map(|m| m.self_uses.clone());
        for u in uses.unwrap_or_default() {
            let u = self.measure_at(&u, ty);
            if path.contains(&u) {
                return Some(last);
            }
            path.push(u);
            if let Some(found) = self.self_loop(ty, path) {
                return Some(found);
            }
            path.pop();
        }
        None
    }

    /// Gives impl method `symbol`, of trait `tr`'s method `trait_symbol`,
    /// for `self_ty`, with `impl_params` type parameters of its impl's,
    /// what the trait's says (`inherit_contracts`).
    fn inherit(
        &mut self,
        tr: &str,
        self_ty: &Type,
        impl_params: usize,
        trait_symbol: &str,
        symbol: &str,
    ) -> Result<(), Error> {
        let theirs = match self.refined.get(trait_symbol) {
            Some(sig) => sig.clone(),
            None => self.fresh_sig(trait_symbol),
        };
        let (Some(their_scheme), Some(def)) = (self.scheme_of(trait_symbol), self.fn_def(symbol))
        else {
            return Ok(());
        };
        let (their_scheme, my_scheme) = (their_scheme.clone(), def.scheme.clone());
        let Some(Translated {
            params,
            ret,
            ensures,
        }) = self.translated(&theirs, &their_scheme, &my_scheme, self_ty, impl_params)
        else {
            return Ok(());
        };
        let mut sig = match self.refined.remove(symbol) {
            Some(sig) => sig,
            None => self.fresh_sig(symbol),
        };
        // What the trait promises of what's behind a `&mut` parameter at
        // return is about when it's done with it, only if the impl's is
        // done with it then too, as the trait's is.
        let promises = ret.is_some() || !ensures.is_empty();
        if promises
            && let Some(j) = (theirs.scoped.iter().zip(&sig.scoped)).position(|(t, m)| *t && !*m)
        {
            let span = self.fn_def(symbol).expect("an impl's method").name.span;
            return Err(Error::ty(
                span,
                format!(
                    "`{}` can't keep what trait `{tr}`'s promises of what's behind `{}` at \
                     return: what it gives back may still borrow it",
                    sig.name,
                    sig.names.get(j).map_or("its parameter", String::as_str)
                ),
            ));
        }
        // What the trait promises names its parameters' values as passed,
        // as an own signature's does, which can't name a `mut` one
        // (`Named::Mut`): an impl's `mut` one may be another by return,
        // and the body's would be checked of that one (H2 of retro 15).
        let def = self.fn_def(symbol).expect("an impl's method");
        let posts: Vec<&Part> = (theirs.ret.iter().chain(&theirs.ensures))
            .flat_map(|r| &r.parts)
            .collect();
        let named = |name: &str| posts.iter().any(|q| super::adts::names_var(&q.pred, name));
        let mutated = (theirs.names.iter().zip(&def.muts)).position(|(n, m)| *m && named(n));
        if let Some(j) = mutated {
            let mine = &def.params[j];
            let fix = match mine.as_str() {
                "self" => "take a `mut` copy by another name, `let mut s = self;`".to_string(),
                _ => format!("write `let mut {mine} = {mine};` in the body"),
            };
            return Err(Error::ty(
                def.name.span,
                format!(
                    "`{mine}` can't be `mut` in `{}`: what trait `{tr}` promises names it, as it \
                     was passed; {fix}",
                    def.name.name
                ),
            ));
        }
        if sig.params.iter().any(Option::is_some) {
            sig.asked = Some(Asked {
                tr: tr.to_string(),
                params: params.clone(),
                own: sig.params.iter().map(Option::is_some).collect(),
            });
        }
        for (mine, theirs) in sig.params.iter_mut().zip(params) {
            if mine.is_none() {
                *mine = theirs;
            }
        }
        sig.ret = match (sig.ret.take(), ret) {
            (Some(mut mine), Some(theirs)) => {
                mine.parts.extend(theirs.parts);
                Some(mine)
            }
            (mine, theirs) => mine.or(theirs),
        };
        sig.ensures.extend(ensures);
        self.refined.insert(symbol.to_string(), sig);
        Ok(())
    }

    /// The refinements of function `symbol`'s signature, with none in it:
    /// for an impl's method that writes none, to inherit its trait's.
    fn fresh_sig(&self, symbol: &str) -> RefinedSig {
        let scheme = self.scheme_of(symbol).expect("a function").clone();
        let (name, names) = match self.fn_def(symbol) {
            Some(def) => (def.name.name.clone(), def.params.clone()),
            None => (symbol.to_string(), Vec::new()),
        };
        let (params, ret) = match &scheme.ty {
            Type::Fn(sig) => (sig.params.clone(), (*sig.ret).clone()),
            _ => (Vec::new(), Type::Unit),
        };
        let scoped = call_scoped(&params, &ret, &scheme.bounds);
        let own = (self.traits.impls.iter())
            .find(|d| d.methods.iter().any(|(_, s)| s == symbol))
            .and_then(|d| Some((&d.self_ty, d.trait_name.as_deref()?)));
        let consumer = |t: &str| targs::consumer(&self.traits, t, &mut Vec::new());
        let framed = lend_framed(&self.adts, &scheme, own, &scoped, &consumer);
        RefinedSig {
            name,
            names,
            type_params: scheme.params.to_vec(),
            params: vec![None; params.len()],
            ret: None,
            ensures: Vec::new(),
            scoped,
            framed,
            asked: None,
            conds: Vec::new(),
            ends: Vec::new(),
        }
    }

    /// Contract `theirs`, of a trait's method or law of scheme
    /// `their_scheme` (generic over `Self`, then its own type parameters),
    /// in the terms of a function of scheme `mine`, whose `Self` is
    /// `self_ty` and whose own type parameters are those after its first
    /// `impl_params`: an impl's method, or the trait's method a law is of.
    /// Each part keeps its predicate, with what its types are in `mine`'s
    /// terms (`Part::scope`). `None` if their own type parameters don't
    /// line up.
    pub(super) fn translated(
        &mut self,
        theirs: &RefinedSig,
        their_scheme: &super::Scheme,
        mine: &super::Scheme,
        self_ty: &Type,
        impl_params: usize,
    ) -> Option<Translated> {
        // What's in the trait's method's signature, in the impl's: its
        // `Self` is the impl's type, and its own type parameters are the
        // impl's method's, in order (step 70 checked they line up).
        let their_own: Vec<String> = (their_scheme.params.as_slice().iter())
            .filter(|p| *p != "Self")
            .cloned()
            .collect();
        let params = mine.params.clone();
        let my_own = &params.as_slice()[impl_params.min(params.as_slice().len())..];
        if their_own.len() != my_own.len() {
            return None;
        }
        let mut names = vec!["Self".to_string()];
        names.extend(their_own);
        let mut args = vec![self_ty.clone()];
        args.extend(
            my_own
                .iter()
                .map(|p| Type::Param(p.clone(), params.is_unsized(p))),
        );
        let subst = crate::types::Subst::new(&names, &args);
        let env = std::mem::replace(&mut self.adts.proj.env, mine.preds.clone());
        let scope = std::sync::Arc::new(subst.clone());
        let translate = |c: &Checker, r: &Refinement| Refinement {
            parts: (r.parts.iter())
                .map(|p| Part {
                    scope: Some(match &p.scope {
                        Some(_) => unreachable!("a trait's method's refinement is its own"),
                        None => scope.clone(),
                    }),
                    ..p.clone()
                })
                .collect(),
            base: (r.base.as_ref()).map(|b| c.adts.normalise(&subst.apply(b))),
        };
        let out = Translated {
            params: (theirs.params.iter())
                .map(|r| r.as_ref().map(|r| translate(self, r)))
                .collect(),
            ret: theirs.ret.as_ref().map(|r| translate(self, r)),
            ensures: theirs.ensures.iter().map(|r| translate(self, r)).collect(),
        };
        self.adts.proj.env = env;
        Some(out)
    }

    /// The free type parameters of function `symbol` (see
    /// `free::free_params`): of its scheme, and if it's a method of an impl
    /// of a trait, the impl's.
    pub(super) fn free_of(&self, symbol: &str) -> Vec<crate::ast::Free> {
        let own = (self.traits.impls.iter())
            .find(|d| d.methods.iter().any(|(_, s)| s == symbol))
            .and_then(|d| Some((&d.self_ty, d.trait_name.as_deref()?)));
        let consumer = |t: &str| targs::consumer(&self.traits, t, &mut Vec::new());
        free::free_params(&self.adts, self.scheme(symbol), own, &consumer)
    }

    /// The free type parameters of every function that has any, by the
    /// node of its name: what the interpreter checks at each call.
    pub(super) fn free_table(&self) -> HashMap<NodeId, Vec<crate::ast::Free>, crate::fx::FxBuild> {
        let own: HashMap<&str, (&Type, &str)> = (self.traits.impls.iter())
            .filter_map(|d| Some((d, d.trait_name.as_deref()?)))
            .flat_map(|(d, tr)| {
                d.methods
                    .iter()
                    .map(move |(_, s)| (s.as_str(), (&d.self_ty, tr)))
            })
            .collect();
        (self.fns.iter())
            .map(|f| {
                let own = own.get(f.symbol.as_str()).copied();
                let consumer = |t: &str| targs::consumer(&self.traits, t, &mut Vec::new());
                (
                    f.name.id,
                    free::free_params(&self.adts, &f.scheme, own, &consumer),
                )
            })
            .filter(|(_, free)| !free.is_empty())
            .collect()
    }

    /// The scheme of function `symbol`, if the checker has seen it: a
    /// function's, or a trait's method's.
    fn scheme_of(&self, symbol: &str) -> Option<&super::Scheme> {
        if let Some(f) = self.fn_def(symbol) {
            return Some(&f.scheme);
        }
        let methods = self.traits.traits.values().flat_map(|t| &t.methods);
        let laws = self.traits.traits.values().flat_map(|t| &t.laws);
        (methods.into_iter())
            .find(|m| m.symbol == symbol)
            .map(|m| &m.scheme)
            .or_else(|| {
                laws.into_iter()
                    .find(|l| l.symbol == symbol)
                    .map(|l| &l.scheme)
            })
    }

    /// Checks the refinements of `f`'s signature, of what `kind` says it
    /// is, and keeps them (see `Pending::Sig`).
    fn sig_refinements(
        &mut self,
        f: &FnDecl,
        params: &[Type],
        ret: &Type,
        kind: SigKind,
        consts: &[Ident],
    ) -> Result<(), Error> {
        let params_written: Vec<TypeExpr> =
            f.params.iter().map(|p| self.written_out(&p.ty)).collect();
        let ret_written = self.written_out(&f.ret);
        let refined = |t: &&TypeExpr| !t.refinements().is_empty();
        // Where it's written, which may be an alias's use.
        let param = (f.params.iter().zip(&params_written))
            .find(|(_, w)| refined(w))
            .map(|(p, _)| &p.ty);
        let result = refined(&&ret_written).then_some(&f.ret);
        let conds = effect_conds(f, kind)?;
        let guards = self.effect_guards(f, kind)?;
        if !guards.is_empty() {
            self.unless.insert(self.sig_owner.0.clone(), guards);
        }
        if param.is_none() && result.is_none() && f.claims().next().is_none() && conds.is_empty() {
            return Ok(());
        }
        let scheme = self.scheme_of(&self.sig_owner.0).cloned();
        let type_params = match &scheme {
            Some(scheme) => scheme.params.to_vec(),
            None => Vec::new(),
        };
        let bounds = match &scheme {
            Some(scheme) => scheme.bounds.clone(),
            None => Vec::new(),
        };
        let mut sig = RefinedSig {
            name: f.name.name.clone(),
            names: f.params.iter().map(|p| p.name.name.clone()).collect(),
            type_params,
            params: Vec::new(),
            ret: None,
            ensures: Vec::new(),
            scoped: call_scoped(params, ret, &bounds),
            framed: Vec::new(),
            asked: None,
            conds: Vec::new(),
            ends: Vec::new(),
        };
        // An intrinsic's postconditions are trusted, and may say what's
        // behind a `&mut` whose borrow outlives the call: what it is when
        // the borrow ends, a *prophecy*, which the caller learns of it
        // there, as the place's next read is after.
        if f.intrinsic.is_some() {
            for (i, t) in params.iter().enumerate() {
                if let Type::Ref(_, true, _) = t {
                    sig.scoped[i] = true;
                }
            }
        }
        // Another function's may say so of what its parameters' types and
        // its result's show nothing done through the result can change:
        // the measures free in what it can write (`lend_framed`), which is
        // proved, not trusted.
        if f.intrinsic.is_none()
            && let Some(scheme) = &scheme
        {
            let symbol = &self.sig_owner.0;
            let own = (self.traits.impls.iter())
                .find(|d| d.methods.iter().any(|(_, s)| s == symbol))
                .and_then(|d| Some((&d.self_ty, d.trait_name.as_deref()?)));
            let consumer = |t: &str| targs::consumer(&self.traits, t, &mut Vec::new());
            sig.framed = lend_framed(&self.adts, scheme, own, &sig.scoped, &consumer);
        }
        // What it's seen as far as, which the fields its refinements name
        // must be too: its own visibility, or for an impl's method of a
        // trait, everywhere, as an impl is seen wherever its trait and type
        // are named.
        let reach = |vis: Vis, what: &str| match vis {
            Vis::Private => None,
            Vis::Pub(_) => Some((
                format!("{what} is public, but its refinement names"),
                Level::Package,
            )),
            Vis::Export(_) => Some((
                format!("{what} is exported, but its refinement names"),
                Level::Export,
            )),
        };
        self.pred_reach = match kind {
            SigKind::Own => reach(f.vis, &format!("`{}`", f.name.name)),
            SigKind::Trait(vis) => reach(
                vis,
                &format!("`{}`, a trait's method, whose trait", f.name.name),
            ),
            SigKind::Impl { discard_when: true } => reach(f.vis, &format!("`{}`", f.name.name)),
            SigKind::Impl {
                discard_when: false,
            } => Some((
                format!(
                    "`{}` is an impl's method of a trait, seen wherever the impl is, but its \
                     refinement names",
                    f.name.name
                ),
                Level::Export,
            )),
        };
        let mut checked = self.sig_refinements_reached(f, params, ret, consts, &mut sig);
        if checked.is_ok() {
            checked = self.cond_refinements(f, params, consts, conds, &mut sig);
        }
        self.pred_reach = None;
        checked?;
        if f.measure.is_some() {
            self.measure_result(f, &sig)?;
        }
        let symbol = self.sig_owner.0.clone();
        self.refined.insert(symbol, sig);
        Ok(())
    }

    /// Fails if measure `f`'s result's refinement, in `sig`, names its
    /// `self`: what it says is a law of every value the measure gives,
    /// wherever it's a variable, where there's no `self` to read
    /// (`Walk::measure_fresh`).
    fn measure_result(&self, f: &FnDecl, sig: &RefinedSig) -> Result<(), Error> {
        for pred in sig.ret.iter().flat_map(Refinement::preds) {
            let mut named = None;
            each_expr(pred, &mut |e| {
                if named.is_none()
                    && let Some(PredName::Param(_)) = self.pred_names.get(&e.id)
                {
                    named = Some(e.span);
                }
            });
            if let Some(span) = named {
                return Err(Error::ty(
                    span,
                    format!(
                        "a measure's result can say only what holds of every value it gives, \
                         so `{}`'s can't name `self`",
                        f.name.name
                    ),
                ));
            }
        }
        Ok(())
    }

    /// The rest of `sig_refinements`, with `pred_reach` set: checks the
    /// refinements of `f`'s parameters, result and `ensures` into `sig`.
    fn sig_refinements_reached(
        &mut self,
        f: &FnDecl,
        params: &[Type],
        ret: &Type,
        consts: &[Ident],
        sig: &mut RefinedSig,
    ) -> Result<(), Error> {
        for (i, p) in f.params.iter().enumerate() {
            let scope = |name: &str| {
                f.params[..i]
                    .iter()
                    .position(|q| q.name.name == name)
                    .map(|j| match f.params[j].mutable {
                        Some(_) => Named::Mut,
                        None => Named::Value(
                            params[j].clone(),
                            PredName::Param(j),
                            f.params[j].name.span,
                        ),
                    })
                    .or_else(|| const_named(consts, name))
            };
            self.pred_again = p.mutable.map(|_| "a `mut` parameter");
            let r = self.refinement(&p.ty, &params[i], &scope);
            self.pred_again = None;
            sig.params.push(r.map_err(|e| later_param(e, f, i))?);
        }
        let scope = |name: &str| {
            f.params
                .iter()
                .position(|q| q.name.name == name)
                .map(|j| match f.params[j].mutable {
                    Some(_) => Named::Mut,
                    None => {
                        Named::Value(params[j].clone(), PredName::Param(j), f.params[j].name.span)
                    }
                })
                .or_else(|| const_named(consts, name))
        };
        // A result's refinement and `ensures` are postconditions: what's
        // behind a call-scoped `&mut` is its value at return, and `old(..)`
        // what it was at the call.
        let post = |what| Some((what, sig.scoped.clone(), sig.framed.clone()));
        self.pred_post = post("the result's refinement");
        let r = self.refinement(&f.ret, ret, &scope);
        self.pred_post = None;
        sig.ret = r?;
        for e in &f.ensures {
            self.pred_post = post("`ensures`");
            let got = self.pred_type(e, &scope);
            self.pred_post = None;
            if got? != Sort::Bool {
                return Err(Error::ty(
                    e.span,
                    format!("expected `bool`, found {}", Sort::Int),
                ));
            }
            sig.ensures.push(Refinement::whole(e.clone()));
        }
        // What's ensured of a lend-framed parameter is true when its
        // borrow ends, which is when the caller next reads it: as of a
        // call-scoped one at return.
        for (i, w) in sig.framed.iter().enumerate() {
            if w.is_some() {
                sig.scoped[i] = true;
            }
        }
        Ok(())
    }

    /// Checks the conditions `conds` of `f`'s effects into `sig`: `bool`
    /// predicates of its parameters as they're given, so a `mut` one's
    /// name is its value at the call (lemma C6 of
    /// docs/90-conditional-effects.md), and no `old(..)`, which is the same.
    /// And what `f` ends by, integers of the same.
    fn cond_refinements(
        &mut self,
        f: &FnDecl,
        params: &[Type],
        consts: &[Ident],
        conds: Vec<(Type, &Expr)>,
        sig: &mut RefinedSig,
    ) -> Result<(), Error> {
        let scope = |name: &str| {
            f.params
                .iter()
                .position(|q| q.name.name == name)
                .map(|j| Named::Value(params[j].clone(), PredName::Param(j), f.params[j].name.span))
                .or_else(|| const_named(consts, name))
        };
        for (atom, e) in conds {
            if self.pred_type(e, &scope)? != Sort::Bool {
                return Err(Error::ty(
                    e.span,
                    format!("expected `bool`, found {}", Sort::Int),
                ));
            }
            sig.conds.push(Cond {
                atom,
                pred: Refinement::whole(e.clone()),
                text: crate::pretty::expr_text(e),
            });
        }
        for e in f.ends.iter().flat_map(|e| &e.by) {
            let got = self.pred_type(e, &scope)?;
            if got != Sort::Int {
                return Err(Error::ty(
                    e.span,
                    format!("expected {}, found {got}", Sort::Int),
                ));
            }
            sig.ends.push(e.clone());
        }
        Ok(())
    }

    /// Checks the refinements of the fields of enum `e`'s variants, whose
    /// symbol is `symbol`, and keeps them, once every impl is collected. A
    /// field's refinement names the fields before it in its variant, by
    /// their binders, as a parameter's names the parameters before it:
    /// positional fields have no other names.
    pub(super) fn variant_refinements(&mut self, e: &EnumDecl, symbol: &str) {
        let any = (e.variants.iter().flat_map(|v| &v.fields))
            .any(|f| !self.written_out(f).refinements().is_empty());
        if any {
            self.pending_refined.push(Pending::Variants {
                e: Box::new(e.clone()),
                symbol: symbol.to_string(),
            });
        }
    }

    fn variants_now(&mut self, e: &EnumDecl, symbol: &str) -> Result<(), Error> {
        let types: Vec<Vec<Type>> = match self.adts.get(symbol).map(|d| &d.kind) {
            Some(crate::types::AdtKind::Enum(variants)) => {
                variants.iter().map(|(_, ts)| ts.clone()).collect()
            }
            _ => unreachable!("enum `{symbol}` collected"),
        };
        let consts: Vec<Ident> = (e.generics.types.iter())
            .filter(|p| e.generics.is_const(p))
            .cloned()
            .collect();
        let mut out = RefinedVariants {
            name: e.name.name.clone(),
            variants: Vec::new(),
        };
        for (v, variant) in e.variants.iter().enumerate() {
            let written: Vec<TypeExpr> =
                variant.fields.iter().map(|f| self.written_out(f)).collect();
            // Each field's binder, if its refinement is of the whole of it.
            let binders: Vec<Option<Ident>> = (written.iter())
                .map(|w| w.refinement().map(|(b, _)| b.clone()))
                .collect();
            let mut rv = RefinedVariant {
                name: variant.name.name.clone(),
                refs: Vec::new(),
                named: Vec::new(),
            };
            for (j, f) in variant.fields.iter().enumerate() {
                let scope = |name: &str| {
                    let at = |k: usize| binders[k].as_ref().is_some_and(|b| b.name == name);
                    if let Some(k) = (0..j).rev().find(|&k| at(k)) {
                        let span = binders[k].as_ref().expect("found").span;
                        return Some(Named::Value(types[v][k].clone(), PredName::Field(k), span));
                    }
                    if (j + 1..binders.len()).any(at) {
                        return Some(Named::Not(format!(
                            "a field's refinement can only name the fields before it, and \
                             `{name}` comes after field {j}"
                        )));
                    }
                    const_named(&consts, name)
                };
                self.pred_again = Some("a variant's field");
                self.pred_reach = match e.vis {
                    Vis::Private => None,
                    Vis::Pub(_) => Some((
                        format!(
                            "`{}` is public, but the refinement of its variant's field names",
                            e.name.name
                        ),
                        Level::Package,
                    )),
                    Vis::Export(_) => Some((
                        format!(
                            "`{}` is exported, but the refinement of its variant's field names",
                            e.name.name
                        ),
                        Level::Export,
                    )),
                };
                let r = self.refinement(f, &types[v][j], &scope);
                self.pred_again = None;
                self.pred_reach = None;
                let r = r?;
                let mut named = Vec::new();
                for pred in r.iter().flat_map(Refinement::preds) {
                    each_expr(pred, &mut |e| {
                        if let Some(PredName::Field(k)) = self.pred_names.get(&e.id)
                            && !named.contains(k)
                        {
                            named.push(*k);
                        }
                    });
                }
                rv.refs.push(r);
                rv.named.push(named);
            }
            out.variants.push(rv);
        }
        self.variant_refined.insert(symbol.to_string(), out);
        Ok(())
    }

    /// Checks the refinements in what alias `symbol` stands for, where it's
    /// declared: for every argument, as its parameters have no bounds, and
    /// naming only their binders, its const parameters and the consts in
    /// its module (R7 of docs/67-refinement-aliases.md), and only what's
    /// seen as far as it is (R5). A use checks the copy it gets again
    /// (`Checker::written_out`), as written there: which can't fail where
    /// this didn't, as each is this with types for its parameters.
    fn alias_now(&mut self, symbol: &str) -> Result<(), Error> {
        let def = self.aliases[symbol].clone();
        let base = self.alias_body(&def)?;
        let consts: Vec<Ident> = (def.params.iter().zip(&def.param_spans).zip(&def.kinds))
            .filter(|(_, k)| **k == ArgKind::Length)
            .map(|((p, span), _)| Ident {
                name: p.clone(),
                span: *span,
                id: NodeId(0),
            })
            .collect();
        let scope = |name: &str| const_named(&consts, name);
        let module = std::mem::replace(&mut self.module, def.module);
        let origin = super::written::Origin {
            alias: def.name.clone(),
            module: def.module,
            vis: def.vis,
        };
        self.pred_reach = alias_reach(&origin);
        let r = self.refinement(&def.body, &base, &scope);
        self.pred_reach = None;
        self.module = module;
        r.map(|_| ())
    }

    /// Checks the refinements of the fields of struct `s`, whose symbol
    /// is `symbol`, and keeps them. A field's names the fields before it,
    /// as visible as it is.
    pub(super) fn field_refinements(&mut self, s: &StructDecl, symbol: &str) -> Result<(), Error> {
        if (s.fields.iter()).all(|f| self.written_out(&f.ty).refinements().is_empty()) {
            return Ok(());
        }
        self.pending_refined.push(Pending::Fields {
            s: Box::new(s.clone()),
            symbol: symbol.to_string(),
        });
        Ok(())
    }

    /// `field_refinements`, once every impl is collected, with the
    /// struct's own bounds in scope (`pending_refinements`): they hold of
    /// every type it's used at, so a field of a type parameter has its
    /// traits' measures.
    ///
    /// A field's own refinement may end `where I: Trait`, of a type
    /// parameter of the struct or an associated type of one: then it's
    /// checked as a predicate where that holds too, and kept with the
    /// bound (`RefinedFields::guards`). It's all the field's type says
    /// then. Its trait is seen as far as the field is, as any name in a
    /// field's type is: whoever can write the field must keep it where
    /// the bound holds (lemma I3 of docs/93-invariants-where.md).
    fn fields_now(&mut self, s: &StructDecl, symbol: &str) -> Result<(), Error> {
        let ty = Type::Adt(symbol.to_string(), Vec::new(), Vec::new());
        let types: Vec<Type> = match self.adts.get(symbol).map(|d| &d.kind) {
            Some(crate::types::AdtKind::Struct(fields)) => {
                fields.iter().map(|(_, t)| t.clone()).collect()
            }
            _ => unreachable!("struct `{ty}` collected"),
        };
        let mut fields = RefinedFields {
            name: s.name.name.clone(),
            names: s.fields.iter().map(|f| f.name.name.clone()).collect(),
            refs: Vec::new(),
            named: Vec::new(),
            guards: Vec::new(),
        };
        let consts: Vec<Ident> = (s.generics.types.iter())
            .filter(|p| s.generics.is_const(p))
            .cloned()
            .collect();
        for (i, f) in s.fields.iter().enumerate() {
            let level = |j: usize| s.fields[j].vis.level();
            let scope = |name: &str| {
                let Some(j) = s.fields.iter().position(|g| g.name.name == name) else {
                    return const_named(&consts, name);
                };
                let is = |l: Level| match l {
                    Level::Module => "is private",
                    Level::Package => "is `pub`",
                    Level::Export => "is exported",
                };
                Some(if j > i {
                    Named::Not(format!(
                        "a field's refinement can only name the fields before it, and `{name}` \
                         comes after `{}`",
                        f.name.name
                    ))
                } else if level(j) != level(i) {
                    Named::Not(format!(
                        "the refinement of `{}`, which {}, can't name `{name}`, which {}: a \
                         field's refinement can only name fields exactly as visible as it",
                        f.name.name,
                        is(level(i)),
                        is(level(j)),
                    ))
                } else {
                    Named::Value(types[j].clone(), PredName::Field(j), s.fields[j].name.span)
                })
            };
            self.pred_again = Some("a field");
            let what = format!("field `{}` of `{}` is", f.name.name, s.name.name);
            self.pred_reach = match f.vis {
                Vis::Private => None,
                Vis::Pub(_) => Some((
                    format!("{what} public, but its refinement names"),
                    Level::Package,
                )),
                Vis::Export(_) => Some((
                    format!("{what} exported, but its refinement names"),
                    Level::Export,
                )),
            };
            self.field_where = self.adts.get(symbol).map(|d| d.params.clone());
            let r = self.refinement(&f.ty, &types[i], &scope);
            self.field_where = None;
            self.pred_again = None;
            self.pred_reach = None;
            let r = r?;
            // The bound it hangs on, if it says one.
            let written = self.written_out(&f.ty);
            let guard = (written.refinements().into_iter())
                .find(|(_, _, p)| matches!(p.kind, ExprKind::Where(..)))
                .and_then(|(_, _, p)| self.info.guards.get(&p.id).cloned());
            if guard.is_some() && r.as_ref().is_some_and(|r| r.parts.len() > 1) {
                return Err(Error::ty(
                    f.ty.span,
                    format!(
                        "the refinement of `{}` ends `where`, so it's all the field's type can say: not also what's in it",
                        f.name.name
                    ),
                ));
            }
            fields.guards.push(guard);
            // A field's own value is its binder, to a refinement of it; one
            // of what's at a position in it (carried) can name the field,
            // the whole value those are in (lemma A6).
            for part in r.iter().flat_map(|r| &r.parts).filter(|p| !p.carried) {
                let mut own = None;
                each_expr(&part.pred, &mut |e| {
                    if let Some(PredName::Field(j)) = self.pred_names.get(&e.id)
                        && *j == i
                    {
                        own = Some(e.span);
                    }
                });
                if let Some(span) = own {
                    let written = self.written_out(&f.ty);
                    let (_, binder, _) = written.refinements().into_iter().next().expect("refined");
                    return Err(Error::ty(
                        span,
                        format!(
                            "a field's refinement names the field's own value by its binder, \
                             `{}`, not `{}`",
                            binder.name, f.name.name
                        ),
                    ));
                }
            }
            let mut named = Vec::new();
            for pred in r.iter().flat_map(Refinement::preds) {
                each_expr(pred, &mut |e| {
                    if let Some(PredName::Field(j)) = self.pred_names.get(&e.id) {
                        named.push(*j);
                    }
                });
            }
            fields.refs.push(r);
            fields.named.push(named);
        }
        self.field_refined.insert(symbol.to_string(), fields);
        Ok(())
    }

    /// Checks the refinement of a `let` of `pat`, of type `t` (the type
    /// without it), written `ann`, in the scope of the locals so far.
    pub(super) fn let_refinement(
        &mut self,
        pat: &Pattern,
        ann: &TypeExpr,
        t: &Type,
        init: bool,
    ) -> Result<(), Error> {
        if self.written_out(ann).refinements().is_empty() {
            return Ok(());
        }
        if !matches!(pat.kind, PatternKind::Bind(..)) {
            return Err(Error::ty(
                ann.span,
                "a refinement can only be the type of a `let` of one variable",
            ));
        }
        if !init {
            return Err(Error::ty(
                ann.span,
                "a `let` with a refinement needs a value, which must have it",
            ));
        }
        let locals: Vec<(String, Type, bool, NodeId, Span)> = self.locals[self.barrier..]
            .iter()
            .map(|l| (l.name.clone(), l.ty.clone(), l.mutable, l.id(), l.def()))
            .collect();
        let scope = |name: &str| {
            locals
                .iter()
                .rev()
                .find(|l| l.0 == name)
                .map(|l| match l.2 {
                    true => Named::Mut,
                    false => Named::Value(l.1.clone(), PredName::Local(l.3), l.4),
                })
        };
        if let PatternKind::Bind(_, true) = pat.kind {
            self.pred_again = Some("a `mut` variable");
        }
        self.pred_owner = self.current;
        let r = self.refinement(ann, t, &scope);
        self.pred_again = None;
        let r = r?.expect("refined");
        // What it names, it uses.
        let named: HashSet<NodeId> = (self.pred_names.values())
            .filter_map(|n| match n {
                PredName::Local(id) => Some(*id),
                _ => None,
            })
            .collect();
        for l in &mut self.locals[self.barrier..] {
            if named.contains(&l.id()) {
                l.used = true;
            }
        }
        let bind = pat.id;
        self.refined_lets.insert(bind, r);
        Ok(())
    }

    /// What the predicate being checked is, for messages: "a refinement",
    /// or "an invariant".
    fn pred_a(&self) -> &'static str {
        match self.pred_invariant {
            true => "an invariant",
            false => "a refinement",
        }
    }

    /// The same, after "this".
    fn pred_noun(&self) -> &'static str {
        match self.pred_invariant {
            true => "invariant",
            false => "refinement",
        }
    }

    /// The bound `g` is, written after a `where` in an invariant or an
    /// `unless` in an effect, in the function being checked: a trait, of a
    /// type parameter, `Self`, or an associated type of one, which a call
    /// may or may not meet. Of any other type it's already so or not.
    pub(super) fn guard_pred(
        &mut self,
        g: &crate::ast::Guard,
    ) -> Result<crate::traits::Pred, Error> {
        let (params, this) = (self.type_params.clone(), self.self_ty.clone());
        self.guard_pred_in(g, &params, this.as_ref())
    }

    /// `guard_pred`, where type parameters `params` are in scope, and
    /// `Self` is `this`, if it's a type.
    pub(in crate::check) fn guard_pred_in(
        &mut self,
        g: &crate::ast::Guard,
        params: &crate::types::Params,
        this: Option<&Type>,
    ) -> Result<crate::traits::Pred, Error> {
        if !g.bound.assoc.is_empty() || g.bound.sig.is_some() || g.bound.effects.is_some() {
            return Err(Error::ty(
                g.bound.span,
                "expected a trait alone here: `T: Trait`, with nothing said of what's in it",
            ));
        }
        let mut lts = super::Lifetimes::Any;
        let t = self.resolve_with(&g.subject, params, &mut lts)?;
        let t = match this {
            Some(s) => Subst::new(&["Self".to_string()], std::slice::from_ref(s)).apply(&t),
            None => t,
        };
        fn open(t: &Type) -> bool {
            match t {
                Type::Param(..) => true,
                Type::Proj(s, ..) => open(s),
                _ => false,
            }
        }
        if !open(&t) {
            fn has_param(t: &Type) -> bool {
                matches!(t, Type::Param(..)) || t.parts().any(has_param)
            }
            let why = match has_param(&t) {
                false => "which either meets it or doesn't",
                true => "which is only partly one",
            };
            return Err(Error::ty(
                g.subject.span,
                format!(
                    "a bound here can only be on a type parameter, `Self`, or an associated type of one, not `{t}`, {why}"
                ),
            ));
        }
        let tr = self.trait_named(&g.bound.name)?;
        Ok(crate::traits::Pred {
            ty: t,
            trait_name: tr,
        })
    }

    /// The effects `f`'s signature says it has only where a bound doesn't
    /// hold, `panic unless T: Trait`; refused where they can't be
    /// (docs/92-where-a-bound-holds.md): of a method of a trait whose impls
    /// may be written for it (`has_glue`), whose bodies nothing walks; of
    /// an intrinsic, an `extern fn` or a const; of anything but `panic`,
    /// `alloc` and `global`; with a condition too; or said twice. A
    /// trait's method's bound is on `Self`, which each impl's type is.
    fn effect_guards(&mut self, f: &FnDecl, kind: SigKind) -> Result<Vec<Unless>, Error> {
        let Some(set) = &f.effects else {
            return Ok(Vec::new());
        };
        let Some(first) = set.items.iter().find(|i| i.unless.is_some()) else {
            return Ok(Vec::new());
        };
        let refuse = |what: &str| {
            Err(Error::ty(
                first.span,
                format!("{what} can't say `unless`: where it has an effect is its own to say"),
            ))
        };
        // An impl's method of a trait may, as its trait's method has an
        // effect there that the impl's associated effect has `unless` a
        // bound holds: `same_signature` checks it says no more (lemma A5
        // of docs/96-associated-effects-unless.md).
        match kind {
            SigKind::Trait(_)
                if (self.sig_trait.as_ref())
                    .is_some_and(|(tr, ..)| crate::traits::has_glue(tr)) =>
            {
                return refuse("a method of a trait that's derived or built in");
            }
            _ => {}
        }
        if f.intrinsic.is_some() {
            return refuse("an intrinsic");
        }
        if f.ext.is_some() {
            return refuse("an `extern fn`");
        }
        if f.konst.is_some() {
            return refuse("a const");
        }
        let params = match self.scheme_of(&self.sig_owner.0) {
            Some(scheme) => scheme.params.clone(),
            None => crate::types::Params::default(),
        };
        let this = self.sig_self.clone();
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
            if item.cond.is_some() {
                return Err(Error::ty(
                    item.span,
                    format!("`{atom}` has a condition and an `unless`: say one"),
                ));
            }
            let said = (set.items.iter()).filter(|i| atom_of(i).as_ref() == Some(&atom));
            if said.count() > 1 {
                return Err(Error::ty(
                    item.span,
                    format!("`{atom}` is said twice: say it once"),
                ));
            }
            let pred = self.guard_pred_in(g, &params, this.as_ref())?;
            if matches!(kind, SigKind::Trait(_)) && pred.ty != Type::Param("Self".into(), false) {
                return Err(Error::ty(
                    g.subject.span,
                    "a trait's method's `unless` is of `Self`, which each impl's type is",
                ));
            }
            let text = format!("{}: {}", pred.ty, super::source_name(&pred.trait_name));
            self.info.unless.insert(item.id, pred.clone());
            out.push(Unless { atom, pred, text });
        }
        Ok(out)
    }

    /// Does bound `p` hold where the body is being checked: by its
    /// function's bounds, and those a walk is under?
    pub(in crate::check) fn pred_holds(&self, p: &crate::traits::Pred) -> bool {
        let (env, local) = (&self.adts.proj.env, &self.adts.proj.local);
        self.traits
            .implements(&p.ty, &p.trait_name, env, local)
            .is_ok()
    }

    /// Walks the body of `f`, function `symbol`, again under the bound of
    /// each effect it says with `unless`, where the bound isn't known to
    /// hold already: what `body_effects` then needs is that the effect
    /// can't happen there (lemma B4 of docs/92-where-a-bound-holds.md).
    /// What the walk can't prove with the bound is an error too: a clause
    /// of an invariant said only there, say.
    fn scenario_walks(&mut self, symbol: &str, f: &FnDecl) {
        self.scenarios.clear();
        for g in self.scenario_guards(symbol, f) {
            let n = self.adts.proj.env.len();
            self.adts.proj.env.extend(g.preds.iter().cloned());
            self.scenario_atoms = vec![g.atom.clone()];
            let done = self.walk_mir(f);
            self.scenario_atoms.clear();
            self.adts.proj.env.truncate(n);
            let note = format!("where `{}`, as `{}` says {}", g.text, f.name.name, g.said);
            let mut errors = done.failed;
            if let Err(e) = done.result {
                errors.push(e);
            }
            for e in errors {
                self.proof_errors
                    .push(e.with_note(f.name.span, note.clone()));
            }
            self.scenarios.push(Scenario {
                guard: g,
                proved: done.proved,
                excused: done.cut.excused,
            });
        }
    }

    /// The effects function `symbol`, `f`, has only where some bounds
    /// don't all hold, that aren't known to here: each it says `unless` a
    /// bound, and each of an associated effect it says whose binding hangs
    /// on a bound here, with every bound it hangs on (lemma A4 of
    /// docs/96-associated-effects-unless.md). One it says `unless` a bound
    /// that holds here it doesn't have at all (`Checker::barred`).
    pub(in crate::check) fn scenario_guards(&self, symbol: &str, f: &FnDecl) -> Vec<ScenarioGuard> {
        let own = self.unless.get(symbol).cloned().unwrap_or_default();
        let declared = match self.scheme_of(symbol).map(|s| &s.ty) {
            Some(Type::Fn(fs)) => self.solved(&fs.effects),
            _ => Type::no_effects(),
        };
        let pairs: Vec<(Type, crate::traits::Pred)> = (own.iter())
            .map(|u| (u.atom.clone(), u.pred.clone()))
            .collect();
        let set = self.adts.proj.guarded_set(&declared, &pairs);
        let mut out = Vec::new();
        for (atom, preds) in set.guarded {
            if preds.iter().all(|p| self.pred_holds(p)) {
                continue;
            }
            // Said without those the rest imply, as an adapter's of an
            // adapter is by its iterator's: `I: BoundedIterator` says
            // `Enumerate<I>`'s too.
            let mut shown: Vec<&crate::traits::Pred> = preds.iter().collect();
            let mut i = 0;
            while i < shown.len() {
                let mut env = self.adts.proj.env.clone();
                let rest = (shown.iter().enumerate()).filter(|(j, _)| *j != i);
                env.extend(rest.map(|(_, p)| (*p).clone()));
                let p = shown[i];
                let local = &self.adts.proj.local;
                match self.traits.implements(&p.ty, &p.trait_name, &env, local) {
                    Ok(_) => {
                        shown.remove(i);
                    }
                    Err(_) => i += 1,
                }
            }
            let text = (shown.iter())
                .map(|p| format!("{}: {}", p.ty, super::source_name(&p.trait_name)))
                .collect::<Vec<_>>()
                .join("` and `");
            let said = match own.iter().find(|u| u.atom == atom) {
                Some(u) if preds.len() == 1 && preds[0] == u.pred => {
                    format!("`with {} unless {}`", u.atom, u.text)
                }
                _ => format!(
                    "`with {}`, which has no `{atom}` there",
                    super::effects::set_text(&super::effects::written_at(f).1)
                ),
            };
            out.push(ScenarioGuard {
                atom,
                preds,
                text,
                said,
            });
        }
        out
    }

    /// Does the bound that clause `id` of an invariant hangs on hold where
    /// the body is being walked: by its function's bounds, and those the
    /// walk is under (`keep_laws`)?
    pub(super) fn guard_holds(&self, id: NodeId) -> bool {
        let (env, local) = (&self.adts.proj.env, &self.adts.proj.local);
        (self.info.guards.get(&id)).is_some_and(|g| {
            self.traits
                .implements(&g.ty, &g.trait_name, env, local)
                .is_ok()
        })
    }

    /// Checks loop invariant `p`, in the scope of the locals at the loop:
    /// a predicate, as a refinement's, but of `mut` variables too, as it's
    /// of their values each time the loop is about to go round, where the
    /// walk reads them (docs/54-loop-invariants.md). Measures behind a
    /// `&mut` too, for the same reason.
    pub(super) fn loop_invariant(&mut self, p: &Expr) -> Result<(), Error> {
        let locals: Vec<(String, Type, NodeId, Span)> = self.locals[self.barrier..]
            .iter()
            .map(|l| (l.name.clone(), l.ty.clone(), l.id(), l.def()))
            .collect();
        let scope = |name: &str| {
            (locals.iter().rev().find(|l| l.0 == name))
                .map(|l| Named::Value(l.1.clone(), PredName::Local(l.2), l.3))
        };
        self.pred_owner = self.current;
        self.pred_invariant = true;
        let got = self.pred_type(p, &scope);
        self.pred_invariant = false;
        let got = got?;
        if got != Sort::Bool {
            return Err(Error::ty(p.span, format!("expected `bool`, found {got}")));
        }
        // What it names, it uses.
        let mut named = HashSet::new();
        each_expr(p, &mut |e| {
            if let Some(PredName::Local(id)) = self.pred_names.get(&e.id) {
                named.insert(*id);
            }
        });
        for l in &mut self.locals[self.barrier..] {
            if named.contains(&l.id()) {
                l.used = true;
            }
        }
        Ok(())
    }

    /// The refinements written in `t`, whose base type is `base`, if there
    /// are any, checked: each of the whole value or of a type argument of
    /// an enum (`refined_arg`), with a predicate that's a `bool` in the
    /// logic, naming what `scope` says.
    fn refinement(
        &mut self,
        t: &TypeExpr,
        base: &Type,
        scope: &dyn Fn(&str) -> Option<Named>,
    ) -> Result<Option<Refinement>, Error> {
        // With the aliases in it written out, which it says the refinements
        // of (`Checker::written_out`).
        let t = &self.written_out(t);
        let written = t.refinements();
        if written.is_empty() {
            return Ok(None);
        }
        let base = self.solved(base);
        let mut parts = Vec::new();
        for (written_path, binder, pred) in written {
            let (of, ways, path, carried) = self.refined_arg(t, &base, &written_path)?;
            let copy = self.copied.contains_key(&pred.id);
            let notes = std::mem::replace(&mut self.copy_notes, copy);
            let kind = super::NoteKind::Var(binder.name.clone());
            self.note(binder.span, kind, Some(of.clone()), Some(binder.span));
            // One written out of an alias names what it does where the
            // alias is declared: its binder, and consts there (R7).
            let origin = self.alias_preds.get(&pred.id).cloned();
            let scope = |name: &str| match name == binder.name {
                true => Some(Named::Value(of.clone(), PredName::Binder, binder.span)),
                false if origin.is_some() => None,
                false => scope(name),
            };
            let outer = origin.as_ref().map(|o| {
                let reach = alias_reach(o);
                (
                    std::mem::replace(&mut self.module, o.module),
                    std::mem::replace(&mut self.pred_reach, reach),
                )
            });
            // One that ends `where I: Trait` is of a struct's field, whole:
            // what's in a value is its type's to say, for every value of
            // it (docs/93-invariants-where.md).
            if let ExprKind::Where(_, g) = &pred.kind
                && (!path.is_empty() || self.field_where.is_none())
            {
                return Err(Error::ty(
                    g.span,
                    "only a struct's field's own refinement can end `where`, not one of what's in it, nor any other",
                ));
            }
            let got = self.pred_type(pred, &scope);
            if let Some((module, reach)) = outer {
                self.module = module;
                self.pred_reach = reach;
            }
            self.copy_notes = notes;
            let got = got?;
            let pred = match &pred.kind {
                ExprKind::Where(inner, _) => &**inner,
                _ => pred,
            };
            if got != Sort::Bool {
                return Err(Error::ty(
                    pred.span,
                    format!("expected `bool`, found {got}"),
                ));
            }
            // A carried one isn't of any part a way gets to: the
            // interpreter checks it of every value there (`Measures::reach`).
            if !path.is_empty() {
                let named = match carried {
                    false => self.named_ways(&base, &ways),
                    true => Vec::new(),
                };
                self.info.measures.ways.insert(pred.id, named);
            }
            if carried {
                let reach = targs::reach(&self.adts, &base, &path);
                self.info.measures.reach.insert(pred.id, reach);
            }
            parts.push(Part {
                pred: pred.clone(),
                binder: binder.name.clone(),
                ways,
                path,
                carried,
                scope: None,
            });
        }
        Ok(Some(Refinement {
            parts,
            base: Some(base),
        }))
    }

    /// `ways` into a value of type `t`, with each variant by name, for the
    /// interpreter.
    fn named_ways(&self, t: &Type, ways: &[Way]) -> Vec<Vec<(String, usize)>> {
        let mut out = Vec::new();
        for way in ways {
            let mut ty = t.clone();
            let mut named = Vec::new();
            for &(v, f) in way {
                let Type::Adt(symbol, ..) = &ty else {
                    unreachable!("a way is through enums")
                };
                let crate::types::AdtKind::Enum(variants) = &self.adts[symbol].kind else {
                    unreachable!("a way is through enums")
                };
                named.push((variants[v].0.clone(), f));
                ty = self.solved(&crate::types::variant_fields(&self.adts, &ty, v)[f]);
            }
            out.push(named);
        }
        out
    }

    /// What the refinement at `path` in `t`, a type written whose base is
    /// `base`, is of: the type there; the ways to each part of a value of
    /// `base` that has it, if each step of `path` is a type argument of an
    /// enum whose variants have the parameter it's for only as whole fields
    /// (so the parts it's of are fields, which every value of the enum is
    /// made with and every pattern reads, and the refinement is what each of
    /// them is, whatever the enum's methods do: lemma E2 of
    /// docs/53-refined-type-arguments.md); the position (`targs::Pos`); and
    /// whether it's *carried*: somewhere else, a struct's type argument, a
    /// tuple's element, what a reference or a box points to, a slice's or an
    /// array's elements. Then it's what every value there is, kept by
    /// parametricity (lemma A2 of docs/60-refined-type-arguments.md).
    fn refined_arg(
        &self,
        t: &TypeExpr,
        base: &Type,
        path: &[usize],
    ) -> Result<(Type, Vec<Way>, Vec<usize>, bool), Error> {
        fn mentions(t: &Type, p: &str) -> bool {
            matches!(t, Type::Param(q, _) if q == p) || t.parts().any(|u| mentions(u, p))
        }
        let mut ways = vec![Vec::new()];
        let mut carried = false;
        let mut pos = Vec::new();
        let mut ty = base.clone();
        let mut written = t.unrefined();
        for &k in path {
            let arg = written.refinable()[k];
            let not = |why: String| Error::ty(arg.span, why);
            // Which of the type's positions it is: a named type's lifetime
            // arguments are written among its type arguments.
            let (j, next) = match (&written.kind, &ty) {
                (TypeExprKind::Named(_, args), Type::Adt(_, _, targs)) => {
                    let j = (args[..k].iter())
                        .filter(|a| !matches!(a.kind, TypeExprKind::Lifetime(_)))
                        .count();
                    match targs.get(j) {
                        Some(next) => (j, next.clone()),
                        None => return Err(not(format!("`{ty}` has no type argument here"))),
                    }
                }
                (TypeExprKind::Named(..), Type::Box(inner))
                | (TypeExprKind::Ref(..), Type::Ref(_, _, inner))
                | (TypeExprKind::Slice(_), Type::Slice(inner))
                | (TypeExprKind::Array(..), Type::Array(inner, _))
                    if k == 0 =>
                {
                    (0, (**inner).clone())
                }
                (TypeExprKind::Tuple(_), Type::Tuple(ts)) if k < ts.len() => (k, ts[k].clone()),
                _ => {
                    return Err(not(format!(
                        "a refinement can't be a type argument of `{ty}`, which isn't a struct, \
                         an enum, a tuple, a reference, a box, a slice or an array"
                    )));
                }
            };
            pos.push(j);
            // Through an enum whose variants have the parameter only as
            // whole fields, it's still of parts: of those fields.
            let enum_steps = match &ty {
                Type::Adt(symbol, ..) if !carried => match self.adts.get(symbol) {
                    Some(def) => match &def.kind {
                        crate::types::AdtKind::Enum(variants) => {
                            let param = def.params.as_slice()[j].clone();
                            let mut steps = Vec::new();
                            let mut whole = true;
                            for (v, (_, fields)) in variants.iter().enumerate() {
                                for (f, ft) in fields.iter().enumerate() {
                                    match ft {
                                        Type::Param(p, _) if *p == param => steps.push((v, f)),
                                        ft if mentions(ft, &param) => whole = false,
                                        _ => {}
                                    }
                                }
                            }
                            whole.then_some(steps)
                        }
                        crate::types::AdtKind::Struct(_) => None,
                    },
                    None => None,
                },
                _ => None,
            };
            match enum_steps {
                Some(steps) => {
                    ways = (ways.iter())
                        .flat_map(|w| {
                            steps.iter().map(move |s| {
                                let mut w = w.clone();
                                w.push(*s);
                                w
                            })
                        })
                        .collect();
                }
                None => {
                    carried = true;
                    ways.clear();
                }
            }
            ty = self.solved(&next);
            written = arg.unrefined();
        }
        Ok((ty, ways, pos, carried))
    }

    /// What name `name`, at `e` in a predicate, names in `scope`: but if
    /// it's what an alias's const parameter was given, written out of the
    /// alias (`Checker::written_out`), what that named where it was given.
    fn pred_name(
        &self,
        e: &Expr,
        name: &str,
        scope: &dyn Fn(&str) -> Option<Named>,
    ) -> Option<Named> {
        match self.pred_fixed.get(&e.id) {
            Some(super::written::Fixed::Param(m, at)) => Some(Named::Value(
                Type::Int(crate::types::IntTy::Usize),
                PredName::Const(m.clone()),
                *at,
            )),
            // A const, which `pred_const` finds by its symbol.
            Some(super::written::Fixed::Item(_)) => None,
            None => scope(name),
        }
    }

    /// Checks `r`, what a predicate or a measure divides by with `op`, is
    /// a constant, but 0: a quotient by one is linear, but not by an
    /// unknown (docs/72-division.md).
    fn divisor(what: &str, op: &BinOp, r: &Expr) -> Result<(), Error> {
        match constant(r) {
            Some(0) => Err(Error::ty(r.span, format!("{what} can't divide by zero"))),
            Some(_) => Ok(()),
            None => Err(Error::ty(
                r.span,
                format!(
                    "{what} can use `{op}` only by a constant: `{}` isn't one",
                    crate::pretty::expr_text(r)
                ),
            )),
        }
    }

    /// The sort of predicate (part) `e`, which must be in the logic:
    /// linear arithmetic on integers, of any integer types, which are all
    /// the integers in it, ℤ, compared, and `bool`s.
    fn pred_type(
        &mut self,
        e: &Expr,
        scope: &dyn Fn(&str) -> Option<Named>,
    ) -> Result<Sort, Error> {
        let want = |cx: &mut Checker, e: &Expr, t: Sort| -> Result<(), Error> {
            let got = cx.pred_type(e, scope)?;
            if got != t {
                return Err(Error::ty(e.span, format!("expected {t}, found {got}")));
            }
            Ok(())
        };
        match &e.kind {
            ExprKind::Int(..) => Ok(Sort::Int),
            ExprKind::Float(..) => Err(Error::ty(
                e.span,
                format!(
                    "{} can't have a float in it: floats aren't in its logic",
                    self.pred_a()
                ),
            )),
            ExprKind::Bool(_) => Ok(Sort::Bool),
            // An invariant's clauses, each a `bool`.
            ExprKind::Clauses(clauses) => {
                for c in clauses {
                    want(self, c, Sort::Bool)?;
                }
                Ok(Sort::Bool)
            }
            // What a loop ends by, each an integer.
            ExprKind::Ends(by) => {
                for e in by {
                    want(self, e, Sort::Int)?;
                }
                Ok(Sort::Bool)
            }
            // One said where a bound holds, and so checked as where it
            // does: a measure of the bound's trait is one there.
            ExprKind::Where(p, g) => {
                let pred = match (self.pred_invariant, self.field_where.clone()) {
                    (true, _) => self.guard_pred(g)?,
                    (false, Some(params)) => self.guard_pred_in(g, &params, None)?,
                    (false, None) => {
                        return Err(Error::ty(
                            g.span,
                            "only a struct's field's refinement, or a loop's invariant, can end `where`: what a struct's values keep where a bound holds of its types",
                        ));
                    }
                };
                self.adts.proj.env.push(pred.clone());
                let got = self.pred_type(p, scope);
                self.adts.proj.env.pop();
                self.info.guards.insert(e.id, pred);
                got
            }
            ExprKind::Var(name, targs) if targs.is_empty() => {
                match self.pred_name(e, name, scope) {
                    Some(Named::Value(t, what, def)) => {
                        let sort = match self.scalar_sort(&t) {
                            Some(sort) => sort,
                            None => return Err(self.not_scalar(e, name, &self.solved(&t))),
                        };
                        if let PredName::Const(c) = &what {
                            self.info.consts.insert(e.id, c.clone());
                        }
                        self.pred_names.insert(e.id, what.clone());
                        let kind = match what {
                            PredName::Field(_) => super::NoteKind::Field(name.clone()),
                            PredName::Const(_) => super::NoteKind::ConstParam(name.clone()),
                            _ => super::NoteKind::Var(name.clone()),
                        };
                        self.note(e.span, kind, Some(self.solved(&t)), Some(def));
                        Ok(sort)
                    }
                    Some(Named::Not(why)) => Err(Error::ty(e.span, why)),
                    Some(Named::Mut) => Err(Error::ty(
                        e.span,
                        format!(
                            "{} can't name `{name}`, which is `mut`: it would be unclear which of \
                         its values it meant",
                            self.pred_a()
                        ),
                    )),
                    // A const, of an integer type or `bool`.
                    None if let Some((symbol, t, def)) = self.pred_const(name, e.id) => {
                        let sort = match t {
                            Type::Int(_) | Type::Char => Sort::Int,
                            Type::Bool => Sort::Bool,
                            t => {
                                return Err(Error::ty(
                                    e.span,
                                    format!(
                                        "{} can't name `{name}`, a const of type `{}`: only integers \
                                     and `bool`s are in its logic",
                                        self.pred_a(),
                                        t.erased()
                                    ),
                                ));
                            }
                        };
                        self.info.pred_consts.insert(e.id, symbol.clone());
                        self.pred_names.insert(e.id, PredName::Item(symbol));
                        let kind = super::NoteKind::Const(name.clone());
                        self.note(e.span, kind, Some(t), Some(def));
                        Ok(sort)
                    }
                    None => Err(Error::ty(
                        e.span,
                        format!("cannot find value `{name}` in this {}", self.pred_noun()),
                    )),
                }
            }
            ExprKind::Unary(UnOp::Neg, x) => want(self, x, Sort::Int).map(|()| Sort::Int),
            ExprKind::Unary(UnOp::Not, x) => want(self, x, Sort::Bool).map(|()| Sort::Bool),
            ExprKind::Binary(op, l, r) => match op {
                BinOp::Add | BinOp::Sub => {
                    want(self, l, Sort::Int)?;
                    want(self, r, Sort::Int)?;
                    Ok(Sort::Int)
                }
                BinOp::Mul => {
                    want(self, l, Sort::Int)?;
                    want(self, r, Sort::Int)?;
                    let d = degree(e);
                    if d > 2 {
                        return Err(Error::ty(
                            e.span,
                            format!(
                                "{} can multiply at most two unknowns: `{}` multiplies {}",
                                self.pred_a(),
                                crate::pretty::expr_text(e),
                                match d {
                                    3 => "three".to_string(),
                                    4 => "four".to_string(),
                                    d => d.to_string(),
                                }
                            ),
                        ));
                    }
                    Ok(Sort::Int)
                }
                // By a constant, linear (docs/72-division.md).
                BinOp::Div | BinOp::Rem => {
                    want(self, l, Sort::Int)?;
                    want(self, r, Sort::Int)?;
                    Self::divisor(self.pred_a(), op, r)?;
                    Ok(Sort::Int)
                }
                BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr => {
                    Err(Error::ty(
                        e.span,
                        format!(
                            "{} can't use `{op}` yet: only `+`, `-`, `*`, and `/` and `%` by a \
                             constant",
                            self.pred_a()
                        ),
                    ))
                }
                BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    want(self, l, Sort::Int)?;
                    want(self, r, Sort::Int)?;
                    Ok(Sort::Bool)
                }
                // Of integers or `bool`s, in the logic; or of two whole
                // values of another type, which are equal if they're the
                // same value (lemma V1 of docs/85-values-in-predicates.md).
                BinOp::Eq | BinOp::Ne => match self.pred_operand(l, scope)? {
                    Operand::Sort(t) => {
                        want(self, r, t)?;
                        Ok(Sort::Bool)
                    }
                    Operand::Value(lt) => {
                        let text = crate::pretty::expr_text;
                        let rt = match self.pred_operand(r, scope)? {
                            Operand::Value(rt) => rt,
                            Operand::Sort(s) => {
                                return Err(Error::ty(
                                    r.span,
                                    format!("expected a value of type `{lt}`, found {s}"),
                                ));
                            }
                        };
                        if lt.erased() != rt.erased() {
                            return Err(Error::ty(
                                e.span,
                                format!(
                                    "{} can't compare `{}`, of type `{lt}`, with `{}`, of type \
                                     `{rt}`: only values of the same type",
                                    self.pred_a(),
                                    text(l),
                                    text(r)
                                ),
                            ));
                        }
                        self.info.measures.values.insert(e.id);
                        Ok(Sort::Bool)
                    }
                },
                BinOp::And | BinOp::Or => {
                    want(self, l, Sort::Bool)?;
                    want(self, r, Sort::Bool)?;
                    Ok(Sort::Bool)
                }
            },
            ExprKind::Call(callee, args)
                if matches!(&callee.kind, ExprKind::Var(n, t) if n == "old" && t.is_empty())
                    && args.len() == 1 =>
            {
                self.enter_old(e)?;
                self.pred_in_old = true;
                let got = self.pred_type(&args[0], scope);
                self.pred_in_old = false;
                got
            }
            // `least::<T>()`, `greatest::<T>()`: how big an integer type
            // is, as the logic knows it (`Walk::range`).
            ExprKind::Call(callee, args)
                if args.is_empty()
                    && let ExprKind::Var(name, targs) = &callee.kind
                    && let [targ] = targs.as_slice()
                    && scope(name).is_none()
                    && let Some(i) = self.pred_fn(name, callee.id)
                    && let symbol @ ("core::num::least" | "core::num::greatest") =
                        self.fns[i].symbol.as_str() =>
            {
                let greatest = symbol.ends_with("greatest");
                let mut lts = super::Lifetimes::Any;
                let t = self.resolve_here_with(targ, &self.type_params, &mut lts)?;
                if !self.int_like(&t) {
                    return Err(Error::ty(
                        targ.span,
                        format!("`{t}` isn't an integer type, which `{name}` is of"),
                    ));
                }
                self.info.pred_bounds.insert(e.id, (greatest, t));
                Ok(Sort::Int)
            }
            ExprKind::Field(..) | ExprKind::Unary(UnOp::Deref, _) => {
                match self.pred_path(e, scope, false)? {
                    Operand::Sort(sort) => Ok(sort),
                    Operand::Value(t) => Err(self.not_scalar(e, &crate::pretty::expr_text(e), &t)),
                }
            }
            ExprKind::MethodCall(x, m, targs, args) if targs.is_empty() && args.is_empty() => {
                let mut at = self.pred_place(x, scope)?;
                let (symbol, derefs, through_mut, of) = self.find_measure(&at.ty, m)?;
                self.info.measures.recv.insert(e.id, of);
                self.recvs.push(e.id);
                at.through_mut |= through_mut;
                let text = format!("{}.{}()", crate::pretty::expr_text(x), m.name);
                self.pred_mutable(x.span, &at, &text, Some((&symbol, derefs)))?;
                if at.through_mut {
                    self.info.measures.behind_mut.insert(e.id);
                }
                let ret = self.measures[&symbol].ret.clone();
                // A trait's, with no default, is no function here: it's
                // its trait's method, as a call of it is.
                if self.fn_position(&symbol).is_none()
                    && let Some(d) = (self.traits.traits.values())
                        .flat_map(|t| &t.methods)
                        .find(|d| d.symbol == symbol)
                {
                    let (ty, def) = (d.scheme.ty.clone(), d.span);
                    let kind = super::NoteKind::Fn(m.name.clone());
                    self.note(m.span, kind, Some(ty), def);
                }
                if let Some(i) = self.fn_position(&symbol) {
                    let (ty, def) = (self.fns[i].scheme.ty.clone(), self.fns[i].name.span);
                    let kind = super::NoteKind::Fn(m.name.clone());
                    self.note(m.span, kind, Some(ty), Some(def));
                    // What names it uses it, or else the struct does.
                    match self.pred_owner {
                        Some(owner) => {
                            self.uses[owner.0].fns.insert(super::scope::FnId(i));
                        }
                        None => self.kept_measures.push(super::scope::FnId(i)),
                    }
                }
                let call = (symbol.clone(), derefs, Some(false));
                self.info.measures.calls.insert(e.id, call);
                self.pred_measures.insert(e.id, (symbol, derefs));
                Ok(match ret {
                    Type::Bool => Sort::Bool,
                    _ => Sort::Int,
                })
            }
            _ => Err(Error::ty(
                e.span,
                format!(
                    "{} can only use literals, names, fields, what references point to (`*r`), \
                     measures, `+`, `-`, `*`, `/` and `%` by a constant, comparisons, `&&`, `||` \
                     and `!`",
                    self.pred_a()
                ),
            )),
        }
    }

    /// Fails unless `old(..)`, `e`, can be where it is: in a
    /// postcondition, and not in another.
    fn enter_old(&self, e: &Expr) -> Result<(), Error> {
        if self.pred_in_old {
            return Err(Error::ty(e.span, "`old(..)` inside `old(..)`"));
        }
        // In a loop's invariant, it's what a parameter of the function
        // was when it was called (docs/92-where-a-bound-holds.md).
        if self.pred_invariant {
            let params = (self.current).map_or(&[][..], |id| self.fns[id.0].params.as_slice());
            let mut stray = None;
            each_expr(e, &mut |x| {
                if let ExprKind::Var(name, _) = &x.kind
                    && name != "old"
                    && !params.contains(name)
                    && stray.is_none()
                {
                    stray = Some((x.span, name.clone()));
                }
            });
            return match stray {
                Some((span, name)) => Err(Error::ty(
                    span,
                    format!(
                        "`old(..)` in an invariant is of the function's parameters, as they were when it was called: `{name}` isn't one"
                    ),
                )),
                None => Ok(()),
            };
        }
        if self.pred_post.is_none() {
            return Err(Error::ty(
                e.span,
                "`old(..)` can only be in a postcondition: `ensures`, or a result's refinement",
            ));
        }
        if self.pred_in_old {
            return Err(Error::ty(e.span, "`old(..)` inside `old(..)`"));
        }
        Ok(())
    }

    /// What `e`, a side of a predicate's `==` or `!=`, is: of a sort of
    /// the logic, or a whole value of a type that isn't in it, a name, a
    /// field, what a reference points to, or one of those in `old(..)`,
    /// which only those compare (docs/85-values-in-predicates.md).
    fn pred_operand(
        &mut self,
        e: &Expr,
        scope: &dyn Fn(&str) -> Option<Named>,
    ) -> Result<Operand, Error> {
        match &e.kind {
            ExprKind::Var(name, targs) if targs.is_empty() => {
                match self.pred_name(e, name, scope) {
                    Some(Named::Value(t, ..)) if self.float_like(&self.solved(&t)) => {
                        Err(self.not_in_logic(e, name, &self.solved(&t)))
                    }
                    Some(Named::Value(t, ..)) if self.scalar_sort(&t).is_none() => {
                        let at = self.pred_place(e, scope)?;
                        Ok(Operand::Value(self.solved(&at.ty)))
                    }
                    _ => self.pred_type(e, scope).map(Operand::Sort),
                }
            }
            ExprKind::Field(..) | ExprKind::Unary(UnOp::Deref, _) => self.pred_path(e, scope, true),
            ExprKind::Call(callee, args)
                if matches!(&callee.kind, ExprKind::Var(n, t) if n == "old" && t.is_empty())
                    && args.len() == 1 =>
            {
                self.enter_old(e)?;
                self.pred_in_old = true;
                let got = self.pred_operand(&args[0], scope);
                self.pred_in_old = false;
                got
            }
            _ => self.pred_type(e, scope).map(Operand::Sort),
        }
    }

    /// What field or `*` `e` of a predicate is: of a sort of the logic, or
    /// a whole value, which only `==` and `!=` take (`whole`), and is an
    /// error elsewhere. What's behind a `&mut` is as `pred_mutable` says.
    fn pred_path(
        &mut self,
        e: &Expr,
        scope: &dyn Fn(&str) -> Option<Named>,
        whole: bool,
    ) -> Result<Operand, Error> {
        let at = self.pred_place(e, scope)?;
        let t = self.solved(&at.ty);
        if self.float_like(&t) {
            return Err(self.not_in_logic(e, &crate::pretty::expr_text(e), &t));
        }
        let got = match self.scalar_sort(&t) {
            Some(sort) => Operand::Sort(sort),
            None if whole => Operand::Value(t),
            None => return Err(self.not_scalar(e, &crate::pretty::expr_text(e), &t)),
        };
        self.pred_mutable(e.span, &at, &crate::pretty::expr_text(e), None)?;
        if at.through_mut {
            self.info.measures.behind_mut.insert(e.id);
        }
        Ok(got)
    }

    /// The sort of a value of type `t` in the logic, if it's in it: an
    /// integer, of any integer type, one not known yet or a `T: Int`'s, or
    /// a `bool`.
    fn scalar_sort(&self, t: &Type) -> Option<Sort> {
        match self.solved(t) {
            _ if self.int_var(t) => Some(Sort::Int),
            Type::Int(_) => Some(Sort::Int),
            t @ Type::Param(_, _)
                if (self.traits)
                    .implements(&t, INT, &self.adts.proj.env, &self.adts.proj.local)
                    .is_ok() =>
            {
                Some(Sort::Int)
            }
            Type::Bool => Some(Sort::Bool),
            _ => None,
        }
    }

    /// The error for `e`, written `text`, of type `t`, which isn't an
    /// integer or a `bool`, named whole in a predicate.
    /// That `text`, a float, of type `t`, can't be named in a predicate:
    /// floats aren't in the logic, not even whole, whose `==` would be
    /// "the same bits", which isn't the program's `==` (lemma F4 of
    /// docs/101-floats.md).
    fn not_in_logic(&self, e: &Expr, text: &str, t: &Type) -> Error {
        Error::ty(
            e.span,
            format!(
                "{} can't name `{text}`, of type `{t}`: floats aren't in its logic",
                self.pred_a()
            ),
        )
    }

    fn not_scalar(&self, e: &Expr, text: &str, t: &Type) -> Error {
        if self.float_like(t) {
            return self.not_in_logic(e, text, t);
        }
        let mut peeled = t;
        while let Type::Ref(_, _, inner) | Type::Box(inner) = peeled {
            peeled = inner;
        }
        // A `*x` is `(*x)` before a `.`.
        let base = match text.starts_with('*') {
            true => format!("({text})"),
            false => text.to_string(),
        };
        let by = match struct_fields(&self.adts, peeled) {
            Some(_) => format!(
                "by its fields and measures: `{base}.f`, or `{base}.m()`, where `m` is a \
                 `#[measure]`; or whole, with `==` or `!=`"
            ),
            None => format!(
                "by its measures: `{base}.m()`, where `m` is a `#[measure]`; or whole, with `==` \
                 or `!=`"
            ),
        };
        Error::ty(
            e.span,
            format!(
                "{} can only name `{text}`, of type `{t}`, {by}",
                self.pred_a()
            ),
        )
    }

    /// What a path in a predicate names: a name, or a field of what one
    /// is or points to, at any depth, `s.head` (see `PredPlace`).
    fn pred_place(
        &mut self,
        e: &Expr,
        scope: &dyn Fn(&str) -> Option<Named>,
    ) -> Result<PredPlace, Error> {
        match &e.kind {
            ExprKind::Var(name, targs) if targs.is_empty() => {
                match self.pred_name(e, name, scope) {
                    Some(Named::Value(t, what, def)) => {
                        self.pred_names.insert(e.id, what.clone());
                        let kind = match what {
                            PredName::Field(_) => super::NoteKind::Field(name.clone()),
                            PredName::Const(_) => super::NoteKind::ConstParam(name.clone()),
                            _ => super::NoteKind::Var(name.clone()),
                        };
                        self.note(e.span, kind, Some(self.solved(&t)), Some(def));
                        Ok(PredPlace {
                            ty: t,
                            named: what,
                            name: name.clone(),
                            through_mut: false,
                            path: Vec::new(),
                        })
                    }
                    // A name that isn't a value: the error it is alone; or a
                    // const, an integer or a `bool`, which has neither.
                    _ => {
                        self.pred_type(e, scope)?;
                        let t = match self.pred_const(name, e.id) {
                            Some((_, t, _)) => t.erased().to_string(),
                            None => "an integer or `bool`".to_string(),
                        };
                        Err(Error::ty(
                            e.span,
                            format!(
                                "`{name}` is a const of type `{t}`, which has no fields or measures"
                            ),
                        ))
                    }
                }
            }
            ExprKind::Field(x, field) => {
                let mut at = self.pred_place(x, scope)?;
                let mut t = self.solved(&at.ty);
                let mut derefs = 0;
                loop {
                    t = match t {
                        Type::Ref(_, mutable, inner) => {
                            at.through_mut |= mutable;
                            self.solved(&inner)
                        }
                        Type::Box(inner) => self.solved(&inner),
                        _ => break,
                    };
                    at.path.push(t.clone());
                    derefs += 1;
                }
                let fields = struct_fields(&self.adts, &t).unwrap_or_default();
                let Some((i, (_, ft))) =
                    (fields.into_iter().enumerate()).find(|(_, (f, _))| *f == field.name)
                else {
                    let e = Error::ty(field.span, format!("`{t}` has no field `{}`", field.name));
                    return Err(Meant::or_not(self.meant_name_of(&t, field, Some(x)), e));
                };
                // A tuple's fields are all exported (lemma T1 of
                // docs/58-tuples.md): seen wherever it is.
                if let Type::Adt(symbol, ..) = &t {
                    self.field_visible(symbol, field)
                        .map_err(|err| Meant::or_not(self.meant_call_of(&t, field, x), err))?;
                    self.field_reach(symbol, field)?;
                    self.note_field(&symbol.clone(), field, &ft);
                }
                self.pred_fields.insert(e.id, (derefs, i));
                at.path.push(self.solved(&ft));
                at.ty = ft;
                Ok(at)
            }
            // What a reference or a box points to, which has a size: of a
            // slice or a `str`, the reference says what's known of it.
            ExprKind::Unary(UnOp::Deref, x) => {
                let mut at = self.pred_place(x, scope)?;
                let inner = match self.solved(&at.ty) {
                    Type::Ref(_, mutable, inner) => {
                        at.through_mut |= mutable;
                        self.solved(&inner)
                    }
                    Type::Box(inner) => self.solved(&inner),
                    t => {
                        return Err(Error::ty(
                            e.span,
                            format!(
                                "`{}` is a `{t}`, which isn't a reference or a box, so it can't \
                                 be dereferenced",
                                crate::pretty::expr_text(x)
                            ),
                        ));
                    }
                };
                if inner.is_unsized() {
                    return Err(Error::ty(
                        e.span,
                        format!(
                            "{} can't name `{}`, a `{inner}`, which has no size: name it by the \
                             reference's measures, `{}.len()`",
                            self.pred_a(),
                            crate::pretty::expr_text(e),
                            crate::pretty::expr_text(x)
                        ),
                    ));
                }
                at.path.push(inner.clone());
                at.ty = inner;
                Ok(at)
            }
            _ => Err(Error::ty(
                e.span,
                format!(
                    "{} can only call a measure of a name, or of a field of one: `s.len()`, \
                     `s.head.len()`",
                    self.pred_a()
                ),
            )),
        }
    }

    /// Fails if field `field` of struct `symbol`, named in a refinement of
    /// a signature or a field, isn't seen as far as that is (`pred_reach`):
    /// what callers prove can't hang on what they can't see.
    fn field_reach(&self, symbol: &str, field: &Ident) -> Result<(), Error> {
        let Some((what, want)) = &self.pred_reach else {
            return Ok(());
        };
        let Some(def) = self.types.iter().find(|d| d.symbol == symbol) else {
            return Ok(());
        };
        let Some(&(_, level)) = def.fields.iter().find(|(name, _)| *name == field.name) else {
            return Ok(());
        };
        if level >= *want {
            return Ok(());
        }
        let why = match level {
            Level::Module => format!("which is private to {}", self.modules.describe(def.module)),
            _ => "which isn't exported".to_string(),
        };
        Err(Error::ty(
            field.span,
            format!(
                "{what} field `{}` of `{}`, {why}",
                field.name,
                super::source_name(symbol)
            ),
        ))
    }

    /// Fails if what `at`, a path of a predicate at `span` that `text`
    /// (a field, a `*`, a measure's call) is of, is behind a `&mut`, where what's
    /// there may have changed by when the predicate is about: when it's
    /// checked again (`pred_again`), or at return in a postcondition, but
    /// of the binder or a call-scoped parameter, or a lend-framed one if
    /// it, or `measure` of it through `derefs` `*`s, reads nothing the
    /// result can write (`Checker::framed`).
    fn pred_mutable(
        &self,
        span: Span,
        at: &PredPlace,
        text: &str,
        measure: Option<(&str, usize)>,
    ) -> Result<(), Error> {
        if !at.through_mut {
            return Ok(());
        }
        let name = &at.name;
        if let Some(what) = self.pred_again {
            let noun = match measure {
                Some(_) => "a measure",
                None if text.starts_with('*') => "what a reference points to",
                None => "a field",
            };
            return Err(Error::ty(
                span,
                format!(
                    "the refinement of {what} can't name {noun} of what's behind `&mut` \
                     `{name}`, which can change"
                ),
            ));
        }
        if self.pred_in_old || matches!(at.named, PredName::Binder) {
            return Ok(());
        }
        let Some((what, scoped, framed)) = &self.pred_post else {
            return Ok(());
        };
        let PredName::Param(j) = at.named else {
            return Ok(());
        };
        if scoped[j] {
            return Ok(());
        }
        let why = match framed.get(j) {
            Some(Some(w)) => match self.framed(at, measure, w) {
                Ok(()) => return Ok(()),
                Err(why) => {
                    let written: Vec<String> = w.types.iter().map(|t| format!("`{t}`")).collect();
                    let (subject, verb) = match measure {
                        Some(_) => (text, "reads"),
                        None => (text, "is"),
                    };
                    // A type parameter with a bound may be any of them.
                    let may = |t: &Type| match w.types.contains(&t.erased()) {
                        true => String::new(),
                        false => ", which may be one of them".to_string(),
                    };
                    let why = match why {
                        Unframed::Free => format!("`{subject}` can look at them"),
                        Unframed::Unknown => format!("what `{subject}` reads isn't known"),
                        Unframed::Is(t) if verb == "is" => {
                            format!("`{subject}` is a `{t}`{}", may(&t))
                        }
                        Unframed::Is(t) => format!("`{subject}` reads a `{t}`{}", may(&t)),
                        Unframed::In(t) if verb == "is" => {
                            format!("`{subject}` is in a `{t}`{}", may(&t))
                        }
                        Unframed::In(t) => {
                            format!("`{subject}` reads what's in a `{t}`{}", may(&t))
                        }
                        Unframed::Has(t) => match verb {
                            "is" => format!("`{subject}` has a `{t}` in it"),
                            _ => format!("`{subject}` reads a value with a `{t}` in it"),
                        },
                    };
                    format!(
                        "the result can write values of {} through what `{name}` lends it, \
                         until that borrow ends, and {why}",
                        written.join(", ")
                    )
                }
            },
            _ => match self.bound_in_writes(j) {
                Some((t, x, b)) => format!(
                    "the result can write values of `{t}` through what `{name}` lends it, until \
                     that borrow ends, and `{x}` is bound by `{b}`, which isn't known to only \
                     look at values: it may give a reference to one of them made of any place, \
                     so what the result writes isn't only what's of its type"
                ),
                None => format!(
                    "the borrow it's lent can outlive the call, as the lifetime of `{name}` is in \
                     the signature elsewhere"
                ),
            },
        };
        Err(Error::ty(
            span,
            format!("{what} can't name `{text}` at return: {why}; write `old(..)`"),
        ))
    }

    /// Can a postcondition name `at` at return, a field or `*` of a
    /// lend-framed parameter, or `measure` of it through its `derefs`
    /// `*`s, though the function's result can write `w` until its borrow
    /// ends (docs/59-lends.md, docs/109-what-a-lend-keeps.md)? Of each type
    /// parameter in `w`, it must be free (`measure_free_in`, lemma L2), and
    /// what's read whole must have no value of it in it. Of each other type
    /// in `w`, which the result writes only in places of that type (lemma
    /// L1′), no place it reads may be one, or in one, nor of a type a bound
    /// can make anything of; and what it reads whole must have none in it.
    fn framed(
        &self,
        at: &PredPlace,
        measure: Option<(&str, usize)>,
        w: &Writes,
    ) -> Result<(), Unframed> {
        let params: Vec<String> = (w.types.iter())
            .filter_map(|t| match t {
                Type::Param(x, _) => Some(x.clone()),
                _ => None,
            })
            .collect();
        let others: Vec<Type> = (w.types.iter())
            .filter(|t| !matches!(t, Type::Param(..)))
            .map(Type::erased)
            .collect();
        let mut reads: Vec<Read> = Vec::new();
        match measure {
            Some((m, derefs)) => {
                if !params.is_empty() && !self.measure_free_in(m, &at.ty, &params) {
                    return Err(Unframed::Free);
                }
                if others.is_empty() {
                    return Ok(());
                }
                let mut path = at.path.clone();
                let mut t = self.solved(&at.ty);
                for _ in 0..derefs {
                    t = match t {
                        Type::Ref(_, _, inner) | Type::Box(inner) => self.solved(&inner),
                        _ => return Err(Unframed::Unknown),
                    };
                    path.push(t.clone());
                }
                if !self.measure_reads(m, &t, &path, 0, &mut reads) {
                    return Err(Unframed::Unknown);
                }
            }
            None => {
                let t = self.solved(&at.ty);
                if let Some(x) = params.iter().find(|x| free::mentions(&t, x)) {
                    return Err(match t {
                        Type::Param(..) => Unframed::Is(t),
                        _ => Unframed::Has(Type::Param(x.clone(), false)),
                    });
                }
                reads.push(Read {
                    path: at.path.clone(),
                    whole: true,
                });
            }
        }
        reads
            .iter()
            .try_for_each(|r| self.read_framed(r, &others, &w.bound))
    }

    /// Does read `r` see nothing of the places of types `others` (region
    /// erased), nor of a type parameter in `bound`, which may be one? If it
    /// may, how.
    fn read_framed(&self, r: &Read, others: &[Type], bound: &[String]) -> Result<(), Unframed> {
        let last = r.path.len().saturating_sub(1);
        for (k, t) in r.path.iter().enumerate() {
            let t = self.solved(t).erased();
            let unknown = match &t {
                Type::Param(x, _) => bound.contains(x),
                Type::Proj(..) | Type::Opaque(..) | Type::Var(_) => true,
                _ => false,
            };
            if unknown || others.contains(&t) {
                return Err(match k == last {
                    true => Unframed::Is(t),
                    false => Unframed::In(t),
                });
            }
        }
        if r.whole
            && let Some(t) = r.path.last()
            && let Some(w) = (others.iter()).find(|w| self.holds_type(t, w, bound, &mut Vec::new()))
        {
            return Err(Unframed::Has(w.clone()));
        }
        Ok(())
    }

    /// Can a value of type `t` have a place of type `w` in it, or itself be
    /// one: through fields, variants, elements, boxes, references and an
    /// intrinsic type's type arguments, or as a type parameter in `bound`,
    /// a projection or an opaque type, which may be anything? Region
    /// erased.
    fn holds_type(&self, t: &Type, w: &Type, bound: &[String], seen: &mut Vec<Type>) -> bool {
        let t = self.solved(t).erased();
        if t == *w {
            return true;
        }
        if seen.contains(&t) {
            return false;
        }
        seen.push(t.clone());
        match &t {
            Type::Param(x, _) => bound.contains(x),
            Type::Proj(..) | Type::Opaque(..) | Type::Var(_) => true,
            Type::Adt(symbol, _, args) if crate::intrinsic::is_intrinsic_type(symbol) => {
                (crate::intrinsic::held(symbol, args).iter())
                    .any(|a| self.holds_type(a, w, bound, seen))
            }
            Type::Adt(..) | Type::Tuple(_) => (crate::types::all_fields(&self.adts, &t).iter())
                .any(|f| self.holds_type(f, w, bound, seen)),
            Type::Ref(_, _, inner)
            | Type::Box(inner)
            | Type::Slice(inner)
            | Type::Array(inner, _) => self.holds_type(inner, w, bound, seen),
            _ => false,
        }
    }

    /// What measure `symbol` reads of a value of type `recv`, the place
    /// at the end of `path` (the types of the places it's in, it last),
    /// into `out`: each place its body reads, with the places it's in, and
    /// through the measures it calls, theirs. `false` if that isn't known:
    /// a trait's measure whose impl isn't, a body it can't follow, or
    /// measures deeper than 8. An intrinsic reads nothing a reference
    /// reaches: a slice's length is the reference's, an array's its
    /// type's, a buffer's capacity no place's.
    fn measure_reads(
        &self,
        symbol: &str,
        recv: &Type,
        path: &[Type],
        depth: usize,
        out: &mut Vec<Read>,
    ) -> bool {
        if depth > 8 {
            return false;
        }
        let symbol = self.measure_at(symbol, recv);
        let Some(m) = self.measures.get(&symbol) else {
            return false;
        };
        if m.of_trait.is_some()
            && matches!(recv, Type::Param(..) | Type::Proj(..) | Type::Opaque(..))
        {
            return false;
        }
        match &m.body {
            Some(body) => self.body_reads(body, recv, path, depth, out),
            None => m.of_trait.is_none(),
        }
    }

    /// `measure_reads`, of `e`, a measure's body or a part of it, of a
    /// receiver of type `recv` at the end of `path`.
    fn body_reads(
        &self,
        e: &Expr,
        recv: &Type,
        path: &[Type],
        depth: usize,
        out: &mut Vec<Read>,
    ) -> bool {
        match &e.kind {
            ExprKind::Int(..) | ExprKind::Bool(_) | ExprKind::Char(_) => true,
            // `least::<T>()`, `greatest::<T>()`: no place.
            ExprKind::Call(_, args) if args.is_empty() => true,
            // A const's name: no place.
            ExprKind::Var(name, _) if name != "self" => true,
            ExprKind::Block(stmts, Some(tail)) if stmts.is_empty() => {
                self.body_reads(tail, recv, path, depth, out)
            }
            ExprKind::Unary(UnOp::Not | UnOp::Neg, x) => self.body_reads(x, recv, path, depth, out),
            ExprKind::Binary(_, l, r) => {
                self.body_reads(l, recv, path, depth, out)
                    && self.body_reads(r, recv, path, depth, out)
            }
            ExprKind::Var(..) | ExprKind::Field(..) | ExprKind::Unary(UnOp::Deref, _) => {
                match self.body_path(e, recv, path) {
                    Some((p, _)) => {
                        out.push(Read {
                            path: p,
                            whole: true,
                        });
                        true
                    }
                    None => false,
                }
            }
            ExprKind::MethodCall(x, m, targs, args) if targs.is_empty() && args.is_empty() => {
                let Some((mut p, mut t)) = self.body_path(x, recv, path) else {
                    return false;
                };
                loop {
                    let found = match self.inherent_named(&t, &m.name) {
                        Some(symbol) => Some(symbol),
                        None => self.trait_measure(&t, m).ok().flatten(),
                    };
                    if let Some(symbol) = found.filter(|s| self.measures.contains_key(s)) {
                        return self.measure_reads(&symbol, &t, &p, depth + 1, out);
                    }
                    t = match t {
                        Type::Ref(_, _, inner) | Type::Box(inner) => self.solved(&inner),
                        _ => return false,
                    };
                    p.push(t.clone());
                }
            }
            // Which variant: of the place, not what's in it.
            ExprKind::Match(x, arms) => {
                let Some((mut p, mut t)) = self.body_path(x, recv, path) else {
                    return false;
                };
                while let Type::Ref(_, _, inner) | Type::Box(inner) = t {
                    t = self.solved(&inner);
                    p.push(t.clone());
                }
                out.push(Read {
                    path: p,
                    whole: false,
                });
                (arms.iter())
                    .all(|a| a.guard.is_none() && self.body_reads(&a.body, recv, path, depth, out))
            }
            _ => false,
        }
    }

    /// The place `e` is, a path in a measure's body from `self`, a value of
    /// type `recv` at the end of `path`: the types of the places it's in
    /// and it, and its type. `self` is the receiver, whose place is `path`'s
    /// last.
    fn body_path(&self, e: &Expr, recv: &Type, path: &[Type]) -> Option<(Vec<Type>, Type)> {
        match &e.kind {
            // `self` is a `&` to the receiver, whose place is `path`'s
            // last: what it points to is that place.
            ExprKind::Var(name, _) if name == "self" => Some((path.to_vec(), recv.clone())),
            ExprKind::Field(x, field) => {
                let (mut p, mut t) = self.body_path(x, recv, path)?;
                while let Type::Ref(_, _, inner) | Type::Box(inner) = t {
                    t = self.solved(&inner);
                    p.push(t.clone());
                }
                let fields = struct_fields(&self.adts, &t)?;
                let (_, ft) = fields.into_iter().find(|(f, _)| *f == field.name)?;
                let ft = self.solved(&ft);
                p.push(ft.clone());
                Some((p, ft))
            }
            // `*self` is the receiver.
            ExprKind::Unary(UnOp::Deref, x) if matches!(&x.kind, ExprKind::Var(n, _) if n == "self") => {
                Some((path.to_vec(), recv.clone()))
            }
            ExprKind::Unary(UnOp::Deref, x) => {
                let (mut p, t) = self.body_path(x, recv, path)?;
                let (Type::Ref(_, _, inner) | Type::Box(inner)) = t else {
                    return None;
                };
                let inner = self.solved(&inner);
                p.push(inner.clone());
                Some((p, inner))
            }
            _ => None,
        }
    }

    /// Is measure `symbol`, of a value of type `ty` (or what it points
    /// to), free in type parameters `w`: is each of its own type
    /// parameters that `ty` has one of `w` in free in its scheme? Then its
    /// value is the same whatever values of `w`'s types are in the value
    /// (lemma L2 of docs/59-lends.md): parametricity, as the measure can
    /// make, compare or look into none.
    fn measure_free_in(&self, symbol: &str, ty: &Type, w: &[String]) -> bool {
        let Some(f) = self.fn_def(symbol) else {
            return false;
        };
        let Type::Fn(sig) = &f.scheme.ty else {
            return false;
        };
        let Some(Type::Ref(_, false, pat)) = sig.params.first() else {
            return false;
        };
        let mut t = self.solved(ty);
        while let Type::Ref(_, _, inner) | Type::Box(inner) = t {
            t = self.solved(&inner);
        }
        let params: Vec<String> = (f.scheme.params.as_slice().iter())
            .filter(|p| f.scheme.params.is_type(p))
            .cloned()
            .collect();
        let mut found = HashMap::new();
        if !crate::traits::matches(pat, &t, &params, &mut found) {
            return false;
        }
        found.iter().all(|(p, u)| {
            !w.iter().any(|x| free::mentions(u, x)) || free::is_free(&f.scheme, p, None)
        })
    }

    /// The measure `m` of a value of type `ty`, or of what it points to,
    /// through however many `&`s, `&mut`s and boxes: its symbol, how many
    /// `*`s it's through, and whether one of them is a `&mut`'s, so that
    /// what it's of may change. A slice's or a string's measure is of the
    /// reference to it, which says how long it is, so the last `*` before
    /// one doesn't count: what's written through a `&mut [T]` can't change
    /// that.
    fn find_measure(&self, ty: &Type, m: &Ident) -> Result<(String, usize, bool, Type), Error> {
        let mut t = self.solved(ty);
        let mut muts: Vec<bool> = Vec::new();
        loop {
            let found = match self.inherent_named(&t, &m.name) {
                Some(symbol) => Some(symbol),
                None => self.trait_measure(&t, m)?,
            };
            if let Some(symbol) = found {
                let Some(measure) = self.measures.get(&symbol) else {
                    break;
                };
                let counted = match measure.unsized_self {
                    true => &muts[..muts.len().saturating_sub(1)],
                    false => &muts[..],
                };
                let through_mut = counted.iter().any(|m| *m);
                // A trait's measure is seen wherever the trait is, which
                // `trait_measure` found in scope: also one it has a body
                // for.
                let fn_def = self.fn_def(&symbol);
                if let Some(f) = fn_def
                    && measure.of_trait.is_none()
                    && !self.modules.visible(f.module, f.level, self.module)
                {
                    return Err(Error::ty(
                        m.span,
                        format!(
                            "measure `{}` of `{t}` {}",
                            m.name,
                            self.modules.hidden_by(f.module, f.level)
                        ),
                    ));
                }
                return Ok((symbol, muts.len(), through_mut, t));
            }
            t = match t {
                Type::Ref(_, mutable, inner) => {
                    muts.push(mutable);
                    self.solved(&inner)
                }
                Type::Box(inner) => {
                    muts.push(false);
                    self.solved(&inner)
                }
                _ => break,
            };
        }
        Err(Error::ty(
            m.span,
            format!(
                "`{}` isn't a measure: {} can only call methods marked `#[measure]`",
                m.name,
                self.pred_a()
            ),
        ))
    }

    /// The measure `m` of a trait's that a value of type `ty` has, if one
    /// does: of a trait its bounds say it implements, for a type parameter
    /// or a projection, or else of a trait in scope that it implements.
    /// Its symbol is the trait's: which impl's it is, is the walk's and
    /// monomorphisation's to find, at the type it's of there
    /// (docs/86-trait-contracts.md).
    fn trait_measure(&self, ty: &Type, m: &Ident) -> Result<Option<String>, Error> {
        let traits: Vec<String> = match ty {
            Type::Param(..) | Type::Proj(..) | Type::Opaque(..) => {
                let mut bounds: Vec<String> = (self.adts.proj.env.iter())
                    .filter(|p| p.ty == *ty)
                    .map(|p| p.trait_name.clone())
                    .collect();
                if let Type::Proj(_, of, a) = ty
                    && let Some(d) = self.traits.traits[of].assoc.iter().find(|d| d.name == *a)
                {
                    bounds.extend(d.bounds.iter().cloned());
                }
                if let Type::Opaque(symbol, ..) = ty
                    && let Some(o) = self.traits.opaques.get(symbol)
                {
                    bounds.extend(o.preds.iter().map(|p| p.trait_name.clone()));
                }
                bounds.iter().flat_map(|b| self.traits.implied(b)).collect()
            }
            _ => {
                let (env, local) = (&self.adts.proj.env, &self.adts.proj.local);
                // Of a type with a closure in it whose captures aren't
                // known yet, by its impl's type alone: whether its bounds
                // hold is checked once they are (`measure_bounds`).
                let unsettled = self.has_unsettled_closure(ty);
                let mut traits: Vec<String> = (self.traits.traits.keys())
                    .filter(|tr| self.modules.trait_in_scope(self.module, tr))
                    .filter(|tr| {
                        (self.traits.method(tr, &m.name))
                            .is_some_and(|d| self.measures.contains_key(&d.symbol))
                    })
                    .filter(|tr| match unsettled {
                        true => self.traits.select(ty, Some(tr), local).is_some(),
                        false => self.traits.implements(ty, tr, env, local).is_ok(),
                    })
                    .cloned()
                    .collect();
                traits.sort();
                if unsettled
                    && let [tr] = traits.as_slice()
                    && let Some(id) = self.current
                {
                    let late = (id, ty.clone(), tr.clone(), m.span);
                    self.measure_bounds.borrow_mut().push(late);
                }
                traits
            }
        };
        let mut found: Vec<String> = (traits.iter())
            .filter_map(|tr| self.traits.method(tr, &m.name))
            .map(|d| d.symbol.clone())
            .filter(|s| self.measures.contains_key(s))
            .collect();
        found.sort();
        found.dedup();
        match &found[..] {
            [] => Ok(None),
            [one] => {
                // The trait's `use`, if that's what put it in scope, is used.
                for tr in &traits {
                    if self
                        .traits
                        .method(tr, &m.name)
                        .is_some_and(|d| d.symbol == *one)
                    {
                        self.modules.use_trait(self.module, tr);
                    }
                }
                Ok(Some(one.clone()))
            }
            _ => Err(Error::ty(
                m.span,
                format!(
                    "`{}` is a measure of several traits `{ty}` implements: which one is meant \
                     can't be said in a predicate yet",
                    m.name
                ),
            )),
        }
    }

    /// Checks the signature of measure `f`, whose parameters and result
    /// have types `params` and `ret`, and keeps it.
    fn measure_signature(&mut self, f: &FnDecl, params: &[Type], ret: &Type) -> Result<(), Error> {
        let of = match (f.receiver(), params) {
            (Some(_), [Type::Ref(_, false, of)]) => self.solved(of),
            _ => {
                return Err(Error::ty(f.parens, "a measure takes only `&self`"));
            }
        };
        if !f.generics.is_empty() {
            return Err(Error::ty(
                f.name.span,
                "a measure has no type parameters of its own",
            ));
        }
        if let Some(e) = &f.effects {
            return Err(Error::ty(
                e.span,
                "a measure can't have effects: what it gives is all it does",
            ));
        }
        let ret = self.solved(ret);
        // An integer of a type parameter's is one of some integer type's.
        let int_param = matches!(ret, Type::Param(_, _))
            && (self.traits)
                .implements(&ret, INT, &self.adts.proj.env, &self.adts.proj.local)
                .is_ok();
        if !matches!(ret, Type::Int(_) | Type::Bool) && !int_param {
            return Err(Error::ty(
                f.ret.span,
                format!("a measure gives an integer or a `bool`, not `{ret}`"),
            ));
        }
        // A trait's, with no default, has no body: it's each impl's.
        let of_trait = self.sig_trait.as_ref().map(|(tr, ..)| tr.clone());
        let abstract_ = matches!(self.sig_trait, Some((.., false)));
        let body = (f.intrinsic.is_none() && !abstract_).then(|| Expr::clone(&f.body));
        let symbol = self.sig_owner.0.clone();
        if !abstract_ {
            self.info.measures.bodies.insert(symbol, body.clone());
        }
        let measure = Measure {
            name: f.name.name.clone(),
            ret,
            module: f.module,
            body,
            unsized_self: matches!(of, Type::Slice(_) | Type::Str),
            of_array: matches!(of, Type::Array(..)) && f.intrinsic.is_some(),
            uses: Vec::new(),
            reads_fields: true,
            of_trait,
            self_uses: Vec::new(),
        };
        self.measures.insert(self.sig_owner.0.clone(), measure);
        Ok(())
    }

    /// Checks the body of measure `symbol`, `body`, is a term of the logic:
    /// `self`'s fields, measures, literals and what a predicate can do with
    /// them; and that it isn't defined by itself, through other measures.
    pub(super) fn measure_body(&mut self, symbol: &str, body: &Expr) -> Result<(), Error> {
        let mut uses = Vec::new();
        let term = match &body.kind {
            ExprKind::Block(stmts, Some(tail)) if stmts.is_empty() => &**tail,
            _ => body,
        };
        self.measure_term(term, false, &mut uses)?;
        uses.dedup();
        // The measures it calls of `self` itself.
        let mut self_uses = Vec::new();
        each_expr(term, &mut |e| {
            if let ExprKind::MethodCall(x, ..) = &e.kind
                && matches!(&x.kind, ExprKind::Var(n, _) if n == "self")
                && let Some((s, ..)) = self.info.measures.calls.get(&e.id)
            {
                self_uses.push(s.clone());
            }
        });
        let mut reads_fields = false;
        each_expr(term, &mut |e| {
            reads_fields |= matches!(e.kind, ExprKind::Field(..))
        });
        let m = self.measures.get_mut(symbol).expect("a measure");
        m.uses = uses;
        m.reads_fields = reads_fields;
        m.self_uses = self_uses;
        // Measures are checked one at a time, so a cycle is found once the
        // last of it is.
        let mut path = vec![symbol.to_string()];
        if let Some(through) = self.measure_cycle(symbol, &mut path) {
            let name = |s: &str| self.measures[s].name.clone();
            return Err(Error::ty(
                body.span,
                format!(
                    "measure `{}` is defined by itself, through `{}`",
                    name(symbol),
                    name(&through)
                ),
            ));
        }
        Ok(())
    }

    /// A measure on the way from the last of `path` back to `start`, if
    /// there's a way.
    fn measure_cycle(&self, start: &str, path: &mut Vec<String>) -> Option<String> {
        let last = path.last().expect("not empty").clone();
        for u in &self.measures[&last].uses {
            if u == start {
                return Some(path.get(1).unwrap_or(&last).clone());
            }
            if path.contains(u) {
                continue;
            }
            path.push(u.clone());
            if let Some(t) = self.measure_cycle(start, path) {
                return Some(t);
            }
            path.pop();
        }
        None
    }

    /// Checks `e`, in a measure's body, is a term of the logic, keeping
    /// the measures it uses in `uses`. Only a `receiver` may be other than
    /// an integer or a `bool`: `self`, or a field of it, whose measure
    /// it's of.
    fn measure_term(
        &mut self,
        e: &Expr,
        receiver: bool,
        uses: &mut Vec<String>,
    ) -> Result<(), Error> {
        let bad = || {
            Error::ty(
                e.span,
                "a measure's body can only use `self`'s fields, measures, literals, `+`, `-`, `*`, \
                 `/` and `%` by a constant, comparisons, `&&`, `||`, `!`, and `if` with an `else`",
            )
        };
        let ty = self.typed.exprs.get(&e.id).map(|t| self.solved(t));
        let scalar = match &ty {
            Some(Type::Int(_) | Type::Bool) => true,
            // One of some integer type, `T: Int`.
            Some(t @ Type::Param(_, _)) => {
                (self
                    .traits
                    .implements(t, INT, &self.adts.proj.env, &self.adts.proj.local))
                .is_ok()
            }
            _ => false,
        };
        if !receiver && !scalar {
            return Err(bad());
        }
        match &e.kind {
            ExprKind::Int(..) | ExprKind::Bool(_) => Ok(()),
            ExprKind::Var(name, _) if name == "self" && receiver => Ok(()),
            ExprKind::Field(x, _) => {
                if let Some(t) = self.typed.exprs.get(&x.id)
                    && self.derefs_mut(t, None, false)
                {
                    return Err(Self::measure_through_mut(x.span));
                }
                self.measure_term(x, true, uses)
            }
            ExprKind::MethodCall(x, m, targs, args) if targs.is_empty() && args.is_empty() => {
                let symbol = match self.typed.methods.get(&e.id) {
                    Some((Res::Fn(s, _), ..)) if self.measures.contains_key(s) => s.clone(),
                    _ => {
                        return Err(Error::ty(
                            m.span,
                            format!(
                                "`{}` isn't a measure: a refinement can only call methods marked \
                                 `#[measure]`",
                                m.name
                            ),
                        ));
                    }
                };
                let (_, derefs, by) = self.typed.methods[&e.id].clone();
                let unsized_self = self.measures[&symbol].unsized_self;
                if let Some(t) = self.typed.exprs.get(&x.id) {
                    if self.derefs_mut(t, Some(derefs), unsized_self) {
                        return Err(Self::measure_through_mut(x.span));
                    }
                    let of = self.peeled(t, derefs);
                    self.info.measures.recv.insert(e.id, of);
                    self.recvs.push(e.id);
                }
                self.info
                    .measures
                    .calls
                    .insert(e.id, (symbol.clone(), derefs, by));
                uses.push(symbol);
                self.measure_term(x, true, uses)
            }
            ExprKind::Unary(UnOp::Neg | UnOp::Not, x) => self.measure_term(x, false, uses),
            // One value or another, as a condition says: a function of the
            // three (docs/88-iterator-laws.md).
            ExprKind::If(c, then, Some(otherwise)) => {
                self.measure_term(c, false, uses)?;
                self.measure_term(block_tail(then).ok_or_else(bad)?, false, uses)?;
                self.measure_term(block_tail(otherwise).ok_or_else(bad)?, false, uses)
            }
            // Which variant `self`, or a field of it, is (docs/59-lends.md):
            // its tag, a function of the value, as a field is.
            ExprKind::Match(x, arms) => {
                self.measure_term(x, true, uses)?;
                for a in arms {
                    if variant_test(&a.pat).is_none() {
                        return Err(Error::ty(
                            a.pat.span,
                            "a measure's `match` can only say which variant a value is: its \
                             patterns can't bind or test what's in one",
                        ));
                    }
                    if let Some(g) = &a.guard {
                        return Err(Error::ty(
                            g.span(),
                            "a measure's `match` can only say which variant a value is: its \
                             arms can't have guards",
                        ));
                    }
                    self.measure_term(&a.body, false, uses)?;
                }
                Ok(())
            }
            ExprKind::Binary(op @ (BinOp::Div | BinOp::Rem), l, r) => {
                Self::divisor("a measure's body", op, r)?;
                self.measure_term(l, false, uses)?;
                self.measure_term(r, false, uses)
            }
            ExprKind::Binary(op, l, r) => {
                if matches!(
                    op,
                    BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr
                ) || (*op == BinOp::Mul && degree(e) > 2)
                    || self.is_ord_call(e.id)
                {
                    return Err(bad());
                }
                self.measure_term(l, false, uses)?;
                self.measure_term(r, false, uses)
            }
            _ => Err(bad()),
        }
    }

    /// Whether getting to what a value of type `ty` points to, through `n`
    /// references and boxes, or all of them, goes through a `&mut`'s `*`:
    /// but for the last one before a slice or a string, if `unsized_self`,
    /// as a measure of one is of the reference (`find_measure`).
    fn derefs_mut(&self, ty: &Type, n: Option<usize>, unsized_self: bool) -> bool {
        let mut t = self.solved(ty);
        let mut muts = Vec::new();
        while n.is_none_or(|n| muts.len() < n) {
            t = match t {
                Type::Ref(_, mutable, inner) => {
                    muts.push(mutable);
                    self.solved(&inner)
                }
                Type::Box(inner) => {
                    muts.push(false);
                    self.solved(&inner)
                }
                _ => break,
            };
        }
        if unsized_self {
            muts.pop();
        }
        muts.contains(&true)
    }

    /// What a value of type `ty` points to, through `n` references and
    /// boxes.
    fn peeled(&self, ty: &Type, n: usize) -> Type {
        let mut t = self.solved(ty);
        for _ in 0..n {
            t = match t {
                Type::Ref(_, _, inner) | Type::Box(inner) => self.solved(&inner),
                t => t,
            };
        }
        t
    }

    /// A measure's body reading through a `&mut`, at `span`: what's behind
    /// one can change while the value holding it, which is all a measure
    /// is a function of, doesn't (lemma H1 of docs/86-trait-contracts.md).
    fn measure_through_mut(span: Span) -> Error {
        Error::ty(
            span,
            "a measure can't read through a `&mut`: what's behind one can change while the value \
             holding it stays the same, and a measure is a function of that value",
        )
    }

    /// Checks what the refinements in body `f` need, and works out which
    /// of its operators can't panic, taking those out of its effects: by
    /// the walk over its MIR (docs/65-refinements-on-mir.md).
    pub(super) fn refine(&mut self, f: &FnDecl) -> Result<(), Error> {
        let id = self.current.expect("in a function");
        let symbol = self.fns[id.0].symbol.clone();
        // The measures its predicates call of types with closures in them,
        // found by their impls' types alone (`trait_measure`): now that the
        // closures are known, those impls' bounds must hold.
        let (mine, others): (Vec<_>, Vec<_>) =
            (self.measure_bounds.take().into_iter()).partition(|(of, ..)| *of == id);
        self.measure_bounds.replace(others);
        for (_, ty, tr, span) in mine {
            let ty = self.solved(&ty);
            let (env, local) = (&self.adts.proj.env, &self.adts.proj.local);
            if self.traits.implements(&ty, &tr, env, local).is_err() {
                let tr = crate::check::source_name(&tr);
                return Err(Error::ty(
                    span,
                    format!("`{ty}` doesn't implement `{tr}`, whose measure this is"),
                ));
            }
        }
        if self.measures.contains_key(&symbol) {
            self.measure_body(&symbol, &f.body)?;
        }
        self.field_asks.borrow_mut().clear();
        let mut done = self.walk_mir(f);
        let guessed = std::mem::take(&mut done.guessed);
        self.apply(&symbol, done)?;
        self.keep_guesses(guessed);
        self.keep_laws(&symbol, f);
        self.scenario_walks(&symbol, f);
        self.field_scenarios(f);
        Ok(())
    }

    /// Writes the guesses the body's walk kept, `guessed`, into its MIR
    /// and its closures', the copy that's kept for running, for the
    /// interpreter to check (`mir::Body::guessed`). The walk that's kept
    /// assumed each at its loop's head and refuted none, so it proved each
    /// wherever the loop goes round again (lemma G1 of
    /// docs/123-counts-inferred.md), of every call the function's own
    /// signature allows: a walk under a bound, or against a law's
    /// signature, assumed more than every call has, and its guesses aren't
    /// kept here.
    fn keep_guesses(&mut self, guessed: Vec<guesses::Kept>) {
        let mut fresh = self.fresh_mir.borrow_mut();
        for kept in guessed {
            // The borrow checker has just made the function's body and
            // its closures'.
            let body = fresh.iter_mut().find(|(k, _)| *k == kept.body);
            debug_assert!(body.is_some(), "a guess of a body that isn't kept");
            if let Some((_, body)) = body {
                body.guessed(kept.head, kept.guess, kept.span);
            }
        }
    }

    /// Walks the body of `f` again under each bound that a refinement of
    /// a struct's field hangs on, of types the body has the struct at,
    /// that its walks couldn't prove and that may hold of some copy
    /// (`Walk::refined_fields`): there the struct's values have the
    /// refinement, so there the body must keep it, wherever it makes or
    /// changes one (docs/93-invariants-where.md). One bound at a time: a
    /// copy that meets two has each refinement kept by the walk under its
    /// own, which assumed no more than the copy has. A walk may ask after
    /// more, so until none is left. One an `unless` of the function's
    /// walked it under already is done.
    fn field_scenarios(&mut self, f: &FnDecl) {
        // A walk under several bounds at once assumed more than one of them.
        let mut done: Vec<crate::traits::Pred> = (self.scenarios.iter())
            .filter(|s| s.guard.preds.len() == 1)
            .map(|s| s.guard.preds[0].clone())
            .collect();
        loop {
            let asks = std::mem::take(&mut *self.field_asks.borrow_mut());
            let Some(ask) =
                (asks.iter()).find(|a| !done.contains(&a.pred) && !self.pred_holds(&a.pred))
            else {
                return;
            };
            let ask = ask.clone();
            *self.field_asks.borrow_mut() = asks;
            // Each is of a type the body has, so they run out; but a body
            // isn't walked without end on a bug.
            if done.len() >= 32 {
                self.proof_errors.push(Error::ty(
                    f.name.span,
                    format!(
                        "`{}` has `{}` at too many types whose bounds its refinement hangs on to check each",
                        f.name.name, ask.name
                    ),
                ));
                return;
            }
            done.push(ask.pred.clone());
            self.adts.proj.env.push(ask.pred.clone());
            let walked = self.walk_mir(f);
            self.adts.proj.env.pop();
            let tr = super::source_name(&ask.pred.trait_name);
            let note = format!(
                "where `{}: {tr}`, which the refinement of field `{}` of `{}` hangs on",
                ask.pred.ty, ask.field, ask.name
            );
            let mut errors = walked.failed;
            if let Err(e) = walked.result {
                errors.push(e);
            }
            for e in errors {
                self.proof_errors
                    .push(e.with_note(f.name.span, note.clone()));
            }
        }
    }

    /// Keeps what a walk of the body of function `symbol` found: the
    /// proofs that failed, which don't stop checking (`Walk::failed`), the
    /// const's value, and which operators were proved not to panic, which
    /// are taken out of its effects.
    fn apply(&mut self, symbol: &str, done: Walked) -> Result<(), Error> {
        let Walked {
            mut failed,
            result,
            known,
            proved,
            failures,
            cut,
            mut endless,
            mut descents,
            ..
        } = done;
        self.proof_errors.append(&mut failed);
        self.proof_errors.append(&mut endless);
        self.descents.append(&mut descents);
        result?;
        if let Some(k) = known {
            self.const_values.insert(symbol.to_string(), k);
        }
        for (node, failure) in failures {
            let span = self
                .effect_sites
                .iter()
                .filter(|s| s.node == Some(node))
                .map(|s| s.span)
                .chain(
                    self.withins
                        .iter()
                        .filter(|s| s.node == Some(node))
                        .map(|s| s.span),
                )
                .next();
            if let Some(span) = span {
                self.proof_failures.insert(span, failure);
            }
        }
        let keep = |node: Option<NodeId>| node.is_none_or(|n| !proved.contains(&n));
        self.effect_sites.retain(|s| keep(s.node));
        self.withins.retain(|w| keep(w.node));
        self.cut_sites(&cut);
        self.info.proved.extend(proved);
        self.implicit_panics();
        Ok(())
    }

    /// Takes out of each site what `cut` says can't happen there, and
    /// notes of each what of its function's own conditional effects it may
    /// have only where their conditions hold (docs/90-conditional-effects.md).
    /// A site is its call's node, or else its operator's.
    fn cut_sites(&mut self, cut: &Cut) {
        let without = |t: Type, gone: &[Type]| {
            Type::effects(
                t.effect_items()
                    .iter()
                    .filter(|e| !gone.contains(e))
                    .cloned(),
            )
        };
        let mut sites = std::mem::take(&mut self.effect_sites);
        for s in &mut sites {
            let Some(n) = s.at.or(s.node) else {
                continue;
            };
            if let Some(gone) = cut.excused.get(&n) {
                s.effects = without(self.solved(&s.effects), gone);
            }
            if let Some(mine) = cut.covered.get(&n) {
                s.covered.extend(mine.iter().cloned());
            }
        }
        sites.retain(|s| !s.effects.is_no_effects());
        self.effect_sites = sites;
        let mut withins = std::mem::take(&mut self.withins);
        for w in &mut withins {
            if let Some(n) = w.at
                && let Some(gone) = cut.excused.get(&n)
            {
                w.sub = without(self.solved(&w.sub), gone);
            }
        }
        self.withins = withins;
    }

    /// The function a call of `symbol` at type arguments `targs` calls:
    /// an impl's method, if it's a trait's and the impl is known
    /// (`select`), with that impl's type arguments, then the method's.
    pub(super) fn callee_at(&self, symbol: &str, targs: Vec<Type>) -> (String, Vec<Type>) {
        let fallback = || (symbol.to_string(), targs.clone());
        let Some((tr, m)) = (self.traits.traits.iter())
            .find_map(|(tr, d)| Some((tr, d.methods.iter().find(|m| m.symbol == symbol)?)))
        else {
            return fallback();
        };
        let Some(self_ty) = targs.first() else {
            return fallback();
        };
        // Its type parameters, and projections and `impl` types, are rigid
        // to `select`, so the impl it finds for a type that's one of those
        // inside one that isn't is the one for every type they can be: any
        // other would overlap it, which the overlap check, and the orphan
        // rule across packages, rule out (lemma A7 of
        // docs/60-refined-type-arguments.md). A type not yet worked out
        // could be anything; effects still to come are any set, and the
        // impl is one that's the type's whatever they are (lemma E1 of
        // docs/82-item-invariants.md).
        fn unknown(t: &Type) -> bool {
            matches!(t, Type::Var(_)) || t.parts().any(unknown)
        }
        let head_open = matches!(
            self_ty,
            Type::Param(_, _) | Type::Proj(..) | Type::Opaque(..)
        );
        if head_open || unknown(self_ty) {
            return fallback();
        }
        let Ok(Some((i, args))) = self.traits.select_ahead(self_ty, tr, &[]) else {
            return fallback();
        };
        let Some((_, method)) = self.traits.impls[i]
            .methods
            .iter()
            .find(|(n, _)| *n == m.name)
        else {
            // The trait's default body, which says what the trait says.
            return fallback();
        };
        let mut all = args;
        all.extend(targs.iter().skip(1).cloned());
        (method.clone(), all)
    }

    /// A walk of the body of `f`, the function being checked, at its start.
    fn new_walk(&self, f: &FnDecl) -> Walk<'_> {
        let id = self.current.expect("in a function");
        Walk {
            cx: self,
            kinds: Vec::new(),
            facts: Default::default(),
            pat_consts: Vec::new(),
            laws: Vec::new(),
            quotients: HashMap::new(),
            choices: HashMap::new(),
            reachable: true,
            cur: HashMap::new(),
            objs: HashMap::new(),
            next_obj: 0,
            measured: HashMap::new(),
            parts: HashMap::new(),
            trees: HashMap::new(),
            tokens: HashMap::new(),
            unsaid: HashMap::new(),
            learned: HashMap::new(),
            decl: HashMap::new(),
            items: HashMap::new(),
            pred_types: None,
            instance: None,
            unfolding: Vec::new(),
            behind: Vec::new(),
            ref_inner: HashMap::new(),
            pointees: HashMap::new(),
            moves_of: HashMap::new(),
            for_loops: HashMap::new(),
            counting: None,
            guesses: Default::default(),
            lent_trees: HashMap::new(),
            coerced_args: Vec::new(),
            no_place_reads: false,
            closure_params: HashMap::new(),
            closure_decls: HashMap::new(),
            closures_refused: HashSet::new(),
            module: self.fns[id.0].module,
            invariants: HashMap::new(),
            alias: HashMap::new(),
            declared: Vec::new(),
            proved: HashSet::new(),
            own_conds: Vec::new(),
            never_panics: f.effects.as_ref().is_some_and(|set| {
                let panic =
                    |e: &Effect| matches!(&e.kind, EffectKind::Named(n) if n.name == "panic");
                !set.items.iter().any(panic)
            }),
            excused: HashMap::new(),
            covered: HashMap::new(),
            kept: Vec::new(),
            always: Vec::new(),
            params: f.params.iter().map(|p| p.name.id).collect(),
            entry: Vec::new(),
            ret: None,
            ensures: None,
            proving_fields: false,
            reproving: Vec::new(),
            closures: 0,
            in_entry: false,
            in_old: false,
            size: None,
            bounds: HashMap::new(),
            consts: HashMap::new(),
            failures: HashMap::new(),
            invalidated: Vec::new(),
            errors: Vec::new(),
            slots: HashMap::new(),
            pinned: Vec::new(),
            deferred: HashMap::new(),
            unset: HashSet::new(),
            returns: Vec::new(),
            call_summaries: HashMap::new(),
            callables: HashMap::new(),
            fn_objs: HashMap::new(),
            known: None,
            dead: HashSet::new(),
            contradictions: Default::default(),
            variants: HashMap::new(),
            going: Default::default(),
        }
    }

    /// Warns of each operator of the body just walked, its closures' too,
    /// whose check wasn't proved to pass, so that it may panic
    /// (`implicit_panics`, off unless asked for), with why the proof
    /// failed.
    fn implicit_panics(&mut self) {
        let sites = (self.effect_sites.iter())
            .filter(|s| s.node.is_some())
            .map(|s| (s.span, s.what.clone()));
        let closures = (self.withins.iter()).filter_map(|w| match (&w.why, w.node) {
            (super::effects::Why::Closure(what), Some(_)) => Some((w.span, what.clone())),
            _ => None,
        });
        let mut found: Vec<(Span, String)> = sites.chain(closures).collect();
        found.sort_by_key(|(span, _)| (span.start, span.end));
        found.dedup_by_key(|(span, _)| *span);
        for (span, what) in found {
            let notes = match self.proof_failures.get(&span) {
                Some(failure) => failure.notes(),
                None => Vec::new(),
            };
            self.warnings.push(crate::error::Warning {
                lint: crate::error::Lint::ImplicitPanics,
                span,
                message: format!("{what} may panic: it wasn't proved not to"),
                fixes: Vec::new(),
                notes,
            });
        }
    }
}

/// What a walk of a body found (`Checker::refine`).
struct Walked {
    failed: Vec<Error>,
    result: Result<(), Error>,
    known: Option<Known>,
    proved: HashSet<NodeId>,
    failures: HashMap<NodeId, ProofFailure>,
    cut: Cut,
    /// The guesses it assumed that it found don't hold, each with where
    /// (`guesses::Guesses::found`).
    refuted: Vec<(guesses::Key, Span)>,
    /// What guesses may prove what it couldn't of: the places of the
    /// proofs it left undone that a loop changes (`guesses::Guesses::about`).
    about: Vec<(Place, [bool; 2])>,
    /// The guesses it assumed, as the MIR says them (`guesses::Kept`):
    /// each proved wherever its loop goes round again, if none is in
    /// `refuted`.
    guessed: Vec<guesses::Kept>,
    /// Of a body's first walk, if it got to its end and left a proof
    /// undone that guesses may help: the one-way guesses that fall the
    /// first time round, and whether a walk with guesses would guess
    /// anything else (`guesses::Walk::ahead`).
    ahead: Option<guesses::Found>,
    /// The loops it couldn't prove end, and what it found of the calls of
    /// functions that say what they end by (`going.rs`). Only of the walk of
    /// a function's body under its own signature, which every call has.
    endless: Vec<Error>,
    descents: Vec<super::ends::Descent>,
}

/// The operators a walk proved can't panic, and why each other one
/// wasn't; and which effects can't happen at which sites (`Cut`).
type Found = (HashSet<NodeId>, HashMap<NodeId, ProofFailure>, Cut);

/// By site, the effects of its callee's that can't happen there, and the
/// function's own conditional ones it has only where they may (`Walk::excused`,
/// `Walk::covered`).
#[derive(Default)]
struct Cut {
    excused: HashMap<NodeId, Vec<Type>>,
    covered: HashMap<NodeId, Vec<Type>>,
}

/// Which of parameters `params` (of a function with result `ret` and
/// lifetime bounds `bounds`) are *call-scoped* `&mut`s: `&'a mut U` where
/// `'a` is in no other part of the signature, not in `U`, another
/// parameter, the result or a bound. Then nothing the function can name
/// outlives `'a`, nor is outlived by it, so no reference it makes from the
/// parameter can be kept anywhere when it returns: what's behind it then
/// is what the caller reads next (see docs/30-postconditions.md). Not if
/// the result has an `impl` type, which may hold every lifetime.
fn call_scoped(params: &[Type], ret: &Type, bounds: &[crate::types::Bound]) -> Vec<bool> {
    fn has_opaque(t: &Type) -> bool {
        matches!(t, Type::Opaque(..)) || t.parts().any(has_opaque)
    }
    let opaque = has_opaque(ret);
    let in_bounds = |r: &crate::types::Region| {
        bounds.iter().any(|b| match b {
            crate::types::Bound::Region(a, b) => a == r || b == r,
            crate::types::Bound::Param(_, a) | crate::types::Bound::Proj(_, a) => a == r,
        })
    };
    (0..params.len())
        .map(|i| {
            let Type::Ref(r @ crate::types::Region::Named(_), true, inner) = &params[i] else {
                return false;
            };
            let elsewhere = params
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, t)| t)
                .chain([ret, &**inner])
                .any(|t| t.regions().contains(&r));
            !opaque && !elsewhere && !in_bounds(r)
        })
        .collect()
}

/// Which of the parameters `params` that aren't call-scoped are
/// *lend-framed* `&mut`s, of a function of scheme `s` with result `ret`
/// (`own` as in `free::free_params`), and what its result can write (see
/// docs/59-lends.md, docs/109-what-a-lend-keeps.md). Parameter `i` is one
/// if it's `&'a mut U`, with `'a` in no other parameter, not in `U` nor in
/// a bound, the result has no `impl` type, and every way the result can
/// write is to values of types it names (`writes`): its parts that hold
/// `'a` are `&'a mut W` and `&'a mut [W]`, for a `W` with no reference in
/// it, or `&'a V` with no `Unsafe` in `V` but in its type parameters,
/// through enums, tuples, structs, boxes, arrays and slices; and each
/// type parameter in a `W`, and in a `V`, is free, but for bounds by
/// traits `consumer` says take values and give none back, as `Ord`
/// (`free::is_free_with`). Then what's written through the result, until
/// its borrow ends, is values of the `W`s in places of those types (lemma
/// L1′), which what reads no such place can't see (lemma L2′): so what the
/// function ensures of that at return is still true when the borrow ends,
/// which is when the caller next reads the place (lemma L3).
pub(super) fn lend_framed(
    adts: &crate::types::Adts,
    s: &crate::types::Scheme,
    own: Option<(&Type, &str)>,
    scoped: &[bool],
    consumer: &dyn Fn(&str) -> bool,
) -> Framed {
    let Type::Fn(sig) = &s.ty else {
        return Vec::new();
    };
    let (params, ret) = (&sig.params, &*sig.ret);
    fn has_opaque(t: &Type) -> bool {
        matches!(t, Type::Opaque(..)) || t.parts().any(has_opaque)
    }
    let in_bounds = |r: &crate::types::Region| {
        s.bounds.iter().any(|b| match b {
            crate::types::Bound::Region(a, b) => a == r || b == r,
            crate::types::Bound::Param(_, a) | crate::types::Bound::Proj(_, a) => a == r,
        })
    };
    let bound: Vec<String> = (s.params.as_slice().iter())
        .filter(|x| s.params.is_type(x) && !free::is_free_with(s, x, own, consumer))
        .cloned()
        .collect();
    (0..params.len())
        .map(|i| {
            if scoped.get(i).copied().unwrap_or(false) || has_opaque(ret) {
                return None;
            }
            let Type::Ref(r @ crate::types::Region::Named(_), true, inner) = &params[i] else {
                return None;
            };
            let elsewhere = (params.iter().enumerate())
                .any(|(j, t)| j != i && t.regions().contains(&r))
                || inner.regions().contains(&r);
            if elsewhere || in_bounds(r) {
                return None;
            }
            let mut types = Vec::new();
            if !writes(adts, ret, r, &mut types, &mut Vec::new()) {
                return None;
            }
            let mut names = Vec::new();
            for t in &types {
                params_in(t, &mut names);
            }
            if names.iter().any(|x| bound.contains(x)) {
                return None;
            }
            Some(Writes {
                types,
                bound: bound.clone(),
            })
        })
        .collect()
}

impl Checker {
    /// Why parameter `j` of the function whose signature is being checked
    /// isn't lend-framed, if it's that its result writes values of a type
    /// with a type parameter in it that a bound may make a reference to a
    /// value of out of any place (`lend_framed`): that type, the parameter,
    /// and the first such bound on it (or "a bound", if it's in another).
    fn bound_in_writes(&self, j: usize) -> Option<(Type, String, String)> {
        let s = self.scheme_of(&self.sig_owner.0)?;
        let Type::Fn(sig) = &s.ty else {
            return None;
        };
        let Some(Type::Ref(r @ crate::types::Region::Named(_), true, _)) = sig.params.get(j) else {
            return None;
        };
        let mut types = Vec::new();
        if !writes(&self.adts, &sig.ret, r, &mut types, &mut Vec::new()) {
            return None;
        }
        let consumer = |t: &str| targs::consumer(&self.traits, t, &mut Vec::new());
        for t in types {
            let mut names = Vec::new();
            params_in(&t, &mut names);
            for x in names {
                if free::is_free_with(s, &x, None, &consumer) {
                    continue;
                }
                let this = s.params.ty(&x);
                let bound = (s.preds.iter())
                    .find(|p| {
                        p.ty == this && !free::is_marker(&p.trait_name) && !consumer(&p.trait_name)
                    })
                    .map_or("a bound".to_string(), |p| p.trait_name.clone());
                return Some((t, x, bound));
            }
        }
        None
    }
}

/// Does what a value of type `t` can write through its references of
/// region `r` go only to values of types it names, which it adds to `w`:
/// each `W` of a `&'r mut W` or `&'r mut [W]` with no reference in it
/// (`owned`), and each type parameter in a `V` of a `&'r V`? (See
/// `lend_framed`.)
fn writes(
    adts: &crate::types::Adts,
    t: &Type,
    r: &crate::types::Region,
    w: &mut Vec<Type>,
    seen: &mut Vec<Type>,
) -> bool {
    if !t.regions().contains(&r) {
        return true;
    }
    let add = |w: &mut Vec<Type>, t: Type| {
        let t = t.erased();
        if !w.contains(&t) {
            w.push(t);
        }
    };
    match t {
        Type::Ref(q, true, inner) if q == r => {
            let x = match &**inner {
                Type::Slice(e) => &**e,
                x => x,
            };
            if !owned(adts, x, &mut Vec::new()) {
                return false;
            }
            add(w, x.clone());
            true
        }
        Type::Ref(q, false, inner) if q == r => {
            // Nothing's written through a `&` but what's in an `Unsafe`,
            // or might be, in a type parameter.
            if !frozen_but_params(adts, inner) {
                return false;
            }
            each_param(inner, &mut |p| add(w, p.clone()));
            writes(adts, inner, r, w, seen)
        }
        Type::Ref(_, _, inner) | Type::Box(inner) | Type::Array(inner, _) | Type::Slice(inner) => {
            writes(adts, inner, r, w, seen)
        }
        Type::Tuple(ts) => ts.iter().all(|t| writes(adts, t, r, w, seen)),
        Type::Adt(symbol, ..) if symbol == crate::check::UNSAFE => false,
        Type::Adt(symbol, _, args) if crate::intrinsic::is_intrinsic_type(symbol) => {
            (crate::intrinsic::held(symbol, args).iter()).all(|t| writes(adts, t, r, w, seen))
        }
        Type::Adt(..) => {
            if seen.contains(t) {
                return true;
            }
            seen.push(t.clone());
            all_fields(adts, t)
                .iter()
                .all(|f| writes(adts, f, r, w, seen))
        }
        // A function value can't hold a reference.
        Type::Fn(_) => true,
        _ => false,
    }
}

/// Is `t` a type whose values hold no reference, nor anything that may be
/// one (a projection, an opaque type), so that what's written in a place
/// of it is in that place: through fields, variants, elements, boxes and
/// an intrinsic type's type arguments? A type parameter's places are its
/// own, which `lend_framed` asks to be free.
fn owned(adts: &crate::types::Adts, t: &Type, seen: &mut Vec<Type>) -> bool {
    match t {
        Type::Int(_)
        | Type::Float(_)
        | Type::Bool
        | Type::Char
        | Type::Unit
        | Type::Never
        | Type::Param(..)
        | Type::Fn(_) => true,
        Type::Box(inner) | Type::Array(inner, _) => owned(adts, inner, seen),
        Type::Tuple(ts) => ts.iter().all(|u| owned(adts, u, seen)),
        Type::Adt(symbol, _, args) if crate::intrinsic::is_intrinsic_type(symbol) => {
            (crate::intrinsic::held(symbol, args).iter()).all(|a| owned(adts, a, seen))
        }
        Type::Adt(..) => {
            if seen.contains(t) {
                return true;
            }
            seen.push(t.clone());
            all_fields(adts, t).iter().all(|f| owned(adts, f, seen))
        }
        _ => false,
    }
}

/// Calls `f` with each type parameter in `t`.
fn each_param(t: &Type, f: &mut impl FnMut(&Type)) {
    if let Type::Param(..) = t {
        f(t);
    }
    for p in t.parts() {
        each_param(p, f);
    }
}

/// Is `t` frozen (`types::frozen`) but for its type parameters?
fn frozen_but_params(adts: &crate::types::Adts, t: &Type) -> bool {
    fn go(adts: &crate::types::Adts, t: &Type, seen: &mut Vec<Type>) -> bool {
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
            Type::Box(inner) | Type::Array(inner, _) | Type::Slice(inner) => go(adts, inner, seen),
            Type::Tuple(ts) => ts.iter().all(|t| go(adts, t, seen)),
            _ => true,
        }
    }
    go(adts, t, &mut Vec::new())
}

/// The type parameters in `t`, into `out`.
fn params_in(t: &Type, out: &mut Vec<String>) {
    if let Type::Param(x, _) = t {
        out.push(x.clone());
    }
    for p in t.parts() {
        params_in(p, out);
    }
}

/// The variants pattern `p` matches, if it only says which variant a
/// value is: `V`, `V(_, _)`, `V(..)`, `_` (every variant: `[]` with
/// `true`), or several of those with `|`. The `bool` says it matches every
/// variant. A `..` is the `_`s it stands for (lemma P1 of
/// docs/100-patterns.md).
fn variant_test(p: &Pattern) -> Option<(Vec<String>, bool)> {
    match &p.kind {
        PatternKind::Wild => Some((Vec::new(), true)),
        PatternKind::Variant(_, _, v, subs)
            if subs
                .iter()
                .all(|s| matches!(s.kind, PatternKind::Wild | PatternKind::Rest(_))) =>
        {
            Some((vec![v.name.clone()], false))
        }
        PatternKind::Or(alts) => {
            let mut names = Vec::new();
            let mut all = false;
            for a in alts {
                let (n, every) = variant_test(a)?;
                names.extend(n);
                all |= every;
            }
            Some((names, all))
        }
        _ => None,
    }
}

/// How far what's in a predicate written out of an alias must be seen: as
/// far as the alias is (R5 of docs/25-type-aliases.md).
fn alias_reach(o: &super::written::Origin) -> Option<(String, Level)> {
    let what = |how: &str| format!("`{}` is {how}, but its refinement names", o.alias);
    match o.vis {
        Vis::Private => None,
        Vis::Pub(_) => Some((what("public"), Level::Package)),
        Vis::Export(_) => Some((what("exported"), Level::Export)),
    }
}

/// `e`, an error in the refinement of parameter `i` of `f`, saying, if it's
/// that a name isn't found which a parameter after it has, that it's one:
/// nothing else is named so, or it would have been found.
fn later_param(mut e: Error, f: &FnDecl, i: usize) -> Error {
    let p = &f.params[i].name.name;
    for q in &f.params[i + 1..] {
        let q = &q.name.name;
        if e.message == format!("cannot find value `{q}` in this refinement") {
            e.message = format!(
                "a parameter's refinement can only name the parameters before it, and `{q}` \
                 comes after `{p}`: put `{q}` first, or say this in `{q}`'s type"
            );
        }
    }
    e
}

/// What `name` names in a predicate, if it's one of the const parameters
/// `consts`: a `usize`, the same all through the function or value.
fn const_named(consts: &[Ident], name: &str) -> Option<Named> {
    let p = consts.iter().rev().find(|p| p.name == name)?;
    let ty = Type::Int(crate::types::IntTy::Usize);
    Some(Named::Value(ty, PredName::Const(name.to_string()), p.span))
}

/// Calls `f` with `e` and everything in it.
fn each_expr(e: &Expr, f: &mut impl FnMut(&Expr)) {
    f(e);
    e.each_child(&mut |c| each_expr(c, f));
}

/// The value of `e`, if it's a constant, of literals: what a predicate
/// can divide by.
fn constant(e: &Expr) -> Option<i128> {
    match &e.kind {
        ExprKind::Int(n, _) => Some(i128::from(*n)),
        ExprKind::Unary(UnOp::Neg, x) => constant(x)?.checked_neg(),
        ExprKind::Binary(op, l, r) => {
            let (a, b) = (constant(l)?, constant(r)?);
            match op {
                BinOp::Add => a.checked_add(b),
                BinOp::Sub => a.checked_sub(b),
                BinOp::Mul => a.checked_mul(b),
                BinOp::Div => a.checked_div(b),
                BinOp::Rem => a.checked_rem(b),
                _ => None,
            }
        }
        _ => None,
    }
}

/// How many unknowns `e`, an integer term, multiplies together: 0 for a
/// constant, 1 for a sum of names, 2 for a product of two. The logic has
/// products of two (`logic::times`).
fn degree(e: &Expr) -> usize {
    match &e.kind {
        ExprKind::Int(..) => 0,
        ExprKind::Unary(UnOp::Neg, x) => degree(x),
        ExprKind::Binary(BinOp::Add | BinOp::Sub, l, r) => degree(l).max(degree(r)),
        ExprKind::Binary(BinOp::Mul, l, r) => degree(l) + degree(r),
        // A quotient by a constant is an unknown of its own, unless what's
        // divided is a constant.
        ExprKind::Binary(BinOp::Div | BinOp::Rem, l, _) => degree(l).min(1),
        _ => 1,
    }
}

/// What an expression is, to the logic: an `i64`, as a linear sum, a
/// `bool`, as a formula, a struct, as its fields' values, a reference or a
/// box, as what it points to, or anything else, of which nothing is known.
/// But for those, each value is an *object*, which says which value it
/// is, so what a measure gives of it (`Walk::measured`).
/// What the logic knows a const's value is, from its initializer: when
/// the value it worked out for the body is a constant, as it is of a
/// literal, or arithmetic on those and on other consts it knows (lemma C5
/// of docs/36-consts.md). Of a call, it's what the function's type says,
/// so nothing, without a refinement. The interpreter, which works out the
/// value while compiling, checks it's this (`crate::consts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Known {
    Int(i128),
    Bool(bool),
}

#[derive(Debug, Clone, PartialEq)]
enum Val {
    Int(Lin),
    Bool(Formula),
    Struct(Obj, Vec<Val>),
    /// An array, known by its length, which its type says: what its
    /// values are isn't followed, but what's said of them is, of its object
    /// (`Walk::trees`).
    Array(Obj, Lin),
    Ref(Obj, Pointee),
    Obj(Obj),
    Other,
}

/// Which value a value that isn't an integer or a `bool` is, by number.
/// Each stands for one value, which never changes: a place that may have
/// changed is another object.
type Obj = u32;

/// What a reference or a box points to: a place, which is read when it's
/// needed, a value, or what isn't known.
#[derive(Debug, Clone, PartialEq)]
enum Pointee {
    Place(Place),
    Val(Box<Val>),
    Unknown,
}

/// What's known of a value of an enum (`Walk::parts`): which of its
/// variants it is, by number, and the values of every variant's fields, of
/// which only those of the variant it is mean anything. Each is a function
/// of the value, as a measure is, so an object's are the same however it's
/// got at (lemma E1 of docs/53-refined-type-arguments.md).
#[derive(Debug, Clone)]
struct Parts {
    /// The enum's symbol.
    symbol: String,
    tag: Lin,
    fields: Vec<Vec<Val>>,
}

/// Where a value is, a *place*: a local variable, and the fields and `*`s
/// from it to there. `self.start`, in a method taking `&mut self`, is the
/// field `start` of `*self`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Place {
    root: NodeId,
    path: Vec<Proj>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Proj {
    /// A struct's field, by index.
    Field(usize),
    /// What a reference or a box points to.
    Deref,
}

impl Place {
    fn local(id: NodeId) -> Place {
        Place {
            root: id,
            path: Vec::new(),
        }
    }

    fn then(&self, p: Proj) -> Place {
        let mut q = self.clone();
        q.path.push(p);
        q
    }

    /// Is it `outer`, or inside it?
    fn within(&self, outer: &Place) -> bool {
        self.root == outer.root && self.path.starts_with(&outer.path)
    }

    /// Is it behind a reference or a box that's `outer` or inside it, so
    /// that it's another place once `outer` has a new value: `*b` of `b`,
    /// `*w.r` of `w`, but not `(*b).r` of `*b`?
    fn behind(&self, outer: &Place) -> bool {
        self.within(outer) && self.path[outer.path.len()..].contains(&Proj::Deref)
    }

    /// The field it is of the place it's in, if it's one.
    fn field_of(&self) -> Option<(Place, usize)> {
        match self.path.last()? {
            Proj::Field(i) => {
                let outer = Place {
                    root: self.root,
                    path: self.path[..self.path.len() - 1].to_vec(),
                };
                Some((outer, *i))
            }
            Proj::Deref => None,
        }
    }
}

/// The state to run each branch from.
struct Snap {
    facts: usize,
    cur: HashMap<Place, Var>,
    objs: HashMap<Place, Obj>,
    reachable: bool,
    declared: usize,
    invalidated: Vec<Invalidation>,
}

/// How a path to where paths meet ended: what it learned, what each place
/// stood for at its end, and whether it gets there.
struct Outcome {
    facts: Vec<Formula>,
    cur: HashMap<Place, Var>,
    objs: HashMap<Place, Obj>,
    reachable: bool,
    invalidated: Vec<Invalidation>,
}

/// The fields of each variant of an enum type, and whether each can hold
/// a value (`Walk::variants_of`).
struct Variants {
    fields: Vec<Vec<Type>>,
    inhabited: Vec<bool>,
}

/// The pass over one body (see `Checker::refine`).
struct Walk<'c> {
    cx: &'c Checker,
    /// While a part of a refinement an impl's method has of its trait's is
    /// worked out: what the types written in it are in the impl's
    /// (`Part::scope`).
    pred_types: Option<std::sync::Arc<Subst>>,
    /// Of a walk keeping a law at one type of a generic impl
    /// (`Checker::keep_law_at`): what the impl's type parameters are
    /// there, which the types of the function's parameters are read at, as
    /// its body's locals are, so a parameter's place has the type its value
    /// has (read at the generic type, the walk would know less of it, never
    /// more). Its one call learns no law, as it's one of them it proves.
    instance: Option<Subst>,
    /// The measures whose bodies are being unfolded (`measure_with`), and
    /// the values they're of: one that would be again, of the same value,
    /// isn't, as it would never end, which `Checker::measure_loops`
    /// refuses once every measure's body is known; nor is one deeper than
    /// `UNFOLD_DEPTH`, as a measure of a field of a type that holds itself
    /// may go on as long as the value does, which the walk doesn't know.
    unfolding: Vec<(String, Option<Obj>)>,
    /// The types of what references point to that `set` is putting in
    /// their places, outermost first: a value of one of them isn't put in
    /// its place again, further in, which in a type that holds a reference
    /// to itself would never end (lemma R3 of
    /// docs/116-reference-results.md). It's read when it's read, as a place
    /// nothing's known of.
    behind: Vec<Type>,
    /// What each shared reference or box `unknown` made points to, its type:
    /// one value, made the first time it's read (`pointee_of`). Made then,
    /// not with the reference, as a type that holds itself through a box,
    /// as an `Expr` does, would be made whole, each of its variants' boxes
    /// to the end of the type.
    ref_inner: HashMap<Obj, Type>,
    /// What each of those points to, once it's been read: the same value
    /// however and wherever it's read next (lemma R1), as a measure of an
    /// object is (`measured`). And a token (`tokens`) that's known where
    /// what its type says of it is: elsewhere, that's said again.
    pointees: HashMap<Obj, (Val, Var)>,
    /// The proofs that failed, which checking goes on past (`failed`).
    errors: Vec<Error>,
    /// What each variable of the logic stands for, by number.
    kinds: Vec<Kind>,
    /// What's known here, on this path.
    facts: facts::Facts,
    /// Which groups of facts `logic::contradictory` refuted and which it
    /// didn't, asked by `proves` once a goal's own facts fail. Not the
    /// path's own, and needn't be: each answer is of the facts it was asked
    /// of, by what they say, wherever they came from, and it's what asking
    /// again would say (`logic::Contradictions`). So what one path learns
    /// it learns of facts, not of the path, and another path with the same
    /// facts would learn the same.
    contradictions: std::cell::RefCell<logic::Contradictions>,
    /// Each enum type's variants, as `variants_of` worked them out. Not the
    /// path's own: what's in it is of the type alone.
    variants: HashMap<Type, std::rc::Rc<Variants>>,
    /// While a `match`'s patterns are worked out, what each const pattern
    /// in them compares with, by the local it's in (`Pat::Eq`): read at
    /// the `match`, on its path, and gone after it, so nothing of it is
    /// kept anywhere else.
    pat_consts: Vec<(crate::mir::Local, Val)>,
    /// Whether this point can be reached at all.
    reachable: bool,
    /// Which variable of the logic each `i64` or `bool` place stands for
    /// here. One that isn't in it is a value nothing's known of yet, but
    /// its refinements.
    cur: HashMap<Place, Var>,
    /// Which object the value at each place that isn't an integer or a
    /// `bool` is here, as `cur` does for those.
    objs: HashMap<Place, Obj>,
    /// How many objects there are.
    next_obj: Obj,
    /// What each measure gives of each object, once it's been asked: by
    /// the object and the measure's symbol. An object is one value, so a
    /// measure of it is one value too.
    measured: HashMap<(Obj, String), Val>,
    /// What's known of each object that's an enum's value: its variant
    /// and fields (see `Parts`).
    parts: HashMap<Obj, Parts>,
    /// What's said of the values at positions of each object: refinements
    /// of type arguments (`targs`). Not the path's own, as facts are: what's
    /// said here of an object made before is said under a fact of the path
    /// (`tokens`), so it's known only where that is (lemma K1 of
    /// docs/61-proof-search.md).
    trees: HashMap<Obj, targs::Tree>,
    /// Each fact `tok == 1` that what's learned of an object's values is
    /// said under (`Walk::assume_tree`), by its `tok`: where in `facts` it
    /// was said, so whether it's known here is cheap to ask.
    tokens: HashMap<Var, usize>,
    /// Each token's case for where it doesn't hold, `!(tok == 1)`, as said in
    /// a tree: so a reader where it's known can leave the case out
    /// (`Walk::here`).
    unsaid: HashMap<Formula, Var>,
    /// What was learned of each object's values at each position, without
    /// its condition, and the `tok` it's said under: so what's known here
    /// already isn't said again.
    learned: HashMap<(Obj, targs::Pos), Vec<(targs::Disj, Var)>>,
    /// What's declared of each local's value's positions, which each
    /// write must keep (`Walk::place_decl`).
    decl: HashMap<NodeId, targs::Tree>,
    /// What every value each iterator object gives has, its items
    /// (`items`): a tree of its `Item` type.
    items: HashMap<Obj, std::rc::Rc<targs::Tree>>,
    /// Which way each measure of each iterator type its protocol keeps may
    /// move (`Walk::moves`).
    moves_of: HashMap<Type, items::Moves>,
    /// The iterator of each `for` walked, by the loop's span (its `for`):
    /// its variable's name, and whether it's a `BoundedIterator`. Only
    /// messages read it (`Walk::counted`), and what a failed proof says of
    /// whether guesses may help (`guesses::Guesses::wanted`).
    for_loops: HashMap<Span, (String, bool)>,
    /// Whether the operator being proved adds one, or takes one away (`Some(false)`): a count,
    /// which a message about a `for` it's in can say more of
    /// (`Walk::counted`).
    counting: Option<bool>,
    /// The invariants guessed for `for`s' loops (`guesses.rs`): which are
    /// assumed, and which were found not to hold, this walk and before.
    /// Not the path's own: each is of a loop, and holds on every path or
    /// is refuted (and the walk not kept).
    guesses: guesses::Guesses,
    /// What the call that last lent each place `&mut` left at its
    /// positions, for when it's read next (`Walk::place_read`).
    lent_trees: HashMap<Place, targs::Tree>,
    /// What each closure literal can count on of each of its parameters, by
    /// the closure's node, as the call it's given to says
    /// (`targs::closure_trees`).
    closure_params: HashMap<NodeId, Vec<targs::Tree>>,
    /// What each closure literal walked here was walked with of its
    /// parameters, by the closure's type's symbol: what it can count on of
    /// them, and what it keeps of what's written through them. A call that
    /// gives one, for a type parameter the callee calls with a `&mut` to
    /// something refined, needs it to be exactly that (lemma W7 of
    /// docs/63-what-is-declared.md).
    closure_decls: HashMap<String, Vec<targs::Tree>>,
    /// The closures a call was refused for so (`targs::closures_given`):
    /// once is enough to say so.
    closures_refused: HashSet<String>,
    /// While working out what's known where branches meet: what a
    /// reference points to isn't read (`Walk::join_values`).
    no_place_reads: bool,
    /// For each argument of the call being checked, how many more
    /// references or boxes a coercion looked through, and its own type
    /// (`Walk::call_trees`).
    coerced_args: Vec<Option<(usize, Type)>>,
    /// The module of the function walked, where its measures are their
    /// bodies.
    module: usize,
    /// The refinement of each refined local, with its name.
    invariants: HashMap<NodeId, (Refinement, String)>,
    /// The refined locals declared with no value, `let x;`: until they're
    /// given one, nothing has their refinement, so where paths meet
    /// (`join_with`) it isn't said of them.
    unset: HashSet<NodeId>,
    /// What each local bound to a `&` of a place points to: `*r` is that
    /// place, which can't change while `r` can be used.
    alias: HashMap<NodeId, Place>,
    /// The locals in scope, in the order they were bound.
    declared: Vec<NodeId>,
    /// The operators proved not to panic, by node.
    proved: HashSet<NodeId>,
    /// The effects the function says it has only when a condition holds,
    /// each with its condition, of what it was given (lemma C6 of
    /// docs/90-conditional-effects.md).
    own_conds: Vec<(Type, Formula)>,
    /// Does the function say its effects, and `panic` in none of them? Then
    /// an operator that isn't proved safe is an error, and worth more of an
    /// explanation (`operator_proof`).
    never_panics: bool,
    /// By site (`effects::Site::at`), the effects of its callee's that
    /// can't happen there, as their conditions are ruled out (lemma C3).
    excused: HashMap<NodeId, Vec<Type>>,
    /// By site, or operator, the function's own conditional effects that
    /// it has only where their conditions hold (lemma C2).
    covered: HashMap<NodeId, Vec<Type>>,
    /// The effects the function has always, if it says them: a site's
    /// callee's condition needn't be ruled out for one of those, outside a
    /// closure, as the site may have it anyway.
    always: Vec<Type>,
    /// What a visit of a site couldn't take out, as `excused` (`false`) or
    /// `covered` (`true`): what's taken out must be on every path that
    /// reaches it.
    kept: Vec<(NodeId, Type, bool)>,
    /// The ids of the function's parameters.
    params: Vec<NodeId>,
    /// Their values at the call (see `Walk::settled`).
    entry: Vec<Val>,
    /// The refinement of the function's result, with its name.
    ret: Option<(Refinement, String)>,
    /// What the function ensures, with its name.
    ensures: Option<(Vec<Refinement>, String)>,
    /// Reading a struct's fields doesn't assume its refinements: they're
    /// being proved.
    proving_fields: bool,
    /// Places lent straight to a call-scoped `&mut` whose own refinement
    /// (a refined local's, or what a refined reference points to) is
    /// proved again after the call (`Walk::post`): until it is, a value
    /// read there doesn't have it.
    reproving: Vec<Place>,
    /// How many closures deep this is.
    closures: usize,
    /// In `old(..)` of a loop's invariant: a parameter's name is what it
    /// was at the call (`entry`).
    in_entry: bool,
    /// In an `old(..)`, of any predicate: what it reads below what's kept
    /// of what the function was given isn't known (`pointee_then`).
    in_old: bool,
    /// The variable for the greatest `isize`, once there's one: how big
    /// it is depends on the machine. The greatest `usize` is twice it, plus
    /// one, and the least `isize` minus it, minus one.
    size: Option<Var>,
    /// The least and greatest values of each type parameter `T: Int`, once
    /// there are some: it can be any integer type, so they're variables,
    /// or, of a `T: Signed`, the least is -1 minus the greatest, and of a
    /// `T: Unsigned`, 0.
    bounds: HashMap<String, (Lin, Lin)>,
    /// The value of each const parameter of the function, once there's one:
    /// a `usize` the caller picks, the same all through.
    consts: HashMap<String, Val>,
    /// What's true everywhere in the function, of the variables of
    /// `size`, `bounds`, `quotients` and `choices`, which no path forgets,
    /// as those are made once, on whichever path first needs them; and that a
    /// character's value is a scalar value. Only what holds in every state
    /// may be one: what defines a new variable (lemma Q2 of
    /// docs/72-division.md), or what holds of a value whatever the path.
    laws: Vec<Formula>,
    /// The variable for the quotient of each sum by each constant greater
    /// than 1, whose law (`truncated`) is in `laws` (`Walk::divide`).
    quotients: HashMap<(Lin, i128), Var>,
    /// The variable for each integer `if c { a } else { b }` of a measure's
    /// body, by its condition and its two values, whose definition is in
    /// `laws` (`Walk::choose`).
    choices: HashMap<(Formula, Lin, Lin), Var>,
    /// Explanations saved at the point each operator's proof failed.
    failures: HashMap<NodeId, ProofFailure>,
    /// Source events that changed a place's value along this path.
    invalidated: Vec<Invalidation>,
    /// On MIR, the value of each local that's no variable's, a
    /// temporary's or the result's, here (`mir::Slot`).
    slots: HashMap<crate::mir::Local, mir::Slot>,
    /// On MIR, the scrutinees whose values the patterns being bound take
    /// apart, as they were matched (`Walk::locate`). Needed where the
    /// scrutinee is at no place the walk can name, as `parent[v]` (behind
    /// the reference `index` gives) in `let Some(p) = parent[v] else ..`:
    /// read again, it would say nothing of what's declared there
    /// (`refine_let_else_index.t`; docs/70-bounds-in-impls.md).
    pinned: Vec<(crate::mir::Place, Val)>,
    /// On MIR, the closures made into locals for a call to give to a
    /// function, walked at the call (`Walk::mir_call`): by local, the
    /// lambda's node, the closure's type, and what it captured, as it was
    /// when it was made (lemma S3 of docs/69-loans.md).
    deferred: HashMap<crate::mir::Local, (NodeId, Type, Vec<Val>)>,
    /// For each closure being walked, innermost last: each place its body
    /// returned, with what was known there (`summary::Ret`).
    returns: Vec<Vec<summary::Ret>>,
    /// For each argument of the call being checked that's a closure given
    /// straight to it, what every run of it gives (`summary::Summary`), by
    /// the argument's index.
    call_summaries: HashMap<usize, std::rc::Rc<summary::Summary>>,
    /// What calling each value of a closure's or a function's type gives,
    /// by its object (docs/78-callable-values.md): what's said of a
    /// value, which never changes.
    callables: HashMap<Obj, summary::Callable>,
    /// The object that's each function's value, at its type arguments: one
    /// value, wherever it's used.
    fn_objs: HashMap<(String, Vec<Type>), Obj>,
    /// On MIR, the value of the const being walked, if its body is known
    /// to give a constant.
    known: Option<Known>,
    /// The variables gone out of scope on this path: what's known of them
    /// is forgotten where paths meet.
    dead: HashSet<NodeId>,
    /// What's kept to see that the function ends, if it says so, and each
    /// loop that says it does (`going.rs`).
    going: going::Going,
}

/// A call, as `Walk::call_at` needs it: its result's type, the function
/// it calls, if it's one (resolved: `Walk::callee_at`), and of each of its
/// arguments (a method's receiver first), where it is, its type, its
/// text, and the references a coercion looked through.
struct CallAt {
    ty: Type,
    resolved: Option<(String, Vec<Type>)>,
    spans: Vec<Span>,
    tys: Vec<Type>,
    texts: Vec<String>,
    coerced: Vec<Option<(usize, Type)>>,
    span: Span,
    /// Its node, if it's a site of effects (`effects::Site::at`).
    at: Option<NodeId>,
}

/// A call's postconditions, to learn once what it's lent is forgotten.
struct Post {
    /// The callee's name, for messages.
    name: String,
    sig: Option<RefinedSig>,
    /// The arguments' values at the call, what's behind references
    /// included.
    old: Vec<Val>,
    /// The place each argument lends to a call-scoped `&mut` parameter.
    scoped: Vec<Option<Place>>,
    targs: Vec<(String, Type)>,
    result: Val,
    /// The result's type.
    ret: Type,
    /// What it leaves at the positions of each place it's lent `&mut`.
    lent: Vec<(Place, targs::Tree)>,
}

/// How many references deep what a function's parameters point to is kept
/// as it is at the call.
const ENTRY_DEPTH: usize = 4;

/// How a predicate's names other than its binder get their values: those
/// of the function being walked, a call's arguments, or the fields of a
/// struct.
#[derive(Clone, Copy)]
enum Env<'a> {
    Here,
    /// At a call, with the arguments' values, and what the callee's type
    /// parameters are there, for its const parameters. One that isn't
    /// among them is the function's own.
    Call(&'a [Val], &'a [(String, Type)]),
    /// Of a struct's value, with its fields' values, and its type
    /// parameters' arguments.
    Fields(&'a [Val], &'a [(String, Type)]),
    /// A postcondition's: the arguments' values at the call, for `old(..)`,
    /// and at return, or `None` for the function being walked, whose
    /// parameters are read where it returns; and the type arguments.
    Post(&'a [Val], Option<&'a [Val]>, &'a [(String, Type)]),
    /// A refinement of a type argument's, with the value of each name in
    /// it by node, as it was where it was said (`targs::Closed`).
    Closed(&'a targs::Closed),
}

impl Walk<'_> {
    fn fresh(&mut self, kind: Kind) -> Var {
        self.kinds.push(kind);
        (self.kinds.len() - 1) as Var
    }

    /// `a / k` or `a % k` (`op`) in the logic, for a constant `k` other
    /// than 0, which is linear (docs/72-division.md): the quotient by
    /// `|k|` is a variable, one for each sum `a` and `|k|`, which a law
    /// (`truncated`) makes the integers' quotient, rounding towards zero, as
    /// `/` does: a function of `a`, so it's the same wherever it's said,
    /// in a body or a predicate, on any path. `a / k` is it, or its
    /// negation if `k < 0`, and `a % k` is `a` minus `|k|` times it, as `a
    /// == (a / k) * k + a % k`. `None` if a number gets too big.
    fn divide(&mut self, op: BinOp, a: &Lin, k: i128) -> Option<Lin> {
        let m = k.checked_abs().filter(|&m| m != 0)?;
        let q = if let Some(n) = a.as_constant() {
            Lin::constant(n.checked_div(m)?)
        } else if m == 1 {
            a.clone()
        } else if let Some(&q) = self.quotients.get(&(a.clone(), m)) {
            Lin::var(q)
        } else {
            let v = self.fresh(Kind::Integer);
            let sign = logic::range_of(a, &self.kinds).map(|(lo, hi)| (lo >= 0, hi <= 0));
            let law = truncated(a, m, &Lin::var(v), sign)?;
            self.laws.push(law);
            self.quotients.insert((a.clone(), m), v);
            Lin::var(v)
        };
        match op {
            BinOp::Div if k > 0 => Some(q),
            BinOp::Div => q.scale(-1),
            _ => a.sub(&q.scale(m)?),
        }
    }

    /// The integer that's `a` where `c` holds and `b` where it doesn't: a
    /// variable, one for each `c`, `a` and `b`, which a law defines. It's a
    /// function of them, as a quotient is (`divide`), so it's the same
    /// wherever it's said, on any path, and what defines it holds in every
    /// state (lemma Q2 of docs/72-division.md). Made anew each time, each
    /// would add a disjunction for a proof to split, so a measure with an
    /// `if` worked out at each turn of two nested loops, or of a zip of two
    /// ranges, made the proofs past them take minutes (step 124).
    ///
    /// The law is one disjunction of two cases, `c && r == a` or `!c && r
    /// == b`, not two implications, `!c || r == a` and `c || r == b`, which
    /// say the same but split into three cases that can hold, the third
    /// `r == a && r == b`. A proof that fails looks at every case until one
    /// can hold, and with a range's `most()` in each of two nested loops,
    /// the inner one enumerated, each failed proof of a sum there looked at
    /// 488 where it looks at 66, and the function took 23 seconds to check
    /// where it takes 2.6 (retrospective 28). `None` if a number gets too
    /// big.
    pub(super) fn choose(&mut self, c: Formula, a: Lin, b: Lin) -> Option<Var> {
        let key = (c, a, b);
        if let Some(&r) = self.choices.get(&key) {
            return Some(r);
        }
        let (c, a, b) = key.clone();
        let v = self.fresh(Kind::Int(
            Lin::constant(i128::from(i64::MIN)),
            Lin::constant(i128::from(u64::MAX)),
        ));
        let r = Lin::var(v);
        let then = Formula::and([c.clone(), Formula::eq(&r, &a)?]);
        let otherwise = Formula::and([c.not(), Formula::eq(&r, &b)?]);
        self.laws.push(Formula::or([then, otherwise]));
        self.choices.insert(key, v);
        Some(v)
    }

    /// `a op b`, in a predicate or a measure's body, if it's in the logic
    /// (`binary`), where `/` and `%` are by a constant (`divide`).
    fn logic_op(&mut self, op: BinOp, a: Val, b: Val) -> Result<Val, Failure> {
        match (op, a, b) {
            (BinOp::Div | BinOp::Rem, Val::Int(a), Val::Int(b)) => {
                let k = b.as_constant().ok_or(Failure::Unsupported)?;
                let v = self.divide(op, &a, k).ok_or(Failure::ArithmeticLimit)?;
                Ok(Val::Int(v))
            }
            (op, a, b) => binary(op, a, b, &mut self.kinds),
        }
    }

    /// Variable `v` of the logic, as a value.
    fn var(&self, v: Var) -> Val {
        match self.kinds[v as usize] {
            Kind::Int(..) | Kind::Bound(..) | Kind::Product(..) | Kind::Integer => {
                Val::Int(Lin::var(v))
            }
            Kind::Bool => Val::Bool(Formula::holds(v)),
        }
    }

    /// The least and greatest values of `t`, if it's an integer type, or a
    /// type parameter that's `Int`, which can be any of them. What's known
    /// of one whose size isn't, as the logic says, is only what holds of
    /// all it can be: of `isize` and `usize`, what holds of 32 and 64 bits,
    /// and of a type parameter, what holds of every integer type, that its
    /// least is at most 0 and its greatest at least 127.
    fn range(&mut self, t: &Type) -> Option<(Lin, Lin)> {
        let size = |w: &mut Self| match w.size {
            Some(v) => Lin::var(v),
            None => {
                let (_, lo) = IntTy::I32.range_64();
                let (_, hi) = IntTy::I64.range_64();
                let v = w.fresh(Kind::Bound(lo, hi));
                w.size = Some(v);
                Lin::var(v)
            }
        };
        match t {
            Type::Int(IntTy::Isize) => {
                let max = size(self);
                Some((max.scale(-1)?.plus(-1)?, max))
            }
            Type::Int(IntTy::Usize) => Some((Lin::constant(0), size(self).scale(2)?.plus(1)?)),
            Type::Int(t) => {
                let (lo, hi) = t.range()?;
                Some((Lin::constant(lo), Lin::constant(hi)))
            }
            // But for the surrogates, in between: see `scalar`.
            Type::Char => Some((Lin::constant(0), Lin::constant(0x10FFFF))),
            Type::Param(p, _) if self.is_int(t) => {
                if let Some(b) = self.bounds.get(p) {
                    return Some(b.clone());
                }
                let (min, _) = IntTy::I64.range_64();
                let (_, max) = IntTy::U64.range_64();
                let (every_lo, every_hi) = super::ints::param_range(self.cx, t);
                let b = if self.implements(t, UNSIGNED) {
                    let hi = self.fresh(Kind::Bound(every_hi, max));
                    (Lin::constant(0), Lin::var(hi))
                } else if self.implements(t, SIGNED) {
                    let (_, i64_max) = IntTy::I64.range_64();
                    let hi = Lin::var(self.fresh(Kind::Bound(every_hi, i64_max)));
                    (hi.scale(-1)?.plus(-1)?, hi)
                } else {
                    let (lo, hi) = (
                        Lin::var(self.fresh(Kind::Bound(min, every_lo))),
                        Lin::var(self.fresh(Kind::Bound(every_hi, max))),
                    );
                    // Two's complement: the greatest is at least -1 minus
                    // the least, as it's equal in a signed type, and the
                    // least is 0 in an unsigned one.
                    let law = Formula::le(&Lin::constant(-1), &hi.add(&lo)?)?;
                    self.laws.push(law);
                    (lo, hi)
                };
                self.bounds.insert(p.clone(), b.clone());
                Some(b)
            }
            _ => None,
        }
    }

    /// That `v`, a character's value, is a Unicode scalar value: in its
    /// range, and not a surrogate. Its range is a variable's kind, but the
    /// gap in it isn't, as a kind is an interval: it's said where a
    /// character's value turns into an integer, by `as`, the only place
    /// it's seen as a number.
    fn scalar(v: &Lin) -> Option<Formula> {
        Some(Formula::and([
            Formula::le(&Lin::constant(0), v)?,
            Formula::le(v, &Lin::constant(0x10FFFF))?,
            Formula::or([
                Formula::le(v, &Lin::constant(0xD7FF))?,
                Formula::le(&Lin::constant(0xE000), v)?,
            ]),
        ]))
    }

    /// Is `t` an integer type, a type parameter that's `Int`, or `char`:
    /// is its value a number, in the logic?
    fn is_scalar(&self, t: &Type) -> bool {
        matches!(t, Type::Char) || self.is_int(t)
    }

    /// Is `t` an integer type, or a type parameter that's `Int`?
    fn is_int(&self, t: &Type) -> bool {
        match t {
            Type::Int(_) => true,
            Type::Param(_, _) => self.implements(t, INT),
            _ => false,
        }
    }

    /// Does `t` implement built-in trait `name`, where the function is?
    pub(super) fn implements(&self, t: &Type, name: &str) -> bool {
        let cx = self.cx;
        (cx.traits
            .implements(t, name, &cx.adts.proj.env, &cx.adts.proj.local))
        .is_ok()
    }

    /// The kind of variable for a value of type `t`, if it's an integer or
    /// a `bool`.
    fn kind(&mut self, t: &Type) -> Option<Kind> {
        match t {
            Type::Bool => Some(Kind::Bool),
            t => self.range(t).map(|(lo, hi)| Kind::Int(lo, hi)),
        }
    }

    /// A value of type `t` of which nothing is known: but if it's a
    /// struct, its fields have its refinements.
    fn unknown(&mut self, t: &Type) -> Val {
        match t {
            Type::Int(_) | Type::Param(_, _) | Type::Char if self.is_scalar(t) => {
                match self.kind(t) {
                    Some(k) => Val::Int(Lin::var(self.fresh(k))),
                    None => Val::Other,
                }
            }
            Type::Bool => Val::Bool(Formula::holds(self.fresh(Kind::Bool))),
            // A tuple is a struct, its fields `0`, `1`, .. (lemma T5 of
            // docs/58-tuples.md).
            Type::Adt(..) | Type::Tuple(_) => match struct_fields(&self.cx.adts, t) {
                Some(fields) => {
                    let vals: Vec<Val> = fields
                        .iter()
                        .map(|(_, ft)| {
                            let ft = self.cx.solved(ft);
                            self.unknown(&ft)
                        })
                        .collect();
                    self.assume_fields(t, &vals);
                    Val::Struct(self.new_obj(), vals)
                }
                None => {
                    let o = self.new_obj();
                    self.enum_parts(o, t, None);
                    Val::Obj(o)
                }
            },
            // What its type says of an array, its length, holds behind any
            // reference to it: nothing can change it.
            Type::Array(_, n) => match self.length(n) {
                Val::Int(l) => Val::Array(self.new_obj(), l),
                _ => Val::Obj(self.new_obj()),
            },
            Type::Ref(_, _, inner) | Type::Box(inner) if matches!(**inner, Type::Array(..)) => {
                let a = self.unknown(inner);
                Val::Ref(self.new_obj(), Pointee::Val(Box::new(a)))
            }
            // What a shared reference or a box points to: one value, as long
            // as the reference is, which is made when it's read (lemma R1 of
            // docs/116-reference-results.md). So what's said of it, by a
            // call's refinement of its result, is of that value wherever it's
            // read.
            Type::Ref(_, false, inner) | Type::Box(inner) if !inner.is_unsized() => {
                let o = self.new_obj();
                self.ref_inner.insert(o, self.cx.solved(inner));
                Val::Ref(o, Pointee::Unknown)
            }
            Type::Ref(..) | Type::Box(_) => Val::Ref(self.new_obj(), Pointee::Unknown),
            t if has_obj(t) => Val::Obj(self.new_obj()),
            _ => Val::Other,
        }
    }

    /// What shared reference or box `o`, of those `unknown` made, points
    /// to: one value, the same each time it's read (lemma R1 of
    /// docs/116-reference-results.md). Nothing's known of it but what's
    /// said of it, by its type, and by the refinements of the call that gave
    /// it. Of another reference, what isn't known (`Val::Other`).
    fn pointee_of(&mut self, o: Obj) -> Val {
        let Some(t) = self.ref_inner.get(&o).cloned() else {
            return Val::Other;
        };
        let v = match self.pointees.get(&o).cloned() {
            Some((v, tok)) if self.token_known(tok) => return v,
            // Made on another path, which what's said of it in making it
            // was a fact of: what its type says of it is said here too.
            Some((v, _)) => {
                self.assume_typed(&v, &t);
                v
            }
            None => self.unknown(&t),
        };
        if v == Val::Other {
            return v;
        }
        let tok = self.fresh(Kind::Bool);
        self.tokens.insert(tok, self.facts.len());
        self.fact(Formula::eq(&Lin::var(tok), &Lin::constant(1)).expect("a small constant"));
        self.pointees.insert(o, (v.clone(), tok));
        v
    }

    /// What `unknown` says of value `v`, of type `t`, it made: of a struct,
    /// its refinements, and of each struct in it. An enum's are said where
    /// its parts are made, once (`enum_parts`).
    fn assume_typed(&mut self, v: &Val, t: &Type) {
        if let (Val::Struct(_, vals), Some(fields)) = (v, struct_fields(&self.cx.adts, t)) {
            for (fv, (_, ft)) in vals.iter().zip(fields) {
                let ft = self.cx.solved(&ft);
                self.assume_typed(fv, &ft);
            }
            self.assume_fields(t, vals);
        }
    }

    /// Gives object `o`, a value of type `t`, its `Parts` if `t` is an
    /// enum and it has none yet: those of `known`, a variant and its
    /// fields' values, if that's what's known, or else new ones nothing's
    /// known of. Each field of a variant it isn't, too, so that a
    /// refinement of it can be said, under the condition that it is.
    fn enum_parts(&mut self, o: Obj, t: &Type, known: Option<(usize, Vec<Val>)>) {
        if self.parts.contains_key(&o) {
            return;
        }
        let Type::Adt(symbol, ..) = t else {
            return;
        };
        let Some(crate::types::AdtKind::Enum(variants)) = self.cx.adts.get(symbol).map(|d| &d.kind)
        else {
            return;
        };
        let n = variants.len();
        let mut fields = Vec::new();
        let mut known = known;
        let all = self.variants_of(t);
        for (v, types) in all.fields.iter().enumerate() {
            if let Some((k, vals)) = &mut known
                && *k == v
            {
                fields.push(std::mem::take(vals));
                continue;
            }
            let vals = (types.iter())
                .map(|ft| {
                    let ft = self.cx.solved(ft);
                    self.unknown(&ft)
                })
                .collect();
            fields.push(vals);
        }
        let tag = match known {
            Some((k, _)) => Lin::constant(i128::try_from(k).expect("few variants")),
            None => {
                let last = i128::try_from(n).expect("few variants") - 1;
                let tag =
                    Lin::var(self.fresh(Kind::Int(Lin::constant(0), Lin::constant(last.max(0)))));
                // It's never a variant that can't hold a value, as `Err` of a
                // `Result<T, !>` can't, whatever the path (lemma C4 of
                // docs/90-conditional-effects.md).
                for (v, &inhabited) in all.inhabited.iter().enumerate() {
                    if !inhabited
                        && let Some(f) =
                            Formula::eq(&tag, &Lin::constant(i128::try_from(v).expect("few")))
                    {
                        self.laws.push(f.not());
                    }
                }
                tag
            }
        };
        let symbol = symbol.clone();
        // Every value of the enum has its variants' fields' refinements,
        // proved where it was made.
        self.assume_variants(t, &tag, &fields);
        self.parts.insert(
            o,
            Parts {
                symbol,
                tag,
                fields,
            },
        );
    }

    /// The fields of each variant of the enum `t`, and whether each can
    /// hold a value: worked out once for each type the walk meets, as
    /// they're of the type alone.
    fn variants_of(&mut self, t: &Type) -> std::rc::Rc<Variants> {
        if let Some(v) = self.variants.get(t) {
            return v.clone();
        }
        let fields = crate::types::variants_fields(&self.cx.adts, t);
        let inhabited = crate::exhaust::variants_inhabited(&self.cx.adts, &fields);
        let v = std::rc::Rc::new(Variants { fields, inhabited });
        self.variants.insert(t.clone(), v.clone());
        v
    }

    /// The index of variant `name` of the enum `symbol`.
    fn variant_index(&self, symbol: &str, name: &str) -> Option<usize> {
        match &self.cx.adts.get(symbol)?.kind {
            crate::types::AdtKind::Enum(variants) => variants.iter().position(|(v, _)| v == name),
            crate::types::AdtKind::Struct(_) => None,
        }
    }

    fn new_obj(&mut self) -> Obj {
        self.next_obj += 1;
        self.next_obj - 1
    }

    /// The object the value at place `p` is: the one it was, if it can't
    /// have changed since, or a new one.
    /// Gives too whether it's a new one.
    fn obj_at(&mut self, p: &Place) -> (Obj, bool) {
        if let Some(&o) = self.objs.get(p) {
            return (o, false);
        }
        let o = self.new_obj();
        self.objs.insert(p.clone(), o);
        (o, true)
    }

    /// What a reference or box `v` points to, if that's known.
    fn pointee(&mut self, v: Val) -> Val {
        match v {
            Val::Ref(_, Pointee::Place(q)) => self.read_place(&q),
            Val::Ref(_, Pointee::Val(v)) => *v,
            Val::Ref(o, Pointee::Unknown) => self.pointee_of(o),
            _ => Val::Other,
        }
    }

    /// What reference or box `r`, of type `t`, of which `decl` is what's
    /// declared, points to, and what's declared of it: below the top of
    /// `decl`, and what `r` itself says (as `place_decl` does through a
    /// `*`). What it says is known of what it points to.
    fn deref_lvalue(&mut self, r: Val, decl: &targs::Tree, t: &Type) -> (Val, targs::Tree) {
        let mut out = targs::below(decl, 0);
        let said = (targs::obj_of(&r))
            .and_then(|o| self.trees.get(&o))
            .map(|tree| targs::below(tree, 0))
            .unwrap_or_default();
        // Of a box, what refinements said of what's in it, not what's in it
        // now, which a write replaces (`targs::place_decl`).
        match t {
            Type::Box(_) => out.extend(targs::widen(&said)),
            _ => out.extend(said.iter().cloned()),
        }
        // What's declared of the place it's to, if that's known (lemma F1
        // of docs/68-fail-closed.md).
        if let Val::Ref(_, Pointee::Place(p)) = &r {
            let p = p.clone();
            out.extend(self.place_decl(&p));
        }
        let inner = match t {
            Type::Ref(_, _, inner) | Type::Box(inner) => self.cx.solved(inner),
            _ => return (Val::Other, out),
        };
        let got = match self.pointee(r) {
            Val::Other => self.unknown(&inner),
            v => v,
        };
        if !said.is_empty() {
            self.assume_tree(&got, &inner, &said);
        }
        (got, out)
    }

    /// The receiver `v` is, after `derefs` `*`s, and then a `&` or `&mut`
    /// if `by` says so: a reborrow of what a reference points to is that
    /// reference, the same object.
    fn autoref(&mut self, mut v: Val, derefs: usize, by: Option<bool>) -> Val {
        let peel = match by {
            Some(_) if derefs > 0 => derefs - 1,
            _ => derefs,
        };
        for _ in 0..peel {
            v = self.pointee(v);
        }
        match by {
            Some(_) if derefs == 0 => Val::Ref(self.new_obj(), Pointee::Val(Box::new(v))),
            _ => v,
        }
    }

    /// What measure `symbol` gives of the value `recv`, its `&self`, points
    /// to. In its module, a struct's is its body, of the struct's fields;
    /// elsewhere, and of anything else, it's a variable of the logic, the
    /// same each time it's asked of the same object. A slice's or a
    /// string's is of the reference, which says how long what it points to
    /// is.
    fn measure(&mut self, symbol: &str, recv: Val) -> Val {
        self.measure_with(symbol, recv, None)
    }

    /// What the measure call at node `id`, of measure `symbol`, in a
    /// predicate whose names are as `env` says, is of: the impl's, for a
    /// trait's, at the type the value it's of is here; with what its
    /// body's type parameters are (`resolve_measure`).
    fn pred_measure(&self, id: NodeId, symbol: &str, env: Env) -> (String, Option<Rc<Subst>>) {
        let Some(t) = (self.cx.depends_on_type(symbol))
            .then(|| self.cx.info.measures.recv.get(&id))
            .flatten()
        else {
            return (symbol.to_string(), None);
        };
        let mut t = t.clone();
        let targs: &[(String, Type)] = match env {
            Env::Closed(c) => {
                for s in &c.types {
                    t = s.apply(&t);
                }
                &[]
            }
            Env::Call(_, targs) | Env::Fields(_, targs) | Env::Post(_, _, targs) => {
                if let Some(s) = &self.pred_types {
                    t = s.apply(&t);
                }
                targs
            }
            Env::Here => {
                if let Some(s) = &self.pred_types {
                    t = s.apply(&t);
                }
                &[]
            }
        };
        if !targs.is_empty() {
            let (names, args): (Vec<String>, Vec<Type>) = targs.iter().cloned().unzip();
            t = Subst::new(&names, &args).apply(&t);
        }
        self.resolve_measure(symbol, &self.cx.solved(&t))
    }

    /// What measure `symbol` of a value of type `ty` (in the walk's own
    /// terms) is: a trait's is the impl's for `ty`, if `ty` has one with
    /// its own, or else the trait's, whose default body, if it has one, is
    /// of `Self` = `ty` (lemma B2 of docs/86-trait-contracts.md). With what
    /// the type parameters of its body are there, for the measures that
    /// body calls. At a type parameter, a projection or an `impl` type, the
    /// impl isn't known, and it's the trait's: what's known of it is what
    /// was learned, of the value, as of any measure whose body isn't seen,
    /// or its default body, which no impl replaces (`impl_measures`), so
    /// is what it is at every type.
    fn resolve_measure(&self, symbol: &str, ty: &Type) -> (String, Option<Rc<Subst>>) {
        let cx = self.cx;
        let Some(m) = cx.measures.get(symbol) else {
            return (symbol.to_string(), None);
        };
        fn unknown(t: &Type) -> bool {
            matches!(t, Type::Var(_)) || t.parts().any(unknown)
        }
        let open = matches!(ty, Type::Param(..) | Type::Proj(..) | Type::Opaque(..)) || unknown(ty);
        match &m.of_trait {
            Some(tr) => {
                // With the equalities in scope, which decide an impl's
                // parameters its bounds fix, as `Map`'s `U` by `F`'s. And
                // only an impl that's the type's whatever the effects
                // still to come in it are (lemma E1 of docs/82).
                let local = &cx.adts.proj.local;
                if !open && let Ok(Some((i, args))) = cx.traits.select_ahead(ty, tr, local) {
                    let d = &cx.traits.impls[i];
                    if let Some((_, s)) = d.methods.iter().find(|(n, _)| *n == m.name)
                        && d.params.as_slice().len() == args.len()
                    {
                        let types = Subst::new(d.params.as_slice(), &args);
                        return (s.clone(), Some(Rc::new(types)));
                    }
                }
                let types = Subst::new(&["Self".to_string()], std::slice::from_ref(ty));
                (symbol.to_string(), Some(Rc::new(types)))
            }
            None => {
                // An inherent one's body is of its impl's type parameters.
                let d = (cx.traits.impls.iter())
                    .find(|d| d.trait_name.is_none() && d.methods.iter().any(|(_, s)| s == symbol));
                let mut found = HashMap::new();
                match d {
                    Some(d)
                        if crate::traits::matches(
                            &d.self_ty,
                            ty,
                            d.params.as_slice(),
                            &mut found,
                        ) =>
                    {
                        let names = d.params.as_slice();
                        let args: Option<Vec<Type>> =
                            names.iter().map(|n| found.get(n).cloned()).collect();
                        match args {
                            Some(args) => {
                                (symbol.to_string(), Some(Rc::new(Subst::new(names, &args))))
                            }
                            None => (symbol.to_string(), None),
                        }
                    }
                    _ => (symbol.to_string(), None),
                }
            }
        }
    }

    /// What measure `symbol` gives of `recv`, as `measure`, with what the
    /// type parameters of its body are, `types`, if that's known
    /// (`Walk::resolve_measure`).
    fn measure_with(&mut self, symbol: &str, recv: Val, types: Option<Rc<Subst>>) -> Val {
        let m = self.cx.measures[symbol].clone();
        let of = match self.pointee(recv.clone()) {
            Val::Struct(o, _) | Val::Ref(o, _) | Val::Obj(o) | Val::Array(o, _) => Some(o),
            _ => None,
        };
        let again = (self.unfolding.iter()).any(|(s, o)| s == symbol && (o.is_none() || *o == of));
        if let Some(body) = &m.body
            && (m.module == self.module || !m.reads_fields)
            && !again
            && self.unfolding.len() < UNFOLD_DEPTH
        {
            let term = match &body.kind {
                ExprKind::Block(_, Some(tail)) => &**tail,
                _ => body,
            };
            self.unfolding.push((symbol.to_string(), of));
            let v = self.measure_term(term, &recv, types.as_deref());
            self.unfolding.pop();
            if let Some(v) = v {
                return v;
            }
        }
        // An array's is its length.
        if m.of_array
            && let Val::Array(_, l) = self.pointee(recv.clone())
        {
            return Val::Int(l);
        }
        let of = match (&recv, m.unsized_self) {
            (Val::Ref(o, _), true) => Some(*o),
            (_, true) => None,
            (_, false) => {
                let target = self.pointee(recv.clone());
                match target {
                    Val::Struct(o, _) | Val::Ref(o, _) | Val::Obj(o) => Some(o),
                    _ => None,
                }
            }
        };
        let Some(o) = of else {
            return self.measure_fresh(symbol);
        };
        if let Some(v) = self.measured.get(&(o, symbol.to_string())) {
            return v.clone();
        }
        let v = self.measure_fresh(symbol);
        self.measured.insert((o, symbol.to_string()), v.clone());
        v
    }

    /// A value of measure `symbol` nothing's known of but what its result's
    /// refinement says, which holds of every value it gives, as it's proved
    /// of its body or, of an intrinsic, trusted: so it's a law, which no
    /// path forgets (lemma L2 of docs/137-t-grep-found.md). It names only
    /// the result (`Checker::measure_result`).
    fn measure_fresh(&mut self, symbol: &str) -> Val {
        let ret = self.cx.measures[symbol].ret.clone();
        let v = self.measure_value(&ret);
        self.measure_law(symbol, &v, true);
        v
    }

    /// That `v`, a value of measure `symbol`, is as its result's refinement
    /// says. What's a bound of its variable is said by the variable's range,
    /// narrowed to it if `new`, as a variable no fact names yet can be; the
    /// rest is a law.
    fn measure_law(&mut self, symbol: &str, v: &Val, new: bool) {
        let Some(r) = self.cx.refined.get(symbol).and_then(|s| s.ret.clone()) else {
            return;
        };
        let Some(f) = self.pred(&r, v, Env::Post(&[], None, &[])) else {
            return;
        };
        let x = match v {
            Val::Int(l) => l.as_var(),
            _ => None,
        };
        let each = match f {
            Formula::And(fs) => fs,
            f => vec![f],
        };
        for f in each {
            if !x.is_some_and(|x| logic::in_range(&mut self.kinds, x, &f, new)) {
                self.laws.push(f);
            }
        }
    }

    /// A value of what a measure gives, `ret`, nothing's known of. One of
    /// a type parameter's, `T: Int` in the measure's impl, is of whichever
    /// integer type that is where it's called: so an integer every
    /// integer type has room for.
    fn measure_value(&mut self, ret: &Type) -> Val {
        match ret {
            Type::Param(_, _) => {
                let (lo, _) = IntTy::I64.range_64();
                let (_, hi) = IntTy::U64.range_64();
                let k = Kind::Int(Lin::constant(lo), Lin::constant(hi));
                Val::Int(Lin::var(self.fresh(k)))
            }
            t => self.unknown(t),
        }
    }

    /// The value of term `e` of a measure's body, whose `self` is `this`,
    /// if the logic can say it.
    fn measure_term(&mut self, e: &Expr, this: &Val, types: Option<&Subst>) -> Option<Val> {
        Some(match &e.kind {
            ExprKind::Int(n, _) => Val::Int(Lin::constant(i128::from(*n))),
            ExprKind::Bool(b) => Val::Bool(if *b { Formula::True } else { Formula::False }),
            ExprKind::Var(..) => this.clone(),
            ExprKind::Field(x, _) => {
                let (derefs, i) = *self.cx.typed.fields.get(&e.id)?;
                let mut v = self.measure_term(x, this, types)?;
                for _ in 0..derefs {
                    v = self.pointee(v);
                }
                match v {
                    Val::Struct(_, mut vals) if i < vals.len() => vals.swap_remove(i),
                    _ => return None,
                }
            }
            ExprKind::MethodCall(x, ..) => {
                let (Res::Fn(symbol, _), derefs, by) = self.cx.typed.methods.get(&e.id)?.clone()
                else {
                    return None;
                };
                let v = self.measure_term(x, this, types)?;
                let recv = self.autoref(v, derefs, by);
                // What it's of: in the body's terms, which `types` says,
                // if that's known; a trait's measure of a value of a type
                // parameter of the body's otherwise says only what's known
                // of it.
                let at = (self.cx.depends_on_type(&symbol))
                    .then(|| self.cx.info.measures.recv.get(&e.id))
                    .flatten()
                    .map(|t| self.cx.solved(&types.map_or(t.clone(), |s| s.apply(t))));
                let (symbol, inner) = match at {
                    Some(t) if types.is_some() || !has_params(&t) => {
                        self.resolve_measure(&symbol, &t)
                    }
                    _ => (symbol, None),
                };
                self.measure_with(&symbol, recv, inner)
            }
            ExprKind::Unary(UnOp::Neg, x) => match self.measure_term(x, this, types)? {
                Val::Int(a) => Val::Int(a.scale(-1)?),
                _ => return None,
            },
            // `a` where `c` holds and `b` where it doesn't: for a `bool`,
            // that formula; for an integer, a new variable that's each where
            // it is, as an integer `match` is.
            ExprKind::If(c, then, Some(otherwise)) => {
                let Val::Bool(c) = self.measure_term(c, this, types)? else {
                    return None;
                };
                let a = self.measure_term(block_tail(then)?, this, types)?;
                let b = self.measure_term(block_tail(otherwise)?, this, types)?;
                match (a, b) {
                    (Val::Bool(a), Val::Bool(b)) => Val::Bool(Formula::or([
                        Formula::and([c.clone(), a]),
                        Formula::and([c.not(), b]),
                    ])),
                    (Val::Int(a), Val::Int(b)) => Val::Int(Lin::var(self.choose(c, a, b)?)),
                    _ => return None,
                }
            }
            ExprKind::Unary(UnOp::Not, x) => match self.measure_term(x, this, types)? {
                Val::Bool(f) => Val::Bool(f.not()),
                _ => return None,
            },
            ExprKind::Binary(op, l, r) => {
                let (a, b) = (
                    self.measure_term(l, this, types)?,
                    self.measure_term(r, this, types)?,
                );
                self.logic_op(*op, a, b).ok()?
            }
            // Which variant it is: the arm whose variant the tag says, the
            // first that does (lemma L5 of docs/59-lends.md).
            ExprKind::Match(x, arms) => {
                let mut v = self.measure_term(x, this, types)?;
                while let Val::Ref(..) = v {
                    v = self.pointee(v);
                }
                let Val::Obj(o) = v else {
                    return None;
                };
                let parts = self.parts.get(&o)?.clone();
                let mut earlier: Vec<Formula> = Vec::new();
                let mut cases: Vec<(Formula, Val)> = Vec::new();
                for a in arms {
                    let (names, every) = variant_test(&a.pat)?;
                    let here = match every {
                        true => Formula::True,
                        false => {
                            let mut tests = Vec::new();
                            for n in &names {
                                let k = self.variant_index(&parts.symbol, n)?;
                                let k = i128::try_from(k).ok()?;
                                tests.push(Formula::eq(&parts.tag, &Lin::constant(k))?);
                            }
                            Formula::or(tests)
                        }
                    };
                    let first = Formula::and(
                        earlier
                            .iter()
                            .map(|f| f.clone().not())
                            .chain([here.clone()])
                            .collect::<Vec<_>>(),
                    );
                    earlier.push(here);
                    cases.push((first, self.measure_term(&a.body, this, types)?));
                }
                match cases.first().map(|(_, v)| v.clone()) {
                    Some(Val::Bool(_)) => {
                        let mut any = Vec::new();
                        for (c, v) in cases {
                            let Val::Bool(f) = v else {
                                return None;
                            };
                            any.push(Formula::and([c, f]));
                        }
                        Val::Bool(Formula::or(any))
                    }
                    Some(Val::Int(_)) => {
                        let r = Lin::var(self.fresh(Kind::Int(
                            Lin::constant(i128::from(i64::MIN)),
                            Lin::constant(i128::from(u64::MAX)),
                        )));
                        for (c, v) in cases {
                            let Val::Int(n) = v else {
                                return None;
                            };
                            let f = Formula::or([c.not(), Formula::eq(&r, &n)?]);
                            self.fact(f);
                        }
                        Val::Int(r)
                    }
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// The refinements of the fields of `t`, if it's a struct that has
    /// any: those every value of it has, and those that hang on a bound
    /// (`RefinedFields::guards`) that the bounds the walk is under prove
    /// of `t`'s types. So the walk assumes one, and proves it, only where
    /// it knows the bound holds, which it then does of every copy of the
    /// body (lemma B2 of docs/92-where-a-bound-holds.md).
    ///
    /// One whose bound isn't proved is left out, as if the field had none:
    /// and if the bound has a type parameter or an opaque type in it, so
    /// that it may hold of some copy, it's kept for the body to be walked
    /// again under it (`Checker::scenario_walks`), whatever asked: there's
    /// no telling here what's read from what's kept. Of types with none,
    /// it's decided for good: an impl of the trait for one is in the
    /// trait's package or the type's (`Checker::orphan`), which are here.
    fn refined_fields(&self, t: &Type) -> Option<std::borrow::Cow<'_, RefinedFields>> {
        use std::borrow::Cow;
        let Type::Adt(symbol, ..) = t else {
            return None;
        };
        let fields = self.cx.field_refined.get(symbol)?;
        if fields.guards.iter().all(Option::is_none) {
            return Some(Cow::Borrowed(fields));
        }
        let args = self.adt_args(t);
        let (names, types): (Vec<String>, Vec<Type>) = args.into_iter().unzip();
        let subst = Subst::new(&names, &types);
        let mut out = fields.clone();
        for j in 0..out.refs.len() {
            let Some(g) = out.guards[j].take() else {
                continue;
            };
            let pred = crate::traits::Pred {
                ty: self.cx.adts.normalise(&self.cx.solved(&subst.apply(&g.ty))),
                trait_name: g.trait_name,
            };
            if self.cx.pred_holds(&pred) {
                continue;
            }
            out.refs[j] = None;
            out.named[j].clear();
            fn open(t: &Type) -> bool {
                matches!(
                    t,
                    Type::Param(..)
                        | Type::Opaque(..)
                        | Type::Var(_)
                        | Type::Const(_)
                        | Type::Inferred(..)
                ) || t.parts().any(open)
            }
            if open(&pred.ty) {
                let mut asks = self.cx.field_asks.borrow_mut();
                if !asks.iter().any(|a| a.pred == pred) {
                    asks.push(FieldAsk {
                        pred,
                        field: out.names[j].clone(),
                        name: out.name.clone(),
                    });
                }
            }
        }
        Some(Cow::Owned(out))
    }

    /// The refinements of enum `t`'s variants' fields, if it has any.
    fn refined_variants(&self, t: &Type) -> Option<&RefinedVariants> {
        match t {
            Type::Adt(symbol, ..) => self.cx.variant_refined.get(symbol),
            _ => None,
        }
    }

    /// Checks that `vals`, the fields of variant `v` of enum `t` being
    /// made, have their refinements, written at `spans`.
    fn need_variant(
        &mut self,
        t: &Type,
        v: usize,
        vals: &[Val],
        spans: &[Span],
        at: Span,
    ) -> Result<(), Error> {
        let Some(rv) = self.refined_variants(t).cloned() else {
            return Ok(());
        };
        let variant = &rv.variants[v];
        let args = self.adt_args(t);
        for (j, r) in variant.refs.iter().enumerate() {
            if let Some(r) = r {
                let what = format!("field {j} of `{}::{}`", rv.name, variant.name);
                let span = spans.get(j).copied().unwrap_or(at);
                self.need(r, &vals[j], Env::Fields(vals, &args), span, what)?;
            }
        }
        Ok(())
    }

    /// What's known of every value of enum `t`, whose tag is `tag` and
    /// whose variants' fields are `fields`: if it's a variant, its fields'
    /// refinements.
    fn assume_variants(&mut self, t: &Type, tag: &Lin, fields: &[Vec<Val>]) {
        let Some(rv) = self.refined_variants(t).cloned() else {
            return;
        };
        let args = self.adt_args(t);
        for (v, variant) in rv.variants.iter().enumerate() {
            let n = i128::try_from(v).expect("few variants");
            let Some(is) = Formula::eq(tag, &Lin::constant(n)) else {
                continue;
            };
            for (j, r) in variant.refs.iter().enumerate() {
                if let Some(r) = r
                    && let Some(f) = self.pred(r, &fields[v][j], Env::Fields(&fields[v], &args))
                {
                    self.fact(Formula::or([is.clone().not(), f]));
                }
            }
        }
    }

    /// What's known of a value of struct `t` whose fields are `vals`: its
    /// refinements, which every value of it has.
    fn assume_fields(&mut self, t: &Type, vals: &[Val]) {
        let Some(fields) = self.refined_fields(t).map(std::borrow::Cow::into_owned) else {
            return;
        };
        for (j, r) in fields.refs.iter().enumerate() {
            if let Some(r) = r
                && let Some(f) = self.pred(r, &vals[j], Env::Fields(vals, &self.adt_args(t)))
            {
                self.fact(f);
            }
        }
    }

    fn ty_of_bind(&self, id: NodeId) -> Type {
        match (self.cx.typed.binds.get(&id), &self.instance) {
            (Some(b), None) => self.cx.solved(&b.ty),
            (Some(b), Some(at)) => self.cx.solved(&at.apply(&self.cx.solved(&b.ty))),
            (None, _) => Type::Unit,
        }
    }

    /// The type of what's at place `p`.
    fn place_ty(&self, p: &Place) -> Type {
        let mut t = self.ty_of_bind(p.root);
        for proj in &p.path {
            t = match (proj, t) {
                (Proj::Deref, Type::Ref(_, _, inner) | Type::Box(inner)) => self.cx.solved(&inner),
                (Proj::Field(i), t) => match struct_fields(&self.cx.adts, &t) {
                    Some(fields) if *i < fields.len() => self.cx.solved(&fields[*i].1),
                    _ => Type::Unit,
                },
                _ => Type::Unit,
            };
        }
        t
    }

    /// Whether each field on the way to place `p` can be seen here, as its
    /// `pub` or `export` says: whether an invariant written here could say
    /// what's at `p`.
    fn fields_seen(&self, p: &Place) -> bool {
        let mut t = self.ty_of_bind(p.root);
        for proj in &p.path {
            if let (Proj::Field(i), Type::Adt(symbol, ..)) = (proj, &t)
                && let Some(def) = self.cx.types.iter().find(|d| d.symbol == *symbol)
                && let Some((_, level)) = def.fields.get(*i)
                && !self.cx.modules.visible(def.module, *level, self.cx.module)
            {
                return false;
            }
            t = match (proj, t) {
                (Proj::Deref, Type::Ref(_, _, inner) | Type::Box(inner)) => self.cx.solved(&inner),
                (Proj::Field(i), t) => match struct_fields(&self.cx.adts, &t) {
                    Some(fields) if *i < fields.len() => self.cx.solved(&fields[*i].1),
                    _ => return true,
                },
                _ => return true,
            };
        }
        true
    }

    /// What `p` points to: if `p` is a local bound to a `&` of a place,
    /// that place.
    fn deref(&self, p: Place) -> Place {
        if p.path.is_empty()
            && let Some(q) = self.alias.get(&p.root)
        {
            return q.clone();
        }
        p.then(Proj::Deref)
    }

    fn fact(&mut self, f: Formula) {
        if f != Formula::True {
            self.facts.push(f);
        }
    }

    /// Does `goal` follow from what's known? Anything does where nothing
    /// gets to.
    /// What can't happen at site `n`: a call of a function of signature
    /// `sig`, with arguments `vals` and type arguments `targs`, or a
    /// `Box::new`, with neither. Each of the callee's effects whose
    /// condition is ruled out here, which the call doesn't have (lemma C3
    /// of docs/90-conditional-effects.md); and, outside a closure, each of
    /// the function's own conditional effects whose condition held at the
    /// call wherever the site may have it (lemma C2): where the callee's
    /// condition, if it has one for it, implies it, or else holds here.
    pub(super) fn cut_effects(
        &mut self,
        n: NodeId,
        sig: Option<&RefinedSig>,
        vals: &[Val],
        targs: &[(String, Type)],
    ) {
        let mut triggers: Vec<(Type, Formula)> = Vec::new();
        for c in sig.map_or(&[][..], |s| &s.conds) {
            if self.closures == 0 && self.always.contains(&c.atom) {
                self.kept.push((n, c.atom.clone(), false));
                continue;
            }
            match self.pred(&c.pred, &Val::Other, Env::Call(vals, targs)) {
                Some(q) if self.proves(Some(&q.clone().not())).is_ok() => {
                    self.excused.entry(n).or_default().push(c.atom.clone());
                }
                Some(q) => {
                    self.kept.push((n, c.atom.clone(), false));
                    triggers.push((c.atom.clone(), q));
                }
                // Not said in the logic: it may hold.
                None => {
                    self.kept.push((n, c.atom.clone(), false));
                    triggers.push((c.atom.clone(), Formula::True));
                }
            }
        }
        if self.closures > 0 {
            return;
        }
        let excused = self.excused.get(&n).cloned().unwrap_or_default();
        for (atom, p) in self.own_conds.clone() {
            if excused.contains(&atom) {
                continue;
            }
            let goal = match triggers.iter().find(|(a, _)| *a == atom) {
                Some((_, q)) => Formula::or([q.clone().not(), p]),
                None => p,
            };
            if self.proves(Some(&goal)).is_ok() {
                self.covered.entry(n).or_default().push(atom);
            } else {
                self.kept.push((n, atom, true));
            }
        }
    }

    /// `excused` and `covered`, but what any visit of a site kept.
    pub(super) fn cut(&mut self) -> Cut {
        let kept = std::mem::take(&mut self.kept);
        let keep = |m: HashMap<NodeId, Vec<Type>>, covered: bool| -> HashMap<NodeId, Vec<Type>> {
            (m.into_iter())
                .map(|(n, mut atoms)| {
                    atoms.retain(|a| !kept.contains(&(n, a.clone(), covered)));
                    (n, atoms)
                })
                .collect()
        };
        Cut {
            excused: keep(std::mem::take(&mut self.excused), false),
            covered: keep(std::mem::take(&mut self.covered), true),
        }
    }

    fn proves(&self, goal: Option<&Formula>) -> Result<(), Failure> {
        if !self.reachable {
            return Ok(());
        }
        let Some(g) = goal else {
            return Err(Failure::Unsupported);
        };
        let known = &mut self.contradictions.borrow_mut();
        let all: Vec<&Formula> = self.facts.iter().chain(&self.laws).collect();
        logic::valid_in(&all, g, &self.kinds, known)
    }

    /// The value at place `p`.
    fn read_place(&mut self, p: &Place) -> Val {
        let t = self.place_ty(p);
        match t {
            Type::Bool => self.leaf(p, &t),
            _ if self.is_scalar(&t) => self.leaf(p, &t),
            Type::Adt(..) | Type::Tuple(_) | Type::Ref(..) | Type::Box(_) => self.read_obj(p, &t),
            t if has_obj(&t) => self.read_obj(p, &t),
            _ => Val::Other,
        }
    }

    /// The value at place `p`, of type `t`, which has an object: a new one
    /// of a refined variable has its refinement.
    fn read_obj(&mut self, p: &Place, t: &Type) -> Val {
        let (o, new) = self.obj_at(p);
        let v = match t {
            Type::Adt(..) | Type::Tuple(_) => match self.fields_of(p, t) {
                Some(vals) => Val::Struct(o, vals),
                None => {
                    self.enum_parts(o, t, None);
                    Val::Obj(o)
                }
            },
            Type::Ref(..) | Type::Box(_) => Val::Ref(o, Pointee::Place(self.deref(p.clone()))),
            // Its length is its type's, whatever's been done to it.
            Type::Array(_, n) => match self.length(n) {
                Val::Int(l) => Val::Array(o, l),
                _ => Val::Obj(o),
            },
            _ => Val::Obj(o),
        };
        if new {
            self.assume_declared(p, t, &v);
        }
        v
    }

    /// That value `v`, of type `t`, at place `p`, is one that's declared
    /// there: as every value written there was proved to be.
    fn assume_declared(&mut self, p: &Place, t: &Type, v: &Val) {
        if p.path.is_empty() {
            self.assume_invariant(p.root, v);
        }
        // What's declared there, and what a call it was lent to left.
        let tree = self.place_read(p);
        self.assume_tree(v, t, &tree);
        // A new value of a field, as after a loop that lends it, is one the
        // struct's refinements hold of, with its other fields, as of every
        // value of the struct (`fields_of`, for a field that's a scalar).
        if !self.proving_fields
            && let Some((q, _)) = p.field_of()
        {
            let qt = self.place_ty(&q);
            if self.refined_fields(&qt).is_some()
                && let Some(vals) = self.fields_of(&q, &qt)
            {
                self.assume_fields(&qt, &vals);
            }
        }
    }

    /// The values of the fields of the struct at `q`, of type `t`: each
    /// one's variable, and a new one for each nothing's known of, which,
    /// with the rest, has the struct's refinements.
    fn fields_of(&mut self, q: &Place, t: &Type) -> Option<Vec<Val>> {
        let fields = struct_fields(&self.cx.adts, t)?;
        let mut fresh = false;
        let mut vals = Vec::new();
        for (j, (_, ft)) in fields.iter().enumerate() {
            let ft = self.cx.solved(ft);
            let p = q.then(Proj::Field(j));
            let Some(kind) = self.kind(&ft) else {
                // A field that's a new object is a new value too.
                if has_obj(&ft) && !self.objs.contains_key(&p) {
                    fresh = true;
                }
                vals.push(self.read_place(&p));
                continue;
            };
            let v = match self.cur.get(&p) {
                Some(&v) => v,
                _ => {
                    fresh = true;
                    let v = self.fresh(kind);
                    let tree = self.place_read(&p);
                    let val = self.var(v);
                    self.assume_tree(&val, &ft, &tree);
                    self.cur.insert(p, v);
                    v
                }
            };
            vals.push(self.var(v));
        }
        if fresh && !self.proving_fields {
            self.assume_fields(t, &vals);
        }
        // And what's declared of the struct where it is, as `read_obj` says
        // of one it reads whole: a field read through a reference a
        // pattern took out of an enum is of a struct whose refinement only
        // the reference says (`place_decl`).
        if fresh && !self.proving_fields && !self.objs.contains_key(q) {
            let tree = self.place_read(q);
            if !tree.is_empty() {
                let (o, _) = self.obj_at(q);
                self.assume_tree(&Val::Struct(o, vals.clone()), t, &tree);
            }
        }
        Some(vals)
    }

    /// The `i64` or `bool`, of type `t`, at place `p`.
    fn leaf(&mut self, p: &Place, t: &Type) -> Val {
        if let Some((q, i)) = p.field_of() {
            let qt = self.place_ty(&q);
            if let Some(mut vals) = self.fields_of(&q, &qt) {
                return vals.swap_remove(i);
            }
        }
        if let Some(&v) = self.cur.get(p) {
            return self.var(v);
        }
        let v = self.unknown(t);
        if let Val::Int(_) | Val::Bool(_) = &v {
            let var = self.kinds.len() as Var - 1;
            self.cur.insert(p.clone(), var);
        }
        if p.path.is_empty() {
            self.assume_invariant(p.root, &v);
        }
        let tree = self.place_read(p);
        self.assume_tree(&v, t, &tree);
        v
    }

    /// Forgets what's known of what's at `p`, and in it: it has a new value.
    /// What it's in changes with it, up to a `*`: a reference is the same
    /// one whatever's written through it.
    fn kill(&mut self, p: &Place) {
        self.detach(p);
        self.cur.retain(|q, _| !q.within(p));
        self.lent_trees.retain(|q, _| !q.within(p));
        // What a box owns is part of its value, as a field is: so the box,
        // and what it's in, change with it too.
        let mut boxed = vec![true; p.path.len() + 1];
        let mut q = Place::local(p.root);
        for (i, step) in p.path.iter().enumerate() {
            let by_box = *step != Proj::Deref || matches!(self.place_ty(&q), Type::Box(_));
            boxed[i + 1] = by_box;
            q = q.then(*step);
        }
        let around = |q: &Place| p.within(q) && (q.path.len()..p.path.len()).all(|i| boxed[i + 1]);
        self.objs.retain(|q, _| !q.within(p) && !around(q));
    }

    /// Place `p` has a new value, `val` if it's known.
    fn write(&mut self, p: &Place, val: Option<Val>, at: Option<Span>) {
        if let Some(span) = at {
            self.invalidate(p, span, "assignment");
        }
        self.kill(p);
        let t = self.place_ty(p);
        self.set(p, &t, val);
    }

    /// What's at `p`, of type `t`, which nothing's known of, is `val`, if
    /// that's known: each `i64` or `bool` in it stands for a new variable of
    /// the logic, equal to its part of `val`, which has its local's
    /// refinement, if it has one.
    fn set(&mut self, p: &Place, t: &Type, val: Option<Val>) {
        let kind = match t {
            Type::Adt(..) | Type::Tuple(_) => {
                if let (Some(Val::Struct(o, vals)), Some(fields)) =
                    (&val, struct_fields(&self.cx.adts, t))
                {
                    self.objs.insert(p.clone(), *o);
                    for (j, (v, (_, ft))) in vals.iter().zip(fields).enumerate() {
                        let ft = self.cx.solved(&ft);
                        self.set(&p.then(Proj::Field(j)), &ft, Some(v.clone()));
                    }
                }
                if let Some(Val::Obj(o)) = &val {
                    self.objs.insert(p.clone(), *o);
                }
                if let (Some(v), true) = (&val, p.path.is_empty()) {
                    self.assume_invariant(p.root, v);
                }
                return;
            }
            _ if !self.is_scalar(t) && *t != Type::Bool => {
                if let Some(Val::Ref(o, _) | Val::Obj(o) | Val::Array(o, _)) = &val {
                    self.objs.insert(p.clone(), *o);
                }
                // What a box owns is a place in it, which has its value; and
                // what a shared reference points to is one that can't change
                // while it's borrowed: a place's, what's there now, and what a
                // call gave, the one value it is (lemma R1 of
                // docs/116-reference-results.md). A box moved out of a place
                // owns what's at the place behind it, until that's another
                // place (`detach`). Not of a type it's in already (R3).
                let behind = match (t, &val) {
                    (Type::Box(inner) | Type::Ref(_, false, inner), Some(Val::Ref(o, to))) => {
                        let inner = self.cx.solved(inner);
                        let again = self.behind.contains(&inner);
                        match to {
                            Pointee::Val(w) => Some(((**w).clone(), inner)),
                            Pointee::Place(q) if !again => {
                                let q = q.clone();
                                Some((self.read_place(&q), inner))
                            }
                            Pointee::Unknown if !again => match self.pointee_of(*o) {
                                Val::Other => None,
                                w => Some((w, inner)),
                            },
                            _ => None,
                        }
                    }
                    _ => None,
                };
                if let Some((w, inner)) = behind {
                    self.behind.push(inner.clone());
                    self.set(&p.then(Proj::Deref), &inner, Some(w));
                    self.behind.pop();
                }
                if let (Some(v), true) = (&val, p.path.is_empty()) {
                    self.assume_invariant(p.root, v);
                }
                return;
            }
            t => match self.kind(t) {
                Some(kind) => kind,
                None => return,
            },
        };
        let v = self.fresh(kind);
        self.cur.insert(p.clone(), v);
        match val {
            // A value nothing's known of has what's declared there, as
            // `None` does.
            Some(val) if val != Val::Other => {
                for f in equal(&self.var(v), &val) {
                    self.fact(f);
                }
            }
            _ => {
                let tree = self.place_read(p);
                let now = self.var(v);
                self.assume_tree(&now, t, &tree);
            }
        }
        if p.path.is_empty() {
            let now = self.var(v);
            self.assume_invariant(p.root, &now);
        }
    }

    /// Local `id` is bound, to `val` if it's known.
    fn bind(&mut self, id: NodeId, val: Option<Val>) {
        self.declared.push(id);
        self.dead.remove(&id);
        self.write(&Place::local(id), val, None);
    }

    /// Local `id`, named `name`, is declared with refinement `r`: of its
    /// whole value and enums' parts, an invariant; what's carried, what's
    /// declared of the values at its positions (`decl`), of its names now.
    fn declare(&mut self, id: NodeId, r: &Refinement, name: &str) {
        if let Some(ways) = r.ways_only() {
            self.invariants.insert(id, (ways, name.to_string()));
        }
        if r.has_carried() {
            let tree = self.carried_tree(r, Env::Here);
            self.decl.insert(id, tree);
        }
    }

    fn assume_invariant(&mut self, id: NodeId, val: &Val) {
        if self.reproving.contains(&Place::local(id)) {
            return;
        }
        if let Some((r, _)) = self.invariants.get(&id).cloned()
            && let Some(f) = self.pred(&r, val, Env::Here)
        {
            self.fact(f);
        }
    }

    /// Refinement `r`'s predicate, of `val`, with its other names' values
    /// from `env`, if it can be said in the logic.
    fn pred(&mut self, r: &Refinement, val: &Val, env: Env) -> Option<Formula> {
        self.predicate(r, val, env).ok()
    }

    fn predicate(&mut self, r: &Refinement, val: &Val, env: Env) -> Result<Formula, Failure> {
        let mut all = Vec::new();
        for part in &r.parts {
            all.push(self.part(part, val, env)?);
        }
        // What its carried parts say of the values at their positions is
        // said of `val`'s objects (lemma A6).
        if r.has_carried()
            && let Some(base) = self.base_in(r, env)
        {
            let tree = self.carried_tree(r, env);
            self.assume_tree(val, &base, &tree);
        }
        Ok(Formula::and(all))
    }

    /// The type refinement `r` refines, with the type arguments `env` has.
    fn base_in(&self, r: &Refinement, env: Env) -> Option<Type> {
        let base = r.base.clone()?;
        let targs = match env {
            Env::Call(_, t) | Env::Fields(_, t) | Env::Post(_, _, t) => t,
            Env::Here | Env::Closed(_) => &[][..],
        };
        if targs.is_empty() {
            return Some(base);
        }
        let names: Vec<String> = targs.iter().map(|(n, _)| n.clone()).collect();
        let args: Vec<Type> = targs.iter().map(|(_, t)| t.clone()).collect();
        Some(
            self.cx
                .solved(&crate::types::Subst::new(&names, &args).apply(&base)),
        )
    }

    /// Refinement part `part`'s predicate, of each part of `val` it's of:
    /// of a variant's field, if `val` is that variant.
    fn part(&mut self, part: &Part, val: &Val, env: Env) -> Result<Formula, Failure> {
        // What every value at a position is (`targs`), which isn't a
        // formula of `val`'s parts: `predicate` and `need` say it.
        if part.carried {
            return Ok(Formula::True);
        }
        let mut all = Vec::new();
        for way in &part.ways {
            let mut guards = Vec::new();
            let mut v = val.clone();
            for &(variant, field) in way {
                let Val::Obj(o) = v else {
                    return Err(Failure::Unsupported);
                };
                let parts = self.parts.get(&o).ok_or(Failure::Unsupported)?;
                let n = i128::try_from(variant).expect("few variants");
                guards
                    .push(Formula::eq(&parts.tag, &Lin::constant(n)).ok_or(Failure::Unsupported)?);
                v = parts.fields[variant][field].clone();
            }
            let outer = std::mem::replace(&mut self.pred_types, part.scope.clone());
            let f = self.term(&part.pred, &v, env);
            self.pred_types = outer;
            let f = match f? {
                Val::Bool(f) => f,
                _ => return Err(Failure::Unsupported),
            };
            all.push(match guards.is_empty() {
                true => f,
                false => Formula::or([Formula::and(guards).not(), f]),
            });
        }
        Ok(Formula::and(all))
    }

    /// What `v`, a reference or box a predicate reads through, points to
    /// (`pointee`): but in an `old(..)`, of one below what's kept of what
    /// the function was given (`settled`), that it isn't known, which says
    /// more than that the predicate isn't in the logic.
    fn pointee_then(&mut self, v: Val) -> Result<Val, Failure> {
        let below = self.in_old && matches!(v, Val::Ref(_, Pointee::Unknown));
        match self.pointee(v) {
            Val::Other if below => Err(Failure::NotKept),
            v => Ok(v),
        }
    }

    fn term(&mut self, e: &Expr, binder: &Val, env: Env) -> Result<Val, Failure> {
        let int = |v: Val| match v {
            Val::Int(l) => Ok(l),
            _ => Err(Failure::Unsupported),
        };
        let boolean = |v: Val| match v {
            Val::Bool(f) => Ok(f),
            _ => Err(Failure::Unsupported),
        };
        Ok(match &e.kind {
            ExprKind::Int(n, _) => Val::Int(Lin::constant(i128::from(*n))),
            ExprKind::Char(c) => Val::Int(Lin::constant(i128::from(u32::from(*c)))),
            ExprKind::Bool(b) => Val::Bool(if *b { Formula::True } else { Formula::False }),
            ExprKind::Var(..) => match (
                self.cx.pred_names.get(&e.id).ok_or(Failure::Unsupported)?,
                env,
            ) {
                (PredName::Binder, _) => binder.clone(),
                (_, Env::Closed(c)) => c.names.get(&e.id).ok_or(Failure::Unsupported)?.clone(),
                (PredName::Param(i), Env::Call(args, _)) => {
                    args.get(*i).ok_or(Failure::Unsupported)?.clone()
                }
                (PredName::Param(i), Env::Post(_, Some(now), _)) => {
                    now.get(*i).ok_or(Failure::Unsupported)?.clone()
                }
                (PredName::Param(i), Env::Here | Env::Post(_, None, _)) => {
                    let id = *self.params.get(*i).ok_or(Failure::Unsupported)?;
                    self.read_place(&Place::local(id))
                }
                (PredName::Local(id), _) if self.in_entry => {
                    let i =
                        (self.params.iter().position(|p| p == id)).ok_or(Failure::Unsupported)?;
                    self.entry.get(i).ok_or(Failure::Unsupported)?.clone()
                }
                (PredName::Local(id), _) => self.read_place(&Place::local(*id)),
                (PredName::Field(j), Env::Fields(vals, _)) => {
                    vals.get(*j).ok_or(Failure::Unsupported)?.clone()
                }
                (PredName::Param(_), Env::Fields(..)) | (PredName::Field(_), _) => {
                    return Err(Failure::Unsupported);
                }
                (
                    PredName::Const(name),
                    Env::Call(_, args) | Env::Fields(_, args) | Env::Post(_, _, args),
                ) => match args.iter().find(|(p, _)| p == name) {
                    Some((_, t)) => self.length(&t.clone()),
                    None => self.length(&Type::Param(name.clone(), false)),
                },
                (PredName::Const(name), Env::Here) => {
                    self.length(&Type::Param(name.clone(), false))
                }
                (PredName::Item(symbol), _) => {
                    let symbol = symbol.clone();
                    self.const_item(&symbol)
                }
            },
            ExprKind::Unary(UnOp::Neg, x) => Val::Int(
                int(self.term(x, binder, env)?)?
                    .scale(-1)
                    .ok_or(Failure::ArithmeticLimit)?,
            ),
            ExprKind::Unary(UnOp::Not, x) => Val::Bool(boolean(self.term(x, binder, env)?)?.not()),
            // What a reference or box points to (docs/85-values-in-predicates.md).
            ExprKind::Unary(UnOp::Deref, x) => {
                let v = self.term(x, binder, env)?;
                self.pointee_then(v)?
            }
            // Two whole values, which are equal if they're the same value.
            ExprKind::Binary(op, l, r) if self.cx.info.measures.values.contains(&e.id) => {
                let (a, b) = (self.term(l, binder, env)?, self.term(r, binder, env)?);
                let same = self.value_eq(&a, &b);
                Val::Bool(match op {
                    BinOp::Ne => same.not(),
                    _ => same,
                })
            }
            ExprKind::Binary(op, l, r) => {
                let (a, b) = (self.term(l, binder, env)?, self.term(r, binder, env)?);
                self.logic_op(*op, a, b)?
            }
            // `least::<T>()` or `greatest::<T>()`, of the type `T` is where
            // the predicate is said.
            ExprKind::Call(_, args) if args.is_empty() => {
                let (greatest, t) = (self.cx.info.pred_bounds.get(&e.id))
                    .cloned()
                    .ok_or(Failure::Unsupported)?;
                let t = match env {
                    Env::Call(_, targs) | Env::Fields(_, targs) | Env::Post(_, _, targs) => {
                        let (names, types): (Vec<String>, Vec<Type>) =
                            targs.iter().cloned().unzip();
                        Subst::new(&names, &types).apply(&t)
                    }
                    Env::Here => t,
                    // A closed refinement is said where it was written:
                    // only of a type that's the same everywhere.
                    Env::Closed(_) => match t {
                        Type::Int(_) => t,
                        _ => return Err(Failure::Unsupported),
                    },
                };
                let (lo, hi) = self.range(&t).ok_or(Failure::Unsupported)?;
                Val::Int(if greatest { hi } else { lo })
            }
            // `old(x)`: `x` at the call; of a closed refinement, what its
            // names were then.
            ExprKind::Call(_, args) if args.len() == 1 => {
                let outer = std::mem::replace(&mut self.in_old, true);
                let v = match env {
                    Env::Post(old, _, targs) => self.term(&args[0], binder, Env::Call(old, targs)),
                    Env::Closed(_) => self.term(&args[0], binder, env),
                    // In a loop's invariant: what the function's parameters
                    // were at the call. Not a closure's, which has no entry
                    // of its own here.
                    Env::Here if self.closures == 0 && !self.in_entry => {
                        self.in_entry = true;
                        let v = self.term(&args[0], binder, env);
                        self.in_entry = false;
                        v
                    }
                    _ => Err(Failure::Unsupported),
                };
                self.in_old = outer;
                v?
            }
            // A field of what's named, through the `*`s the checker found:
            // of a struct, as every value of one is, in the logic, its
            // fields' values.
            ExprKind::Field(x, _) => {
                let (derefs, i) = *self.cx.pred_fields.get(&e.id).ok_or(Failure::Unsupported)?;
                let mut v = self.term(x, binder, env)?;
                for _ in 0..derefs {
                    v = self.pointee_then(v)?;
                }
                match v {
                    Val::Struct(_, mut vals) if i < vals.len() => vals.swap_remove(i),
                    _ => return Err(Failure::Unsupported),
                }
            }
            // A measure of what's named, through the `*`s the checker
            // found: the `&self` it's given is the last reference.
            ExprKind::MethodCall(x, ..) => {
                let (symbol, derefs) = self
                    .cx
                    .pred_measures
                    .get(&e.id)
                    .ok_or(Failure::Unsupported)?
                    .clone();
                let v = self.term(x, binder, env)?;
                let recv = self.autoref(v, derefs, Some(false));
                let (symbol, types) = self.pred_measure(e.id, &symbol, env);
                self.measure_with(&symbol, recv, types)
            }
            _ => return Err(Failure::Unsupported),
        })
    }

    /// Fails with `what` at `span` unless refinement `r` holds of `val`,
    /// with names from `env`: each of its parts, which the error names.
    fn need(
        &mut self,
        r: &Refinement,
        val: &Val,
        env: Env,
        span: Span,
        what: String,
    ) -> Result<(), Error> {
        if r.has_carried()
            && let Some(base) = self.base_in(r, env)
        {
            let decl = self.written_tree(val, &base);
            self.need_carried(r, val, &base, env, Some(&decl), span, &what)?;
            // Proved of the values at each position where nothing can
            // write, which never change: so it's known of them from here on,
            // as an empty list's elements, which have every refinement, do
            // once the list's declared as having one. Not where something
            // can (behind a `&mut`): there it would say what may be written.
            let mut proved = self.carried_tree(r, env);
            proved.retain(|(pos, _)| {
                !matches!(
                    self.type_at(&base, pos),
                    Some((_, crate::borrowck::regions::Variance::Inv)) | None
                )
            });
            self.assume_tree(val, &base, &proved);
        }
        self.need_parts(r, val, env, span, &|_, text| {
            format!("can't prove `{text}` for {what}")
        });
        Ok(())
    }

    /// As `need`, for a refinement with no carried parts, failing with the
    /// message `says` makes of the binder and predicate of the part that
    /// can't be proved.
    pub(super) fn need_parts(
        &mut self,
        r: &Refinement,
        val: &Val,
        env: Env,
        span: Span,
        says: &dyn Fn(&str, &str) -> String,
    ) {
        for part in &r.parts {
            if part.carried {
                continue;
            }
            let goal = self.part(part, val, env);
            let outcome = if !self.reachable {
                Ok(())
            } else {
                match &goal {
                    Ok(g) => self.proves(Some(g)),
                    Err(reason) => Err(*reason),
                }
            };
            let Err(reason) = outcome else {
                continue;
            };
            let failure = self.refused(reason, goal.as_ref().ok(), Some(val), &part.text());
            self.failed(failure.attach(Error::ty(span, says(&part.binder, &part.text()))));
            // Assumed from here on, as if it had been proved.
            for part in &r.parts {
                if !part.carried
                    && let Ok(g) = self.part(part, val, env)
                {
                    self.fact(g);
                }
            }
            return;
        }
    }

    /// `e`, that a refinement couldn't be proved, is reported, but checking
    /// goes on as if it had been: it's assumed from here on, as if proved,
    /// so no later failure is a consequence of this one, and each is worth
    /// saying (D1 of docs/62-t-chess-findings.md).
    pub(super) fn failed(&mut self, e: Error) {
        self.errors.push(e);
    }

    /// Fails at `span` unless the fields `vals` of a value of struct `t`
    /// have its refinements: all of them, or with `changed`, those about
    /// that field.
    fn need_fields(
        &mut self,
        t: &Type,
        vals: &[Val],
        changed: Option<usize>,
        span: Span,
    ) -> Result<(), Error> {
        let Some(fields) = self.refined_fields(t).map(std::borrow::Cow::into_owned) else {
            return Ok(());
        };
        let which: Vec<usize> = match changed {
            Some(i) => fields.about(i).collect(),
            None => (0..fields.refs.len()).collect(),
        };
        for j in which {
            let Some(r) = &fields.refs[j] else {
                continue;
            };
            let mut what = format!("field `{}` of `{}`", fields.names[j], fields.name);
            if let Some(i) = changed
                && i != j
            {
                what += &format!(", which names `{}`", fields.names[i]);
            }
            let args = self.adt_args(t);
            self.need(r, &vals[j], Env::Fields(vals, &args), span, what)?;
        }
        Ok(())
    }

    /// `v`, the function's result, at `span`, must have its refinement,
    /// and what the function leaves what `ensures` says. Both are about the
    /// parameters as they are here, and with `old(..)`, at the call.
    fn result(&mut self, v: Val, span: Span) -> Result<(), Error> {
        if self.closures > 0 {
            return Ok(());
        }
        let entry = self.entry.clone();
        // What may be written through it must be what its type declares.
        if let Some(id) = self.cx.current
            && let Type::Fn(sig) = &self.cx.fns[id.0].scheme.ty
        {
            let ret = self.cx.solved(&sig.ret);
            let declared = match &self.ret {
                Some((r, _)) if r.has_carried() => {
                    self.carried_tree(&r.clone(), Env::Post(&entry, None, &[]))
                }
                _ => Vec::new(),
            };
            let name = self.cx.fns[id.0].name.name.clone();
            let what = format!("the result of `{name}`");
            self.keep_inv(&v, &ret, &declared, &[], span, &what)?;
            self.opaque_result(&v, &ret, span, &name);
        }
        if let Some((r, name)) = self.ret.clone() {
            let what = match self.cx.current.is_some_and(|id| self.cx.fns[id.0].konst) {
                true => format!("the value of const `{name}`"),
                false => format!("the result of `{name}`"),
            };
            self.need(&r, &v, Env::Post(&entry, None, &[]), span, what)?;
        }
        if let Some((ensures, name)) = self.ensures.clone() {
            for r in &ensures {
                let what = format!("what `{name}` ensures");
                self.need(r, &Val::Other, Env::Post(&entry, None, &[]), span, what)?;
            }
        }
        Ok(())
    }

    /// `v`, with what each reference in it points to read now, `depth`
    /// references and structs deep, rather than when it's needed: what a
    /// function was given, which `old(..)` names. Deeper, what a reference
    /// points to isn't known: read later, it would be what's there then,
    /// which may have been written since. So the value mentions no place,
    /// and is what was there when it was settled, or unknown
    /// (retrospective 18: a reference left as it was below the depth made
    /// `old(*****a)` the value written after).
    fn settled(&mut self, v: Val, depth: usize) -> Val {
        let below = depth.saturating_sub(1);
        match v {
            Val::Ref(o, Pointee::Place(q)) if depth > 0 => {
                let to = self.read_place(&q);
                let to = self.settled(to, below);
                Val::Ref(o, Pointee::Val(Box::new(to)))
            }
            Val::Ref(o, Pointee::Place(_)) => Val::Ref(o, Pointee::Unknown),
            // What a box owns is a value already, but what it holds may
            // point to places.
            Val::Ref(o, Pointee::Val(to)) => {
                Val::Ref(o, Pointee::Val(Box::new(self.settled(*to, below))))
            }
            Val::Struct(o, vals) => {
                let vals = vals.into_iter().map(|v| self.settled(v, below)).collect();
                Val::Struct(o, vals)
            }
            v => v,
        }
    }

    /// The state to run each branch from.
    fn snapshot(&self) -> Snap {
        Snap {
            facts: self.facts.len(),
            cur: self.cur.clone(),
            objs: self.objs.clone(),
            reachable: self.reachable,
            declared: self.declared.len(),
            invalidated: self.invalidated.clone(),
        }
    }

    /// Goes back to `start`.
    fn restore(&mut self, start: &Snap) {
        self.facts.truncate(start.facts);
        self.cur = start.cur.clone();
        self.objs = start.objs.clone();
        self.reachable = start.reachable;
        self.declared.truncate(start.declared);
        self.invalidated = start.invalidated.clone();
    }

    /// Where paths `outcomes`, all from `start`, meet: what's known is
    /// that one of them was taken, and each place is whichever value the
    /// path taken gave it. A place a path gave a new value nothing's
    /// known of, or never read, is nothing known in that one. Of each of
    /// `values`, a type and the value each path gives it, in order, gives
    /// what it is after.
    fn join_with(
        &mut self,
        start: &Snap,
        outcomes: Vec<Outcome>,
        values: Vec<(Type, Vec<Val>)>,
    ) -> Vec<Val> {
        self.restore(start);
        let taken: Vec<bool> = outcomes.iter().map(|o| o.reachable).collect();
        let reached: Vec<Outcome> = outcomes.into_iter().filter(|o| o.reachable).collect();
        let values: Vec<(Type, Vec<Val>)> = (values.into_iter())
            .map(|(t, vals)| {
                let vals = vals.into_iter().zip(&taken).filter(|(_, k)| **k);
                (t, vals.map(|(v, _)| v).collect())
            })
            .collect();
        if reached.is_empty() {
            self.reachable = false;
            return values.iter().map(|(t, _)| self.unknown(t)).collect();
        }
        let in_scope: HashSet<NodeId> = self.declared.iter().copied().collect();
        if let [_] = &reached[..] {
            let o = reached.into_iter().next().expect("one");
            self.facts.extend(o.facts);
            self.cur = o.cur;
            self.cur.retain(|p, _| in_scope.contains(&p.root));
            self.objs = o.objs;
            self.objs.retain(|p, _| in_scope.contains(&p.root));
            self.invalidated = o.invalidated;
            return values.into_iter().map(|(_, mut v)| v.remove(0)).collect();
        }
        // A place is the same object after, if every branch left it so;
        // else it's one nothing's known of.
        let mut objs = reached[0].objs.clone();
        objs.retain(|p, o| {
            in_scope.contains(&p.root) && reached.iter().all(|r| r.objs.get(p) == Some(o))
        });
        let mut places: Vec<&Place> = (reached.iter())
            .flat_map(|o| o.cur.keys())
            .filter(|p| in_scope.contains(&p.root))
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        places.sort();
        let mut cur = HashMap::new();
        let mut new: Vec<(Var, Vec<Option<Var>>)> = Vec::new();
        for p in places {
            let vars: Vec<Option<Var>> = reached.iter().map(|o| o.cur.get(p).copied()).collect();
            match vars[0] {
                Some(v) if vars.iter().all(|w| *w == Some(v)) => {
                    cur.insert(p.clone(), v);
                }
                _ => {
                    let had = vars.iter().flatten().next().expect("in one");
                    let n = self.fresh(self.kinds[*had as usize].clone());
                    cur.insert(p.clone(), n);
                    // A branch that never read the local, since a loop's
                    // head forgot it, says nothing of the value after; but
                    // every value it's had has its refinement, which each
                    // write proved, so the one after does too, on every
                    // branch (lemma J3 of docs/61-proof-search.md). Not of a
                    // local declared with no value: on a branch where it
                    // still has none, nothing has its refinement.
                    if vars.iter().any(Option::is_none)
                        && p.path.is_empty()
                        && !self.unset.contains(&p.root)
                    {
                        let now = self.var(n);
                        self.assume_invariant(p.root, &now);
                    }
                    new.push((n, vars));
                }
            }
        }
        // Which branch was taken, as a variable of its own, `sel`: the
        // joined fact below says `sel == i` in branch `i`'s case and in no
        // other, so `sel == i` implies branch `i`'s facts (lemma J1 of
        // docs/61-proof-search.md). What's said of positions of each
        // branch's objects is said, under that condition, of the one after
        // (`targs`): of a reference, what may be written through it is
        // whichever place's that branch's points to. The condition is the
        // one atom, never a copy of the branch's facts, which nested joins
        // would copy again at each level, doubling what's known each time.
        let last = Lin::constant(reached.len() as i128 - 1);
        let sel = self.fresh(Kind::Int(Lin::constant(0), last));
        let guards: Vec<Formula> = (0..reached.len())
            .map(|i| {
                Formula::eq(&Lin::var(sel), &Lin::constant(i as i128)).expect("a small constant")
            })
            .collect();
        let mut tree_joins: Vec<(Obj, Type, Vec<Option<Obj>>)> = Vec::new();
        // A place each branch left a different object at is a new one, of
        // which each measure every branch knows of its object is, in each
        // case, what it was of that branch's: a measure is a function of
        // the value.
        //
        // A branch with no object there, as one that never read the place
        // while another did (the left of an `||` that's true), says nothing
        // of it in its case: what's declared there, below, is said of the
        // one after, as a read there would. The place's object after is then
        // still one some branch knows things of, which a place dropped would
        // lose (retrospective 23), as a local's value is (`new`, above). Not
        // the object a read there would have made at the start: what's
        // above it may have changed on the branch, as a reference that
        // `*q` reads through, rebound, which a read at the start would say
        // what's behind the old one of.
        let mut joined: Vec<(Val, Vec<Option<Val>>)> = Vec::new();
        let mut differ: Vec<Place> = (reached.iter())
            .flat_map(|r| r.objs.keys())
            .filter(|p| in_scope.contains(&p.root) && !objs.contains_key(*p))
            .cloned()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        differ.sort();
        let mut partial: Vec<Place> = Vec::new();
        for p in &differ {
            let t = self.place_ty(p);
            let each: Vec<Option<Obj>> = reached.iter().map(|r| r.objs.get(p).copied()).collect();
            if each.contains(&None) {
                partial.push(p.clone());
            }
            let mut symbols: Vec<String> = (self.measured.keys())
                .filter(|(o, _)| each.contains(&Some(*o)))
                .map(|(_, m)| m.clone())
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            symbols.sort();
            let o = self.new_obj();
            for m in symbols {
                let vals: Vec<Option<Val>> = (each.iter())
                    .map(|b| b.and_then(|b| self.measured.get(&(b, m.clone())).cloned()))
                    .collect();
                if !(vals.iter().flatten()).all(|v| matches!(v, Val::Int(_) | Val::Bool(_))) {
                    continue;
                }
                let v = self.measure_fresh(&m);
                self.measured.insert((o, m), v.clone());
                joined.push((v, vals));
            }
            // An enum's parts are what they were in each branch's.
            if (each.iter()).all(|b| b.is_some_and(|b| self.parts.contains_key(&b))) {
                self.enum_parts(o, &t, None);
                let vals = each.iter().map(|b| b.map(Val::Obj)).collect();
                joined.push((Val::Obj(o), vals));
            }
            tree_joins.push((o, t, each));
            objs.insert(p.clone(), o);
        }
        let results: Vec<Val> = values.iter().map(|(t, _)| self.unknown(t)).collect();
        for (o, t, each) in tree_joins {
            self.join_trees(o, &t, &each, &guards);
        }
        for (result, (t, vals)) in results.iter().zip(&values) {
            self.join_values(result, t, vals, &guards);
        }
        let mut cases = Vec::new();
        for (i, o) in reached.into_iter().enumerate() {
            for event in o.invalidated {
                if !self.invalidated.contains(&event) {
                    self.invalidated.push(event);
                }
            }
            let mut parts = o.facts;
            parts.push(guards[i].clone());
            for (result, (_, vals)) in results.iter().zip(&values) {
                parts.extend(self.same(result, &vals[i]));
            }
            for (n, vars) in &new {
                if let Some(v) = vars[i] {
                    parts.extend(equal(&self.var(*n), &self.var(v)));
                }
            }
            for (v, vals) in &joined {
                if let Some(b) = &vals[i] {
                    parts.extend(self.same(v, b));
                }
            }
            cases.push(Formula::and(parts));
        }
        self.fact(Formula::or(cases));
        self.cur = cur;
        self.objs = objs;
        // What's declared at a place some branch had no object at, of its
        // value after, which a read there would have assumed in that
        // branch: of its fields too, which are joined apart from it.
        for p in partial {
            let t = self.place_ty(&p);
            let v = self.read_obj(&p, &t);
            self.assume_declared(&p, &t, &v);
        }
        results
    }

    /// That `a` and `b` are equal, as far as the logic can say: `equal`,
    /// and of enums' values, their parts (see `Parts`), which are
    /// functions of the value.
    fn same(&mut self, a: &Val, b: &Val) -> Vec<Formula> {
        let mut out = match (a, b) {
            (Val::Obj(x), Val::Obj(y)) => {
                let (Some(p), Some(q)) = (self.parts.get(x).cloned(), self.parts.get(y).cloned())
                else {
                    return self.same_measures(*x, *y);
                };
                let mut out: Vec<Formula> = Formula::eq(&p.tag, &q.tag).into_iter().collect();
                for (f, g) in p.fields.iter().zip(&q.fields) {
                    for (a, b) in f.iter().zip(g) {
                        out.extend(self.same(a, b));
                    }
                }
                out
            }
            (Val::Struct(_, a), Val::Struct(_, b)) => {
                let mut out = Vec::new();
                for (a, b) in a.iter().zip(b) {
                    out.extend(self.same(a, b));
                }
                out
            }
            _ => equal(a, b),
        };
        if let (
            Val::Obj(x) | Val::Struct(x, _) | Val::Ref(x, _),
            Val::Obj(y) | Val::Struct(y, _) | Val::Ref(y, _),
        ) = (a, b)
        {
            out.extend(self.same_measures(*x, *y));
        }
        out
    }

    /// That objects `x` and `y`, which are equal, have the same measures:
    /// each `y` has, which `x` then has, as a measure is a function of the
    /// value (a slice's, of the reference).
    fn same_measures(&mut self, x: Obj, y: Obj) -> Vec<Formula> {
        if x == y {
            return Vec::new();
        }
        let mut symbols: Vec<String> = (self.measured.keys())
            .filter(|(o, _)| *o == y)
            .map(|(_, m)| m.clone())
            .collect();
        symbols.sort();
        let mut out = Vec::new();
        for m in symbols {
            let w = self.measured[&(y, m.clone())].clone();
            let v = match self.measured.get(&(x, m.clone())) {
                Some(v) => v.clone(),
                None => {
                    let v = self.measure_fresh(&m);
                    self.measured.insert((x, m), v.clone());
                    v
                }
            };
            out.extend(equal(&v, &w));
        }
        out
    }

    /// The head of a loop at `span` that changes `changed`, with invariant
    /// `inv`, from the paths into it from outside: the invariant holds as
    /// the loop starts; then each place the loop may change is forgotten,
    /// but for the measures its frame keeps (`frames`, from `frames_of`),
    /// and the invariant is assumed of them.
    fn loop_start(
        &mut self,
        changed: &[Invalidation],
        frames: &[(Place, Vec<String>)],
        inv: Vec<Expr>,
        span: Span,
    ) -> Result<(), Error> {
        let inv: Vec<Refinement> = inv.into_iter().map(Refinement::whole).collect();
        for r in &inv {
            let span = r.parts[0].pred.span;
            let what = "the loop's invariant, as the loop starts".to_string();
            self.need(r, &Val::Other, Env::Here, span, what)?;
        }
        self.forget(changed, frames, span, !inv.is_empty());
        for r in &inv {
            if let Some(f) = self.pred(r, &Val::Other, Env::Here) {
                self.fact(f);
            }
        }
        Ok(())
    }

    /// Each place the loop may change has a value nothing's known of but
    /// its refinements, and the measures `frames` says the loop keeps of
    /// it: those are what they were. Keep why its entry facts cannot be
    /// assumed.
    fn forget(
        &mut self,
        changes: &[Invalidation],
        frames: &[(Place, Vec<String>)],
        loop_span: Span,
        invariant: bool,
    ) {
        let kept = self.measures_now(frames);
        for change in changes {
            self.invalidate_loop(change, loop_span, invariant);
            self.kill(change.place());
        }
        self.measures_kept(kept);
    }

    /// The value of each measure `frames` names of its place, now: before
    /// what changes the place, which keeps them (`measures_kept`).
    fn measures_now(&mut self, frames: &[(Place, Vec<String>)]) -> Vec<(Place, String, Was)> {
        let mut kept = Vec::new();
        for (p, measures) in frames {
            for m in measures {
                // What an iterator gives, kept as its measures are: every
                // change is a call of its protocol (lemma I5 of
                // docs/82-item-invariants.md).
                if m == items::ITEMS {
                    if let Some(g) = self.items_at(p) {
                        kept.push((p.clone(), m.clone(), Was::Items(g)));
                    }
                    continue;
                }
                let recv = Val::Ref(self.new_obj(), Pointee::Place(p.clone()));
                kept.push((p.clone(), m.clone(), Was::Measure(self.measure(m, recv))));
            }
        }
        kept
    }

    /// Each measure in `kept` of its place is what it was
    /// (`measures_now`): what changed the place since kept it.
    fn measures_kept(&mut self, kept: Vec<(Place, String, Was)>) {
        for (p, m, before) in kept {
            let before = match before {
                Was::Measure(v) => v,
                Was::Items(g) => {
                    self.keep_items(&p, g);
                    continue;
                }
            };
            let recv = Val::Ref(self.new_obj(), Pointee::Place(p));
            let now = self.measure(&m, recv);
            for f in equal(&now, &before) {
                self.fact(f);
            }
        }
    }

    /// The measures a loop keeps of each place it changes, `changed`:
    /// its *frame*. Of the loop's `changes`, each a place changed with
    /// the measures of places in it the change keeps (`Keeps`): nothing,
    /// for an assignment; for a place lent straight to a call-scoped
    /// `&mut`, the measures the call keeps of it (`keeps_at`); for one a
    /// closure captures, those its body keeps of each place in it
    /// (`closure_frames`). A measure of place `p` is kept if every change
    /// in the loop to `p`, to a place in it, or to one it's in, keeps it
    /// of `p`. By induction on how many times round the loop has been, at
    /// the head, and anywhere in the body, the measure is what it was
    /// before the loop: each change since was one keeping it, which
    /// nothing else could see or write `p` during (it's lent, and the
    /// borrow checker lets nothing else have it while it is), and a
    /// measure is of the value alone (lemma F1 of docs/52-loop-frames.md).
    /// The same of a closure's body, by induction on how many times it's
    /// run (lemma F2 of docs/69-loans.md). And of what an iterator gives,
    /// kept as if a measure, `items::ITEMS`, by a call of its protocol or
    /// of a function generic in it given no other: what it leaves there
    /// gives what the iterator did (lemmas I1, I3, I5 of
    /// docs/82-item-invariants.md).
    fn frames_of(
        &mut self,
        changes: &[(Place, Keeps)],
        changed: &[Invalidation],
    ) -> Vec<(Place, Vec<String>)> {
        let mut places: Vec<&Place> = changed.iter().map(|c| c.place()).collect();
        places.sort();
        places.dedup();
        let mut frames = Vec::new();
        let none = Vec::new();
        for p in places {
            let mut kept: Option<Vec<String>> = None;
            for (q, keeps) in changes {
                if !q.within(p) && !p.within(q) {
                    continue;
                }
                let keeps = (keeps.iter().find(|(f, _)| f == p)).map_or(&none, |(_, ms)| ms);
                kept = Some(match kept {
                    None => keeps.clone(),
                    Some(k) => k.into_iter().filter(|m| keeps.contains(m)).collect(),
                });
            }
            if let Some(k) = kept.filter(|k| !k.is_empty()) {
                frames.push((p.clone(), k));
            }
        }
        frames
    }

    /// The measures of what a call of `symbol` (resolved) at type
    /// arguments `targs`, with arguments of types `tys` (`None` for one
    /// whose type isn't known), lends its argument `i` to a call-scoped
    /// `&mut` its postconditions say it leaves as they were, for every
    /// value of its other arguments: the postconditions are assumed of new
    /// objects for what's behind the `&mut` before and after, and new
    /// values for the other arguments, which nothing's known of, and each
    /// measure they ask of what's there after must be proved equal to the
    /// one before. Those are what any call it makes at any time keeps:
    /// what the callee proved, and the variables here are new, so what's
    /// known here says nothing of them.
    fn keeps_at(
        &mut self,
        symbol: &str,
        targs: Vec<Type>,
        tys: &[Option<Type>],
        i: usize,
    ) -> Option<Vec<String>> {
        // With what laws of it say (docs/88-iterator-laws.md).
        let sig = self.with_laws(self.cx.refined.get(symbol).cloned(), symbol, &targs)?;
        if !sig.scoped.get(i).copied().unwrap_or(false) || sig.ensures.is_empty() {
            return None;
        }
        let targs: Vec<(String, Type)> = (sig.type_params.iter().cloned()).zip(targs).collect();
        let (before, after) = (self.new_obj(), self.new_obj());
        let behind =
            |w: &mut Self, o: Obj| Val::Ref(w.new_obj(), Pointee::Val(Box::new(Val::Obj(o))));
        let mut old = Vec::new();
        let mut now = Vec::new();
        for (j, t) in tys.iter().enumerate() {
            if j == i {
                old.push(behind(self, before));
                now.push(behind(self, after));
            } else {
                let v = match t {
                    None => Val::Other,
                    Some(t) => self.unknown(t),
                };
                old.push(v.clone());
                now.push(v);
            }
        }
        let start = self.facts.len();
        let reachable = std::mem::replace(&mut self.reachable, true);
        for r in &sig.ensures {
            if let Some(f) = self.pred(r, &Val::Other, Env::Post(&old, Some(&now), &targs)) {
                self.fact(f);
            }
        }
        let asked: Vec<(String, Val)> = (self.measured.iter())
            .filter(|((o, _), _)| *o == after)
            .map(|((_, m), v)| (m.clone(), v.clone()))
            .collect();
        let mut kept = Vec::new();
        for (m, v) in asked {
            if self.cx.measures[&m].unsized_self {
                continue;
            }
            let recv = behind(self, before);
            let was = self.measure(&m, recv);
            let same = equal(&v, &was);
            if !same.is_empty() && same.iter().all(|f| self.proves(Some(f)).is_ok()) {
                kept.push(m);
            }
        }
        self.facts.truncate(start);
        self.reachable = reachable;
        kept.sort();
        Some(kept)
    }

    /// `l op r`, an operator at node `site` on integers of type `ty`:
    /// proves it can't panic if it can, and gives its value, which it has
    /// if it didn't panic.
    fn arith(&mut self, site: NodeId, op: BinOp, l: Val, r: Val, ty: &Type) -> Val {
        if op.bitwise() {
            return self.bits(site, op, l, r, ty);
        }
        let (Val::Int(a), Val::Int(b), Some((min, max))) = (l, r, self.range(ty)) else {
            if self.reachable {
                self.operator_proof(
                    site,
                    None,
                    Failure::Unsupported,
                    &format!("`{op}` must be safe for `{ty}`"),
                );
            }
            return self.unknown(ty);
        };
        let in_range = |l: &Lin| Some(Formula::and([Formula::le(&min, l)?, Formula::le(l, &max)?]));
        // Why the value isn't in the logic, if it isn't: a product of
        // three variables isn't, nor a number too big for it.
        let mut missing = Failure::ArithmeticLimit;
        let (value, goal) = match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul => {
                let value = match op {
                    BinOp::Add => a.add(&b),
                    BinOp::Sub => a.sub(&b),
                    _ => logic::times(&a, &b, &mut self.kinds)
                        .map_err(|f| missing = f)
                        .ok(),
                };
                let goal = value.as_ref().and_then(in_range);
                (value, goal)
            }
            // Not by zero, nor the least value by -1. Whatever else is
            // divided fits: the quotient is no further from 0 than what's
            // divided, but for the least value of a signed type by -1, which
            // in each is one past its greatest. So this suffices of every
            // integer type, and so of a type parameter's, though the logic
            // knows of none of them what its greatest value is, but that
            // it's at least -1 minus its least: it holds in every one.
            _ => {
                let goal = (|| {
                    let zero = Formula::eq(&b, &Lin::constant(0))?;
                    let overflow = Formula::and([
                        Formula::eq(&a, &min)?,
                        Formula::eq(&b, &Lin::constant(-1))?,
                    ]);
                    Some(Formula::and([zero.not(), overflow.not()]))
                })();
                (None, goal)
            }
        };
        let condition = if matches!(op, BinOp::Div | BinOp::Rem) {
            format!("the divisor must be nonzero and `{op}` must not overflow `{ty}`")
        } else {
            format!("the result of `{op}` must fit in `{ty}`")
        };
        let one = Some(1);
        self.counting = match op {
            BinOp::Add if a.as_constant() == one || b.as_constant() == one => Some(true),
            BinOp::Sub if b.as_constant() == one => Some(false),
            _ => None,
        };
        self.operator_proof(site, goal, missing, &condition);
        self.counting = None;
        match value {
            Some(v) => Val::Int(v),
            // By a constant, what a predicate's `/` or `%` is (`divide`).
            None if let Some(v) = b.as_constant().and_then(|k| self.divide(op, &a, k)) => {
                Val::Int(v)
            }
            None => {
                let result = self.unknown(ty);
                if let Val::Int(q) = &result
                    && op == BinOp::Rem
                    && let Some(f) = remainder(&a, &b, q)
                {
                    self.fact(f);
                } else if let Val::Int(q) = &result
                    && op == BinOp::Div
                    && let Some(f) = self.quotient(&a, &b, q)
                {
                    self.fact(f);
                }
                result
            }
        }
    }

    /// What `q = a / b` says of `q · b`, for a divisor that isn't a
    /// constant (`divide` has those), when the signs of `a` and `b` are
    /// known here: it's within one `b` of `a`, on the side of zero, as
    /// division rounds towards zero. `a = q·b + r`, where `r` has the sign
    /// of `a` and is smaller than `b`: for `a >= 0` and `b > 0`, `q·b <= a
    /// <= q·b + b - 1`. A product: what the logic knows of it is in
    /// `logic::lemmas`.
    fn quotient(&mut self, a: &Lin, b: &Lin, q: &Lin) -> Option<Formula> {
        let zero = Lin::constant(0);
        let a_sign = if self.proves(Formula::le(&zero, a).as_ref()).is_ok() {
            1
        } else if self.proves(Formula::le(a, &zero).as_ref()).is_ok() {
            -1
        } else {
            return None;
        };
        let b_sign = if self.proves(Formula::lt(&zero, b).as_ref()).is_ok() {
            1
        } else if self.proves(Formula::lt(b, &zero).as_ref()).is_ok() {
            -1
        } else {
            return None;
        };
        let qb = logic::times(q, b, &mut self.kinds).ok()?;
        // |r| <= |b| - 1, as a sum: b - 1 when b > 0, -b - 1 when b < 0.
        let most = b.scale(b_sign)?.plus(-1)?;
        // q has the sign of a·b, or is 0.
        let q_sign = if a_sign == b_sign {
            Formula::le(&zero, q)?
        } else {
            Formula::le(q, &zero)?
        };
        Some(if a_sign > 0 {
            // q·b <= a <= q·b + |b| - 1
            Formula::and([
                q_sign,
                Formula::le(&qb, a)?,
                Formula::le(a, &qb.add(&most)?)?,
            ])
        } else {
            // q·b - |b| + 1 <= a <= q·b
            Formula::and([
                q_sign,
                Formula::le(&qb.sub(&most)?, a)?,
                Formula::le(a, &qb)?,
            ])
        })
    }

    /// `l op r` for a bitwise operator or a shift at node `site`, on
    /// integers of type `ty`. Only `<<` can panic: by a constant it's
    /// multiplying, so linear, and proved not to as `*` is; by anything
    /// else it isn't proved. The others aren't linear, but for `>>` by a
    /// constant, so their result is a new value, of which the logic knows
    /// what `bitwise` says.
    fn bits(&mut self, site: NodeId, op: BinOp, l: Val, r: Val, ty: &Type) -> Val {
        let (Val::Int(a), Val::Int(b)) = (l, r) else {
            return self.unknown(ty);
        };
        if op == BinOp::Shl {
            let shifted = b
                .as_constant()
                .filter(|k| (0..=MAX_SHIFT).contains(k))
                .and_then(|k| a.scale(1 << k));
            let Some(v) = shifted else {
                if self.reachable {
                    let reason = if b
                        .as_constant()
                        .is_some_and(|k| (0..=MAX_SHIFT).contains(&k))
                    {
                        Failure::ArithmeticLimit
                    } else {
                        Failure::Unsupported
                    };
                    self.operator_proof(
                        site,
                        None,
                        reason,
                        "the shifted value must fit in its integer type",
                    );
                }
                return self.unknown(ty);
            };
            let goal = self.fits(&v, ty);
            self.operator_proof(
                site,
                goal,
                Failure::ArithmeticLimit,
                &format!("the shifted value must fit in `{ty}`"),
            );
            return Val::Int(v);
        }
        let result = self.unknown(ty);
        if let Val::Int(q) = &result
            && let Some(f) = bitwise(op, &a, &b, q)
        {
            self.fact(f);
        }
        result
    }

    /// That `v` is a value of `ty`, if it's known to be, as a goal: for
    /// `-x` and `x as T`, whose values are what's in ℤ.
    fn fits(&mut self, v: &Lin, ty: &Type) -> Option<Formula> {
        let (min, max) = self.range(ty)?;
        Some(Formula::and([Formula::le(&min, v)?, Formula::le(v, &max)?]))
    }

    /// `sig`, of function `symbol` called at type arguments `targs`, with
    /// what each law of the method it is promises, if its `Self` implements
    /// the law's trait here (lemma L1 of docs/88-iterator-laws.md): the
    /// impl's method monomorphisation runs was checked to keep it.
    pub(super) fn with_laws(
        &self,
        sig: Option<RefinedSig>,
        symbol: &str,
        targs: &[Type],
    ) -> Option<RefinedSig> {
        let Some(posts) = self.cx.law_posts.get(symbol) else {
            return sig;
        };
        if self.instance.is_some() {
            return sig;
        }
        // What `Self` is: the first type argument of a trait's method, or
        // an impl's type at its type arguments.
        let this = match (self.cx.traits.impls.iter())
            .find(|d| d.methods.iter().any(|(_, s)| s == symbol))
        {
            Some(d) => {
                let n = d.params.as_slice().len().min(targs.len());
                Subst::new(&d.params.as_slice()[..n], &targs[..n]).apply(&d.self_ty)
            }
            None => targs.first()?.clone(),
        };
        let this = self.cx.solved(&this);
        let mut sig = sig;
        for p in posts {
            if !self.implements(&this, &p.tr)
                || laws::from_contract(&self.cx.traits, &this, &p.tr, symbol)
            {
                continue;
            }
            let s = sig.get_or_insert_with(|| self.cx.fresh_sig(symbol));
            if let Some(r) = &p.ret {
                match &mut s.ret {
                    Some(mine) => mine.parts.extend(r.parts.iter().cloned()),
                    None => s.ret = Some(r.clone()),
                }
            }
            s.ensures.extend(p.ensures.iter().cloned());
        }
        sig
    }

    /// The function a call of `symbol` at type arguments `targs` calls
    /// (`Checker::callee_at`).
    fn callee_at(&self, symbol: &str, targs: Vec<Type>) -> (String, Vec<Type>) {
        self.cx.callee_at(symbol, targs)
    }

    /// The value of length `n`: a `Nat`'s number, or a const parameter's
    /// variable, one for the whole function, as the caller picks it once;
    /// or a const item's value, if it's known, and else a variable of its
    /// own the same way.
    fn length(&mut self, n: &Type) -> Val {
        let usize = Type::Int(crate::types::IntTy::Usize);
        match n {
            Type::Nat(k) => Val::Int(Lin::constant(i128::from(*k))),
            Type::Const(symbol) => self.const_item(symbol),
            Type::Param(name, _) => {
                if let Some(v) = self.consts.get(name) {
                    return v.clone();
                }
                let v = self.unknown(&usize);
                self.consts.insert(name.clone(), v.clone());
                v
            }
            _ => self.unknown(&usize),
        }
    }

    /// The value of const `symbol`, wherever it's named, in a body, a
    /// length or a predicate: what's known of it (`Known`), or else one
    /// variable for the whole function, of the const's type, of which what
    /// its type's refinement says holds.
    fn const_item(&mut self, symbol: &str) -> Val {
        match self.cx.const_values.get(symbol) {
            Some(Known::Int(k)) => return Val::Int(Lin::constant(*k)),
            Some(Known::Bool(true)) => return Val::Bool(Formula::True),
            Some(Known::Bool(false)) => return Val::Bool(Formula::False),
            None => {}
        }
        // Not a name a const parameter can have.
        let key = format!("const {symbol}");
        if let Some(v) = self.consts.get(&key) {
            return v.clone();
        }
        let ty = match self
            .cx
            .fns
            .iter()
            .find(|f| f.symbol == symbol)
            .map(|f| &f.scheme.ty)
        {
            Some(Type::Fn(sig)) => (*sig.ret).clone(),
            _ => return Val::Other,
        };
        let v = self.unknown(&ty);
        // It holds everywhere in the function, not only on the path where
        // the const is first named, which a branch would forget.
        if let Some(r) = self.cx.refined.get(symbol).and_then(|s| s.ret.clone())
            && let Some(f) = self.pred(&r, &v, Env::Post(&[], None, &[]))
        {
            self.laws.push(f);
        }
        self.consts.insert(key, v.clone());
        v
    }

    /// What struct type `t`'s type parameters are, by name.
    fn adt_args(&self, t: &Type) -> Vec<(String, Type)> {
        match t {
            Type::Adt(symbol, _, args) => match self.cx.adts.get(symbol) {
                Some(d) => d.params.iter().cloned().zip(args.iter().cloned()).collect(),
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Fails if `e`, which names function `symbol` but doesn't call it,
    /// names one with refined parameters.
    fn as_value(&self, symbol: &str, span: Span) -> Result<(), Error> {
        if symbol == crate::check::GPU_PTX {
            return Err(Error::ty(
                span,
                "`core::gpu::ptx` can only be called, not used as a value: it's the PTX of the \
                 kernels of the package that calls it",
            ));
        }
        let Some(sig) = self.cx.refined.get(symbol) else {
            return Ok(());
        };
        if let Some(i) = sig.params.iter().position(Option::is_some) {
            return Err(Error::ty(
                span,
                format!(
                    "`{}` can't be used as a value: its parameter `{}` has a refinement, which \
                     a call through a value wouldn't check",
                    sig.name, sig.names[i]
                ),
            ));
        }
        Ok(())
    }

    /// A call at `site`, with arguments whose values are `vals` (the
    /// receiver first, for a method) at `places`: checks its refined
    /// parameters, and gives its result, and what it has yet to give once
    /// what it's lent is forgotten (`post_now`).
    fn call_at(
        &mut self,
        site: &CallAt,
        vals: Vec<Val>,
        places: Vec<Option<Place>>,
    ) -> Result<(Val, Post), Error> {
        let ty = site.ty.clone();
        let resolved = site.resolved.clone();
        let symbol = resolved.as_ref().map(|(s, _)| s.as_str());
        let sig = symbol.and_then(|s| self.cx.refined.get(s)).cloned();
        let sig = match &resolved {
            Some((s, targs)) => self.with_laws(sig, s, targs),
            None => sig,
        };
        let targs: Vec<(String, Type)> = match (&sig, &resolved) {
            (Some(sig), Some((_, targs))) => {
                sig.type_params.iter().cloned().zip(targs.clone()).collect()
            }
            _ => Vec::new(),
        };
        if let Some(sig) = &sig {
            for (i, r) in sig.params.iter().enumerate() {
                if let (Some(r), Some(span)) = (r, site.spans.get(i))
                    && let Some(r) = r.ways_only()
                {
                    let what = format!("argument `{}` of `{}`", sig.names[i], sig.name);
                    self.need(&r, &vals[i], Env::Call(&vals, &targs), *span, what)?;
                }
            }
        }
        if let Some(n) = site.at {
            self.cut_effects(n, sig.as_ref(), &vals, &targs);
        }
        if let (Some(s), Some(sig)) = (symbol, &sig) {
            self.goes_down_to(s, sig, &vals, &targs, site.span);
        }
        // A call through a value: nothing keeps what's at an invariant
        // position of what it's given, so nothing may be declared there.
        if resolved.is_none() && self.reachable {
            for (j, t) in site.tys.iter().enumerate() {
                let (Some(v), p) = (vals.get(j), places.get(j).cloned().flatten()) else {
                    continue;
                };
                let written = match &p {
                    Some(p) => targs::under(&self.place_decl(p), 0),
                    None => self.written_tree(v, t),
                };
                if self.declared_inv(t, &written) {
                    return Err(Error::ty(
                        site.spans[j],
                        format!(
                            "can't give `{}` to a call through a value: what's behind it has \
                             refinements of type arguments, which the call could write past",
                            site.texts.get(j).map_or("it", |t| t.as_str())
                        ),
                    ));
                }
            }
        }
        // Refinements of type arguments: what the call needs of them, and
        // says of its result and of what it's lent (`targs`).
        let trees = match &resolved {
            Some((s, t)) if self.reachable => self.call_trees(
                s,
                t,
                sig.as_ref(),
                &vals,
                &places,
                &site.spans,
                &site.coerced,
                site.span,
            )?,
            _ => targs::CallTrees::default(),
        };
        if ty == Type::Never {
            self.reachable = false;
        }
        // A measure is what it measures.
        if let Some(s) = symbol
            && self.cx.measures.contains_key(s)
            && let Some(recv) = vals.first()
        {
            let post = Post {
                name: String::new(),
                sig: None,
                old: Vec::new(),
                scoped: Vec::new(),
                targs: Vec::new(),
                result: Val::Other,
                ret: Type::Unit,
                lent: Vec::new(),
            };
            // What its body's type parameters are here: the call's type
            // arguments, its impl's first.
            let types = (resolved.as_ref()).and_then(|(_, args)| {
                let names = self.cx.scheme_of(s)?.params.as_slice();
                (names.len() == args.len()).then(|| Rc::new(Subst::new(names, args)))
            });
            return Ok((self.measure_with(s, recv.clone(), types), post));
        }
        let mut result = self.unknown(&ty);
        if let Some(s) = symbol
            && self.reachable
        {
            result = self.free_theorems(s, &vals, result);
        }
        self.assume_tree(&result, &ty, &trees.result);
        // An iterator, or an adapter of it, given back by code generic in
        // it: what it gives (docs/82-item-invariants.md).
        if let Some((s, t)) = &resolved
            && self.reachable
        {
            self.make_items(s, t, &vals, &result, &ty);
        }
        // What the two intrinsics that say how big an integer type is give.
        if let (Some(f @ ("core::num::least" | "core::num::greatest")), Val::Int(v)) =
            (symbol, &result)
            && let Some((lo, hi)) = self.range(&ty)
            && let Some(f) = Formula::eq(v, if f.ends_with("least") { &lo } else { &hi })
        {
            self.fact(f);
        }
        // What it ensures, and its result's refinement, are about what it
        // leaves behind what it's lent, which is learned once that's
        // forgotten, where it returns (`Walk::post`); and about the
        // arguments as they are now, which are kept.
        // A law's signature says it too, of a trait's method that has none
        // (`with_laws`).
        let scoped = match (&sig, symbol) {
            (Some(sig), _) => sig.scoped.clone(),
            (None, Some(s)) => self.cx.scoped_params(s),
            (None, None) => Vec::new(),
        };
        let scoped: Vec<Option<Place>> = places
            .into_iter()
            .enumerate()
            .map(|(i, p)| p.filter(|_| scoped.get(i) == Some(&true)))
            .collect();
        // The struct a field lent is in is whole until now, so it has its
        // refinements: what's known of its other fields, which the call
        // can't change, proves them again after.
        for p in scoped.iter().flatten() {
            for (q, _) in self.constrained_around(p) {
                let t = self.place_ty(&q);
                self.fields_of(&q, &t);
            }
        }
        let old = match sig.is_some() {
            true => vals
                .into_iter()
                .map(|v| self.settled(v, ENTRY_DEPTH))
                .collect(),
            false => Vec::new(),
        };
        let name = match symbol {
            Some(s) => s.rsplit("::").next().unwrap_or(s).to_string(),
            None => "the function".to_string(),
        };
        let post = Post {
            name,
            sig,
            old,
            scoped,
            targs,
            result: result.clone(),
            ret: ty.clone(),
            lent: trees.lent,
        };
        Ok((result, post))
    }

    /// `result`, what a call of function `symbol` with arguments `vals`
    /// gives, with what its free type parameters say of it (lemma P1 of
    /// docs/55-free-theorems.md): each value of one in it is one of those
    /// in the arguments, of the variants they're of. So each part of
    /// `result` a way gets to, if it's there, is one of the parts the
    /// arguments' ways get to that are there: the one, if there's one,
    /// which it then is, as an object is one value; and none if there's
    /// none, so it isn't there. If a part of an argument can't be followed,
    /// nothing is said of the parts of the result it could be.
    fn free_theorems(&mut self, symbol: &str, vals: &[Val], mut result: Val) -> Val {
        let free = self.cx.free_of(symbol);
        for p in &free {
            let candidates: Option<Vec<(Vec<Formula>, Val)>> = (p.params.iter())
                .map(|(i, way)| self.follow(vals.get(*i)?, way))
                .collect();
            let Some(candidates) = candidates else {
                continue;
            };
            for way in &p.result {
                self.free_part(&mut result, way, &candidates);
            }
        }
        result
    }

    /// The part of `v` that `way` gets to, with the conditions that it's
    /// there: that each enum on the way is that variant. `None` if it isn't
    /// known what `v` is made of.
    fn follow(&self, v: &Val, way: &[(String, usize)]) -> Option<(Vec<Formula>, Val)> {
        let mut guards = Vec::new();
        let mut v = v.clone();
        for (variant, field) in way {
            let Val::Obj(o) = v else {
                return None;
            };
            let parts = self.parts.get(&o)?;
            let k = self.variant_index(&parts.symbol, variant)?;
            let n = i128::try_from(k).expect("few variants");
            guards.push(Formula::eq(&parts.tag, &Lin::constant(n))?);
            v = parts.fields[k].get(*field)?.clone();
        }
        Some((guards, v))
    }

    /// What a free theorem says of the part of `result` that `way` gets to,
    /// whose value is one of `candidates`, each with the conditions that
    /// it's there (see `free_theorems`).
    fn free_part(
        &mut self,
        result: &mut Val,
        way: &[(String, usize)],
        candidates: &[(Vec<Formula>, Val)],
    ) {
        let Some((last, rest)) = way.split_last() else {
            // The whole result: the call returns, so it's one of them.
            match candidates {
                [] => self.reachable = false,
                [(guards, v)] => {
                    for g in guards {
                        self.fact(g.clone());
                    }
                    *result = v.clone();
                }
                _ => {
                    let f = self.one_of(result, candidates);
                    self.fact(f);
                }
            }
            return;
        };
        // The enum the part is a field of, and the conditions it's there.
        let Some((mut guards, Val::Obj(o))) = self.follow(result, rest) else {
            return;
        };
        let Some(parts) = self.parts.get(&o) else {
            return;
        };
        let (variant, field) = last;
        let Some(k) = self.variant_index(&parts.symbol, variant) else {
            return;
        };
        let n = i128::try_from(k).expect("few variants");
        let Some(tag) = Formula::eq(&parts.tag, &Lin::constant(n)) else {
            return;
        };
        guards.push(tag);
        let Some(part) = parts.fields[k].get(*field).cloned() else {
            return;
        };
        let there = Formula::and(guards);
        let f = match candidates {
            // It can't be there.
            [] => there.not(),
            // It's that value, whenever it's there: an object is one value,
            // what isn't there is no value, and so can be any.
            [(g, v)] => {
                if let Some(p) = self.parts.get_mut(&o) {
                    p.fields[k][*field] = v.clone();
                }
                Formula::or([there.not(), Formula::and(g.clone())])
            }
            _ => Formula::or([there.not(), self.one_of(&part, candidates)]),
        };
        self.fact(f);
    }

    /// That `v` is one of `candidates`, there: the disjunction of each's
    /// conditions with its equality to `v`.
    fn one_of(&mut self, v: &Val, candidates: &[(Vec<Formula>, Val)]) -> Formula {
        let mut cases = Vec::new();
        for (g, c) in candidates {
            let mut all = g.clone();
            all.extend(self.same(v, c));
            cases.push(Formula::and(all));
        }
        Formula::or(cases)
    }

    /// What a call at `span` gives once what it's lent is forgotten,
    /// `post`: its postconditions, of the values behind what it lent to
    /// call-scoped `&mut`s, which are what it left there, as nothing it
    /// made from them outlives it; and the refinements of the struct of
    /// each field a refinement is about it lent, proved again.
    /// Learns what call `post` is of ensures and says of its result, once
    /// what it was lent is forgotten. Gives the result's value, if a
    /// postcondition defines it (`definitions`).
    fn post_now(&mut self, post: Post, span: Span) -> Result<Option<Val>, Error> {
        for (p, tree) in &post.lent {
            self.lent_trees.insert(p.clone(), tree.clone());
        }
        // Each place lent whose own refinement is proved again below: a
        // refined local's, or what's declared of it where it is (what a
        // refined `&mut` points to). Until then, reading it, as for what
        // the call ensures, doesn't assume it.
        let mut reprove: Vec<(Place, Option<Refinement>, Vec<targs::Disj>)> = Vec::new();
        for p in post.scoped.iter().flatten() {
            let local = (p.path.is_empty())
                .then(|| self.invariants.get(&p.root).map(|(r, _)| r.clone()))
                .flatten();
            // Without the field refinements of a struct it's in, which
            // would read the struct's fields, assuming them before
            // `prove_fields` proves them: what's declared of the place
            // itself comes through a `*` only.
            let own: Vec<targs::Disj> = (self.place_decl_own(p).into_iter())
                .filter(|(pos, d)| pos.is_empty() && !d.is_any())
                .map(|(_, d)| d)
                .collect();
            if local.is_some() || !own.is_empty() {
                self.reproving.push(p.clone());
                reprove.push((p.clone(), local, own));
            }
        }
        let mut defined = None;
        if let Some(sig) = &post.sig {
            // What's behind a call-scoped `&mut` is what the call left
            // there: at the place lent, or, if that isn't known, a value
            // nothing's known of, never the one before. The reference is
            // the one it was, the same object: so what it says of what it
            // points to, a slice's length, is too.
            let now: Vec<Val> = (post.old.iter().zip(&post.scoped).enumerate())
                .map(|(i, (v, p))| {
                    let o = match v {
                        Val::Ref(o, _) => *o,
                        _ => self.new_obj(),
                    };
                    match p {
                        Some(p) => Val::Ref(o, Pointee::Place(p.clone())),
                        None if sig.scoped.get(i) == Some(&true) => Val::Ref(o, Pointee::Unknown),
                        None => v.clone(),
                    }
                })
                .collect();
            let env = Env::Post(&post.old, Some(&now), &post.targs);
            // A field lent here is a new value, which the struct's
            // refinements are proved of below, not assumed: so reading it
            // for what the call ensures assumes nothing of it but that.
            let lent_field =
                (post.scoped.iter().flatten()).any(|p| !self.constrained_around(p).is_empty());
            let was = self.proving_fields;
            self.proving_fields |= lent_field;
            defined = self.definitions(sig, &post.scoped, (&post.result, &post.ret), env);
            // What the call leaves at the positions of what it's lent holds
            // of what's defined there too, which writing it forgot.
            for (p, tree) in &post.lent {
                self.lent_trees.insert(p.clone(), tree.clone());
            }
            let result = defined.clone().unwrap_or_else(|| post.result.clone());
            let mut facts = Vec::new();
            if let Some(r) = &sig.ret
                && let Some(f) = self.pred(r, &result, env)
            {
                facts.push(f);
            }
            for r in &sig.ensures {
                if let Some(f) = self.pred(r, &Val::Other, env) {
                    facts.push(f);
                }
            }
            self.proving_fields = was;
            for f in facts {
                self.fact(f);
            }
        }
        for p in post.scoped.iter().flatten() {
            for (q, i) in self.constrained_around(p) {
                self.prove_fields(&q, i, span)?;
            }
        }
        for (p, local, own) in reprove {
            let t = self.place_ty(&p);
            let v = self.read_place(&p);
            let name = self.place_name(&p).unwrap_or_default();
            let name = match name.strip_prefix('(').and_then(|n| n.strip_suffix(')')) {
                Some(inner) => inner.to_string(),
                None => name,
            };
            let what = format!("`{name}` after the call to `{}`", post.name);
            if let Some(r) = &local {
                self.need(r, &v, Env::Here, span, what.clone())?;
            }
            let tree: targs::Tree = own.into_iter().map(|d| (Vec::new(), d)).collect();
            self.need_tree(&v, &t, &tree, None, span, &what)?;
            self.reproving.retain(|q| *q != p);
            // Proved: so it's known of what's there now.
            if p.path.is_empty() {
                self.assume_invariant(p.root, &v);
            }
            self.assume_tree(&v, &t, &tree);
        }
        Ok(defined)
    }

    /// What a call's postconditions, of signature `sig`, define (lemma V5
    /// of docs/85-values-in-predicates.md): each `==` of whole values
    /// that's a part of one, or one of a part's `&&`s, with a side *at
    /// return*: the result, or what a call-scoped `&mut` parameter points
    /// to, at `scoped`, or a field or a `*` of that. The other side, with
    /// names from `env`, is its value: a place's is written, so it's then
    /// that value, its object, which nothing else knew; the result's is
    /// given back. The callee proved it (or it's an intrinsic's, trusted
    /// and checked by the interpreter), of the value it left, which is the
    /// value after, as the parameter is call-scoped.
    fn definitions(
        &mut self,
        sig: &RefinedSig,
        scoped: &[Option<Place>],
        (result, ret): (&Val, &Type),
        env: Env,
    ) -> Option<Val> {
        let mut eqs = Vec::new();
        for r in sig.ret.iter().chain(&sig.ensures) {
            for part in &r.parts {
                if !part.carried && part.ways.len() == 1 && part.ways[0].is_empty() {
                    self.equations(&part.pred, &mut eqs);
                }
            }
        }
        let mut defined: Option<Val> = None;
        for (l, r) in eqs {
            let (target, other) = match (self.at_return(&l, scoped), self.at_return(&r, scoped)) {
                (Some(t), _) => (t, r),
                (None, Some(t)) => (t, l),
                (None, None) => continue,
            };
            let binder = defined.clone().unwrap_or_else(|| result.clone());
            // Of a value nothing's known of, the place is better read anew,
            // which has what's declared there.
            let Ok(v) = self.term(&other, &binder, env) else {
                continue;
            };
            if v == Val::Other {
                continue;
            }
            match target {
                Target::Result => defined = Some(self.left(v, ret)),
                Target::Place(p) => {
                    let t = self.place_ty(&p);
                    let v = self.left(v, &t);
                    self.write(&p, Some(v), None);
                }
            }
        }
        defined
    }

    /// What's known at return of `v`, of type `t`, a value as the call
    /// found it (lemma V5 of docs/85-values-in-predicates.md): it's the
    /// same value, but what a `&mut` in it points to may have been written
    /// through it since, so that isn't known. What a shared reference
    /// points to can't have changed while it's borrowed, and what a box
    /// owns is part of the value.
    fn left(&mut self, v: Val, t: &Type) -> Val {
        match (v, self.cx.solved(t)) {
            (Val::Ref(o, _), Type::Ref(_, true, _)) => Val::Ref(o, Pointee::Unknown),
            (Val::Ref(o, Pointee::Val(w)), Type::Ref(_, false, inner) | Type::Box(inner)) => {
                let w = self.left(*w, &inner);
                Val::Ref(o, Pointee::Val(Box::new(w)))
            }
            (Val::Struct(o, vals), t) => match struct_fields(&self.cx.adts, &t) {
                Some(fields) if fields.len() == vals.len() => {
                    let vals = (vals.into_iter().zip(fields))
                        .map(|(v, (_, ft))| self.left(v, &ft))
                        .collect();
                    Val::Struct(o, vals)
                }
                // Its fields are found again, as of a value nothing's
                // known of but which it is.
                _ => Val::Obj(o),
            },
            (v, _) => v,
        }
    }

    /// Each `==` of whole values in `e` that's `e` or one of its `&&`s,
    /// as its two sides.
    fn equations(&self, e: &Expr, out: &mut Vec<(Expr, Expr)>) {
        match &e.kind {
            ExprKind::Binary(BinOp::And, l, r) => {
                self.equations(l, out);
                self.equations(r, out);
            }
            ExprKind::Binary(BinOp::Eq, l, r) if self.cx.info.measures.values.contains(&e.id) => {
                out.push(((**l).clone(), (**r).clone()));
            }
            _ => {}
        }
    }

    /// Where `e`, a side of a postcondition's `==`, is at return, if it's
    /// what a call can define: the result, or a place of the caller's,
    /// what a call-scoped `&mut` parameter points to, `scoped`, or a
    /// field or `*` in that. Not what's in `old(..)`.
    fn at_return(&self, e: &Expr, scoped: &[Option<Place>]) -> Option<Target> {
        let lent = |x: &Expr| match (&x.kind, self.cx.pred_names.get(&x.id)) {
            (ExprKind::Var(..), Some(PredName::Param(i))) => scoped.get(*i).cloned().flatten(),
            _ => None,
        };
        match &e.kind {
            ExprKind::Var(..) => match self.cx.pred_names.get(&e.id) {
                Some(PredName::Binder) => Some(Target::Result),
                _ => None,
            },
            ExprKind::Unary(UnOp::Deref, x) => match &x.kind {
                ExprKind::Var(..) => lent(x).map(Target::Place),
                _ => match self.at_return(x, scoped)? {
                    Target::Place(q) => Some(Target::Place(self.deref(q))),
                    Target::Result => None,
                },
            },
            ExprKind::Field(x, _) => {
                let &(mut derefs, i) = self.cx.pred_fields.get(&e.id)?;
                let mut q = match &x.kind {
                    ExprKind::Var(..) if derefs > 0 => {
                        derefs -= 1;
                        lent(x)?
                    }
                    ExprKind::Var(..) => return None,
                    _ => match self.at_return(x, scoped)? {
                        Target::Place(q) => q,
                        Target::Result => return None,
                    },
                };
                for _ in 0..derefs {
                    q = self.deref(q);
                }
                Some(Target::Place(q.then(Proj::Field(i))))
            }
            _ => None,
        }
    }

    /// That `a` and `b` are the same value, as the logic sees values
    /// (lemmas V3 and V4 of docs/85-values-in-predicates.md): true of one
    /// object; of structs, that their fields are; of enums, that they're
    /// the same variant, with the same fields; of integers and `bool`s, as
    /// the logic says; and then, of two objects, that what's known of the
    /// measures of each is of the other's too, as a measure is a function
    /// of the value. Of anything else, a `bool` of its own, which proves
    /// nothing, and refutes nothing.
    fn value_eq(&mut self, a: &Val, b: &Val) -> Formula {
        let obj = |v: &Val| match v {
            Val::Struct(o, _) | Val::Ref(o, _) | Val::Obj(o) | Val::Array(o, _) => Some(*o),
            _ => None,
        };
        let (x, y) = (obj(a), obj(b));
        if x.is_some() && x == y {
            return Formula::True;
        }
        let mut all = match (a, b) {
            (Val::Int(a), Val::Int(b)) => match Formula::eq(a, b) {
                Some(f) => return f,
                None => return self.atom(),
            },
            (Val::Bool(a), Val::Bool(b)) => return Formula::iff(a.clone(), b.clone()),
            (Val::Struct(_, f), Val::Struct(_, g)) if f.len() == g.len() => {
                let mut all = Vec::new();
                for (f, g) in f.iter().zip(g) {
                    all.push(self.value_eq(f, g));
                }
                all
            }
            (Val::Obj(x), Val::Obj(y)) => {
                match (self.parts.get(x).cloned(), self.parts.get(y).cloned()) {
                    (Some(p), Some(q))
                        if p.symbol == q.symbol && p.fields.len() == q.fields.len() =>
                    {
                        let Some(tags) = Formula::eq(&p.tag, &q.tag) else {
                            return self.atom();
                        };
                        let mut all = vec![tags];
                        for (k, (f, g)) in p.fields.iter().zip(&q.fields).enumerate() {
                            let n = i128::try_from(k).expect("few variants");
                            let Some(is) = Formula::eq(&p.tag, &Lin::constant(n)) else {
                                return self.atom();
                            };
                            let mut same = Vec::new();
                            for (f, g) in f.iter().zip(g) {
                                same.push(self.value_eq(f, g));
                            }
                            all.push(Formula::or([is.not(), Formula::and(same)]));
                        }
                        all
                    }
                    _ => return self.atom(),
                }
            }
            _ => return self.atom(),
        };
        if let (Some(x), Some(y)) = (x, y) {
            all.extend(self.same_measures(x, y));
            all.extend(self.same_measures(y, x));
        }
        Formula::and(all)
    }

    /// A `bool` of the logic nothing's known of, as a formula.
    fn atom(&mut self) -> Formula {
        let v = self.fresh(Kind::Bool);
        match self.var(v) {
            Val::Bool(f) => f,
            _ => Formula::False,
        }
    }

    /// After a write to `p`, a part of a refined local, at `span`: the
    /// local's refinement, an invariant, must still hold of its whole value
    /// (step 8; the write to a part used to go unchecked, which tuples'
    /// `t.0 = ..` made easy to write, docs/58-tuples.md).
    fn keep_invariant(&mut self, p: &Place, span: Span) -> Result<(), Error> {
        if p.path.is_empty() || p.path.contains(&Proj::Deref) && !self.boxes_only(p) {
            return Ok(());
        }
        let Some((r, name)) = self.invariants.get(&p.root).cloned() else {
            return Ok(());
        };
        // Its fields as they are now: reading the local whole would be a
        // new value of it, which has its refinement, assumed.
        let root = Place::local(p.root);
        let t = self.place_ty(&root);
        let whole = match self.fields_of(&root, &t) {
            Some(vals) => Val::Struct(self.new_obj(), vals),
            None => match self.read_place(&root) {
                Val::Ref(_, Pointee::Place(q)) => {
                    let o = self.new_obj();
                    Val::Ref(o, Pointee::Val(Box::new(self.read_place(&q))))
                }
                _ => Val::Other,
            },
        };
        self.need(&r, &whole, Env::Here, span, format!("`{name}`"))
    }

    /// Before `new`, of type `ty`, is written to place `p`, written
    /// `place`: it must have what's declared there (lemma A6), of what's
    /// in a local through fields and boxes, the local's, and through a
    /// reference, what the reference says.
    fn keep_declared(
        &mut self,
        p: &Place,
        place: &str,
        new: &Val,
        ty: &Type,
        span: Span,
    ) -> Result<(), Error> {
        let d = self.place_decl(p);
        let what = match (self.boxes_only(p), self.cx.typed.binds.get(&p.root)) {
            (true, Some(b)) => format!("`{}`", b.name),
            _ => format!("what's written through `{place}`"),
        };
        let written = self.written_tree(new, ty);
        self.need_tree(new, ty, &d, Some(&written), span, &what)
    }

    /// Is every `*` on the way from `p`'s local to it of a box?
    fn boxes_only(&mut self, p: &Place) -> bool {
        let mut q = Place::local(p.root);
        for step in &p.path {
            if *step == Proj::Deref && !matches!(self.place_ty(&q), Type::Box(_)) {
                return false;
            }
            q = q.then(*step);
        }
        true
    }

    /// The fields that place `p` is, or is in, that a refinement is
    /// about, innermost first, each as its struct's place and its index:
    /// through fields and boxes, not references (see `Walk::constrained_mir`).
    fn constrained_around(&self, p: &Place) -> Vec<(Place, usize)> {
        let mut out = Vec::new();
        for k in (1..=p.path.len()).rev() {
            let q = Place {
                root: p.root,
                path: p.path[..k - 1].to_vec(),
            };
            match p.path[k - 1] {
                Proj::Field(i) => {
                    let t = self.place_ty(&q);
                    if self
                        .refined_fields(&t)
                        .and_then(|f| f.constrained(i))
                        .is_some()
                    {
                        out.push((q, i));
                    }
                }
                Proj::Deref => {
                    if !matches!(self.place_ty(&q), Type::Box(_)) {
                        break;
                    }
                }
            }
        }
        out
    }

    /// Before a write to place `p`: what's known of the structs around it
    /// whose refinements are about the fields it's in (but the one it's a
    /// field of, which an assignment proves itself), while they're whole.
    fn around_before(&mut self, p: &Place) {
        for (q, i) in self.constrained_around(p) {
            if q.then(Proj::Field(i)) != *p {
                let t = self.place_ty(&q);
                self.fields_of(&q, &t);
            }
        }
    }

    /// After a write to place `p`: those structs' refinements, proved again.
    fn around_after(&mut self, p: &Place, span: Span) -> Result<(), Error> {
        for (q, i) in self.constrained_around(p) {
            if q.then(Proj::Field(i)) != *p {
                self.prove_fields(&q, i, span)?;
            }
        }
        Ok(())
    }

    /// The refinements of the struct at `q` about its field `i` hold, as
    /// it is now, after what's in that field changed: proved of its
    /// fields' values, without assuming them, and then known.
    fn prove_fields(&mut self, q: &Place, i: usize, span: Span) -> Result<(), Error> {
        let t = self.place_ty(q);
        self.proving_fields = true;
        let vals = self.fields_of(q, &t);
        self.proving_fields = false;
        if let Some(vals) = vals {
            self.need_fields(&t, &vals, Some(i), span)?;
            self.assume_fields(&t, &vals);
        }
        Ok(())
    }
}

/// `a op b` in the logic, if it's in it: why not if it isn't. A product
/// may add a variable to `kinds` (`logic::times`).
fn binary(op: BinOp, a: Val, b: Val, kinds: &mut Vec<Kind>) -> Result<Val, Failure> {
    let limit = Failure::ArithmeticLimit;
    Ok(match (op, a, b) {
        (BinOp::Add, Val::Int(a), Val::Int(b)) => Val::Int(a.add(&b).ok_or(limit)?),
        (BinOp::Sub, Val::Int(a), Val::Int(b)) => Val::Int(a.sub(&b).ok_or(limit)?),
        (BinOp::Mul, Val::Int(a), Val::Int(b)) => Val::Int(logic::times(&a, &b, kinds)?),
        (op, Val::Int(a), Val::Int(b)) => Val::Bool(compare(op, &a, &b).ok_or(limit)?),
        (BinOp::Eq, Val::Bool(a), Val::Bool(b)) => Val::Bool(Formula::iff(a, b)),
        (BinOp::Ne, Val::Bool(a), Val::Bool(b)) => Val::Bool(Formula::iff(a, b).not()),
        (BinOp::And, Val::Bool(a), Val::Bool(b)) => Val::Bool(Formula::and([a, b])),
        (BinOp::Or, Val::Bool(a), Val::Bool(b)) => Val::Bool(Formula::or([a, b])),
        _ => return Err(Failure::Unsupported),
    })
}

/// Does a value of type `t` have an object (see `Val`): is it anything
/// but an integer, a `bool`, `()` or a function?
fn has_obj(t: &Type) -> bool {
    !matches!(
        t,
        Type::Int(_) | Type::Bool | Type::Char | Type::Unit | Type::Never
    )
}

/// That `a` and `b` are equal, as far as the logic can say.
fn equal(a: &Val, b: &Val) -> Vec<Formula> {
    match (a, b) {
        (Val::Int(a), Val::Int(b)) => Formula::eq(a, b).into_iter().collect(),
        (Val::Bool(a), Val::Bool(b)) => vec![Formula::iff(a.clone(), b.clone())],
        (Val::Struct(_, a), Val::Struct(_, b)) => {
            a.iter().zip(b).flat_map(|(a, b)| equal(a, b)).collect()
        }
        _ => Vec::new(),
    }
}

/// `a op b`, for a comparison `op`.
fn compare(op: BinOp, a: &Lin, b: &Lin) -> Option<Formula> {
    match op {
        BinOp::Lt => Formula::lt(a, b),
        BinOp::Le => Formula::le(a, b),
        BinOp::Gt => Formula::lt(b, a),
        BinOp::Ge => Formula::le(b, a),
        BinOp::Eq => Formula::eq(a, b),
        BinOp::Ne => Some(Formula::eq(a, b)?.not()),
        _ => None,
    }
}

/// The greatest constant `k` the logic takes `x << k` and `x >> k` to be
/// linear by, as `x` times or divided by 2^k: the integers of every type
/// are less than 2^64 from 0, so further is as good as infinitely far.
const MAX_SHIFT: i128 = 64;

/// What the logic knows of `q`, the result of `a op b` for a bitwise
/// operator or `>>`. Each part is a lemma of two's complement arithmetic,
/// in which a non-negative number has finitely many 1 bits and a negative
/// one infinitely many, to its left:
///
/// - `a & b` has only bits both have, so it's between 0 and `a` if `a >= 0`,
///   and the same of `b`; and it's negative if both are. If `b` is all
///   ones, `2^m - 1`, a number from 0 to `b` keeps all of its bits.
/// - `a | b` has the bits either has: so it's at least each and at most
///   their sum if both are non-negative (it's `a + b - (a & b)`), and
///   negative if either is.
/// - `a ^ b` is non-negative when they have the same sign, and at most their
///   sum if both are non-negative (it's `a + b - 2·(a & b)`).
/// - `a >> b` is `a` divided by 2^b, rounding down: between 0 and `a`, or
///   `a` and -1. By a constant `k`, `2^k·q <= a <= 2^k·q + 2^k - 1`.
///
/// `None` if a number gets too big.
fn bitwise(op: BinOp, a: &Lin, b: &Lin, q: &Lin) -> Option<Formula> {
    let zero = Lin::constant(0);
    let natural = |x: &Lin| Formula::le(&zero, x);
    let implies = |p: Formula, c: Formula| Formula::or([p.not(), c]);
    let between = |lo: &Lin, x: &Lin, hi: &Lin| {
        Some(Formula::and([Formula::le(lo, x)?, Formula::le(x, hi)?]))
    };
    Some(match op {
        BinOp::BitAnd => {
            let mut parts = vec![
                implies(natural(a)?, between(&zero, q, a)?),
                implies(natural(b)?, between(&zero, q, b)?),
                implies(
                    Formula::and([natural(a)?.not(), natural(b)?.not()]),
                    natural(q)?.not(),
                ),
            ];
            for (x, mask) in [(a, b), (b, a)] {
                if let Some(k) = mask.as_constant()
                    && k >= 0
                    && (k + 1).count_ones() == 1
                {
                    parts.push(implies(between(&zero, x, mask)?, Formula::eq(q, x)?));
                }
            }
            Formula::and(parts)
        }
        BinOp::BitOr => Formula::and([
            implies(
                Formula::and([natural(a)?, natural(b)?]),
                Formula::and([
                    Formula::le(a, q)?,
                    Formula::le(b, q)?,
                    Formula::le(q, &a.add(b)?)?,
                ]),
            ),
            implies(
                Formula::or([natural(a)?.not(), natural(b)?.not()]),
                natural(q)?.not(),
            ),
        ]),
        BinOp::BitXor => Formula::and([
            implies(
                Formula::and([natural(a)?, natural(b)?]),
                Formula::le(q, &a.add(b)?)?,
            ),
            Formula::iff(natural(q)?, Formula::iff(natural(a)?, natural(b)?)),
        ]),
        BinOp::Shr => {
            let minus_one = Lin::constant(-1);
            let mut parts = vec![
                implies(natural(a)?, between(&zero, q, a)?),
                implies(natural(a)?.not(), between(a, q, &minus_one)?),
            ];
            match b.as_constant() {
                Some(k @ 0..MAX_SHIFT) => {
                    let p = 1i128 << k;
                    let pq = q.scale(p)?;
                    parts.push(between(&pq, a, &pq.plus(p - 1)?)?);
                }
                Some(MAX_SHIFT..) => {
                    parts.push(implies(natural(a)?, Formula::eq(q, &zero)?));
                    parts.push(implies(natural(a)?.not(), Formula::eq(q, &minus_one)?));
                }
                _ => {}
            }
            Formula::and(parts)
        }
        _ => return None,
    })
}

/// The law that makes `q` the quotient of `a` by a constant `m >= 1`,
/// rounding towards zero, which the logic can say, as it's linear: `m·q <=
/// a <= m·q + m - 1` if `a >= 0`, and `m·q - m + 1 <= a <= m·q` if `a <= 0`.
/// Exactly one integer is that (lemma Q1 of docs/72-division.md): the
/// greatest with `m·q <= a`, or the least with `a <= m·q`, which agree at
/// 0. If `a`'s variables' ranges say it's never negative, or never
/// positive (`sign`), only that half: the other then says nothing, and
/// would be a case for the procedure to split. `None` if a number gets
/// too big.
fn truncated(a: &Lin, m: i128, q: &Lin, sign: Option<(bool, bool)>) -> Option<Formula> {
    let zero = Lin::constant(0);
    let mq = q.scale(m)?;
    let when_pos = Formula::and([Formula::le(&mq, a)?, Formula::le(a, &mq.plus(m - 1)?)?]);
    let when_neg = Formula::and([Formula::le(&mq.plus(1 - m)?, a)?, Formula::le(a, &mq)?]);
    Some(match sign {
        Some((true, _)) => when_pos,
        Some((_, true)) => when_neg,
        _ => Formula::and([
            Formula::or([Formula::le(&zero, a)?.not(), when_pos]),
            Formula::or([Formula::le(a, &zero)?.not(), when_neg]),
        ]),
    })
}

/// What the logic knows of `q = a % b`, by any `b`, which is linear in
/// all three (lemma L4 of step 28): rounding towards zero, the remainder
/// is less than `b` from 0, no further from 0 than `a`, and 0 or of `a`'s
/// sign. These hold of the integers, and so of every integer type, as `%`
/// gives the integers' remainder whenever it doesn't fail: it's less than
/// `b` from 0, so it fits whatever `b` does, and the one case that fails,
/// the least value by -1, is proved not to happen before this is known
/// (and its remainder, 0, would satisfy it anyway). Nothing for `b = 0`,
/// which fails. `None` if a number gets too big.
fn remainder(a: &Lin, b: &Lin, q: &Lin) -> Option<Formula> {
    let zero = Lin::constant(0);
    let le = Formula::le;
    let (a_pos, a_neg) = (le(&zero, a)?, le(a, &zero)?);
    // Less than `|b|` from 0, at `lo..=hi`, one way or the other of it.
    let cases = [
        (Formula::lt(&zero, b)?, b.scale(-1)?.plus(1)?, b.plus(-1)?),
        (Formula::lt(b, &zero)?, b.plus(1)?, b.scale(-1)?.plus(-1)?),
    ];
    let mut parts = Vec::new();
    for (sign, lo, hi) in cases {
        let when = |p: Formula, c: [Formula; 3]| {
            Formula::or([Formula::and([sign.clone(), p]).not(), Formula::and(c)])
        };
        parts.push(when(a_pos.clone(), [le(&zero, q)?, le(q, &hi)?, le(q, a)?]));
        parts.push(when(a_neg.clone(), [le(&lo, q)?, le(q, &zero)?, le(a, q)?]));
    }
    Some(Formula::and(parts))
}

/// The effects `f` says with conditions, `with panic if P`, of what `kind`
/// says it is, each with its condition; refused where they can't be (see
/// docs/90-conditional-effects.md): of a trait's method or an impl's of
/// one, whose calls through the trait know only the trait's; of an
/// intrinsic, an `extern fn` or a const; of `unsafe`, which says what a
/// caller must keep, not what the call does; of an effect parameter or an
/// associated effect, which are what's given; and of an effect said twice.
fn effect_conds(f: &FnDecl, kind: SigKind) -> Result<Vec<(Type, &Expr)>, Error> {
    let Some(set) = &f.effects else {
        return Ok(Vec::new());
    };
    let Some(first) = set.items.iter().find_map(|i| i.cond.as_deref()) else {
        return Ok(Vec::new());
    };
    let refuse = |what: &str| {
        Err(Error::ty(
            first.span,
            format!("{what} can't say when it has an effect"),
        ))
    };
    match kind {
        SigKind::Trait(_) => return refuse("a trait's method"),
        SigKind::Impl { .. } => return refuse("an impl's method of a trait"),
        SigKind::Own => {}
    }
    if f.intrinsic.is_some() {
        return refuse("an intrinsic");
    }
    if f.ext.is_some() {
        return refuse("an `extern fn`");
    }
    if f.konst.is_some() {
        return refuse("a const");
    }
    let mut out = Vec::new();
    let mut seen: Vec<(Type, bool)> = Vec::new();
    for item in &set.items {
        let atom = match &item.kind {
            EffectKind::Named(n) => match n.name.as_str() {
                "panic" => Some(Type::Panic),
                "alloc" => Some(Type::Alloc),
                "global" => Some(Type::Global),
                "unsafe" => Some(Type::Unsafe),
                _ => None,
            },
            EffectKind::Proj(..) => None,
        };
        if let Some(a) = &atom
            && let Some((_, conditional)) = seen.iter().find(|(t, _)| t == a)
            && (*conditional || item.cond.is_some())
        {
            return Err(Error::ty(
                item.span,
                format!("`{a}` is said twice: say it once, with `||` between its conditions"),
            ));
        }
        let Some(cond) = &item.cond else {
            if let Some(a) = atom {
                seen.push((a, false));
            }
            continue;
        };
        match atom {
            Some(Type::Unsafe) => {
                return Err(Error::ty(
                    item.span,
                    "`unsafe` can't have a condition: it says what the caller must keep, not \
                     what the call does",
                ));
            }
            Some(a) => {
                seen.push((a.clone(), true));
                out.push((a, &**cond));
            }
            None => {
                return Err(Error::ty(
                    item.span,
                    "only `panic`, `alloc` and `global` can have a condition: an effect \
                     parameter or an associated effect is what's given",
                ));
            }
        }
    }
    // An effect parameter, or an associated effect, may be the effect a
    // condition is of, at a call: ruling the condition out wouldn't rule
    // that out (lemma C3 of docs/90-conditional-effects.md).
    let named = |i: &Effect| {
        matches!(&i.kind, EffectKind::Named(n)
            if matches!(n.name.as_str(), "panic" | "alloc" | "global" | "unsafe"))
    };
    if let Some(other) = set.items.iter().find(|i| !named(i)) {
        return Err(Error::ty(
            other.span,
            "an effect with a condition can't be beside an effect parameter or an associated \
             effect, which may be it at a call",
        ));
    }
    Ok(out)
}
