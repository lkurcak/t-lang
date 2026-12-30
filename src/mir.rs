//! MIR, the *mid-level intermediate representation* the borrow checker
//! works on, named after rustc's. A function body becomes a graph of basic
//! blocks: straight runs of simple statements, each ending in a jump. Every
//! value is in a numbered local, every step reads and writes *places* (a
//! local, maybe with fields and `*`s after it), and the order things happen
//! in, including which branch runs and where each variable and temporary
//! goes away, is spelled out. That's what makes questions like "is `x`
//! still borrowed here?" answerable: here is a point in the graph.
//!
//! It's also what runs. The borrow checker builds it from each function's
//! checked body (`borrowck/build.rs`), at the function's own generic types;
//! monomorphisation makes a copy of it for each list of type arguments
//! (`mono.rs`), and the interpreter runs those (`interp.rs`). So what the
//! borrow checker checks is the program that runs, not another lowering of
//! the same source that had better agree with it. What only running needs,
//! like the values of constants and the node of each operator whose panic
//! the checker ruled out, rides along where the borrow checker ignores it.

use crate::ast::{BinOp, Expr, NodeId, UnOp};
use crate::error::Span;
use crate::traits::FnKind;
use crate::types::Type;
use std::fmt;

/// Whose body a MIR body is: a function's, by symbol, or a closure's, by
/// its lambda's node.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Fn(String),
    Closure(NodeId),
}

/// A local, by its index in `Body::locals`. `RETURN` holds what the body
/// returns; the parameters come next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Local(pub(crate) usize);

pub(crate) const RETURN: Local = Local(0);

/// A basic block, by its index in `Body::blocks`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Bb(pub(crate) usize);

/// A point in the body: before statement `index` of `block`, or before its
/// terminator, if `index` is how many statements it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Point {
    pub(crate) block: Bb,
    pub(crate) index: usize,
}

#[derive(Clone)]
pub(crate) struct Body {
    pub(crate) locals: Vec<LocalDecl>,
    pub(crate) blocks: Vec<Block>,
    /// How many parameters there are: locals `1..=params`.
    pub(crate) params: usize,
    /// For a closure's body, the variables it captured, as its first
    /// parameter's fields, in order.
    pub(crate) env: Vec<EnvVar>,
    /// Where closures made here borrow what they capture mutably, as they
    /// change it, by the span of the borrow: the change.
    pub(crate) changed_by_closures: Vec<Span>,
    /// Where closures made here borrow a reference uniquely, to change what
    /// it points to: by `&mut`, but needing it unique only, not `mut`.
    pub(crate) unique_by_closures: Vec<Span>,
    /// The first block of each loop, which the end of its body and each
    /// `continue` go back to. It comes before every block of the body.
    pub(crate) heads: Vec<Bb>,
    /// The points of the `Dead`s and `Assign`s that drop a value which may
    /// still be there, and whose type may reach a `discard` of its own:
    /// there, the drop uses the value (see `moves::drop_uses`).
    pub(crate) drop_uses: std::collections::HashSet<Point>,
    /// The refinements its `let`s give their variables, which
    /// `StmtKind::Refine` checks as it runs, and its loops' invariants,
    /// which `StmtKind::Holds` does.
    pub(crate) refinements: Vec<Refinement>,
    /// Where its `unsafe` blocks are: an unsafe operation called from
    /// inside one is in it.
    pub(crate) unsafe_blocks: Vec<Span>,
    /// The invariants the refinement checker guessed of its `for`s' loops,
    /// and kept (`Body::guessed`): what `StmtKind::Starts` and
    /// `StmtKind::Guessed` are of.
    pub(crate) guesses: Vec<Guess>,
    /// The calls made only for what they prove, `by f(x);`, by the number
    /// their `StmtKind::By` has: the locals each has of its own, which are
    /// named nowhere else (docs/139-by.md).
    pub(crate) unrun: Vec<std::ops::Range<usize>>,
}

/// An invariant the refinement checker guessed of a loop, and kept: what
/// it's of (`GuessOf`), the value at `var` or one worked out from it, which
/// as the loop started was what `StmtKind::Starts` kept, and is never more
/// or never less than that at the loop's head (`Guess::holds`).
#[derive(Clone)]
pub(crate) struct Guess {
    /// Where the value is: a local, or a place in one, or in a closure's
    /// body, maybe in what the closure captured.
    pub(crate) var: Place,
    /// The value's name, for the interpreter to say.
    pub(crate) name: String,
    pub(crate) of: GuessOf,
    pub(crate) up: bool,
}

/// What a guess is of.
#[derive(Clone)]
pub(crate) enum GuessOf {
    /// That variable `var` moves by at most one with each value the loop's
    /// iterator, the local `iter`, gives, up (`up`) or down
    /// (docs/123-counts-inferred.md). So `var + iter.most()` is never more
    /// than it was as the loop started, or `var - iter.most()` never less:
    /// `most` is `BoundedIterator`'s measure, what an iterator has left at
    /// most, which monomorphisation writes as the one of the iterator's
    /// type in each copy (`Mono::measure_copy`).
    Count { iter: Local, most: String },
    /// That the integer at `var` only goes up (`up`), or only down, from
    /// what it was as the loop started (docs/130-one-way.md).
    Value,
    /// That measure `.0` of the value at `var` only goes up, or only down:
    /// as `Value`, of the measure, which monomorphisation writes as the
    /// one of the value's type in each copy.
    Measure(String),
}

impl Guess {
    /// Whether it holds, of what it's of `now` at the loop's head and what
    /// that was as the loop started, `start`.
    pub(crate) fn holds(&self, now: i128, start: i128) -> bool {
        match self.op() {
            "<=" => now <= start,
            _ => now >= start,
        }
    }

    /// How what it's of compares, at the loop's head, with what it was as
    /// the loop started: a count up plus what's left, or a value that only
    /// goes down, is never more; the others never less.
    pub(crate) fn op(&self) -> &'static str {
        match (&self.of, self.up) {
            (GuessOf::Count { .. }, true) | (GuessOf::Value | GuessOf::Measure(_), false) => "<=",
            _ => ">=",
        }
    }
}

/// A refinement a `let` gives its variable, `{ binder: T | pred }`, and
/// those of its type's enums' type arguments (`parts`, each a binder and a
/// predicate), and for each other variable named in them, where it is
/// there. A loop's invariant is one part, whose binder is `""`, as it's of
/// no value but the variables'.
#[derive(Clone)]
pub(crate) struct Refinement {
    pub(crate) parts: Vec<(String, Expr)>,
    pub(crate) env: Vec<(String, Place)>,
}

/// What the refinement checker needs of a body beyond what runs, which
/// the borrow checker's lowering knows and MIR doesn't keep: which
/// binding each variable is, and where things are in the source, for
/// messages (see `check/refine/mir.rs`). Nothing that runs reads it.
#[derive(Clone, Default)]
pub(crate) struct Notes {
    /// The id of the binding each local is, by local, if it's a variable
    /// or a parameter.
    pub(crate) ids: Vec<Option<NodeId>>,
    /// For each block that returns: where what it returns is written, and
    /// whether it's the end of the body, rather than a `return`.
    pub(crate) returns: std::collections::HashMap<Bb, (Span, bool)>,
    pub(crate) loops: Vec<LoopNote>,
    /// By statement, what messages about it say.
    pub(crate) stmts: std::collections::HashMap<Point, StmtNote>,
    /// By statement, the node of the call or `Box::new` it is, whose
    /// effects the checker's site for it says (`check::effects::Site::at`).
    pub(crate) sites: std::collections::HashMap<Point, NodeId>,
    /// By statement, the places whose values may be dropped there, as drop
    /// elaboration will drop them (`borrowck::drops::may_drop`): only in
    /// the copy kept for the refinement checker.
    pub(crate) drops: std::collections::HashMap<Point, Vec<Place>>,
    /// By statement, the places it drops by an impl of `Discard` for a
    /// refined type, whose refinement must hold of them there
    /// (`borrowck::moves::linear`, lemma W1 of docs/80-discard-when.md).
    pub(crate) drops_when: std::collections::HashMap<Point, Vec<Place>>,
}

/// A loop, as the refinement checker sees it.
#[derive(Clone)]
pub(crate) struct LoopNote {
    pub(crate) head: Bb,
    /// The loop, `while` to `}`.
    pub(crate) span: Span,
    /// Its head and every block lowered inside it, its loops' too.
    pub(crate) blocks: Vec<Bb>,
    /// The `}` of its body.
    pub(crate) end: Span,
    /// Each block that goes back to its head by a `continue`, with the
    /// `continue`'s span.
    pub(crate) continues: std::collections::HashMap<Bb, Span>,
}

/// What messages about a statement say of it.
#[derive(Clone)]
pub(crate) enum StmtNote {
    /// A call's operands' expressions (a method's receiver first), or an
    /// aggregate's fields' values, in order: where each is; and of a call
    /// through a value, its arguments' texts.
    Operands(Vec<Span>, Vec<String>),
    /// An assignment, `place = value`: where the value is, and the place's
    /// text.
    Assign { value: Span, place: String },
    /// A negated literal, `-1`, a constant to MIR: the `-`'s node, which
    /// the checker proves can't overflow.
    Negated(NodeId),
    /// A `&mut` the program writes, of the place with this text: `&mut x`,
    /// or a method's receiver borrowed as one.
    Borrow(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocalKind {
    Return,
    Param,
    /// A variable the program declares.
    Var,
    /// The closure whose body this is, its first parameter: by `&`, by
    /// `&mut` or by value, as it's `Fn`, `FnMut` or `FnOnce`. What it
    /// captured are its fields (see `Body::env`).
    Env,
    /// A value the program doesn't name, like a function's result before
    /// it's used.
    Temp,
}

/// A place a closure captured, in a variable: how, and as what the
/// variable is declared where the closure is, which says if it may be
/// changed.
#[derive(Debug, Clone)]
pub(crate) struct EnvVar {
    /// How the place is written: `p`, `p.x`, `*r`.
    pub(crate) name: String,
    pub(crate) capture: crate::ast::Capture,
    /// The variable's id (see `check/typed.rs`).
    pub(crate) id: crate::ast::NodeId,
    /// The fields and `*`s from the variable to the place
    /// (`Typed::place_path`).
    pub(crate) path: Vec<Proj>,
    /// Where it's declared.
    pub(crate) span: Span,
    pub(crate) mutable: bool,
}

#[derive(Clone)]
pub(crate) struct LocalDecl {
    /// With its regions numbered (see `regions.rs`).
    pub(crate) ty: Type,
    pub(crate) kind: LocalKind,
    pub(crate) mutable: bool,
    /// The variable's name, if it has one.
    pub(crate) name: Option<String>,
    /// Where it's declared, or for a temporary, the expression it holds.
    pub(crate) span: Span,
    /// For a variable that's `mut`, where the `mut` is, from the `mut` to
    /// the name.
    pub(crate) mut_span: Option<Span>,
    /// For a variable bound by reference (match ergonomics), whether it's
    /// `&mut`.
    pub(crate) by_ref: Option<bool>,
    /// Declared with no value, `let x;`: an assignment gives it its first
    /// one, whether it's `mut` or not.
    pub(crate) deferred: bool,
    /// For a temporary holding the `&'static` a use of a static is, the
    /// static's name, as messages write `*` of it.
    pub(crate) of_static: Option<String>,
}

/// A call that's never run: its number in `Body::unrun`, where it starts,
/// and where each statement of it is (`Body::unrun_calls`).
type UnrunCall = (usize, Point, Vec<Point>);

#[derive(Default, Clone)]
pub(crate) struct Block {
    pub(crate) stmts: Vec<Statement>,
    pub(crate) term: Option<Term>,
}

/// The types statement `st` names, beside its places' locals': what it
/// makes, casts to or drops, and the type arguments of what it calls,
/// those `targs` gives of an intrinsic copy by name among them.
pub(crate) fn named_types<'s>(
    st: &'s Statement,
    targs: impl Fn(&str) -> &'s [Type],
) -> Vec<&'s Type> {
    match &st.kind {
        StmtKind::Assign { value, .. } => match value {
            Rvalue::Aggregate(_, t, _) | Rvalue::Cast(_, t, _) => vec![t],
            Rvalue::Call(Operand::Const(Const::Fn(f, args)), _) => {
                args.iter().chain(targs(f)).collect()
            }
            _ => Vec::new(),
        },
        StmtKind::Drop(_, t) => vec![t],
        _ => Vec::new(),
    }
}

#[derive(Clone)]
pub(crate) struct Statement {
    pub(crate) kind: StmtKind,
    pub(crate) span: Span,
}

#[derive(Clone)]
pub(crate) enum StmtKind {
    /// Writes the value of the rvalue to the place. `declare` says it's a
    /// variable getting its first value, where it's declared, which it can
    /// have whether it's `mut` or not.
    Assign {
        place: Place,
        value: Rvalue,
        declare: bool,
    },
    /// Looks at what's in a place, without using it up: a `match` looking
    /// at which variant its scrutinee is.
    Inspect(Place),
    /// A local goes out of scope: what it holds is dropped, and its memory
    /// freed.
    Dead(Local),
    /// A value is *used up* by a pattern that takes it apart, where it is:
    /// a struct, or variant `.1` of an enum, that isn't `Discard`, matched
    /// by value. What the pattern's variables didn't move out of it is
    /// dropped, and then nothing's there. (See `moves::linear`.)
    Consume(Place, Option<usize>),
    /// The local has just been given a value that must have refinement
    /// `.1` of `Body::refinements`, and keep it whenever it's assigned to.
    /// Only the interpreter looks: it's what the refinement checker proved.
    Refine(Local, usize),
    /// A loop's invariant, refinement `.0` of `Body::refinements`, holds of
    /// the variables it names: at the loop's head, each time round. The
    /// `Inspect`s just before it read them, for the borrow checker; only
    /// the interpreter looks at this, at what the refinement checker
    /// proved.
    Holds(usize),
    /// A loop starts, of which the refinement checker kept guess `.0` of
    /// `Body::guesses`: what the guess is of, the variable's value plus or
    /// minus what the iterator has left at most, is kept, as it is now. At
    /// the end of the block the loop is entered from. Only the interpreter
    /// looks.
    Starts(usize),
    /// Guess `.0` of `Body::guesses` holds, of what `Starts` kept: at the
    /// loop's head, each time round. Only the interpreter looks, at what
    /// the refinement checker assumed there and proved wherever the loop
    /// goes round again (lemma G1 of docs/123-counts-inferred.md).
    Guessed(usize),
    /// A loop that says what it `ends by`, refinement `.0` of
    /// `Body::refinements`, is entered, from outside it: it hasn't gone
    /// round yet. Only the interpreter looks.
    Enters(usize),
    /// What the loop ends by, refinement `.0` of `Body::refinements`, an
    /// integer a part, is less here, at its head, than the last time round
    /// (docs/138-ends.md). The `Inspect`s just before it read what it names,
    /// for the borrow checker; only the interpreter looks at this, at what
    /// the refinement checker proved.
    Down(usize),
    /// A pattern has taken apart the value at the place, by value, and
    /// left it there, not used up, as the borrow checker knew its type to
    /// be `Discard`. Only the interpreter looks: it checks that it is, at
    /// the type it turned out to be.
    Kept(Place),
    /// What's from here to `Done(k)` is call `k` of `Body::unrun`, `by f(x);`:
    /// made for what it proves, and never run (docs/139-by.md). The borrow
    /// checker and the refinement checker go through it as if it were run,
    /// and copies are made without it (`Body::without_unrun`).
    By(usize),
    /// The end of the call `.0` of `Body::unrun`: what it made is dropped.
    Done(usize),
    /// Drops the value at the place, all of it, which must be there, by
    /// the *drop glue* of its type, `.1`: its own `discard`, or its parts,
    /// each by theirs. Then nothing's there. Only drop elaboration makes
    /// these (`borrowck/drops.rs`), after the borrow checker's done.
    Drop(Place, Type),
    /// Frees the box at the place, whose value has been moved out or
    /// dropped already. Then nothing's there. Drop elaboration makes these
    /// too, where what a box points to was moved out of.
    Free(Place),
}

#[derive(Clone)]
pub(crate) enum Term {
    Goto(Bb),
    /// To the first block if the operand is `true`, else the second.
    Branch(Operand, Bb, Bb),
    /// To the block of the first of the patterns the value at the place
    /// matches: a `match`'s arms, or which alternative of an or-pattern
    /// binds its variables. The checker made sure one does. What the
    /// patterns test, the `Inspect`s before read, for the borrow checker.
    Match(Place, Vec<Pat>, Vec<Bb>),
    Return,
    /// Control never gets here: after a call of a function that returns
    /// `!`.
    Unreachable,
}

/// What a pattern tests of a value, by index rather than by name: all
/// running needs. Integer patterns match characters too, by their scalar
/// values.
#[derive(Debug, Clone)]
pub(crate) enum Pat {
    /// Anything, as `_` and a variable do.
    Any,
    /// A number in `lo..=hi`, either end maybe open.
    Range(Option<i128>, Option<i128>),
    Bool(bool),
    /// A `&str` with these bytes.
    Str(String),
    /// Equal to the value of this local, an integer, `bool`, `char` or
    /// `&str` worked out before the match: a const's, which a pattern names
    /// (docs/100-patterns.md). By the language's own `==`, so no code of
    /// the program's runs.
    Eq(Local),
    /// Variant `.0` of an enum, with patterns for its fields.
    Variant(usize, Vec<Pat>),
    /// Patterns for some of a struct's fields, by index.
    Struct(Vec<(usize, Pat)>),
    /// Patterns for each of an array's values.
    Array(Vec<Pat>),
    /// Patterns for a slice's first values, and for its last if it may have
    /// more between them, or `None` if it has no others.
    Slice(Vec<Pat>, Option<Vec<Pat>>),
    Or(Vec<Pat>),
    /// What the reference there points to matches (match ergonomics).
    Deref(Box<Pat>),
}

/// Somewhere a value is: a local, and then fields and `*`s.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Place {
    pub(crate) local: Local,
    pub(crate) proj: Vec<Proj>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Proj {
    /// What a reference or box points to.
    Deref,
    /// Field `.0` of a struct, in declaration order.
    Field(usize),
    /// Field `.1` of variant `.0` of an enum.
    Variant(usize, usize),
    /// Value `.0` of a slice, from its first, in a pattern, which is only
    /// taken apart where it has one (docs/143-slice-patterns.md).
    Front(usize),
    /// Value `.0` of a slice from its last, which is 0, in a pattern that
    /// only a slice of `.1` values or more matches: so it's none of the
    /// first `.1 - .0 - 1`.
    Back(usize, usize),
    /// A slice's values but its first `.0` and its last `.1`: what a
    /// pattern's `rest @ ..` names, a slice too, and always the last
    /// projection of a place.
    Rest(usize, usize),
}

impl Place {
    pub(crate) fn local(local: Local) -> Place {
        Place {
            local,
            proj: Vec::new(),
        }
    }

    pub(crate) fn project(&self, p: Proj) -> Place {
        let mut place = self.clone();
        place.proj.push(p);
        place
    }

    /// Is this `other`, or a part of it?
    pub(crate) fn within(&self, other: &Place) -> bool {
        self.local == other.local && self.proj.starts_with(&other.proj)
    }
}

#[derive(Clone)]
pub(crate) enum Rvalue {
    Use(Operand),
    /// `&'r place` or `&'r mut place`, with region variable `'r`.
    Ref(usize, bool, Place),
    /// With the operator's node: whether the checker proved it can't
    /// panic is `Info::proved`'s, by node.
    Unary(UnOp, Operand, NodeId),
    /// `==` and `!=` read their operands without using them up: those are
    /// `Copy`s, whatever their types. So do `<` and the like, which on
    /// what isn't an integer call `Ord`'s method, by reference.
    Binary(BinOp, Operand, Operand, NodeId),
    /// `x as T`, to type `T`: the same number, or the character it's the
    /// scalar value of.
    Cast(Operand, Type, NodeId),
    /// A struct, variant, box, array or closure, of the type, from its
    /// parts.
    Aggregate(Agg, Type, Vec<Operand>),
    Call(Operand, Vec<Operand>),
}

/// What an `Rvalue::Aggregate` makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Agg {
    /// A struct, its fields in declaration order.
    Struct,
    /// Variant `.0` of an enum.
    Variant(usize),
    /// `Box::new(x)`.
    Box,
    /// `[a, b, c]`.
    Array,
    /// `[v; n]`, of the length the type says.
    Repeat,
    /// The closure made by the lambda with this node, of what it captures.
    Closure(NodeId),
}

impl Rvalue {
    pub(crate) fn operands(&self) -> Vec<&Operand> {
        match self {
            Rvalue::Use(o) | Rvalue::Unary(_, o, _) | Rvalue::Cast(o, ..) => vec![o],
            Rvalue::Ref(..) => Vec::new(),
            Rvalue::Binary(_, a, b, _) => vec![a, b],
            Rvalue::Aggregate(_, _, os) => os.iter().collect(),
            Rvalue::Call(f, args) => std::iter::once(f).chain(args).collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Operand {
    /// Reads the value at the place, leaving it there.
    Copy(Place),
    /// Takes the value out of the place, which has nothing in it after.
    Move(Place),
    /// A value that doesn't come from a place: a literal, or a function.
    Const(Const),
}

/// A value that doesn't come from a place.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Const {
    /// An integer, of its type: an integer type, or in generic code,
    /// maybe one that's a type parameter's.
    Int(i128, Type),
    /// A floating-point value, of its type: a float type, or in generic
    /// code, a type parameter's that's `Float`.
    Float(FloatLit, Type),
    Bool(bool),
    Char(char),
    Unit,
    /// A string literal, a `&str`.
    Str(String),
    /// A byte string literal.
    Bytes(Vec<u8>),
    /// A function, by symbol, at type arguments. A method of a trait, at
    /// `Self` first, is the impl's, once monomorphisation knows `Self`.
    Fn(String, Vec<Type>),
    /// The value of a const parameter of the function: a `usize`.
    Param(String),
    /// A `&'static` to static `.0`, by symbol: where it is, for the whole
    /// run (see docs/38-statics.md).
    Static(String),
    /// What's called is the call's first argument, its receiver: a
    /// closure, or what a bound says can be called, by `&` for `Fn`, `&mut`
    /// for `FnMut`, or by value for `FnOnce`.
    Receiver(FnKind),
    /// The PTX of the kernels of the package whose root module is `.0`,
    /// and a 0 after it, a `&'static [u8]`: what `core::gpu::ptx()` gives,
    /// called in that package, whose bytes the build makes (see
    /// `crate::gpu`, docs/114-kernels.md).
    Ptx(usize),
}

/// What a `Const::Float` is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FloatLit {
    /// A literal, as written: its value is the nearest of its type
    /// (`types::float_bits`), worked out where the type is known, so never
    /// rounded twice.
    Text(String),
    /// A const's value, by its bits, of a type that's known.
    Bits(u64),
}

impl FloatLit {
    /// Its bits, as a `t`.
    pub(crate) fn bits(&self, t: crate::types::FloatTy) -> u64 {
        match self {
            FloatLit::Text(x) => {
                crate::types::float_bits(x, t).expect("the checker says it's finite")
            }
            FloatLit::Bits(b) => *b,
        }
    }
}

impl std::fmt::Display for FloatLit {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            FloatLit::Text(x) => f.write_str(x),
            FloatLit::Bits(b) => write!(f, "{b:#x}"),
        }
    }
}

impl Operand {
    pub(crate) fn place(&self) -> Option<&Place> {
        match self {
            Operand::Copy(p) | Operand::Move(p) => Some(p),
            Operand::Const(_) => None,
        }
    }
}

impl Body {
    /// The body as it runs: with the types' regions erased, which matter
    /// only to the borrow checker.
    pub(crate) fn erased(&self) -> Body {
        Body {
            locals: (self.locals.iter())
                .map(|l| LocalDecl {
                    ty: l.ty.erased(),
                    name: l.name.clone(),
                    of_static: l.of_static.clone(),
                    mut_span: l.mut_span,
                    ..*l
                })
                .collect(),
            blocks: self.blocks.clone(),
            params: self.params,
            env: self.env.clone(),
            changed_by_closures: Vec::new(),
            unique_by_closures: Vec::new(),
            heads: self.heads.clone(),
            drop_uses: Default::default(),
            refinements: self.refinements.clone(),
            unsafe_blocks: self.unsafe_blocks.clone(),
            guesses: self.guesses.clone(),
            unrun: self.unrun.clone(),
        }
    }

    /// Replaces every type in the body, `t`, with `f(t)`: the effect
    /// variables the checker had left in them with the sets it settled on
    /// (see `Checker::keep_mir`).
    pub(crate) fn map_types(&mut self, f: &mut impl FnMut(&Type) -> Type) {
        fn operand(o: &mut Operand, f: &mut impl FnMut(&Type) -> Type) {
            match o {
                Operand::Const(Const::Int(_, t) | Const::Float(_, t)) => *t = f(t),
                Operand::Const(Const::Fn(_, args)) => args.iter_mut().for_each(|t| *t = f(t)),
                _ => {}
            }
        }
        for l in &mut self.locals {
            l.ty = f(&l.ty);
        }
        for block in &mut self.blocks {
            for s in &mut block.stmts {
                match &mut s.kind {
                    StmtKind::Assign { value, .. } => {
                        match value {
                            Rvalue::Cast(_, t, _) | Rvalue::Aggregate(_, t, _) => *t = f(t),
                            _ => {}
                        }
                        match value {
                            Rvalue::Use(o) | Rvalue::Unary(_, o, _) | Rvalue::Cast(o, ..) => {
                                operand(o, f)
                            }
                            Rvalue::Ref(..) => {}
                            Rvalue::Binary(_, a, b, _) => {
                                operand(a, f);
                                operand(b, f);
                            }
                            Rvalue::Aggregate(_, _, os) => {
                                os.iter_mut().for_each(|o| operand(o, f))
                            }
                            Rvalue::Call(c, args) => {
                                operand(c, f);
                                args.iter_mut().for_each(|o| operand(o, f));
                            }
                        }
                    }
                    StmtKind::Drop(_, t) => *t = f(t),
                    _ => {}
                }
            }
            if let Some(Term::Branch(o, ..)) = &mut block.term {
                operand(o, f);
            }
        }
    }

    /// Keeps guess `g` of the loop whose head is `head`, for the
    /// interpreter to check: what it's of is kept as the loop starts
    /// (`StmtKind::Starts`), at the end of each block control gets to
    /// without going through the head that goes on to it, which is the
    /// one block the loop is entered from, by a `goto`; and it must hold at
    /// the head, each time round (`StmtKind::Guessed`). Which block is
    /// the head's stays so through drop elaboration, which only adds
    /// blocks; where the block before it ends may not.
    pub(crate) fn guessed(&mut self, head: Bb, g: Guess, span: Span) {
        let guess = self.guesses.len();
        self.guesses.push(g);
        let mut outside = vec![false; self.blocks.len()];
        let mut todo = vec![Bb(0)];
        while let Some(b) = todo.pop() {
            if b != head && !std::mem::replace(&mut outside[b.0], true) {
                todo.extend(self.successors(b));
            }
        }
        for b in (0..self.blocks.len()).filter(|b| outside[*b]) {
            if self.successors(Bb(b)).contains(&head) {
                let kind = StmtKind::Starts(guess);
                self.blocks[b].stmts.push(Statement { kind, span });
            }
        }
        // After those of the head already, in the order they were kept.
        let stmts = &mut self.blocks[head.0].stmts;
        let at = (stmts.iter())
            .take_while(|s| matches!(s.kind, StmtKind::Guessed(_)))
            .count();
        let kind = StmtKind::Guessed(guess);
        stmts.insert(at, Statement { kind, span });
    }

    /// The closures it makes, each by its lambda's node.
    pub(crate) fn closures_made(&self) -> impl Iterator<Item = NodeId> {
        (self.blocks.iter().flat_map(|b| &b.stmts)).filter_map(|s| match &s.kind {
            StmtKind::Assign {
                value: Rvalue::Aggregate(Agg::Closure(id), ..),
                ..
            } => Some(*id),
            _ => None,
        })
    }

    /// Empties each block that control can't get to, and says which it can:
    /// a block keeps its number.
    pub(crate) fn blank_unreached(&mut self) -> Vec<bool> {
        let mut reached = vec![false; self.blocks.len()];
        let mut next = vec![Bb(0)];
        while let Some(b) = next.pop() {
            if !std::mem::replace(&mut reached[b.0], true) {
                next.extend(self.successors(b));
            }
        }
        for (block, reached) in self.blocks.iter_mut().zip(&reached) {
            if !reached {
                *block = Block::default();
            }
        }
        reached
    }

    /// Each call in the body that's never run, `by f(x);`, by its number in
    /// `unrun`: where it starts, its `By`, and where every statement of it
    /// is, its `Done` last. One that control can't get to has none. Or the
    /// number of one that never gives anything back, so whose `Done`
    /// control never gets to, which the borrow checker refuses
    /// (`borrowck::unrun`): after it, there's none.
    pub(crate) fn unrun_calls(&self) -> Result<Vec<UnrunCall>, usize> {
        let mut out = Vec::new();
        if self.unrun.is_empty() {
            return Ok(out);
        }
        for (b, block) in self.blocks.iter().enumerate() {
            for (index, s) in block.stmts.iter().enumerate() {
                let StmtKind::By(k) = s.kind else { continue };
                let from = Point {
                    block: Bb(b),
                    index,
                };
                let (mut points, mut done) = (Vec::new(), None);
                let mut seen = vec![false; self.blocks.len()];
                let mut next = vec![(from.block, index + 1)];
                while let Some((block, first)) = next.pop() {
                    let stmts = &self.blocks[block.0].stmts;
                    let end = (first..stmts.len())
                        .find(|&i| matches!(stmts[i].kind, StmtKind::Done(d) if d == k));
                    let last = end.unwrap_or(stmts.len());
                    points.extend((first..last).map(|index| Point { block, index }));
                    match end {
                        Some(index) => done = Some(Point { block, index }),
                        None => next.extend(
                            (self.successors(block).into_iter())
                                .filter(|s| !std::mem::replace(&mut seen[s.0], true))
                                .map(|s| (s, 0)),
                        ),
                    }
                }
                points.push(done.ok_or(k)?);
                out.push((k, from, points));
            }
        }
        Ok(out)
    }

    /// The body as it runs: without the calls it makes only for what they
    /// prove, whose own locals are left as `()`s nothing names, and whose
    /// blocks as ones nothing goes to.
    pub(crate) fn without_unrun(&self) -> Body {
        let mut out = self.clone();
        for (_, from, points) in self.unrun_calls().expect("each gives something back") {
            // What's after it goes where it starts: into its block, or, if
            // it's in blocks of its own, into the one it ends in, which
            // nothing else goes to.
            let done = *points.last().expect("its `Done`");
            for p in &points {
                out.blocks[p.block.0].stmts[p.index].kind = StmtKind::Done(0);
            }
            out.blocks[from.block.0].stmts[from.index].kind = StmtKind::Done(0);
            if done.block != from.block {
                out.blocks[from.block.0].term = Some(Term::Goto(done.block));
            }
        }
        for block in &mut out.blocks {
            (block.stmts).retain(|s| !matches!(s.kind, StmtKind::By(_) | StmtKind::Done(_)));
        }
        for l in std::mem::take(&mut out.unrun).into_iter().flatten() {
            out.locals[l].ty = Type::Unit;
        }
        out
    }

    /// The blocks control can go to after `b`.
    pub(crate) fn successors(&self, b: Bb) -> Vec<Bb> {
        match &self.blocks[b.0].term {
            Some(Term::Goto(t)) => vec![*t],
            Some(Term::Branch(_, t, f)) => vec![*t, *f],
            Some(Term::Match(_, _, ts)) => ts.clone(),
            Some(Term::Return | Term::Unreachable) | None => Vec::new(),
        }
    }

    /// Can control get from point `from` to point `to` without going back
    /// round a loop, to its head from inside it? Then what happens at
    /// `from` can happen before `to` in the same time round.
    pub(crate) fn same_round(&self, from: Point, to: Point) -> bool {
        if from.block == to.block && from.index < to.index {
            return true;
        }
        let back = |b: Bb, s: Bb| self.heads.contains(&s) && s.0 < b.0;
        let mut seen = vec![false; self.blocks.len()];
        let mut todo = vec![from.block];
        while let Some(b) = todo.pop() {
            for s in self.successors(b) {
                if back(b, s) || std::mem::replace(&mut seen[s.0], true) {
                    continue;
                }
                if s == to.block {
                    return true;
                }
                todo.push(s);
            }
        }
        false
    }

    /// The blocks that can come right before each block.
    pub(crate) fn predecessors(&self) -> Vec<Vec<Bb>> {
        let mut preds = vec![Vec::new(); self.blocks.len()];
        for b in 0..self.blocks.len() {
            for s in self.successors(Bb(b)) {
                preds[s.0].push(Bb(b));
            }
        }
        preds
    }
}

impl fmt::Display for Body {
    /// For debugging the borrow checker.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (i, l) in self.locals.iter().enumerate() {
            let name = l.name.as_deref().unwrap_or("");
            writeln!(f, "let _{i}: {:?} // {name} {:?}", l.ty, l.kind)?;
        }
        for (b, block) in self.blocks.iter().enumerate() {
            writeln!(f, "bb{b}:")?;
            for s in &block.stmts {
                match &s.kind {
                    StmtKind::Assign { place, value, .. } => {
                        writeln!(f, "    {place:?} = {}", show_rvalue(value))?
                    }
                    StmtKind::Inspect(p) => writeln!(f, "    inspect {p:?}")?,
                    StmtKind::Dead(l) => writeln!(f, "    dead _{}", l.0)?,
                    StmtKind::Consume(p, v) => writeln!(f, "    consume {p:?} {v:?}")?,
                    StmtKind::Refine(l, r) => writeln!(f, "    refine _{} {r}", l.0)?,
                    StmtKind::Holds(r) => writeln!(f, "    holds {r}")?,
                    StmtKind::Starts(g) => writeln!(f, "    starts {g}")?,
                    StmtKind::Guessed(g) => writeln!(f, "    guessed {g}")?,
                    StmtKind::Enters(r) => writeln!(f, "    enters {r}")?,
                    StmtKind::Down(r) => writeln!(f, "    down {r}")?,
                    StmtKind::Kept(p) => writeln!(f, "    kept {p:?}")?,
                    StmtKind::By(k) => writeln!(f, "    by {k}")?,
                    StmtKind::Done(k) => writeln!(f, "    done {k}")?,
                    StmtKind::Drop(p, t) => writeln!(f, "    drop {p:?}: {t}")?,
                    StmtKind::Free(p) => writeln!(f, "    free {p:?}")?,
                }
            }
            match &block.term {
                Some(Term::Goto(t)) => writeln!(f, "    goto bb{}", t.0)?,
                Some(Term::Branch(o, t, e)) => {
                    writeln!(f, "    if {o:?} bb{} else bb{}", t.0, e.0)?
                }
                Some(Term::Match(p, pats, ts)) => writeln!(f, "    match {p:?} {pats:?} {ts:?}")?,
                Some(Term::Return) => writeln!(f, "    return")?,
                Some(Term::Unreachable) => writeln!(f, "    unreachable")?,
                None => writeln!(f, "    <none>")?,
            }
        }
        Ok(())
    }
}

fn show_rvalue(r: &Rvalue) -> String {
    match r {
        Rvalue::Use(o) => format!("{o:?}"),
        Rvalue::Ref(v, m, p) => format!("&'{v} {}{p:?}", if *m { "mut " } else { "" }),
        Rvalue::Unary(op, o, _) => format!("{op}{o:?}"),
        Rvalue::Binary(op, a, b, _) => format!("{a:?} {op} {b:?}"),
        Rvalue::Cast(o, t, _) => format!("{o:?} as {t}"),
        Rvalue::Aggregate(k, t, os) => format!("{k:?}<{t}>{os:?}"),
        Rvalue::Call(c, args) => format!("call {c:?}{args:?}"),
    }
}

impl fmt::Debug for Body {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// How `t mono` names what a body's aggregates make: struct fields and
/// enum variants, by their types' copies' names and their indices.
pub(crate) trait Names {
    fn field(&self, ty: &str, i: usize) -> Option<String>;
    fn variant(&self, ty: &str, i: usize) -> Option<String>;
}

impl Body {
    /// The body as `t mono` prints it, each line indented by `indent`: its
    /// locals, then its blocks, those control can't get to left out.
    pub(crate) fn render(&self, indent: &str, names: &dyn Names) -> String {
        let mut out = String::new();
        for (i, l) in self.locals.iter().enumerate() {
            let m = if l.mutable && l.kind != LocalKind::Temp && i > 0 {
                "mut "
            } else {
                ""
            };
            let what = match (&l.name, l.kind) {
                (Some(n), _) => format!(" // {n}"),
                (None, LocalKind::Env) => " // the closure".to_string(),
                _ => String::new(),
            };
            out.push_str(&format!("{indent}let {m}_{i}: {};{what}\n", l.ty));
        }
        for (b, block) in self.blocks.iter().enumerate() {
            let Some(term) = &block.term else { continue };
            out.push_str(&format!("{indent}bb{b}: {{\n"));
            let inner = format!("{indent}    ");
            for s in &block.stmts {
                let line = match &s.kind {
                    StmtKind::Assign { place, value, .. } => {
                        format!("{} = {}", show_place(place), show_rv(value, names))
                    }
                    StmtKind::Inspect(p) => format!("inspect {}", show_place(p)),
                    StmtKind::Dead(l) => format!("dead _{}", l.0),
                    StmtKind::Consume(p, _) => format!("consume {}", show_place(p)),
                    StmtKind::Kept(p) => format!("kept {}", show_place(p)),
                    StmtKind::By(k) => format!("by {k}"),
                    StmtKind::Done(k) => format!("done {k}"),
                    StmtKind::Drop(p, _) => format!("drop {}", show_place(p)),
                    StmtKind::Free(p) => format!("free {}", show_place(p)),
                    StmtKind::Holds(r) => {
                        let (_, pred) = &self.refinements[*r].parts[0];
                        format!("holds {}", crate::pretty::expr_text(pred))
                    }
                    StmtKind::Starts(g) => format!("starts {}", self.guesses[*g].sum()),
                    StmtKind::Guessed(g) => {
                        let g = &self.guesses[*g];
                        let (sum, op) = (g.sum(), g.op());
                        format!("guessed {sum} {op} what it started as")
                    }
                    StmtKind::Enters(r) | StmtKind::Down(r) => {
                        let by: Vec<String> = (self.refinements[*r].parts.iter())
                            .map(|(_, e)| crate::pretty::expr_text(e))
                            .collect();
                        let what = match &s.kind {
                            StmtKind::Enters(_) => "enters, ends by",
                            _ => "down",
                        };
                        format!("{what} {}", by.join(", "))
                    }
                    StmtKind::Refine(l, r) => {
                        let r = &self.refinements[*r];
                        let parts: Vec<String> = (r.parts.iter())
                            .map(|(binder, pred)| {
                                let pred = crate::pretty::expr_text(pred);
                                format!("{{ {binder} | {pred} }}")
                            })
                            .collect();
                        format!("refine _{} {}", l.0, parts.join(" "))
                    }
                };
                out.push_str(&format!("{inner}{line};\n"));
            }
            let line = match term {
                Term::Goto(t) => format!("goto bb{}", t.0),
                Term::Branch(o, t, e) => {
                    format!("if {} {{ bb{} }} else {{ bb{} }}", show_op(o), t.0, e.0)
                }
                Term::Match(p, pats, ts) => {
                    let arms: Vec<String> = (pats.iter().zip(ts))
                        .map(|(pat, t)| format!("{} => bb{}", show_pat(pat), t.0))
                        .collect();
                    format!("match {} {{ {} }}", show_place(p), arms.join(", "))
                }
                Term::Return => "return".to_string(),
                Term::Unreachable => "unreachable".to_string(),
            };
            out.push_str(&format!("{inner}{line};\n{indent}}}\n"));
        }
        out
    }
}

impl Guess {
    /// What it's of, as `t mono` prints it: the variable plus or minus what
    /// the iterator has left at most; the value; or the measure of it.
    fn sum(&self) -> String {
        let var = show_place(&self.var);
        match &self.of {
            GuessOf::Count { iter, .. } => {
                let op = if self.up { "+" } else { "-" };
                format!("{var} {op} _{}.most()", iter.0)
            }
            GuessOf::Value => var,
            GuessOf::Measure(m) => format!("{m}({var})"),
        }
    }
}

fn show_place(p: &Place) -> String {
    let mut s = format!("_{}", p.local.0);
    for proj in &p.proj {
        s = match proj {
            Proj::Deref => format!("(*{s})"),
            Proj::Field(i) => format!("{s}.{i}"),
            Proj::Variant(v, i) => format!("({s} as #{v}).{i}"),
            Proj::Front(i) => format!("{s}[{i}]"),
            Proj::Back(i, _) => format!("{s}[-{}]", i + 1),
            Proj::Rest(front, back) => format!("{s}[{front}..-{back}]"),
        };
    }
    s
}

fn show_op(o: &Operand) -> String {
    match o {
        Operand::Copy(p) => format!("copy {}", show_place(p)),
        Operand::Move(p) => format!("move {}", show_place(p)),
        Operand::Const(c) => match c {
            Const::Int(n, t) => format!("{n}_{t}"),
            Const::Float(x, t) => format!("{x}_{t}"),
            Const::Bool(b) => b.to_string(),
            Const::Char(c) => format!("{c:?}"),
            Const::Unit => "()".to_string(),
            Const::Str(s) => format!("{s:?}"),
            Const::Bytes(b) => format!("b{:?}", String::from_utf8_lossy(b)),
            Const::Fn(name, args) if args.is_empty() => name.clone(),
            Const::Fn(name, args) => {
                let args: Vec<String> = args.iter().map(Type::to_string).collect();
                format!("{name}::<{}>", args.join(", "))
            }
            Const::Param(name) => name.clone(),
            Const::Static(name) => format!("&{name}"),
            Const::Receiver(_) => "<receiver>".to_string(),
            Const::Ptx(p) => format!("<the PTX of package {p}>"),
        },
    }
}

fn show_ops(os: &[Operand]) -> String {
    os.iter().map(show_op).collect::<Vec<_>>().join(", ")
}

fn show_rv(r: &Rvalue, names: &dyn Names) -> String {
    match r {
        Rvalue::Use(o) => show_op(o),
        Rvalue::Ref(_, m, p) => format!("&{}{}", if *m { "mut " } else { "" }, show_place(p)),
        Rvalue::Unary(op, o, _) => format!("{op}{}", show_op(o)),
        Rvalue::Binary(op, a, b, _) => format!("{} {op} {}", show_op(a), show_op(b)),
        Rvalue::Cast(o, t, _) => format!("{} as {t}", show_op(o)),
        Rvalue::Aggregate(k, t, os) => {
            let copy = match t {
                Type::Adt(name, _, args) => crate::mono::mangle(name, args),
                t => t.to_string(),
            };
            match k {
                Agg::Struct => {
                    let fields: Vec<String> = (os.iter().enumerate())
                        .map(|(i, o)| {
                            let f = names.field(&copy, i).unwrap_or_else(|| i.to_string());
                            format!("{f}: {}", show_op(o))
                        })
                        .collect();
                    format!("{copy} {{ {} }}", fields.join(", "))
                }
                Agg::Variant(i) => {
                    let v = names.variant(&copy, *i).unwrap_or_else(|| format!("#{i}"));
                    match os.is_empty() {
                        true => format!("{copy}::{v}"),
                        false => format!("{copy}::{v}({})", show_ops(os)),
                    }
                }
                Agg::Box => format!("Box::new({})", show_ops(os)),
                Agg::Array => format!("[{}]", show_ops(os)),
                Agg::Repeat => match t {
                    Type::Array(_, n) => format!("[{}; {n}]", show_ops(os)),
                    _ => format!("[{}; ?]", show_ops(os)),
                },
                Agg::Closure(id) => format!("{{closure#{}}}({})", id.0, show_ops(os)),
            }
        }
        Rvalue::Call(f, args) => match f {
            Operand::Const(Const::Receiver(_)) => match args.split_first() {
                Some((recv, rest)) => format!("({})({})", show_op(recv), show_ops(rest)),
                None => "<receiver>()".to_string(),
            },
            f => format!("{}({})", show_op(f), show_ops(args)),
        },
    }
}

impl Pat {
    /// The locals it reads: what each `Eq` in it compares with.
    pub(crate) fn locals(&self) -> Vec<Local> {
        match self {
            Pat::Eq(l) => vec![*l],
            Pat::Variant(_, pats) | Pat::Array(pats) | Pat::Or(pats) => {
                pats.iter().flat_map(Pat::locals).collect()
            }
            Pat::Struct(fields) => fields.iter().flat_map(|(_, p)| p.locals()).collect(),
            Pat::Slice(front, back) => (front.iter().chain(back.iter().flatten()))
                .flat_map(Pat::locals)
                .collect(),
            Pat::Deref(p) => p.locals(),
            Pat::Any | Pat::Range(..) | Pat::Bool(_) | Pat::Str(_) => Vec::new(),
        }
    }
}

fn show_pat(p: &Pat) -> String {
    match p {
        Pat::Any => "_".to_string(),
        Pat::Range(Some(a), Some(b)) if a == b => a.to_string(),
        Pat::Range(a, b) => format!(
            "{}..={}",
            a.map_or(String::new(), |a| a.to_string()),
            b.map_or(String::new(), |b| b.to_string())
        ),
        Pat::Bool(b) => b.to_string(),
        Pat::Str(s) => crate::lexer::str_literal(s),
        Pat::Eq(l) => format!("== _{}", l.0),
        Pat::Variant(i, pats) if pats.is_empty() => format!("#{i}"),
        Pat::Variant(i, pats) => format!("#{i}({})", show_pats(pats)),
        Pat::Struct(fields) => {
            let fields: Vec<String> = (fields.iter())
                .map(|(i, p)| format!("{i}: {}", show_pat(p)))
                .collect();
            format!("{{ {} }}", fields.join(", "))
        }
        Pat::Array(pats) | Pat::Slice(pats, None) => format!("[{}]", show_pats(pats)),
        Pat::Slice(front, Some(back)) => {
            let front: String = front.iter().map(|p| show_pat(p) + ", ").collect();
            let back: String = back
                .iter()
                .map(|p| ", ".to_string() + &show_pat(p))
                .collect();
            format!("[{front}..{back}]")
        }
        Pat::Or(alts) => alts.iter().map(show_pat).collect::<Vec<_>>().join(" | "),
        Pat::Deref(p) => format!("&{}", show_pat(p)),
    }
}

fn show_pats(ps: &[Pat]) -> String {
    ps.iter().map(show_pat).collect::<Vec<_>>().join(", ")
}
