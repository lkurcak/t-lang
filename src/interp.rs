//! The interpreter. It gives the language its meaning (its *dynamic
//! semantics*) so we can check that the type system is right, and it's
//! what a backend has to agree with.
//!
//! It runs MIR (`mir.rs`): the borrow checker builds each function's from
//! its checked body and checks it, monomorphisation copies it for each
//! list of type arguments, and this runs the copies, a basic block at a
//! time. So what runs is what the borrow checker checked, the order things
//! happen in and where each value goes away included (docs/32-mir.md).
//!
//! Look at how often this file calls `unsound(..)`: every place where a value
//! could have the "wrong shape", like adding a bool, calling an int, an `if`
//! on a number, or a `match` where no arm fits. The type checker promises
//! those places are unreachable for every program it accepts. That promise
//! is the *type soundness* theorem ("well-typed programs don't go wrong"),
//! and those calls are where you'd see it fail if the checker had a bug.
//!
//! Since step 5 it also keeps memory the way a compiled program would, so
//! that the borrow checker's promises can fail here too. Every local lives
//! in a *slot*, made when it's first given a value and freed when it goes
//! out of scope (`StmtKind::Dead`); a box's value lives in a slot on the
//! *heap*, freed when the box is dropped. A reference is the address of a
//! slot and the path to a field in it, so following one to a slot that was
//! freed is a *dangling reference*. Moving a value out of a place leaves
//! `Value::Moved` behind, so using it again is a *use after move*, and
//! freeing a box twice a *double free*. A function that returns with a
//! local still in a slot is a bug in the lowering, and at the end, the heap
//! must be empty: anything left is a *leak*. The borrow checker promises
//! none of those happen (docs/05-ownership.md).
//!
//! Since step 6a.1 it keeps linear values the same way. What moves and
//! what's copied, and which patterns use up what they take apart, is what
//! the borrow checker decided, by the types it knew: in generic code, a
//! value of a type parameter that isn't known to be `Copy` moves, even
//! where it's an `i64`, so that a body means the same at every type. The
//! types monomorphisation made, which say which are `Copy` and which
//! `Discard`, only check those decisions: a copy of a value whose type isn't
//! `Copy`, or a value taken apart by value and not used up whose type isn't
//! `Discard` (`StmtKind::Kept`), is a checker bug. Throwing away whole a
//! value that isn't `Discard`, rather than using it up, is a leak too
//! (docs/06a.1-linear-types.md). Except on the way out of a run-time error:
//! that's a panic, which aborts, so nothing is really dropped.
//!
//! What's dropped where was worked out before it runs, by drop elaboration
//! (`borrowck/drops.rs`): a `drop` runs its type's glue, which
//! monomorphisation wrote (`mono/glue.rs`), sometimes behind a drop flag.
//! What this still sees, what's in each slot, checks that: a `drop` of what
//! isn't all there, or a `dead`, assignment or pattern leaving behind what
//! needed dropping, is a bug in elaboration (docs/32.1-drops.md).

use crate::ast::*;
use crate::error::{Error, Span};
use crate::fx::FxBuild;
use crate::intrinsic::{
    ArgsOp, ArrayOp, AtomicOp, ClockOp, EnvOp, FloatOp, FsOp, Intrinsic, MessageOp, Output,
    OutputOp, PtrOp, RawBufOp, ReadDirOp, ReadFileOp, SliceOp, SlotsOp, StdinOp, VolatileOp,
};
use crate::mono::{glue_name, is_glue};
use crate::types::{FloatTy, IntTy, Type};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::rc::Rc;

mod floats;
mod threads;

/// Deep enough for any reasonable recursion, shallow enough to stop runaway
/// recursion with an error instead of crashing the interpreter itself.
const MAX_CALL_DEPTH: usize = 10_000;

/// What a call says of where an abort under it is shown (see
/// `Interp::blamed`).
#[derive(Debug, Clone, Copy)]
enum Blame {
    /// Where it happens: what was called doesn't blame its caller.
    No,
    /// At the call, and further out if that's in a body that blames its
    /// caller too.
    Caller,
    /// At the call, and nowhere further out: a call through a value, whose
    /// site is where the value was made.
    Here,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// An integer, of its type: always one of that type's values, here on
    /// a 64-bit machine.
    Int(i128, IntTy),
    /// A float, of its type, by its bits (see `floats`): so the same value
    /// as another exactly when its bits are.
    Float(u64, crate::types::FloatTy),
    Bool(bool),
    /// A character: a Unicode scalar value, as Rust's `char` is.
    Char(char),
    Unit,
    /// A function, by name. It can only see its own parameters and other
    /// functions. Nested ones have been lifted to the top level by now,
    /// under their symbols (see `lift.rs`). For one that blames its caller,
    /// or an intrinsic, where it was made a value: its caller, wherever
    /// it's called through the value (docs/34-blame-caller.md, B3).
    Fn(String, Option<Span>),
    /// A closure: an anonymous function, plus the local variables it can see.
    Closure(Closure),
    /// A struct: its type's name, and its fields in declaration order.
    Struct(String, Vec<(String, Value)>),
    /// An enum value: its type's name, which variant, and that variant's fields.
    Variant(String, String, Vec<Value>),
    /// A reference, `&` or `&mut`: where the value it points to is.
    Ref(Ptr),
    /// A box: where its value is, on the heap.
    Box(Ptr),
    /// A `RawBuf`: where its slots are, on the heap, as a `Slots`.
    RawBuf(Ptr),
    /// A `core::ffi::Ptr`: `None` if it's null, else where what it points
    /// to is, as a reference's, of a run of values if it was a slice's
    /// first, and their type, which a `cast` doesn't change. The
    /// interpreter makes no other, as it calls no C (docs/112-ffi.md).
    Addr(Option<(Ptr, Pointee)>),
    /// A `JoinHandle`: which thread it's of, by number (see `threads`).
    Thread(usize),
    /// An arena's `Slots`: where its values are, on the heap, as a `Slots`
    /// of a `Box` for each, in the order they were put in.
    Arena(Ptr),
    /// The slots of a `RawBuf`, each a value, or `Moved` if it's
    /// uninitialised, on the heap, where a `RawBuf` points. Or an array's
    /// values, `[T; N]`, wherever the array is, exactly `N` of them (lemma
    /// A1 of docs/22-arrays.md), each `Moved` once a pattern has moved it
    /// out.
    Slots(Vec<Value>),
    /// What's left in a place whose value was moved out.
    Moved,
}

/// Where a value is: a slot, and the fields to follow inside the value
/// there, each by its index among its struct's or variant's fields.
#[derive(Debug, Clone, PartialEq)]
pub struct Ptr {
    slot: usize,
    /// Which use of the slot it points into. Each time a slot is freed, it
    /// counts up, so a pointer from before isn't fooled by the slot's next
    /// use.
    generation: u64,
    path: Vec<usize>,
    /// For a slice, `[T]`: which of the `Slots` there it is, as the index
    /// of the first and how many. A reference to a slice is one with this.
    range: Option<(usize, usize)>,
}

impl Ptr {
    /// Field `i` of the value this points to.
    fn field(&self, i: usize) -> Ptr {
        let mut p = self.clone();
        p.path.push(i);
        p
    }

    /// Slots `lo..lo + len` of the `Slots` this points to, as a slice.
    fn slice(&self, lo: usize, len: usize) -> Ptr {
        Ptr {
            range: Some((lo, len)),
            ..self.clone()
        }
    }
}

/// What `|x| x + n` evaluates to: its code, the name of its body's copy
/// (see `mono::closure_copy`), and what it captured, its *environment*:
/// for each variable, a reference to it, or its value, moved or copied in,
/// as `Lambda::modes` says (see docs/06c-closures.md). Like a struct's
/// fields, as that's what it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Closure {
    pub code: String,
    pub env: Vec<(String, Value)>,
}

/// How the body of a closure takes the closure: `Some(m)` by reference,
/// `&mut` if `m`, as it's `Fn` or `FnMut`; `None` by value, as it's
/// `FnOnce`.
pub(crate) fn env_by(body: &crate::mir::Body) -> Option<bool> {
    let env = (body.locals.get(1))
        .filter(|l| l.kind == crate::mir::LocalKind::Env)
        .unwrap_or_else(|| unsound("a closure's body that doesn't take the closure"));
    match &env.ty {
        crate::types::Type::Ref(_, m, _) => Some(*m),
        _ => None,
    }
}

/// A function or closure being run: its body, the copy of the function
/// it's in, the function's name if it's a function's, and the slot of
/// each of its locals that has one.
struct Frame<'p> {
    body: &'p crate::mir::Body,
    f: Option<&'p str>,
    slots: Vec<Option<Ptr>>,
    /// What each `old(..)` in its loops' invariants was when it was
    /// called, by node (`Interp::entry_olds`).
    olds: HashMap<NodeId, PredValue, FxBuild>,
    /// What each guess the checker kept of its `for`s' loops was of as its
    /// loop last started, by the guess (`Interp::starts`).
    starts: HashMap<usize, i128, FxBuild>,
    /// What each loop that says what it ends by did the last time round, by
    /// its refinement (`Interp::down`).
    downs: HashMap<usize, Vec<i128>, FxBuild>,
}

/// Each function that says it `ends` being run, by its declaration: for
/// each call of it, how many calls of glue there were then
/// (`Interp::glue_calls`), and what it ends by (`Interp::goes_down`).
type Going = HashMap<*const FnDecl, Vec<(usize, Vec<i128>)>, FxBuild>;

/// Where a function or closure being run is: the `unsafe` blocks of its
/// body, the statement it's at, and the function's name, if it's one.
#[derive(Clone)]
struct Site<'p> {
    unsafe_blocks: &'p [Span],
    span: Span,
    f: Option<&'p str>,
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Int(n, _) => write!(f, "{n}"),
            Value::Float(x, t) => f.write_str(&floats::show(*x, *t)),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Char(c) => write!(f, "{c}"),
            Value::Unit => f.write_str("()"),
            Value::Fn(name, _) => write!(f, "<fn {}>", crate::check::source_name(name)),
            Value::Closure(_) => f.write_str("<closure>"),
            Value::Ref(_) => f.write_str("<reference>"),
            Value::Box(_) => f.write_str("<box>"),
            Value::RawBuf(_) => f.write_str("<buffer>"),
            Value::Addr(None) => f.write_str("<null>"),
            Value::Addr(Some(_)) => f.write_str("<address>"),
            Value::Arena(_) => f.write_str("<arena>"),
            Value::Thread(id) => write!(f, "<thread {id}>"),
            Value::Slots(_) => f.write_str("<slots>"),
            Value::Moved => f.write_str("<moved>"),
            Value::Struct(name, fields) if fields.is_empty() => {
                write!(f, "{} {{}}", crate::check::source_name(name))
            }
            Value::Struct(name, fields) => {
                write!(f, "{} {{ ", crate::check::source_name(name))?;
                for (i, (field, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{field}: {v}")?;
                }
                f.write_str(" }")
            }
            Value::Variant(ty, variant, fields) => {
                write!(f, "{}::{variant}", crate::check::source_name(ty))?;
                if !fields.is_empty() {
                    f.write_str("(")?;
                    for (i, v) in fields.iter().enumerate() {
                        if i > 0 {
                            f.write_str(", ")?;
                        }
                        write!(f, "{v}")?;
                    }
                    f.write_str(")")?;
                }
                Ok(())
            }
        }
    }
}

/// Runs `main`, with `term` as its streams. Anything the program prints goes there, even if the
/// program later fails.
pub fn run(program: &crate::mono::Executable, term: &mut dyn Terminal) -> Result<Value, Error> {
    run_entry(program, "main", term).result
}

/// How running an entry ended: its value or error, and whether it
/// aborted by a panic (not by running out of memory, or of stack).
pub struct Ended {
    pub result: Result<Value, Error>,
    pub panicked: bool,
}

/// Runs `entry`, `main` or a test, as the program: with its own memory,
/// and, for `main`, the `Os`. An error it gives back is reported, and
/// after it, everything must have been freed. Tests don't share anything:
/// each run starts from nothing (docs/31-tests.md, T2).
pub fn run_entry(program: &crate::mono::Executable, entry: &str, term: &mut dyn Terminal) -> Ended {
    let mut interp = Interp::new(program, term, 64, None);
    let result = interp.entry(program, entry);
    Ended {
        result,
        panicked: interp.panicked,
    }
}

/// `run_entry`, but for its threads: what a compiled program's may do in
/// any order is done in an order that depends on `seed` alone. At each
/// point where one can see what another does, any that can goes on; a
/// `wake_one` wakes any that sleeps there; and now and then one that would
/// sleep doesn't. So many seeds try many of the ways a program may go
/// (docs/141-waiting.md).
pub fn run_shuffled(
    program: &crate::mono::Executable,
    entry: &str,
    term: &mut dyn Terminal,
    seed: u64,
) -> Ended {
    let mut interp = Interp::new(program, term, 64, None);
    interp.threads.chance = Some(seed);
    let result = interp.entry(program, entry);
    Ended {
        result,
        panicked: interp.panicked,
    }
}

/// Why working out a const's value failed (`evaluate`).
pub(crate) enum Failed {
    /// It aborted: panicked, or ran out of stack, with this error.
    Aborted(Error),
    /// It took more than its budget of steps.
    Budget,
}

/// The value const `entry` gives, worked out on a machine whose `usize` is
/// `bits` bits, in at most `budget` steps, each a basic block: as plain
/// data, which a const's type says it is (lemma C4 of docs/36-consts.md).
pub(crate) fn evaluate(
    program: &crate::mono::Executable,
    entry: &str,
    bits: u32,
    budget: u64,
) -> Result<crate::consts::Value, Failed> {
    let mut term = Captured::default();
    let mut interp = Interp::new(program, &mut term, bits, Some(budget));
    match interp.call(
        Value::Fn(entry.to_string(), None),
        Vec::new(),
        Span::new(0, 0),
    ) {
        Ok(v) => Ok(interp.tree(&v)),
        Err(_) if interp.out_of_steps => Err(Failed::Budget),
        Err(e) => Err(Failed::Aborted(e)),
    }
}

impl<'p, 'o> Interp<'p, 'o> {
    /// An interpreter of `program`, with `term` as its streams, on a
    /// machine whose `usize` is `bits` bits, that stops after `steps`
    /// basic blocks, if there's a limit.
    fn new(
        program: &'p crate::mono::Executable,
        term: &'o mut dyn Terminal,
        bits: u32,
        steps: Option<u64>,
    ) -> Interp<'p, 'o> {
        let prog = program.program();
        let fns = prog.fns.iter().map(|f| (f.name.name.as_str(), f)).collect();
        let derived = |tr: &str| -> HashSet<&str, FxBuild> {
            let with = prog.types.iter().filter(|d| d.derive_of(tr).is_some());
            with.map(|d| d.name().name.as_str()).collect()
        };
        let structs = prog
            .types
            .iter()
            .filter_map(|t| match t {
                TypeDecl::Struct(s) => Some((s.name.name.as_str(), s)),
                TypeDecl::Enum(_) | TypeDecl::Alias(_) => None,
            })
            .collect();
        let enums = prog
            .types
            .iter()
            .filter_map(|t| match t {
                TypeDecl::Enum(e) => Some((e.name.name.as_str(), e)),
                TypeDecl::Struct(_) | TypeDecl::Alias(_) => None,
            })
            .collect();
        let mut memory = Memory::default();
        // Where every empty slice points: no slots, never freed.
        let nowhere = memory.alloc(Value::Slots(Vec::new()), false);
        Interp {
            fns,
            structs,
            enums,
            nowhere,
            literals: HashMap::default(),
            statics: HashMap::default(),
            copy: derived("Copy"),
            discard: derived("Discard"),
            aborting: false,
            message: String::new(),
            panicked: false,
            calls: Vec::new(),
            going: Going::default(),
            ending: Vec::new(),
            glue_calls: 0,
            memory,
            depth: 0,
            frames: Vec::new(),
            sites: Vec::new(),
            proved: &prog.proved,
            measures: &prog.measures,
            refined: HashMap::default(),
            type_refinements: RefCell::default(),
            pred_reads: RefCell::default(),
            measure_calls: RefCell::default(),
            body_olds: RefCell::default(),
            threads: threads::Threads::default(),
            exe: program,
            term,
            dirs: Vec::new(),
            bits,
            steps,
            out_of_steps: false,
        }
    }

    /// Value `v`, of a const, as plain data: what a reference points to
    /// is bytes, of a literal, which are all a const's references can
    /// point to.
    fn tree(&self, v: &Value) -> crate::consts::Value {
        use crate::consts::Value as C;
        match v {
            Value::Int(n, _) => C::Int(*n),
            Value::Float(x, _) => C::Float(*x),
            Value::Bool(b) => C::Bool(*b),
            Value::Char(c) => C::Char(*c),
            Value::Unit => C::Unit,
            Value::Struct(_, fields) => {
                C::Struct(fields.iter().map(|(_, f)| self.tree(f)).collect())
            }
            Value::Variant(ty, variant, fields) => {
                let i = (self.enums[ty.as_str()].variants.iter())
                    .position(|v| v.name.name == *variant)
                    .unwrap_or_else(|| unsound(&format!("no variant `{variant}` of `{ty}`")));
                C::Variant(i, fields.iter().map(|f| self.tree(f)).collect())
            }
            Value::Slots(values) => C::Array(values.iter().map(|f| self.tree(f)).collect()),
            Value::Ref(p) => {
                let whole = Ptr {
                    range: None,
                    ..p.clone()
                };
                let Value::Slots(slots) = self.memory.get(&whole) else {
                    unsound("a const's reference to what isn't bytes")
                };
                let (lo, len) = p.range.unwrap_or((0, slots.len()));
                let bytes = slots[lo..lo + len].iter().map(|b| match b {
                    Value::Int(n, IntTy::U8) => *n as u8,
                    other => unsound(&format!("a const's reference to `{other}`, not a byte")),
                });
                C::Bytes(bytes.collect())
            }
            other => unsound(&format!("a const's value `{other}` isn't plain data")),
        }
    }
}

impl<'p> Interp<'p, '_> {
    /// How many bytes a value of `t`, which is `Plain`, takes on the
    /// machine this is (see `bits`).
    fn plain_size(&self, t: &Type) -> usize {
        let n = (t.plain_size(u64::from(self.bits / 8)))
            .unwrap_or_else(|| unsound(&format!("the size of `{t}`, which isn't `Plain`")));
        usize::try_from(n).unwrap_or_else(|_| unsound("a size past a `usize`"))
    }

    /// How many bytes value `v` takes, a `Plain` type's: an integer's or a
    /// float's, or an array's values'. What a predicate's `byte_len` reads,
    /// which has values and no types.
    fn value_size(&self, v: &Value) -> usize {
        match v {
            Value::Int(_, t) => self.plain_size(&Type::Int(*t)),
            Value::Float(_, t) => self.plain_size(&Type::Float(*t)),
            Value::Slots(values) => values.iter().map(|v| self.value_size(v)).sum(),
            v => unsound(&format!("the size of `{v}`, which isn't `Plain`")),
        }
    }

    /// The least and greatest `t` on the machine this is (see `bits`).
    fn range(&self, t: IntTy) -> (i128, i128) {
        t.range_at(self.bits)
    }

    /// `n`, as a `t`, which it must be one of.
    fn int_of(&self, n: i128, t: IntTy) -> Value {
        let (lo, hi) = self.range(t);
        if !(lo..=hi).contains(&n) {
            unsound(&format!("{n} as {}", t.a()));
        }
        Value::Int(n, t)
    }

    /// The `t` that `n` is congruent to modulo 2^w, if `t` is `w` bits wide:
    /// `n` is right in its last `w` bits, which is all that's kept of a
    /// product that overflowed `i128`, as `wrapping_mul` is.
    fn wrap(&self, n: i128, t: IntTy) -> i128 {
        let (lo, hi) = self.range(t);
        let modulus = hi - lo + 1;
        let m = n.rem_euclid(modulus);
        if m > hi { m - modulus } else { m }
    }

    /// A `usize`, from a count the interpreter keeps.
    fn usize_of(&self, n: usize) -> Value {
        self.int_of(n as i128, IntTy::Usize)
    }

    /// `run_entry`'s work.
    fn entry(&mut self, program: &crate::mono::Executable, entry: &str) -> Result<Value, Error> {
        // `main` takes nothing, or the one `std::Os` there is, whose
        // arguments and environment are UTF-8.
        let params = self.fns[entry].params.len();
        if params > 0
            && let Some(what) = self.term.not_unicode()
        {
            return Err(Error::runtime(self.fns[entry].name.span, what.to_string()));
        }
        let args = match params {
            0 => Vec::new(),
            _ => vec![Value::Struct(
                "std::Os".into(),
                [
                    "stdin", "stdout", "stderr", "args", "env", "fs", "clock", "entropy", "threads",
                ]
                .into_iter()
                .zip([
                    "std::io::Stdin",
                    "std::io::Stdout",
                    "std::io::Stderr",
                    "std::env::Args",
                    "std::env::Env",
                    "std::fs::Fs",
                    "std::time::Clock",
                    "std::entropy::Entropy",
                    "std::thread::Threads",
                ])
                .map(|(field, ty)| (field.to_string(), Value::Struct(ty.into(), Vec::new())))
                .collect(),
            )],
        };
        // The interpreter's own panic, a bug's, waits for the threads to
        // give up before it goes on (`wind_down`), as they run on it.
        let main = Value::Fn(entry.to_string(), None);
        let call = std::panic::AssertUnwindSafe(|| self.call(main, args, Span::new(0, 0)));
        let result = match std::panic::catch_unwind(call) {
            Ok(result) => result,
            Err(p) => Err(self.stopped(p)),
        };
        let result = self.wind_down(result)?;
        // An error it gives back is reported, by the copy of `std::rt::report`
        // monomorphisation made for it, with its own `Stderr`.
        if let Value::Variant(ty, variant, fields) = &result
            && ty.starts_with("core::result::Result::<")
            && variant == "Err"
        {
            let report = (program.report(entry))
                .unwrap_or_else(|| unsound("no `std::rt::report` for the entry's error"))
                .to_string();
            let [e] = fields.as_slice() else {
                unsound("an `Err` of one field")
            };
            let at = self.memory.alloc(e.clone(), false);
            let stderr = Value::Struct("std::io::Stderr".into(), Vec::new());
            self.call(
                Value::Fn(report, None),
                vec![Value::Ref(at.clone()), stderr],
                Span::new(0, 0),
            )?;
            self.memory.free(&at, false);
        }
        if let Some(glue) = program.entry_drop(entry) {
            self.call(
                Value::Fn(glue.to_string(), None),
                vec![result.clone()],
                Span::new(0, 0),
            )?;
        }
        if self.memory.on_heap > 0 {
            unsound(&format!(
                "memory leak: {} boxes or buffers were never freed",
                self.memory.on_heap
            ));
        }
        // Each `ReadFile` is dropped, and its `discard` closes it, as a box
        // is freed: one left open is a file whose value was lost.
        if self.term.files_open() > 0 {
            unsound(&format!(
                "file leak: {} files were never closed",
                self.term.files_open()
            ));
        }
        // Each `ReadDir` is dropped, and its `discard` frees what it read.
        let dirs = self.dirs.iter().filter(|d| d.is_some()).count();
        if dirs > 0 {
            unsound(&format!(
                "directory leak: {dirs} directories read were never dropped"
            ));
        }
        // A `Raw` is dropped, and its `discard` puts the terminal back, by
        // the time `main` returns, as it holds the input `main` was given.
        if self.term.raw_on() {
            unsound("the terminal was left in raw mode");
        }
        Ok(result)
    }
}

/// Checks what free theorems say of a call of `f` with arguments `given`
/// that gave `result` (lemma P1 of docs/55-free-theorems.md): each part of
/// the result a free type parameter's way gets to, if it's there, is one of
/// the parts of the arguments its ways get to that are there. The checker
/// counts on it; nothing in T should be able to break it.
fn free_theorems(free: &[crate::ast::Free], given: &[Value], result: &Value, f: &str) {
    for p in free {
        let candidates: Vec<&Value> = (p.params.iter())
            .filter_map(|(i, way)| part(given.get(*i)?, way))
            .collect();
        for way in &p.result {
            if let Some(v) = part(result, way)
                && !candidates.contains(&v)
            {
                unsound(&format!(
                    "what `{f}` gave of its free type parameter `{}`, `{v}`, isn't one of \
                     its arguments' values of it",
                    p.name
                ));
            }
        }
    }
}

/// The part of `v` that `way` gets to, if it's there: each enum on the way
/// is the variant the way goes through.
fn part<'v>(v: &'v Value, way: &[(String, usize)]) -> Option<&'v Value> {
    let mut v = v;
    for (variant, field) in way {
        match v {
            Value::Variant(_, name, fields) if name == variant => v = fields.get(*field)?,
            Value::Variant(..) => return None,
            _ => unsound(&format!(
                "a free theorem's way into `{v}`, which isn't an enum's value"
            )),
        }
    }
    Some(v)
}

/// The part `proj` of the slice of `len` values from `lo` that `p` points
/// to, which a pattern that matched it says it has: a value, or what's left
/// without some.
fn slice_part(p: &Ptr, (lo, len): (usize, usize), proj: crate::mir::Proj) -> Option<Ptr> {
    use crate::mir::Proj;
    let value = |i: Option<usize>| match i.filter(|i| *i < len) {
        Some(i) => Ptr {
            range: None,
            ..p.field(lo + i)
        },
        None => unsound(&format!("{proj:?} of a slice of {len}")),
    };
    match proj {
        Proj::Front(i) => Some(value(Some(i))),
        Proj::Back(i, least) => {
            if len < least {
                unsound(&format!("{proj:?} of a slice of {len}"));
            }
            Some(value(len.checked_sub(i + 1)))
        }
        Proj::Rest(front, back) => match len.checked_sub(front + back) {
            Some(left) => Some(p.slice(lo + front, left)),
            None => unsound(&format!("{proj:?} of a slice of {len}")),
        },
        _ => None,
    }
}

#[track_caller]
fn unsound(what: &str) -> ! {
    unreachable!("type soundness violated: {what}. This is a bug in the type checker.")
}

/// Is `now`, what something ends by, less than `was`, in order: does the
/// first that differs go down, from what isn't negative (lemma E1 of
/// docs/138-ends.md)?
fn less(now: &[i128], was: &[i128]) -> bool {
    (now.iter().zip(was))
        .find(|(now, was)| now != was)
        .is_some_and(|(now, was)| now < was && *was >= 0)
}

/// `es`, as written, `a, b`.
fn texts<'e>(es: impl Iterator<Item = &'e Expr>) -> String {
    let es: Vec<String> = es.map(crate::pretty::expr_text).collect();
    es.join(", ")
}

fn int(v: Value) -> i128 {
    match v {
        Value::Int(n, _) => n,
        other => unsound(&format!("expected an integer, got `{other}`")),
    }
}

/// The floating-point type written `t`, after monomorphisation.
fn float_ty(t: &TypeExpr) -> FloatTy {
    match &t.kind {
        TypeExprKind::Named(name, _) => FloatTy::named(name)
            .unwrap_or_else(|| unsound(&format!("`{name}` as a floating-point type"))),
        _ => unsound("a floating-point type that isn't named"),
    }
}

/// The integer type written `t`, after monomorphisation.
fn int_ty(t: &TypeExpr) -> IntTy {
    match &t.kind {
        TypeExprKind::Named(name, _) => {
            IntTy::named(name).unwrap_or_else(|| unsound(&format!("`{name}` as an integer type")))
        }
        _ => unsound("an integer type that isn't named"),
    }
}

/// Is function `f` a copy of an impl's `discard`: of `Discard`, or of
/// `Discard` for a refined type (`DiscardWhen`)?
fn is_discard_fn(f: &str) -> bool {
    let Some(f) = f.strip_suffix(">::discard") else {
        return false;
    };
    [crate::traits::DISCARD, crate::traits::DISCARD_WHEN]
        .iter()
        .any(|tr| f.strip_suffix(tr).is_some_and(|f| f.ends_with(" as ")))
}

fn bool(v: Value) -> bool {
    match v {
        Value::Bool(b) => b,
        other => unsound(&format!("expected a bool, got `{other}`")),
    }
}

/// A place for a value to live: a variable or temporary on the stack, or
/// what a box holds, on the heap.
struct Slot {
    value: Value,
    generation: u64,
    live: bool,
}

/// Every slot, in use or not.
#[derive(Default)]
struct Memory {
    slots: Vec<Slot>,
    /// Slots not in use, to use again.
    free: Vec<usize>,
    /// How many slots are on the heap, for finding leaks.
    on_heap: usize,
}

impl Memory {
    /// A new slot holding `value`, on the heap if `heap`.
    fn alloc(&mut self, value: Value, heap: bool) -> Ptr {
        self.on_heap += usize::from(heap);
        let slot = match self.free.pop() {
            Some(i) => {
                let s = &mut self.slots[i];
                s.value = value;
                s.live = true;
                i
            }
            None => {
                self.slots.push(Slot {
                    value,
                    generation: 0,
                    live: true,
                });
                self.slots.len() - 1
            }
        };
        Ptr {
            slot,
            generation: self.slots[slot].generation,
            path: Vec::new(),
            range: None,
        }
    }

    /// Frees the slot `p` points to, which must be in use, and returns
    /// what was in it.
    fn free(&mut self, p: &Ptr, heap: bool) -> Value {
        self.slot(p);
        let s = &mut self.slots[p.slot];
        s.live = false;
        s.generation += 1;
        self.free.push(p.slot);
        self.on_heap -= usize::from(heap);
        std::mem::replace(&mut s.value, Value::Unit)
    }

    /// The slot `p` points into, which must still be there.
    fn slot(&self, p: &Ptr) -> &Slot {
        let s = &self.slots[p.slot];
        if !s.live || s.generation != p.generation {
            unsound("a reference to memory that was freed: a dangling reference, or a double free");
        }
        s
    }

    /// The value `p` points to.
    fn get(&self, p: &Ptr) -> &Value {
        let mut v = &self.slot(p).value;
        for &i in &p.path {
            v = match v {
                Value::Struct(_, fields) => &fields[i].1,
                Value::Variant(_, _, fields) => &fields[i],
                Value::Closure(c) => &c.env[i].1,
                Value::Slots(slots) => &slots[i],
                Value::Moved => unsound("use of a value that was moved"),
                other => unsound(&format!("field {i} of `{other}`")),
            };
        }
        v
    }

    fn get_mut(&mut self, p: &Ptr) -> &mut Value {
        self.slot(p);
        let mut v = &mut self.slots[p.slot].value;
        for &i in &p.path {
            v = match v {
                Value::Struct(_, fields) => &mut fields[i].1,
                Value::Variant(_, _, fields) => &mut fields[i],
                Value::Closure(c) => &mut c.env[i].1,
                Value::Slots(slots) => &mut slots[i],
                Value::Moved => unsound("assignment into a value that was moved"),
                other => unsound(&format!("field {i} of `{other}`")),
            };
        }
        v
    }
}

struct Interp<'p, 'o> {
    /// How many bits a `usize` is on the machine this is, 32 or 64.
    bits: u32,
    /// How many more basic blocks it may run, if there's a limit: there is
    /// for a const, worked out while compiling (`evaluate`).
    steps: Option<u64>,
    /// Did it stop because `steps` ran out?
    out_of_steps: bool,
    fns: HashMap<&'p str, &'p FnDecl, FxBuild>,
    /// For putting struct literals' fields in declaration order.
    structs: HashMap<&'p str, &'p StructDecl, FxBuild>,
    /// For the copies of `Option` that intrinsics make.
    enums: HashMap<&'p str, &'p EnumDecl, FxBuild>,
    /// The `Slots` every empty slice is of.
    nowhere: Ptr,
    /// Where each literal's bytes are, by what they are: slots of `u8`s,
    /// never freed nor changed, made the first time they're needed.
    literals: HashMap<Vec<u8>, Ptr, FxBuild>,
    /// Where each static is, by symbol, once it's been used: a slot made
    /// then from its value, worked out while compiling, so it doesn't
    /// matter when (lemma Y6 of docs/38-statics.md). It's never freed.
    statics: HashMap<String, Ptr, FxBuild>,
    /// The structs and enums that are `Copy`, and that are `Discard`, as
    /// monomorphisation's copies of them say.
    copy: HashSet<&'p str, FxBuild>,
    discard: HashSet<&'p str, FxBuild>,
    /// Is a run-time error on its way out? Then what's dropped isn't
    /// checked for leaks: a panic aborts.
    aborting: bool,
    /// The message `core::panic::panic_with` is writing.
    message: String,
    /// Whether the program aborted by a panic.
    panicked: bool,
    /// Where each call being run was called, outermost first, and whether
    /// what it called blames its caller: where a panic is shown (see
    /// `Interp::blamed`).
    calls: Vec<(Span, Blame)>,
    /// The functions being run that say they end, and how many calls of
    /// glue are being.
    going: Going,
    /// The functions being run that say they `end`, innermost last, from
    /// the first that's given no impls by a caller that doesn't say so, and
    /// but for those that a const being worked out is in: whatever is called
    /// in one says so too (`Interp::may_end`).
    ending: Vec<&'p FnDecl>,
    glue_calls: usize,
    memory: Memory,
    depth: usize,
    /// The functions being run, outermost first, by name: whose effects
    /// each panic and allocation must be among (see `effect`); each with
    /// those it says it has only when a condition holds, whose conditions
    /// held when it was called (lemma C7 of docs/90-conditional-effects.md).
    frames: Vec<(String, Vec<String>)>,
    /// Where each function and closure being run is, innermost last (see
    /// `unsafe_op`).
    sites: Vec<Site<'p>>,
    /// The operators the checker proved can't panic, by node.
    proved: &'p HashSet<NodeId>,
    /// What the checker found of measures, for refinements that use them.
    measures: &'p crate::ast::Measures,
    /// The refinement of each refined variable, by its slot and the
    /// slot's generation: what each assignment to it must keep.
    refined: HashMap<(usize, u64), Refined<'p>, FxBuild>,
    /// The refinements written in each type `type_refined` was asked of,
    /// by where the type is: found once, as the program doesn't change, where
    /// they were found at every call (`refinements_in`).
    type_refinements: Found<*const TypeExpr, Parts<'p>>,
    /// What `refined_at` reads of each predicate, by where it is and
    /// whether it's a postcondition's, found once (`reads_of`).
    pred_reads: Found<(*const Expr, bool), Rc<PredReads<'p>>>,
    /// What each measure call calls, by its node, found once
    /// (`measure_at`).
    measure_calls: Found<NodeId, MeasureAt<'p>>,
    /// Each `old(..)` in the loops' invariants of each body run, by where
    /// the body is, found once (`olds_in`).
    body_olds: Found<*const crate::mir::Body, Olds<'p>>,
    /// What runs: the MIR of each copy of a function and closure.
    exe: &'p crate::mono::Executable,
    /// The program's threads, and which is running (see `threads`).
    threads: threads::Threads<'p>,
    /// The operating system's streams, as the program's `std::Os` reaches
    /// them.
    term: &'o mut dyn Terminal,
    /// The directories read, by number, as a `ReadDir` holds one: each
    /// listing, and how many of its entries `os_next` has gone through.
    /// `None` once its `ReadDir` is dropped.
    dirs: Vec<Option<(Listing, usize)>>,
}

/// The streams of the operating system, for the intrinsics of `std::io`'s
/// `Stdin`, `Stdout` and `Stderr` (see docs/19-std-io.md and
/// docs/47-io.md), and what the program was started with, for `std::env`'s:
/// the process's own, for `t run`, or in memory, for tests.
pub trait Terminal {
    /// Reads into `buf`: how many bytes, at least one unless the input
    /// has ended or `buf` is empty, without waiting for more.
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize>;

    /// Writes all of `buf` to the output, or to where errors go if `err`.
    fn write(&mut self, err: bool, buf: &[u8]) -> std::io::Result<()>;

    /// Writes out what waits in the output's buffer, or that of where
    /// errors go if `err`.
    fn flush(&mut self, err: bool) -> std::io::Result<()>;

    /// Is the stream a terminal: the input, if `stream` is `None`, or else
    /// the output, or where errors go if it's `Some(true)`?
    fn is_terminal(&self, stream: Option<bool>) -> bool;

    /// What the program was started as, then its arguments, each UTF-8.
    fn args(&self) -> &[String];

    /// The variables of its environment, each name with its value.
    fn env(&self) -> &[(String, String)];

    /// What isn't UTF-8 of what the program was started with, if
    /// something isn't: then a program given the `Os` doesn't start
    /// (docs/47-io.md, lemma A1).
    fn not_unicode(&self) -> Option<&str> {
        None
    }

    /// Opens the file at `path`, which has no `\0`, to be read, for
    /// `std::fs::Fs::open`: its number, by which it's read and closed.
    fn open(&mut self, path: &str) -> std::io::Result<usize>;

    /// Reads into `buf` from open file `file`, as `read` does from the
    /// input: what's buffered, or else what one read gives.
    fn read_file(&mut self, file: usize, buf: &mut [u8]) -> std::io::Result<usize>;

    /// Closes open file `file`, which isn't read again.
    fn close(&mut self, file: usize);

    /// Writes all of `bytes` to the file at `path`, made if there's none,
    /// after what it holds if `append`, or else instead of it.
    fn write_file(&mut self, path: &str, bytes: &[u8], append: bool) -> std::io::Result<()>;

    /// Removes the file at `path`.
    fn remove(&mut self, path: &str) -> std::io::Result<()>;

    /// How many files are open.
    fn files_open(&self) -> usize;

    /// What the directory at `path`, which has no `\0`, holds, read whole,
    /// for `std::fs::Fs::read_dir`.
    fn read_dir(&mut self, path: &str) -> std::io::Result<Listing>;

    /// What `path`, which has no `\0`, is, following a symbolic link if
    /// `follow`, for `std::fs::Fs::metadata`: its kind, as `kind` gives it,
    /// and its length.
    fn metadata(&mut self, path: &str, follow: bool) -> std::io::Result<(u8, u64)>;

    /// Now, by a clock that only goes forward, in nanoseconds since some
    /// moment before the program began: for `std::time::Clock::now`.
    fn now(&self) -> u64 {
        monotonic_now()
    }

    /// Waits until `now()` is no less than `deadline`.
    fn sleep_until(&mut self, deadline: u64) {
        loop {
            let now = self.now();
            if now >= deadline {
                return;
            }
            std::thread::sleep(std::time::Duration::from_nanos(deadline - now));
        }
    }

    /// The nanoseconds since 1970 by the time of day, or `None` if that's
    /// before 1970.
    fn unix_time(&self) -> Option<u64> {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        since
            .ok()
            .map(|d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX - 1))
    }

    /// Fills `buf` with entropy, as the operating system's.
    fn fill_entropy(&mut self, buf: &mut [u8]) -> std::io::Result<()> {
        os_entropy(buf)
    }

    /// Puts the terminal the input is in raw mode, keeping how it was:
    /// `ENOTTY` if the input isn't one.
    fn raw_enter(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::from_raw_os_error(ENOTTY))
    }

    /// Puts the terminal back as `raw_enter` found it.
    fn raw_leave(&mut self) {
        unsound("raw mode left, but never entered")
    }

    /// Is the terminal in raw mode?
    fn raw_on(&self) -> bool {
        false
    }

    /// Waits until there's input to read, or `now()` is no less than
    /// `deadline`: whether there's input, which it looks for even if
    /// `deadline` was past from the start. Only in raw mode.
    fn wait(&mut self, _deadline: u64) -> std::io::Result<bool> {
        unsound("a wait for input, not in raw mode")
    }

    /// The size of the terminal the output goes to, or where errors go if
    /// `err`: its columns and rows, or `ENOTTY` if it isn't one.
    fn size(&self, _err: bool) -> std::io::Result<(u16, u16)> {
        Err(std::io::Error::from_raw_os_error(ENOTTY))
    }
}

/// The failure of an operating system's asked about a terminal of
/// something that isn't one: `ENOTTY`, which is 25 wherever T runs.
pub const ENOTTY: i32 = 25;

/// Now, by `std::time::Instant`, in nanoseconds since the first time this
/// was asked: as a compiled program's `CLOCK_MONOTONIC`, from some moment
/// before the program began, one past it so even the first is after it.
pub fn monotonic_now() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let start = *START.get_or_init(std::time::Instant::now);
    u64::try_from(start.elapsed().as_nanos())
        .unwrap_or(u64::MAX)
        .saturating_add(1)
}

/// Fills `buf` with the operating system's entropy, as a compiled
/// program's `getentropy` does: the operating system's own failure, or
/// `Unsupported` where it has none to give.
pub fn os_entropy(buf: &mut [u8]) -> std::io::Result<()> {
    getrandom::fill(buf).map_err(|e| match e.raw_os_error() {
        Some(code) => std::io::Error::from_raw_os_error(code),
        None => std::io::Error::from(std::io::ErrorKind::Unsupported),
    })
}

/// The failure of an operating system's that has no file at the path it
/// was given: `ENOENT`, which is 2 wherever T runs.
fn not_found() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::NotFound, Errno(2))
}

/// What a directory holds, as `std::fs::Fs::read_dir` reads it whole (see
/// docs/136-directories.md): each entry's name, as the operating system
/// has it, and its kind, as `kind` gives it, or why it couldn't be found;
/// sorted by the names' bytes, as a compiled program's are, without `.`
/// and `..`.
pub type Listing = Vec<(Vec<u8>, std::io::Result<u8>)>;

/// The place in `std::fs::Kind` of the kind `t` says: `File`, `Dir`,
/// `Symlink` or `Other`.
pub fn kind(t: std::fs::FileType) -> u8 {
    match () {
        _ if t.is_file() => 0,
        _ if t.is_dir() => 1,
        _ if t.is_symlink() => 2,
        _ => 3,
    }
}

/// The operating system's directory at `path`, read whole, as a compiled
/// program reads it: each entry's kind not following a link, and one that's
/// gone by the time its kind is asked left out, as if it had gone before.
/// A name is the operating system's bytes: on Windows, WTF-8, which isn't
/// UTF-8 where its UTF-16 isn't either.
pub fn os_read_dir(path: &std::path::Path) -> std::io::Result<Listing> {
    let mut listing = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let name = entry.file_name().as_encoded_bytes().to_vec();
        match entry.file_type() {
            Ok(t) => listing.push((name, Ok(kind(t)))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => listing.push((name, Err(e))),
        }
    }
    listing.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(listing)
}

/// What the operating system says `path` is, following a symbolic link if
/// `follow`: its kind, as `kind` gives it, and its length.
pub fn os_metadata(path: &std::path::Path, follow: bool) -> std::io::Result<(u8, u64)> {
    let m = match follow {
        true => std::fs::metadata(path)?,
        false => std::fs::symlink_metadata(path)?,
    };
    Ok((kind(m.file_type()), m.len()))
}

/// The failure of an operating system's asked for a directory of what
/// isn't one: `ENOTDIR`, which is 20 on Linux and macOS.
fn not_a_dir() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::NotADirectory, Errno(20))
}

/// Streams in memory: input given ahead, and what's written kept, none a
/// terminal; and the arguments and environment the program is given.
#[derive(Default)]
pub struct Captured {
    pub input: std::collections::VecDeque<u8>,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
    /// What the program was started as, then its arguments. Empty is as
    /// `t-program` and none.
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// The files, in memory, by path: one directory, with no others in it,
    /// so a path with a `/` names no file.
    pub files: std::collections::BTreeMap<String, Vec<u8>>,
    /// The files open to be read, by number: what each held when it was
    /// opened, and how much of that has been read. `None` once closed.
    pub open: Vec<Option<(Vec<u8>, usize)>>,
}

impl Captured {
    /// Reads `input`, with the arguments `args` after the program's name
    /// `program`, and the environment `env`.
    pub fn new(
        input: Vec<u8>,
        program: &str,
        args: Vec<String>,
        env: Vec<(String, String)>,
    ) -> Captured {
        Captured {
            input: input.into(),
            args: std::iter::once(program.to_string()).chain(args).collect(),
            env,
            ..Captured::default()
        }
    }
}

impl Terminal for Captured {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = buf.len().min(self.input.len());
        for (b, i) in buf.iter_mut().zip(self.input.drain(..n)) {
            *b = i;
        }
        Ok(n)
    }

    fn write(&mut self, err: bool, buf: &[u8]) -> std::io::Result<()> {
        match err {
            true => self.err.extend_from_slice(buf),
            false => self.out.extend_from_slice(buf),
        }
        Ok(())
    }

    fn flush(&mut self, _err: bool) -> std::io::Result<()> {
        Ok(())
    }

    fn is_terminal(&self, _stream: Option<bool>) -> bool {
        false
    }

    fn args(&self) -> &[String] {
        static NONE: std::sync::LazyLock<[String; 1]> =
            std::sync::LazyLock::new(|| ["t-program".to_string()]);
        match self.args.is_empty() {
            true => &*NONE,
            false => &self.args,
        }
    }

    fn env(&self) -> &[(String, String)] {
        &self.env
    }

    fn open(&mut self, path: &str) -> std::io::Result<usize> {
        let held = self.files.get(path).ok_or_else(not_found)?.clone();
        self.open.push(Some((held, 0)));
        Ok(self.open.len() - 1)
    }

    fn read_file(&mut self, file: usize, buf: &mut [u8]) -> std::io::Result<usize> {
        let Some(Some((held, at))) = self.open.get_mut(file) else {
            unsound("a read of a file that isn't open")
        };
        let n = buf.len().min(held.len() - *at);
        buf[..n].copy_from_slice(&held[*at..*at + n]);
        *at += n;
        Ok(n)
    }

    fn close(&mut self, file: usize) {
        match self.open.get_mut(file) {
            Some(f @ Some(_)) => *f = None,
            _ => unsound("a file closed twice, or never opened"),
        }
    }

    fn write_file(&mut self, path: &str, bytes: &[u8], append: bool) -> std::io::Result<()> {
        if path.is_empty() || path.contains('/') {
            return Err(not_found());
        }
        let held = self.files.entry(path.to_string()).or_default();
        if !append {
            held.clear();
        }
        held.extend_from_slice(bytes);
        Ok(())
    }

    fn remove(&mut self, path: &str) -> std::io::Result<()> {
        self.files.remove(path).map(|_| ()).ok_or_else(not_found)
    }

    fn files_open(&self) -> usize {
        self.open.iter().filter(|f| f.is_some()).count()
    }

    /// The one directory, `.`, holds the files, in the order of their
    /// names, which is their bytes'.
    fn read_dir(&mut self, path: &str) -> std::io::Result<Listing> {
        match path {
            "." => Ok((self.files.keys())
                .map(|name| (name.as_bytes().to_vec(), Ok(0)))
                .collect()),
            _ if self.files.contains_key(path) => Err(not_a_dir()),
            _ => Err(not_found()),
        }
    }

    /// `.` is a directory, whose length means nothing, so it's 0; each
    /// file is a file, of its bytes. There are no links to follow.
    fn metadata(&mut self, path: &str, _follow: bool) -> std::io::Result<(u8, u64)> {
        match (path, self.files.get(path)) {
            (".", _) => Ok((1, 0)),
            (_, Some(held)) => Ok((0, held.len() as u64)),
            (_, None) => Err(not_found()),
        }
    }
}

/// What a stream's intrinsic gives back for `e`: bit 63, the `ErrorKind`
/// by its place in `core::io`'s enum in bits 32 to 39, and the operating
/// system's number for it, if it has one, in the low 32 bits, as
/// `std::io::failure` reads it. One of the in-memory files' (`Errno`) is
/// the same on every machine; on a Unix, one of the operating system's is
/// of its `errno` as a compiled program's is (`t_io_fail` in
/// `cgen/hosted.h`), and elsewhere of the kind Rust gives it.
pub fn io_failure(e: &std::io::Error) -> u64 {
    use std::io::ErrorKind as K;
    let errno = (e.get_ref().and_then(|x| x.downcast_ref::<Errno>())).map(|n| n.0);
    #[cfg(unix)]
    let errno = errno.or(e.raw_os_error());
    let kind: u64 = match (errno, e.kind()) {
        (Some(n), _) => errno_kind(n),
        (None, K::NotFound) => 0,
        (None, K::PermissionDenied) => 1,
        (None, K::AlreadyExists) => 2,
        (None, K::BrokenPipe) => 3,
        (None, K::InvalidData) => 4,
        (None, K::UnexpectedEof) => 5,
        (None, K::Unsupported) => 6,
        (None, K::InvalidInput) => 7,
        (None, K::NotADirectory) => 8,
        (None, K::IsADirectory) => 9,
        (None, K::DirectoryNotEmpty) => 10,
        (None, K::ReadOnlyFilesystem) => 11,
        (None, K::StorageFull) => 13,
        (None, K::QuotaExceeded) => 14,
        (None, K::FileTooLarge) => 15,
        (None, K::ResourceBusy) => 16,
        (None, K::ExecutableFileBusy) => 17,
        (None, K::InvalidFilename) => 18,
        (None, K::OutOfMemory) => 19,
        _ if e.raw_os_error() == Some(ENOTTY) => 6,
        _ => 20,
    };
    let code = match errno {
        Some(n) => n,
        None => e.raw_os_error().unwrap_or(0),
    };
    (1 << 63) | (kind << 32) | u64::from(code as u32)
}

/// The place in `core::io::ErrorKind` of `errno` `n`, as `t_io_fail` gives
/// it: Linux's and macOS's numbers, which the in-memory files' are too.
fn errno_kind(n: i32) -> u64 {
    #[cfg(unix)]
    use libc::{
        EACCES, EBUSY, EDQUOT, EEXIST, EFBIG, EINVAL, EISDIR, ELOOP, ENAMETOOLONG, ENOENT, ENOMEM,
        ENOSPC, ENOSYS, ENOTDIR, ENOTEMPTY, ENOTSUP, EPERM, EPIPE, EROFS, ETXTBSY,
    };
    #[cfg(not(unix))]
    const ENOENT: i32 = 2;
    #[cfg(not(unix))]
    const ENOTDIR: i32 = 20;
    #[cfg(unix)]
    let kind = match n {
        ENOENT => 0,
        EACCES | EPERM => 1,
        EEXIST => 2,
        EPIPE => 3,
        ENOSYS | ENOTSUP | ENOTTY => 6,
        EINVAL => 7,
        ENOTDIR => 8,
        EISDIR => 9,
        ENOTEMPTY => 10,
        EROFS => 11,
        ELOOP => 12,
        ENOSPC => 13,
        EDQUOT => 14,
        EFBIG => 15,
        EBUSY => 16,
        ETXTBSY => 17,
        ENAMETOOLONG => 18,
        ENOMEM => 19,
        _ => 20,
    };
    #[cfg(not(unix))]
    let kind = match n {
        ENOENT => 0,
        ENOTDIR => 8,
        _ => 20,
    };
    kind
}

/// A failure of the in-memory files', with the `errno` a compiled program
/// gets there, which `io_failure` reads on every machine: so the
/// interpreter's is the same on Windows, whose own numbers are others.
#[derive(Debug)]
struct Errno(i32);

impl std::fmt::Display for Errno {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "errno {}", self.0)
    }
}

impl std::error::Error for Errno {}

/// What an intrinsic that gives back 0 or a failure gives back for `r`.
fn status(r: std::io::Result<()>) -> Value {
    let r = match r {
        Ok(()) => 0,
        Err(e) => io_failure(&e),
    };
    Value::Int(i128::from(r), IntTy::U64)
}

/// A refinement to check at run time (see `check/refine.rs`): its binder,
/// predicate, and the values of the other names in it, which can't change.
#[derive(Clone)]
struct Refined<'p> {
    /// Each binder and predicate, with the ways to the parts of the value
    /// it's of: the whole value's, and those of its enums' type arguments
    /// (`Measures::ways`).
    parts: Vec<RefinedPart<'p>>,
    env: Vec<(String, Value)>,
    /// What each measure the predicate calls of a name other than its
    /// binder gives, by node: found when it's made, as the predicate is
    /// about then, and what's behind a reference may change after.
    measured: Measured,
}

/// What `Refined::measured` holds: few, as a predicate calls few measures,
/// so a list, where a map took more to make than to read.
#[derive(Clone, Default)]
struct Measured(Vec<(NodeId, PredValue)>);

impl Measured {
    fn get(&self, id: &NodeId) -> Option<&PredValue> {
        self.0.iter().find(|(n, _)| n == id).map(|(_, v)| v)
    }

    fn contains_key(&self, id: &NodeId) -> bool {
        self.0.iter().any(|(n, _)| n == id)
    }

    /// Says `v` of `id`, in place of what it said before, if it did.
    fn insert(&mut self, id: NodeId, v: PredValue) {
        match self.0.iter_mut().find(|(n, _)| *n == id) {
            Some(at) => at.1 = v,
            None => self.0.push((id, v)),
        }
    }
}

impl Extend<(NodeId, PredValue)> for Measured {
    fn extend<I: IntoIterator<Item = (NodeId, PredValue)>>(&mut self, items: I) {
        for (id, v) in items {
            self.insert(id, v);
        }
    }
}

/// One predicate of a `Refined`, as the program has it: a refinement is
/// made at each call, of each refined parameter, result and field, so it
/// copies none of it.
#[derive(Clone)]
struct RefinedPart<'p> {
    binder: &'p str,
    pred: &'p Expr,
    /// Through which variant and field of each enum on the way to each
    /// part of the value it's of: one empty way for the whole value.
    ways: &'p [Vec<(String, usize)>],
    /// Of a carried one, of every value at a position, the way to each
    /// (`Measures::reach`), instead.
    reach: Option<&'p [crate::ast::Reach]>,
}

/// The ways of a predicate of the whole value: one, empty.
static WHOLE: [Vec<(String, usize)>; 1] = [Vec::new()];

/// What a predicate evaluates to: integers are the mathematical ones. A
/// value that's neither is only ever what a measure is of.
#[derive(Clone)]
enum PredValue {
    Int(i128),
    Bool(bool),
    Val(Value),
}

impl PredValue {
    fn int(self) -> i128 {
        match self {
            PredValue::Int(n) => n,
            _ => unsound("a refinement's `bool` used as an integer"),
        }
    }

    fn boolean(self) -> bool {
        match self {
            PredValue::Bool(b) => b,
            _ => unsound("a refinement's integer used as a `bool`"),
        }
    }

    fn of(v: &Value) -> PredValue {
        match v {
            Value::Int(n, _) => PredValue::Int(*n),
            Value::Bool(b) => PredValue::Bool(*b),
            v => PredValue::Val(v.clone()),
        }
    }

    /// The value a measure, a field or a `*` is of. An integer or a `bool`
    /// is one too: a trait's measure its type implements is of it
    /// (`impl Width for u8`), whose body can read nothing of it but other
    /// measures, so it's given as some integer type that holds it, not
    /// its own. A field or a `match` of one is still the checker's mistake,
    /// which those say.
    fn val(self) -> Value {
        match self {
            PredValue::Val(v) => v,
            PredValue::Bool(b) => Value::Bool(b),
            PredValue::Int(n) if n < 0 => Value::Int(n, IntTy::I64),
            PredValue::Int(n) => Value::Int(n, IntTy::U64),
        }
    }
}

/// `a op b` in a predicate, of integers in ℤ.
fn pred_op(op: BinOp, a: PredValue, b: PredValue) -> PredValue {
    match (op, a, b) {
        (BinOp::And, a, b) => PredValue::Bool(a.boolean() && b.boolean()),
        (BinOp::Or, a, b) => PredValue::Bool(a.boolean() || b.boolean()),
        (BinOp::Eq, PredValue::Bool(a), PredValue::Bool(b)) => PredValue::Bool(a == b),
        (BinOp::Ne, PredValue::Bool(a), PredValue::Bool(b)) => PredValue::Bool(a != b),
        (op, a, b) => {
            let (a, b) = (a.int(), b.int());
            let arith = |n: Option<i128>| match n {
                Some(n) => PredValue::Int(n),
                None => unsound("a refinement's arithmetic out of range"),
            };
            match op {
                BinOp::Add => arith(a.checked_add(b)),
                BinOp::Sub => arith(a.checked_sub(b)),
                BinOp::Mul => arith(a.checked_mul(b)),
                // By a constant other than 0, rounding towards zero, as the
                // integers' `/` does in the logic (docs/72-division.md).
                BinOp::Div if b != 0 => arith(a.checked_div(b)),
                BinOp::Rem if b != 0 => arith(a.checked_rem(b)),
                BinOp::Eq => PredValue::Bool(a == b),
                BinOp::Ne => PredValue::Bool(a != b),
                BinOp::Lt => PredValue::Bool(a < b),
                BinOp::Le => PredValue::Bool(a <= b),
                BinOp::Gt => PredValue::Bool(a > b),
                BinOp::Ge => PredValue::Bool(a >= b),
                _ => unsound(&format!("`{op}` in a refinement")),
            }
        }
    }
}

impl Refined<'_> {
    /// Does it name anything behind a `&mut` (`behind_mut`), which may
    /// change?
    fn reads_behind_mut(&self, behind_mut: &HashSet<NodeId, FxBuild>) -> bool {
        fn reads(e: &Expr, ids: &HashSet<NodeId, FxBuild>) -> bool {
            ids.contains(&e.id) || e.children().into_iter().any(|c| reads(c, ids))
        }
        self.parts.iter().any(|p| reads(p.pred, behind_mut))
    }

    /// Stops the program, as the checker is wrong, unless it holds of `v`,
    /// which is `what`: each part of it, of each part of `v` it's of that
    /// `v` has, being those variants.
    fn check(&self, i: &Interp, v: &Value, what: &dyn std::fmt::Display) {
        for part in &self.parts {
            // Each value at its position, wherever in `v` that is.
            if let Some(reach) = &part.reach {
                let mut found = Vec::new();
                i.reach(v, reach, 0, &mut found, &mut HashSet::new());
                for at in found {
                    if let PredValue::Bool(false) = self.eval(i, part.pred, part.binder, &at) {
                        unsound(&format!(
                            "{what} has `{at}` in it where its type's refinement `{}` is, which it \
                             doesn't have",
                            crate::pretty::expr_text(part.pred)
                        ));
                    }
                }
                continue;
            }
            for way in part.ways {
                let mut at = v;
                let mut there = true;
                for (variant, field) in way {
                    match at {
                        Value::Variant(_, name, fields) if name == variant => at = &fields[*field],
                        _ => {
                            there = false;
                            break;
                        }
                    }
                }
                if !there {
                    continue;
                }
                if let PredValue::Bool(false) = self.eval(i, part.pred, part.binder, at) {
                    let what = match way.is_empty() {
                        true => what.to_string(),
                        false => format!("{what}, of which a part"),
                    };
                    unsound(&format!(
                        "{what} is `{at}`, which doesn't have its refinement `{}`",
                        crate::pretty::expr_text(part.pred)
                    ));
                }
            }
        }
    }

    fn eval(&self, i: &Interp, e: &Expr, binder: &str, v: &Value) -> PredValue {
        let go = |e: &Expr| self.eval(i, e, binder, v);
        // What was found at the call: a whole value `==` compares, as the
        // logic sees it (`Interp::model`).
        if let Some(m) = self.measured.get(&e.id) {
            return m.clone();
        }
        match &e.kind {
            ExprKind::Int(n, _) => PredValue::Int(i128::from(*n)),
            ExprKind::Bool(b) => PredValue::Bool(*b),
            ExprKind::Var(name, _) if name == binder => PredValue::of(v),
            ExprKind::Var(name, _) => match self.env.iter().find(|(n, _)| n == name) {
                Some((_, v)) => PredValue::of(v),
                None => unsound(&format!("a refinement naming `{name}`, which isn't there")),
            },
            // `least::<u8>()` or `greatest::<u8>()`, of the type
            // monomorphisation wrote.
            ExprKind::Call(f, args)
                if args.is_empty()
                    && let ExprKind::Var(name, targs) = &f.kind
                    && let [t] = targs.as_slice()
                    && let crate::ast::TypeExprKind::Named(n, _) = &t.kind
                    && let Some(ty) = crate::types::IntTy::named(n) =>
            {
                let (lo, hi) = i.range(ty);
                PredValue::Int(if name.ends_with("least") { lo } else { hi })
            }
            ExprKind::Unary(UnOp::Neg, x) => PredValue::Int(-go(x).int()),
            ExprKind::Unary(UnOp::Not, x) => PredValue::Bool(!go(x).boolean()),
            ExprKind::Unary(UnOp::Deref, x) => PredValue::of(i.pred_target(&go(x).val())),
            // Two whole values: the same value, as the logic sees values
            // (lemma V1 of docs/85-values-in-predicates.md).
            ExprKind::Binary(op, l, r) if i.measures.values.contains(&e.id) => {
                let same = match (go(l), go(r)) {
                    (PredValue::Val(a), PredValue::Val(b)) => i.model(&a) == i.model(&b),
                    (PredValue::Int(a), PredValue::Int(b)) => a == b,
                    (PredValue::Bool(a), PredValue::Bool(b)) => a == b,
                    _ => unsound("`==` of whole values of two kinds"),
                };
                PredValue::Bool(match op {
                    BinOp::Ne => !same,
                    _ => same,
                })
            }
            ExprKind::Binary(op, l, r) => pred_op(*op, go(l), go(r)),
            ExprKind::MethodCall(x, ..) => match self.measured.get(&e.id) {
                Some(m) => m.clone(),
                None => match self.path(i, x, binder, v) {
                    Some(recv) => i.measure_call(e.id, recv),
                    None => i.measure_call(e.id, &go(x).val()),
                },
            },
            ExprKind::Field(x, name) => match self.measured.get(&e.id) {
                Some(m) => m.clone(),
                None => match self.path(i, x, binder, v) {
                    Some(base) => i.pred_field(base, &name.name),
                    None => i.pred_field(&go(x).val(), &name.name),
                },
            },
            // `old(x)` in a postcondition: its measures were found at the
            // call.
            ExprKind::Call(_, args) if args.len() == 1 => go(&args[0]),
            _ => unsound("a refinement outside the logic"),
        }
    }

    /// The value path `e` of a predicate is, a name or a field of one,
    /// through references and boxes, where it's one and nothing on it was
    /// found when this was made (`measured`): as `eval` would give it, but
    /// where it is, so a measure or field of it copies none of the rest.
    fn path<'a>(
        &'a self,
        i: &'a Interp,
        e: &Expr,
        binder: &str,
        v: &'a Value,
    ) -> Option<&'a Value> {
        if self.measured.contains_key(&e.id) {
            return None;
        }
        match &e.kind {
            ExprKind::Var(name, _) if name == binder => Some(v),
            ExprKind::Var(name, _) => self.env.iter().find(|(n, _)| n == name).map(|(_, v)| v),
            ExprKind::Field(x, name) => match i.through(self.path(i, x, binder, v)?) {
                Value::Struct(_, fields) => (fields.iter())
                    .find(|(n, _)| *n == name.name)
                    .map(|(_, f)| f),
                _ => None,
            },
            _ => None,
        }
    }
}

/// Each measure call and field in predicate `e`, with the name its path
/// is from (`s` of `s.head.len()`): in a postcondition (`post`), only those
/// inside `old(..)` and those not of what's behind a `&mut` (`at_return`
/// has those), which are the same at the call as at return.
fn each_measure_call<'e>(
    e: &'e Expr,
    post: bool,
    at_return: &HashSet<NodeId, FxBuild>,
    out: &mut Vec<(&'e Expr, &'e str)>,
) {
    match &e.kind {
        // Found at return, and so is the path it's of: `x.items` of
        // `x.items.len()` isn't measured at the call, where it would be
        // what `x.items` was then (until 0.119.0 it was, so an `ensures`
        // of a field of a `&mut` was checked against the call).
        ExprKind::MethodCall(..) | ExprKind::Field(..) | ExprKind::Unary(UnOp::Deref, _)
            if post && at_return.contains(&e.id) =>
        {
            return;
        }
        ExprKind::MethodCall(..) | ExprKind::Field(..) | ExprKind::Unary(UnOp::Deref, _) => {
            if let Some(root) = path_root(e) {
                out.push((e, root));
            }
        }
        ExprKind::Call(_, args) if args.len() == 1 => {
            return each_measure_call(&args[0], false, at_return, out);
        }
        _ => {}
    }
    e.each_child(&mut |c| each_measure_call(c, post, at_return, out));
}

/// The name path `e` of a predicate is from: `s` of `s.head.len()`.
fn path_root(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Var(name, _) => Some(name),
        ExprKind::Field(x, _) | ExprKind::MethodCall(x, ..) | ExprKind::Unary(UnOp::Deref, x) => {
            path_root(x)
        }
        _ => None,
    }
}

/// Each side of an `==` or `!=` of whole values in predicate `e` (in
/// `values`) that's what it was at the call: in a postcondition (`post`),
/// those in `old(..)`, and those not of what's behind a `&mut`
/// (`at_return` has those); in any other predicate, all of them.
fn each_value_side<'e>(
    e: &'e Expr,
    post: bool,
    at_return: &HashSet<NodeId, FxBuild>,
    values: &HashSet<NodeId, FxBuild>,
    out: &mut Vec<&'e Expr>,
) {
    match &e.kind {
        ExprKind::Binary(_, l, r) if values.contains(&e.id) => {
            for side in [l, r] {
                if !post || !at_return.contains(&side.id) {
                    out.push(side);
                }
            }
        }
        ExprKind::Call(_, args) if args.len() == 1 => {
            return each_value_side(&args[0], false, at_return, values, out);
        }
        _ => {}
    }
    e.each_child(&mut |c| each_value_side(c, post, at_return, values, out));
}

/// The names `e` names, each once.
fn names_in(e: &Expr) -> Vec<&str> {
    fn go<'e>(e: &'e Expr, out: &mut Vec<&'e str>) {
        if let ExprKind::Var(n, _) = &e.kind
            && !out.contains(&n.as_str())
        {
            out.push(n);
        }
        e.each_child(&mut |c| go(c, out));
    }
    let mut out = Vec::new();
    go(e, &mut out);
    out
}

/// What the interpreter works out once, of the program, which doesn't
/// change while it runs: by where it's found, or by node.
type Found<K, V> = RefCell<HashMap<K, V, FxBuild>>;

/// The binder and predicate of each refinement written in a type
/// (`Interp::refinements_in`).
type Parts<'p> = Rc<[(&'p str, &'p Expr)]>;

/// Each `old(..)` in the loops' invariants of a body, and what it's of
/// (`Interp::olds_in`).
type Olds<'p> = Rc<[(&'p Expr, &'p Expr)]>;

/// The measure a call in a predicate or a measure's body calls, by
/// symbol, how many references and boxes of what it's of to go through
/// first, and its body, if it has one (`Interp::measure_at`).
type MeasureAt<'p> = (&'p str, usize, Option<&'p Option<Expr>>);

/// What `Interp::refined_at` reads of a predicate, the same each time:
/// the names it names (`names_in`), its measure calls and fields found when
/// it's made (`each_measure_call`), and the sides of its `==`s of whole
/// values found then (`each_value_side`), each with the names it names.
struct PredReads<'p> {
    names: Vec<&'p str>,
    calls: Vec<(&'p Expr, &'p str)>,
    sides: Vec<(&'p Expr, Vec<&'p str>)>,
}

impl<'p> Interp<'p, '_> {
    /// The refinements written in type `t`, if it has any, whose other
    /// names have the values `env`: what the measures they call of them
    /// give is found now, or of a postcondition (`post`), as `refined_at`.
    fn type_refined(
        &self,
        t: &'p TypeExpr,
        env: &[(&str, &Value)],
        post: bool,
    ) -> Option<Refined<'p>> {
        let parts = self.refinements_in(t);
        (!parts.is_empty()).then(|| self.refined_at(&parts, env, post))
    }

    /// The binder and predicate of each refinement written in type `t`,
    /// found the first time it's asked of `t` (`type_refinements`).
    fn refinements_in(&self, t: &'p TypeExpr) -> Parts<'p> {
        let key: *const TypeExpr = t;
        if let Some(parts) = self.type_refinements.borrow().get(&key) {
            return parts.clone();
        }
        let parts: Parts<'p> = (t.refinements().into_iter())
            .map(|(_, v, pred)| (v.name.as_str(), pred))
            .collect();
        (self.type_refinements.borrow_mut()).insert(key, parts.clone());
        parts
    }

    /// What `refined_at` reads of predicate `pred`, of a postcondition
    /// (`post`) or not, found the first time it's asked (`pred_reads`).
    fn reads_of(&self, pred: &'p Expr, post: bool) -> Rc<PredReads<'p>> {
        let key: (*const Expr, bool) = (pred, post);
        if let Some(reads) = self.pred_reads.borrow().get(&key) {
            return reads.clone();
        }
        let measures = self.measures;
        let mut calls = Vec::new();
        each_measure_call(pred, post, &measures.behind_mut, &mut calls);
        let mut sides = Vec::new();
        each_value_side(
            pred,
            post,
            &measures.behind_mut,
            &measures.values,
            &mut sides,
        );
        let reads = Rc::new(PredReads {
            names: names_in(pred),
            calls,
            sides: sides.into_iter().map(|e| (e, names_in(e))).collect(),
        });
        self.pred_reads.borrow_mut().insert(key, reads.clone());
        reads
    }

    /// The refinement with parts `parts`, each a binder and a predicate,
    /// as `refined`; of a postcondition (`post`): what's behind its names
    /// is found when it's checked, at return, but for what's in `old(..)`.
    /// It keeps what of `env` they name, which is all they can read of it.
    fn refined_at(
        &self,
        parts: &[(&'p str, &'p Expr)],
        env: &[(&str, &Value)],
        post: bool,
    ) -> Refined<'p> {
        let measures = self.measures;
        let reads: Vec<Rc<PredReads<'p>>> = (parts.iter())
            .map(|&(_, pred)| self.reads_of(pred, post))
            .collect();
        let env = (env.iter())
            .filter(|(n, _)| reads.iter().any(|r| r.names.iter().any(|m| m == n)))
            .map(|&(n, v)| (n.to_string(), v.clone()))
            .collect();
        let mut r = Refined {
            parts: (parts.iter())
                .map(|&(binder, pred)| RefinedPart {
                    binder,
                    pred,
                    ways: match measures.ways.get(&pred.id) {
                        Some(ways) => ways,
                        None => &WHOLE,
                    },
                    reach: measures.reach.get(&pred.id).map(|r| r.as_slice()),
                })
                .collect(),
            env,
            measured: Measured::default(),
        };
        for (&(binder, _), reads) in parts.iter().zip(&reads) {
            for &(e, root) in &reads.calls {
                if root != binder {
                    let m = r.eval(self, e, binder, &Value::Unit);
                    r.measured.insert(e.id, m);
                }
            }
            // A whole value `==` compares, as it is now, what a box owns
            // too, which may change by when it's checked.
            for (side, names) in &reads.sides {
                if !names.contains(&binder)
                    && let PredValue::Val(v) = r.eval(self, side, binder, &Value::Unit)
                {
                    r.measured.insert(side.id, PredValue::Val(self.model(&v)));
                }
            }
        }
        r
    }

    /// What value `v` is to the logic (lemma V1 of
    /// docs/85-values-in-predicates.md), which `==` compares whole, as a
    /// value that's its own model, so a model taken twice is the same: a box
    /// by what it owns; what's in an `Unsafe`, a cell's, by nothing, as no
    /// predicate can see it; a buffer by where it is and its capacity; a
    /// function by which it is; anything else by its parts, a reference by
    /// where it points.
    fn model(&self, v: &Value) -> Value {
        match v {
            Value::Box(p) => {
                let owned = self.model(self.memory.get(p));
                Value::Struct("{box}".to_string(), vec![(String::new(), owned)])
            }
            Value::Struct(ty, _) if ty.split("::<").next() == Some(crate::check::UNSAFE) => {
                Value::Unit
            }
            Value::Struct(ty, fields) => Value::Struct(
                ty.clone(),
                (fields.iter())
                    .map(|(n, f)| (n.clone(), self.model(f)))
                    .collect(),
            ),
            Value::Variant(ty, name, fields) => Value::Variant(
                ty.clone(),
                name.clone(),
                fields.iter().map(|f| self.model(f)).collect(),
            ),
            Value::Slots(values) => Value::Slots(values.iter().map(|v| self.model(v)).collect()),
            Value::Closure(c) => Value::Closure(Closure {
                code: c.code.clone(),
                env: (c.env.iter())
                    .map(|(n, v)| (n.clone(), self.model(v)))
                    .collect(),
            }),
            Value::Fn(name, _) => Value::Fn(name.clone(), None),
            // Where its slots are, and how many, which `cap` says; not
            // what's in them, which no predicate can see.
            Value::RawBuf(p) => {
                let cap = match self.memory.get(p) {
                    Value::Slots(slots) => slots.len() as i128,
                    _ => -1,
                };
                Value::Struct(
                    "{raw}".to_string(),
                    vec![
                        (String::new(), Value::Ref(p.clone())),
                        ("cap".to_string(), Value::Int(cap, IntTy::Usize)),
                    ],
                )
            }
            v => v.clone(),
        }
    }

    /// What the measure call at `node`, in a predicate or a measure's body,
    /// gives of receiver `recv`, through the `*`s the checker found.
    fn measure_call(&self, node: NodeId, recv: &Value) -> PredValue {
        let (symbol, peel, body) = self.measure_at(node);
        let this = (0..peel).fold(recv, |v, _| self.pred_target(v));
        self.measure_of(symbol, body, this)
    }

    /// The measure the call at `node` calls, how many references and boxes
    /// of what it's of to go through first, and the measure's body, if
    /// it's one (`Measures::bodies`): found once, by the node, where they
    /// were found by the measure's symbol at every call (`measure_calls`).
    fn measure_at(&self, node: NodeId) -> MeasureAt<'p> {
        if let Some(&at) = self.measure_calls.borrow().get(&node) {
            return at;
        }
        let measures = self.measures;
        let Some((symbol, derefs, by)) = measures.calls.get(&node) else {
            unsound("a measure the checker didn't find")
        };
        let peel = match by {
            Some(_) if *derefs > 0 => derefs - 1,
            _ => *derefs,
        };
        let at = (symbol.as_str(), peel, measures.bodies.get(symbol.as_str()));
        self.measure_calls.borrow_mut().insert(node, at);
        at
    }

    /// What a reference or box `v` points to, if it's one, but a slice's
    /// or a string's, whose measures are of it; or else `v`.
    fn pred_target<'a>(&'a self, v: &'a Value) -> &'a Value {
        match v {
            Value::Ref(p) | Value::Box(p) if p.range.is_none() => self.memory.get(p),
            _ => v,
        }
    }

    /// What `v` is, through every reference and box but a slice's or a
    /// string's.
    fn through<'a>(&'a self, mut v: &'a Value) -> &'a Value {
        while let Value::Ref(p) | Value::Box(p) = v
            && p.range.is_none()
        {
            v = self.memory.get(p);
        }
        v
    }

    /// What measure `symbol` gives of `this`, its `&self`, or what that
    /// points to: its body's value, or an intrinsic's.
    fn measure(&self, symbol: &str, this: &Value) -> PredValue {
        self.measure_of(symbol, self.measures.bodies.get(symbol), this)
    }

    /// `measure`, of the body `body` the measures have of `symbol`, if
    /// they have one.
    fn measure_of(&self, symbol: &str, body: Option<&Option<Expr>>, this: &Value) -> PredValue {
        match body {
            Some(Some(body)) => {
                let term = match &body.kind {
                    ExprKind::Block(_, Some(tail)) => &**tail,
                    _ => body,
                };
                self.measure_term(term, this)
            }
            Some(None) => match (symbol, &this) {
                (
                    "<[T]>::len" | "<str>::len",
                    Value::Ref(Ptr {
                        range: Some((_, len)),
                        ..
                    }),
                ) => PredValue::Int(*len as i128),
                // Each value of a slice of `Plain` values is as big as its
                // first: its type's size.
                (
                    "<[T]>::byte_len",
                    Value::Ref(
                        p @ Ptr {
                            range: Some((lo, len)),
                            ..
                        },
                    ),
                ) => PredValue::Int(match *len {
                    0 => 0,
                    len => {
                        let first = self.memory.get(&Ptr {
                            range: None,
                            ..p.field(*lo)
                        });
                        (len * self.value_size(first)) as i128
                    }
                }),
                ("<[T; N]>::len", this) => match self.pred_target(this) {
                    Value::Slots(values) => PredValue::Int(values.len() as i128),
                    other => unsound(&format!("`len` of `{other}`, which isn't an array")),
                },
                ("<RawBuf<T>>::cap", this) => match self.pred_target(this) {
                    Value::RawBuf(q) => match self.memory.get(q) {
                        Value::Slots(slots) => PredValue::Int(slots.len() as i128),
                        other => unsound(&format!("a `RawBuf` of `{other}`")),
                    },
                    other => unsound(&format!("`cap` of `{other}`")),
                },
                // How many there are of what the program was started with.
                ("<Args>::len", _) => PredValue::Int(self.term.args().len() as i128 - 1),
                ("<Env>::len", _) => PredValue::Int(self.term.env().len() as i128),
                (_, this) => unsound(&format!("intrinsic measure `{symbol}` of `{this}`")),
            },
            None => unsound(&format!("`{symbol}` isn't a measure")),
        }
    }

    /// Field `name` of `v`, or of what it points to, through references
    /// and boxes: of a predicate's path, or a measure's body.
    fn pred_field(&self, v: &Value, name: &str) -> PredValue {
        let v = self.through(v);
        match v {
            Value::Struct(_, fields) => match fields.iter().find(|(n, _)| *n == name) {
                Some((_, f)) => PredValue::of(f),
                None => unsound(&format!("no field `{name}` in `{v}`")),
            },
            _ => unsound(&format!("field `{name}` of `{v}`")),
        }
    }

    /// The value term `e` of a measure's body, whose `self` is `this`, is,
    /// where it's `self` or a field of it, through references and boxes:
    /// where it is, so a measure or field of it copies none of the rest.
    fn measure_path<'a>(&'a self, e: &Expr, this: &'a Value) -> Option<&'a Value> {
        match &e.kind {
            ExprKind::Var(..) => Some(this),
            ExprKind::Field(x, name) => match self.through(self.measure_path(x, this)?) {
                Value::Struct(_, fields) => (fields.iter())
                    .find(|(n, _)| *n == name.name)
                    .map(|(_, f)| f),
                _ => None,
            },
            _ => None,
        }
    }

    /// The value of term `e` of a measure's body, whose `self` is `this`.
    fn measure_term(&self, e: &Expr, this: &Value) -> PredValue {
        match &e.kind {
            ExprKind::Int(n, _) => PredValue::Int(i128::from(*n)),
            ExprKind::Bool(b) => PredValue::Bool(*b),
            ExprKind::Var(..) => PredValue::Val(this.clone()),
            ExprKind::Field(x, name) => match self.measure_path(x, this) {
                Some(base) => self.pred_field(base, &name.name),
                None => self.pred_field(&self.measure_term(x, this).val(), &name.name),
            },
            ExprKind::MethodCall(x, ..) => match self.measure_path(x, this) {
                Some(recv) => self.measure_call(e.id, recv),
                None => self.measure_call(e.id, &self.measure_term(x, this).val()),
            },
            ExprKind::If(c, then, Some(otherwise)) => {
                let branch = match self.measure_term(c, this).boolean() {
                    true => then,
                    false => otherwise,
                };
                match &branch.kind {
                    ExprKind::Block(_, Some(tail)) => self.measure_term(tail, this),
                    _ => self.measure_term(branch, this),
                }
            }
            ExprKind::Unary(UnOp::Neg, x) => PredValue::Int(-self.measure_term(x, this).int()),
            ExprKind::Unary(UnOp::Not, x) => PredValue::Bool(!self.measure_term(x, this).boolean()),
            ExprKind::Binary(op, l, r) => {
                pred_op(*op, self.measure_term(l, this), self.measure_term(r, this))
            }
            // Which variant it is (docs/59-lends.md).
            ExprKind::Match(x, arms) => {
                let owned;
                let v = match self.measure_path(x, this) {
                    Some(v) => self.through(v),
                    None => {
                        owned = self.measure_term(x, this).val();
                        self.through(&owned)
                    }
                };
                let Value::Variant(_, variant, _) = v else {
                    unsound(&format!("a measure's `match` of `{v}`"))
                };
                for a in arms {
                    if variant_matches(&a.pat, variant) {
                        return self.measure_term(&a.body, this);
                    }
                }
                unsound("a measure's `match` that no arm matches")
            }
            _ => unsound("a measure's body outside the logic"),
        }
    }

    /// The value at `p`, moved out if `moves`, or else copied, as the
    /// borrow checker decided. It must all be there. What it copies, it
    /// knew to be `Copy`, which a type parameter is only if every type it
    /// can be is; what it moves needn't be at the type it turned out to be.
    fn read(&mut self, p: &Ptr, moves: bool) -> Value {
        let v = self.memory.get(p);
        if self.taken_apart(v) {
            unsound("use of a value that was moved out of, at least in part");
        }
        if moves {
            std::mem::replace(self.memory.get_mut(p), Value::Moved)
        } else if !self.copyable(v) {
            unsound(&format!("a copy of `{v}`, whose type isn't `Copy`"));
        } else {
            v.clone()
        }
    }

    /// Is `v`'s type `Copy`? A box's never is, and a reference's always is,
    /// as far as memory goes: that a `&mut` isn't is the borrow checker's
    /// business.
    fn copyable(&self, v: &Value) -> bool {
        match v {
            Value::Box(_) | Value::RawBuf(_) | Value::Arena(_) => false,
            // A tuple is `Copy` if its values are (lemma T4 of
            // docs/58-tuples.md).
            Value::Struct(ty, fields) if is_tuple(ty) => {
                fields.iter().all(|(_, v)| self.copyable(v))
            }
            Value::Struct(ty, _) | Value::Variant(ty, ..) => self.copy.contains(ty.as_str()),
            // A closure is `Copy` if what it holds is.
            Value::Closure(c) => c.env.iter().all(|(_, v)| self.copyable(v)),
            _ => true,
        }
    }

    /// Has some of `v` been moved out of, maybe all of it? Through boxes
    /// too, which own what they point to.
    fn taken_apart(&self, v: &Value) -> bool {
        match v {
            Value::Moved => true,
            Value::Box(p) => self.taken_apart(self.memory.get(p)),
            Value::Struct(_, fields) => fields.iter().any(|(_, v)| self.taken_apart(v)),
            Value::Variant(_, _, fields) => fields.iter().any(|v| self.taken_apart(v)),
            Value::Closure(c) => c.env.iter().any(|(_, v)| self.taken_apart(v)),
            Value::Slots(values) => values.iter().any(|v| self.taken_apart(v)),
            _ => false,
        }
    }

    /// Drops `v`, of type `ty`, all of which must be there (lemma E1 of
    /// docs/32.1-drops.md): by its type's drop glue, which monomorphisation
    /// wrote, or for an arena's `Slots`, by freeing its values, first put
    /// in first, each by the glue of its box.
    ///
    /// Throwing away a value that isn't `Discard` is a leak: the borrow
    /// checker said this drop never happens, or happens to what's been
    /// taken apart, which drop elaboration drops part by part instead.
    fn drop(&mut self, v: Value, ty: &crate::types::Type, span: Span) -> Result<(), Error> {
        if self.taken_apart(&v) {
            unsound(&format!(
                "a drop of `{v}`, which isn't all there: drop elaboration is wrong"
            ));
        }
        if let Value::RawBuf(_) = v {
            unsound("a `RawBuf` was thrown away, and it isn't `Discard`: a leak");
        }
        // One that isn't `Discard` may be thrown away by its impl of
        // `Discard` for a refined type, whose `discard` checks that holds
        // of it first (lemma W3 of docs/80-discard-when.md).
        if let Value::Struct(ty, _) | Value::Variant(ty, ..) = &v
            && !is_tuple(ty)
            && !self.discard.contains(ty.as_str())
            && self.discard_when(ty).is_none()
        {
            unsound(&format!(
                "a `{}` was thrown away, and it isn't `Discard`: a leak",
                crate::check::source_name(ty)
            ));
        }
        if let Value::Arena(p) = v {
            let crate::types::Type::Adt(_, _, args) = ty else {
                unsound("an arena of no type")
            };
            let boxed = crate::types::Type::Box(Box::new(args[0].clone()));
            let Value::Slots(values) = self.memory.free(&p, true) else {
                unsound("an arena's values")
            };
            let mut result = Ok(());
            for v in values {
                let r = self.drop(v, &boxed, span);
                if result.is_ok() {
                    result = r;
                }
            }
            return result;
        }
        let name = glue_name("{drop}", ty);
        let exe = self.exe;
        match exe.body(&name) {
            Some(body) => self.glue(body, vec![v], span).map(|_| ()),
            None if self.needs_drop(&v) => unsound(&format!("no drop glue for `{v}`, as `{name}`")),
            None => Ok(()),
        }
    }

    /// The `discard` of a struct or enum's own, if type `ty` has one.
    ///
    /// Relies on monomorphisation having made a copy of it for every type
    /// that has one (`Mono::type_decl`).
    /// The type of what in `v`, a struct's or enum's value that's there,
    /// isn't `Discard`, if something is: `v`, or for a tuple, which is if
    /// its values are, one of them.
    fn not_discard(&self, v: &Value) -> Option<String> {
        match v {
            Value::Struct(ty, fields) if is_tuple(ty) => {
                fields.iter().find_map(|(_, v)| self.not_discard(v))
            }
            Value::Struct(ty, _) | Value::Variant(ty, ..)
                if !self.discard.contains(ty.as_str()) =>
            {
                Some(ty.clone())
            }
            _ => None,
        }
    }

    fn user_discard(&self, ty: &str) -> Option<String> {
        let name = format!("<{ty} as {}>::discard", crate::traits::DISCARD);
        self.fns.contains_key(name.as_str()).then_some(name)
    }

    /// The `discard` of an impl of `Discard` for a refined type that's of
    /// type `ty`, which isn't `Discard`, if it has one.
    fn discard_when(&self, ty: &str) -> Option<String> {
        let name = format!("<{ty} as {}>::discard", crate::traits::DISCARD_WHEN);
        self.fns.contains_key(name.as_str()).then_some(name)
    }

    /// The error at `span`, of a program that panics: from here on,
    /// nothing is dropped for real.
    fn panic(&mut self, span: Span, message: impl Into<String>) -> Error {
        self.aborting = true;
        Error::runtime(self.blamed(span), message)
    }

    /// Where an abort at `span` is shown: there, unless it's directly in
    /// the body of a function that blames its caller, which it then is
    /// where that was called, and so on out (docs/34-blame-caller.md, B2).
    /// A closure's body, and one of a function that doesn't, ends it.
    fn blamed(&self, span: Span) -> Span {
        let mut at = span;
        for &(call, blame) in self.calls.iter().rev() {
            match blame {
                Blame::No => break,
                Blame::Caller => at = call,
                Blame::Here => return call,
            }
        }
        at
    }

    /// A panic, which every function being run must say it may have: if
    /// one doesn't, the checker let through what it shouldn't have
    /// (see docs/07-effects.md). Not running out of stack, which no effect
    /// says.
    fn panics(&mut self, span: Span, message: impl Into<String>) -> Error {
        self.effect("panic");
        self.panicked = true;
        self.panic(span, message)
    }

    /// Running out of memory, which aborts as a panic does, but is part of
    /// `alloc`, not `panic`: every function being run must say `alloc`
    /// (see docs/16-out-of-memory.md).
    fn out_of_memory(&mut self, span: Span, message: impl Into<String>) -> Error {
        self.effect("alloc");
        self.panic(span, message)
    }

    /// Checks that every function being run says it may have effect
    /// `name`, as one that's happening. Closures are checked through the
    /// functions that call them, which have their effects.
    fn effect(&self, name: &str) {
        for (f, allowed) in &self.frames {
            // A const's initializer may panic, while compiling, where it's
            // run: once it's known not to, it's its value (`crate::consts`).
            // A static's too, which is run to make the static, at its
            // first use.
            if self.fns[f.as_str()].is_const() {
                continue;
            }
            let says = self.fns[f.as_str()]
                .effects
                .iter()
                .flat_map(|e| &e.items)
                .any(|e| e.cond.is_none() && e.to_string() == name)
                || allowed.iter().any(|a| a == name);
            if !says {
                unsound(&format!(
                    "`{f}` doesn't say `with {name}`, but it's running at a `{name}`"
                ));
            }
        }
    }

    /// The effects function `decl` says it has only when a condition
    /// holds, whose conditions hold of its parameters' values `env`.
    fn allowed_effects(&self, decl: &'p FnDecl, env: &[(&str, &Value)]) -> Vec<String> {
        let items = decl.effects.iter().flat_map(|s| &s.items);
        let conds = items.filter_map(|i| Some((i, i.cond.as_deref()?)));
        let mut allowed = Vec::new();
        for (item, cond) in conds {
            let EffectKind::Named(n) = &item.kind else {
                continue;
            };
            let r = self.refined_at(&[("", cond)], env, false);
            if let PredValue::Bool(true) = r.eval(self, cond, "", &Value::Unit) {
                allowed.push(n.name.clone());
            }
        }
        allowed
    }

    fn call(&mut self, f: Value, args: Vec<Value>, span: Span) -> Result<Value, Error> {
        match f {
            // Glue, which monomorphisation wrote: a body with no
            // declaration, which nothing checks the effects of, as it has
            // none.
            Value::Fn(name, _) if is_glue(&name) => {
                let exe = self.exe;
                let body = (exe.body(&name))
                    .unwrap_or_else(|| unsound(&format!("glue `{name}` has no body")));
                self.glue(body, args, span)
            }
            Value::Fn(name, Some(at)) => {
                // Called through a value made at `at`: what aborts in it
                // is shown there, and nowhere further out, as the site is
                // the value's, not the call's.
                self.calls.push((at, Blame::Here));
                let result = self.call(Value::Fn(name, None), args, at);
                self.calls.pop();
                result
            }
            Value::Fn(name, None) => {
                let decl = self.fns[name.as_str()];
                // What a refinement names of the parameters: their values
                // here, which can't change.
                let env: Vec<(&str, &Value)> = decl
                    .params
                    .iter()
                    .zip(&args)
                    .map(|(p, v)| (p.name.name.as_str(), v))
                    .collect();
                let refinement = |i: &Self, t: &'p TypeExpr| i.type_refined(t, &env, false);
                // A result's refinement and `ensures` are about what's
                // behind the arguments at return.
                let ret = self.type_refined(&decl.ret, &env, true);
                let mut ensures: Vec<Refined> = (decl.ensures.iter())
                    .map(|e| self.refined_at(&[("", e)], &env, true))
                    .collect();
                // An impl's method of a trait has the trait's method's
                // contract too, with its names (D1 of
                // docs/86-trait-contracts.md): what it asks of a parameter
                // the impl's doesn't refine itself, what it gives back,
                // what it ensures.
                let exe = self.exe;
                let theirs = exe.inherited(&name);
                let their_env: Vec<(&str, &Value)> = match theirs {
                    Some(t) => (t.params.iter())
                        .zip(&args)
                        .map(|(p, v)| (p.name.name.as_str(), v))
                        .collect(),
                    None => Vec::new(),
                };
                let their_ret = theirs.and_then(|t| self.type_refined(&t.ret, &their_env, true));
                if let Some(t) = theirs {
                    ensures.extend(
                        (t.ensures.iter()).map(|e| self.refined_at(&[("", e)], &their_env, true)),
                    );
                }
                // And what each law of it its type keeps promises
                // (docs/88-iterator-laws.md), with the law's names.
                let mut law_rets = Vec::new();
                for law in exe.laws(&name) {
                    let env: Vec<(&str, &Value)> = (law.params.iter())
                        .zip(&args)
                        .map(|(p, v)| (p.name.name.as_str(), v))
                        .collect();
                    if let Some(r) = self.type_refined(&law.ret, &env, true) {
                        law_rets.push(r);
                    }
                    ensures.extend(
                        (law.ensures.iter()).map(|e| self.refined_at(&[("", e)], &env, true)),
                    );
                }
                // The arguments as they're given, if a free theorem says
                // what the result is of them.
                let free = self.measures.free.get(&decl.name.id);
                let given = free.map(|_| args.clone());
                let mut refined = Vec::new();
                for (i, (p, v)) in decl.params.iter().zip(&args).enumerate() {
                    let mut r = refinement(self, &p.ty);
                    if r.is_none()
                        && let Some(q) = theirs.and_then(|t| t.params.get(i))
                    {
                        r = self.type_refined(&q.ty, &their_env, false);
                    }
                    if let Some(r) = &r {
                        r.check(
                            self,
                            v,
                            &format_args!("argument `{}` of `{}`", p.name.name, decl.name.name),
                        );
                    }
                    // One of what's behind a `&mut` is what the argument
                    // points to at the call, which the function may change:
                    // it's only checked here. Any other's can't change, as
                    // its parameter isn't `mut`, or names nothing behind a
                    // `&mut` if it is.
                    refined.push(r.filter(|r| !r.reads_behind_mut(&self.measures.behind_mut)));
                }
                // What an intrinsic gives is trusted, and so checked: its
                // refinement too.
                // What a C function does is the machine's: there's none here
                // (docs/40-extern.md, I).
                if decl.ends.is_none() && decl.konst.is_none() && decl.measure.is_none() {
                    self.may_end(&decl.name.name);
                }
                let result = if decl.is_import() {
                    let message = format!(
                        "`{}` is a C function, which the interpreter can't call: build the \
                         program, with `t build`, to run it",
                        decl.name.name
                    );
                    Err(self.panic(span, message))
                } else if decl.intrinsic.is_some() {
                    let which = (self.exe.intrinsic(&name))
                        .unwrap_or_else(|| unsound(&format!("`{name}` is no intrinsic")));
                    self.intrinsic(which, &name, args, span)
                } else {
                    let exe = self.exe;
                    let (name, body) = (exe.body_named(&name))
                        .unwrap_or_else(|| unsound(&format!("`{name}` has no body")));
                    // Its effects with conditions, of which those whose
                    // conditions hold of what it's given may happen.
                    let allowed = self.allowed_effects(decl, &env);
                    self.frames.push((name.to_string(), allowed));
                    let blames = decl.blame_caller.is_some();
                    let ends = decl.ends.as_ref().map(|e| self.goes_down(decl, e, &env));
                    // A const's value is worked out before the program runs,
                    // by functions that needn't say that they end.
                    let outer = decl.konst.map(|_| std::mem::take(&mut self.ending));
                    // One that's given impls by what doesn't say that it ends
                    // does only if they do.
                    let binds = ends.is_some() && (!self.ending.is_empty() || exe.ends_alone(name));
                    self.ending.extend(binds.then_some(decl));
                    let result = self.run(body, Some(name), blames, args, refined, span);
                    if binds {
                        self.ending.pop();
                    }
                    if ends.is_some() {
                        self.going
                            .get_mut(&std::ptr::from_ref(decl))
                            .expect("pushed")
                            .pop();
                    }
                    self.ending = outer.unwrap_or(std::mem::take(&mut self.ending));
                    self.frames.pop();
                    result
                };
                if let (Ok(v), Some(r)) = (&result, ret) {
                    r.check(self, v, &format_args!("the result of `{}`", decl.name.name));
                }
                if let (Ok(v), Some(r)) = (&result, their_ret) {
                    let name = &decl.name.name;
                    r.check(
                        self,
                        v,
                        &format_args!("the result of `{name}`, as its trait's says"),
                    );
                }
                if let Ok(v) = &result {
                    for r in &law_rets {
                        let name = &decl.name.name;
                        r.check(
                            self,
                            v,
                            &format_args!("the result of `{name}`, as a law says"),
                        );
                    }
                }
                if let (Ok(v), Some(free), Some(given)) = (&result, free, &given) {
                    free_theorems(free, given, v, &decl.name.name);
                }
                if result.is_ok() {
                    for r in &ensures {
                        let name = &decl.name.name;
                        r.check(self, &Value::Unit, &format_args!("what `{name}` ensures"));
                    }
                }
                result
            }
            // A closure called by value is the call's to use up, and what's
            // left of it is dropped when it returns. One whose body takes it
            // by reference is called through one, by the shim
            // monomorphisation wrote instead (`Cx::by_ref_body`).
            Value::Closure(c) => {
                self.may_end("a closure");
                let exe = self.exe;
                let body = (exe.body(&c.code))
                    .unwrap_or_else(|| unsound(&format!("closure `{}` has no body", c.code)));
                match env_by(body) {
                    None => {
                        let mut all = vec![Value::Closure(c.clone())];
                        all.extend(args);
                        self.run(body, None, false, all, Vec::new(), span)
                    }
                    Some(_) => {
                        unsound("a closure whose body takes it by reference called by value")
                    }
                }
            }
            // Through a reference, what it points to is called, in place.
            Value::Ref(p) => match self.memory.get(&p).clone() {
                Value::Closure(_) => self.call_closure(&p, args, span),
                f => self.call(f, args, span),
            },
            other => unsound(&format!("called a non-function `{other}`")),
        }
    }

    /// Calls the closure at `at`, in place: its body gets a reference to it,
    /// as it's `Fn` or `FnMut`.
    fn call_closure(&mut self, at: &Ptr, args: Vec<Value>, span: Span) -> Result<Value, Error> {
        let Value::Closure(c) = self.memory.get(at).clone() else {
            unreachable!("a closure")
        };
        self.may_end("a closure");
        let exe = self.exe;
        let body = (exe.body(&c.code))
            .unwrap_or_else(|| unsound(&format!("closure `{}` has no body", c.code)));
        if env_by(body).is_none() {
            unsound("a closure that's `FnOnce` called through a reference");
        }
        let all = std::iter::once(Value::Ref(at.clone()))
            .chain(args)
            .collect();
        self.run(body, None, false, all, Vec::new(), span)
    }

    /// Runs `body`, glue monomorphisation wrote.
    fn glue(
        &mut self,
        body: &'p crate::mir::Body,
        args: Vec<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        self.glue_calls += 1;
        let result = self.run(body, None, false, args, Vec::new(), span);
        self.glue_calls -= 1;
        result
    }

    /// Runs MIR `body`, of function `f` or else of a closure or glue, with
    /// its parameters `args`, the first the closure if it's a closure's, those with
    /// refinements having them, called at `span`; `blames` if `f` blames
    /// its caller. Each local's slot is made when it's first given a value,
    /// and freed when it goes out of scope (`StmtKind::Dead`), which drops
    /// what's in it.
    fn run(
        &mut self,
        body: &'p crate::mir::Body,
        f: Option<&'p str>,
        blames: bool,
        args: Vec<Value>,
        refined: Vec<Option<Refined<'p>>>,
        span: Span,
    ) -> Result<Value, Error> {
        let blame = match blames {
            true => Blame::Caller,
            false => Blame::No,
        };
        self.calls.push((span, blame));
        let result = self.run_body(body, f, args, refined, span);
        self.calls.pop();
        result
    }

    /// `run`, once the call is on `calls`.
    fn run_body(
        &mut self,
        body: &'p crate::mir::Body,
        f: Option<&'p str>,
        args: Vec<Value>,
        refined: Vec<Option<Refined<'p>>>,
        span: Span,
    ) -> Result<Value, Error> {
        use crate::mir::{Bb, StmtKind, Term};
        if self.depth >= MAX_CALL_DEPTH {
            return Err(self.panic(
                span,
                format!("stack overflow (more than {MAX_CALL_DEPTH} nested calls)"),
            ));
        }
        if args.len() != body.params {
            unsound("a call with the wrong number of arguments");
        }
        let mut fr = Frame {
            body,
            f,
            slots: vec![None; body.locals.len()],
            olds: HashMap::default(),
            starts: HashMap::default(),
            downs: HashMap::default(),
        };
        // A function's parameters come after its closure, if it's a
        // closure's.
        let skip = args.len() - refined.len().min(args.len());
        for (i, v) in args.into_iter().enumerate() {
            let p = self.memory.alloc(v, false);
            if let Some(Some(r)) = i.checked_sub(skip).and_then(|j| refined.get(j)) {
                self.refined.insert((p.slot, p.generation), r.clone());
            }
            fr.slots[i + 1] = Some(p);
        }
        fr.olds = self.entry_olds(&fr);
        self.sites.push(Site {
            unsafe_blocks: &body.unsafe_blocks,
            span,
            f,
        });
        self.depth += 1;
        let mut b = Bb(0);
        let result = 'run: loop {
            let block = &body.blocks[b.0];
            for s in &block.stmts {
                self.sites.last_mut().expect("pushed").span = s.span;
                let done = match &s.kind {
                    StmtKind::Assign { place, value, .. } => {
                        match self.rvalue(&mut fr, value, s.span) {
                            Ok(v) => self.write(&mut fr, place, v),
                            Err(e) => Err(e),
                        }
                    }
                    StmtKind::Inspect(_) => Ok(()),
                    StmtKind::Dead(l) => self.dead(&mut fr, l.0),
                    // What the pattern didn't move out was dropped before.
                    StmtKind::Consume(place, _) => {
                        let p = self.ptr(&fr, place);
                        let old = std::mem::replace(self.memory.get_mut(&p), Value::Moved);
                        self.parts_left_behind(old, "taken apart by a pattern");
                        Ok(())
                    }
                    StmtKind::Drop(place, ty) => {
                        let p = self.ptr(&fr, place);
                        let v = std::mem::replace(self.memory.get_mut(&p), Value::Moved);
                        self.drop(v, ty, s.span)
                    }
                    StmtKind::Free(place) => {
                        let p = self.ptr(&fr, place);
                        match std::mem::replace(self.memory.get_mut(&p), Value::Moved) {
                            Value::Box(q) => {
                                let inner = self.memory.free(&q, true);
                                self.left_behind(&inner, "freed");
                                Ok(())
                            }
                            v => unsound(&format!("`free` of `{v}`, which isn't a box")),
                        }
                    }
                    StmtKind::Refine(l, r) => {
                        self.refine(&fr, *l, &body.refinements[*r]);
                        Ok(())
                    }
                    StmtKind::Holds(r) => {
                        self.holds(&fr, &body.refinements[*r]);
                        Ok(())
                    }
                    StmtKind::Starts(g) => {
                        self.starts(&mut fr, *g);
                        Ok(())
                    }
                    StmtKind::Guessed(g) => {
                        self.guessed(&fr, *g);
                        Ok(())
                    }
                    StmtKind::Enters(r) => {
                        fr.downs.remove(r);
                        Ok(())
                    }
                    StmtKind::Down(r) => {
                        self.down(&mut fr, *r);
                        Ok(())
                    }
                    StmtKind::By(_) | StmtKind::Done(_) => {
                        unreachable!("lowered without what's never run")
                    }
                    // The checker leaves only what it knew to be `Discard`,
                    // which a type parameter is only if every type it can
                    // be is.
                    StmtKind::Kept(place) => {
                        let p = self.ptr(&fr, place);
                        if let Some(ty) = self.not_discard(self.memory.get(&p)) {
                            unsound(&format!(
                                "a `{}`, which isn't `Discard`, taken apart and not used up",
                                crate::check::source_name(&ty)
                            ));
                        }
                        Ok(())
                    }
                };
                if let Err(e) = done {
                    break 'run Err(e);
                }
            }
            if let Some(n) = &mut self.steps {
                if *n == 0 {
                    self.out_of_steps = true;
                    let at = self.sites.last().expect("pushed").span;
                    break 'run Err(self.panic(at, "out of steps"));
                }
                *n -= 1;
            }
            match block.term.as_ref() {
                Some(Term::Goto(t)) => b = *t,
                Some(Term::Branch(o, t, e)) => {
                    b = match bool(self.operand(&fr, o)) {
                        true => *t,
                        false => *e,
                    }
                }
                Some(Term::Match(place, pats, targets)) => {
                    let p = self.ptr(&fr, place);
                    let Some(i) = pats.iter().position(|pat| self.matches(&fr, pat, &p)) else {
                        unsound(&format!("no `match` arm fits `{}`", self.memory.get(&p)));
                    };
                    b = targets[i];
                }
                Some(Term::Return) => {
                    let v = match fr.slots[0].take() {
                        Some(p) => self.memory.free(&p, false),
                        None => unsound("a function returning with no value"),
                    };
                    if fr.slots.iter().any(Option::is_some) {
                        unsound("a local outlived the function it's in");
                    }
                    break Ok(v);
                }
                Some(Term::Unreachable) => unsound("control got where it can't"),
                None => unsound("a block with no end"),
            }
        };
        self.depth -= 1;
        self.sites.pop();
        result
    }

    /// Where the value at `place` is, in frame `fr`: following its
    /// fields and `*`s, which does nothing but read memory.
    fn ptr(&self, fr: &Frame, place: &crate::mir::Place) -> Ptr {
        use crate::mir::Proj;
        let Some(mut p) = fr.slots[place.local.0].clone() else {
            unsound("use of a local with no value")
        };
        // What's in a refined variable can change through a call it's lent
        // to, which no assignment says: its refinement, and what's said of
        // every value at a position of it, is checked again each time it's
        // used. Not once it's been taken apart, as the `self` of a
        // `discard` is, which is never read whole again.
        if let Some(r) = self.refined.get(&(p.slot, p.generation))
            && !self.taken_apart(self.memory.get(&p))
        {
            r.check(self, self.memory.get(&p), &"a refined variable used");
        }
        for proj in &place.proj {
            // A slice's, which `p` points to the values of.
            if let Some(range) = p.range
                && let Some(q) = slice_part(&p, range, *proj)
            {
                p = q;
                continue;
            }
            p = match (proj, self.memory.get(&p)) {
                (Proj::Deref, Value::Ref(q) | Value::Box(q)) => q.clone(),
                (Proj::Deref, other) => unsound(&format!("`*` on `{other}`")),
                (Proj::Field(i), v @ Value::Struct(..)) => {
                    self.check_fields(v, "read");
                    p.field(*i)
                }
                (Proj::Field(i), Value::Closure(_) | Value::Slots(_)) => p.field(*i),
                (Proj::Variant(_, i), v @ Value::Variant(..)) => {
                    self.check_variant(v, "read");
                    p.field(*i)
                }
                (_, Value::Moved) => unsound("use of a value that was moved"),
                (proj, other) => unsound(&format!("{proj:?} of `{other}`")),
            };
        }
        p
    }

    /// Value `v`, made at `span`: a function that blames its caller, or an
    /// intrinsic, is called there, wherever it's called through `v`
    /// (docs/34-blame-caller.md, B3).
    fn made_at(&self, v: Value, span: Span) -> Value {
        match v {
            Value::Fn(name, None) if self.blames_caller(&name) => Value::Fn(name, Some(span)),
            v => v,
        }
    }

    /// Whether function `name`'s aborts are shown where it's called: it
    /// says `#[blame_caller]`, or it's an intrinsic, which is called as an
    /// operator is.
    fn blames_caller(&self, name: &str) -> bool {
        (self.fns.get(name)).is_some_and(|d| d.blame_caller.is_some() || d.intrinsic.is_some())
    }

    /// What operand `o` gives, in frame `fr`: moved out of its place, or
    /// copied, as the borrow checker decided.
    fn operand(&mut self, fr: &Frame, o: &crate::mir::Operand) -> Value {
        use crate::mir::{Const, Operand};
        match o {
            Operand::Copy(p) => {
                let p = self.ptr(fr, p);
                self.read(&p, false)
            }
            Operand::Move(p) => {
                let p = self.ptr(fr, p);
                self.read(&p, true)
            }
            Operand::Const(c) => match c {
                Const::Int(n, crate::types::Type::Int(t)) => self.int_of(*n, *t),
                Const::Int(_, t) => unsound(&format!("an integer of type `{t}`")),
                Const::Float(x, crate::types::Type::Float(t)) => Value::Float(x.bits(*t), *t),
                Const::Float(_, t) => unsound(&format!("a float of type `{t}`")),
                Const::Bool(b) => Value::Bool(*b),
                Const::Char(c) => Value::Char(*c),
                Const::Unit => Value::Unit,
                Const::Str(s) => Value::Ref(self.literal(s.as_bytes())),
                Const::Bytes(b) => Value::Ref(self.literal(b)),
                Const::Fn(name, _) => Value::Fn(name.clone(), None),
                Const::Param(_) => unsound("a const parameter left after monomorphising"),
                Const::Static(symbol) => Value::Ref(self.static_place(symbol)),
                Const::Receiver(_) => unsound("a call's receiver as a value"),
                Const::Ptx(_) => unsound("a kernel's PTX, outside a `CStr`"),
            },
        }
    }

    /// What `value` gives, in frame `fr`, at `span`.
    fn rvalue(
        &mut self,
        fr: &mut Frame,
        value: &crate::mir::Rvalue,
        span: Span,
    ) -> Result<Value, Error> {
        use crate::mir::{Agg, Const, Operand, Rvalue};
        use crate::types::Type;
        Ok(match value {
            Rvalue::Use(o) => {
                let v = self.operand(fr, o);
                self.made_at(v, span)
            }
            Rvalue::Ref(_, _, p) => Value::Ref(self.ptr(fr, p)),
            Rvalue::Unary(op, o, id) => {
                let v = self.operand(fr, o);
                match op {
                    UnOp::Neg if let Value::Float(x, t) = v => Value::Float(floats::neg(x, t), t),
                    UnOp::Neg => {
                        let zero = match v {
                            Value::Int(_, t) => Value::Int(0, t),
                            ref other => unsound(&format!("`-` of `{other}`")),
                        };
                        self.arith(BinOp::Sub, zero, v, *id, span)?
                    }
                    // Each bit flipped: the least plus the greatest, minus
                    // it, which is in its type, so never panics.
                    _ => match v {
                        Value::Int(n, t) => {
                            let (lo, hi) = self.range(t);
                            self.int_of(lo + hi - n, t)
                        }
                        v => Value::Bool(!bool(v)),
                    },
                }
            }
            // `==` looks at its operands where they are, and moves neither.
            Rvalue::Binary(op @ (BinOp::Eq | BinOp::Ne), l, r, _) => {
                let (Operand::Copy(l), Operand::Copy(r)) = (l, r) else {
                    unsound("`==` of what isn't a place")
                };
                let (l, r) = (self.ptr(fr, l), self.ptr(fr, r));
                let same = self.equal(&l, &r);
                Value::Bool(same == (*op == BinOp::Eq))
            }
            Rvalue::Binary(op, l, r, id) => {
                let l = self.operand(fr, l);
                let r = self.operand(fr, r);
                match (&l, &r) {
                    // IEEE's, which never panics (docs/101-floats.md).
                    (Value::Float(a, t), Value::Float(b, u)) if t == u => match op.arith() {
                        true => Value::Float(floats::arith(*op, *a, *b, *t), *t),
                        false => Value::Bool(floats::compare(*op, *a, *b, *t)),
                    },
                    // Characters by their numbers, as core's `Ord` says.
                    (Value::Char(a), Value::Char(b)) => Value::Bool(match op {
                        BinOp::Lt => a < b,
                        BinOp::Le => a <= b,
                        BinOp::Gt => a > b,
                        BinOp::Ge => a >= b,
                        _ => unsound(&format!("`{op}` of `{l}` and `{r}`")),
                    }),
                    _ => self.arith(*op, l, r, *id, span)?,
                }
            }
            Rvalue::Cast(o, t, id) => {
                let v = self.operand(fr, o);
                if matches!(v, Value::Float(..)) || matches!(t, Type::Float(_)) {
                    return match self.float_cast(v, t) {
                        Ok(v) => Ok(v),
                        Err(message) => {
                            self.not_proved(*id);
                            Err(self.panics(span, message))
                        }
                    };
                }
                let n = match v {
                    Value::Char(c) => i128::from(u32::from(c)),
                    v => int(v),
                };
                match t {
                    // A character's scalar value; a number as a character,
                    // if it's one.
                    Type::Char => match u32::try_from(n).ok().and_then(char::from_u32) {
                        Some(c) => Value::Char(c),
                        None => {
                            self.not_proved(*id);
                            let message = format!("`{n}` isn't a character");
                            return Err(self.panics(span, message));
                        }
                    },
                    // The same number, if it fits.
                    Type::Int(t) => {
                        let (lo, hi) = self.range(*t);
                        if !(lo..=hi).contains(&n) {
                            self.not_proved(*id);
                            let message = format!("`as` overflowed: {n} isn't {}", t.a());
                            return Err(self.panics(span, message));
                        }
                        Value::Int(n, *t)
                    }
                    t => unsound(&format!("`as` to `{t}`")),
                }
            }
            // What `core::gpu::ptx()` gives is made by the build, by a C
            // compiler, which the interpreter doesn't run (docs/114-kernels.md).
            Rvalue::Aggregate(_, _, os)
                if os
                    .iter()
                    .any(|o| matches!(o, Operand::Const(Const::Ptx(_)))) =>
            {
                let message = "`core::gpu::ptx` is the GPU's code, which the interpreter can't \
                               make: build the program, with `t build`, to run it";
                return Err(self.panic(span, message.to_string()));
            }
            Rvalue::Aggregate(k, t, os) => {
                let values: Vec<Value> = (os.iter())
                    .map(|o| {
                        let v = self.operand(fr, o);
                        self.made_at(v, span)
                    })
                    .collect();
                match (k, t) {
                    // Its fields `0`, `1`, .., by its type (lemma T1 of
                    // docs/58-tuples.md).
                    (Agg::Struct, t @ Type::Tuple(_)) => {
                        let fields = (values.into_iter().enumerate())
                            .map(|(i, v)| (i.to_string(), v))
                            .collect();
                        Value::Struct(t.symbols(), fields)
                    }
                    (Agg::Struct, Type::Adt(name, _, args)) => {
                        let name = crate::mono::mangle(name, args);
                        let decl = self.structs[name.as_str()];
                        let fields = (decl.fields.iter())
                            .zip(values)
                            .map(|(f, v)| (f.name.name.clone(), v))
                            .collect();
                        let v = Value::Struct(name, fields);
                        self.check_fields(&v, "made");
                        v
                    }
                    (Agg::Variant(i), Type::Adt(name, _, args)) => {
                        let name = crate::mono::mangle(name, args);
                        let variant = self.enums[name.as_str()].variants[*i].name.name.clone();
                        let v = Value::Variant(name, variant, values);
                        self.check_variant(&v, "made");
                        v
                    }
                    (Agg::Box, _) => {
                        let [v] = <[Value; 1]>::try_from(values)
                            .unwrap_or_else(|_| unsound("a box of one value"));
                        self.effect("alloc");
                        Value::Box(self.memory.alloc(v, true))
                    }
                    (Agg::Array, _) => Value::Slots(values),
                    // `n` copies of `v`, which is `Copy`.
                    (Agg::Repeat, Type::Array(_, n)) => {
                        let [v] = <[Value; 1]>::try_from(values)
                            .unwrap_or_else(|_| unsound("a repeat of one value"));
                        let Type::Nat(n) = **n else {
                            unsound("an array of no length")
                        };
                        Value::Slots(vec![v; n as usize])
                    }
                    // What it captured, by the names its body knows them by.
                    // Its body is its type's, wherever it's made: in the
                    // function the closure is in, or in its `{fn}` glue.
                    (Agg::Closure(_), t) => {
                        let exe = self.exe;
                        let code = (exe.closure_body(t))
                            .unwrap_or_else(|| unsound(&format!("closure type `{t}` has no body")))
                            .to_string();
                        let body = (exe.body(&code))
                            .unwrap_or_else(|| unsound(&format!("closure `{code}` has no body")));
                        let env = (body.env.iter().map(|v| v.name.clone()))
                            .zip(values)
                            .collect();
                        Value::Closure(Closure { code, env })
                    }
                    (k, t) => unsound(&format!("{k:?} of type `{t}`")),
                }
            }
            Rvalue::Call(f, args) => {
                let mut args: Vec<Value> = (args.iter())
                    .map(|o| {
                        let v = self.operand(fr, o);
                        self.made_at(v, span)
                    })
                    .collect();
                let f = match f {
                    Operand::Const(Const::Receiver(_)) => {
                        if args.is_empty() {
                            unsound("a call of a receiver with none");
                        }
                        args.remove(0)
                    }
                    f => self.operand(fr, f),
                };
                self.call(f, args, span)?
            }
        })
    }

    /// Writes `v` to `place`, in frame `fr`: what was there is dropped. A
    /// local with no slot yet gets one.
    fn write(&mut self, fr: &mut Frame, place: &crate::mir::Place, v: Value) -> Result<(), Error> {
        if place.proj.is_empty() && fr.slots[place.local.0].is_none() {
            fr.slots[place.local.0] = Some(self.memory.alloc(v, false));
            return Ok(());
        }
        let p = self.ptr(fr, place);
        if p.path.is_empty()
            && let Some(r) = self.refined.get(&(p.slot, p.generation))
        {
            r.check(self, &v, &"a refined variable assigned");
        }
        let old = std::mem::replace(self.memory.get_mut(&p), v);
        self.left_behind(&old, "assigned over");
        if !p.path.is_empty() {
            let mut outer = p.clone();
            outer.path.pop();
            self.check_fields(self.memory.get(&outer), "assigned to");
        }
        Ok(())
    }

    /// Local `l` of frame `fr` goes out of scope: what's in its slot is
    /// dropped, and the slot freed.
    ///
    /// In a type's own `discard`, `self` is dropped part by part, as the
    /// borrow checker has it (lemma D3 of docs/20-destructors.md): its
    /// `discard` is what's running.
    fn dead(&mut self, fr: &mut Frame, l: usize) -> Result<(), Error> {
        let Some(p) = fr.slots[l].take() else {
            return Ok(());
        };
        let v = self.memory.free(&p, false);
        match l == 1 && fr.f.is_some_and(is_discard_fn) {
            true => self.parts_left_behind(v, "dropped by its own `discard`"),
            false => self.left_behind(&v, "out of scope"),
        }
        Ok(())
    }

    /// `left_behind` of each part of `v`, which was taken apart, or in its
    /// own `discard`, is being dropped part by part.
    fn parts_left_behind(&self, v: Value, what: &str) {
        let parts: Vec<Value> = match v {
            Value::Struct(_, fields) => fields.into_iter().map(|(_, v)| v).collect(),
            Value::Variant(_, _, fields) => fields,
            Value::Slots(values) => values,
            Value::Moved => Vec::new(),
            v => unsound(&format!("`{v}` taken apart")),
        };
        for v in &parts {
            self.left_behind(v, what);
        }
    }

    /// Stops the program, as drop elaboration is wrong, if `v`, just
    /// `what`, holds anything dropping it would have done something
    /// with: elaboration should have dropped it first (E1 of
    /// docs/32.1-drops.md).
    fn left_behind(&self, v: &Value, what: &str) {
        if self.needs_drop(v) {
            unsound(&format!(
                "`{v}` was {what} still holding what needed dropping: drop elaboration is wrong"
            ));
        }
    }

    /// Would dropping `v` do anything: free memory, call a `discard`, or
    /// throw away what isn't `Discard`?
    fn needs_drop(&self, v: &Value) -> bool {
        match v {
            Value::Box(_) | Value::RawBuf(_) | Value::Arena(_) => true,
            Value::Struct(ty, _) | Value::Variant(ty, ..)
                if !is_tuple(ty)
                    && !self.taken_apart(v)
                    && (!self.discard.contains(ty.as_str()) || self.user_discard(ty).is_some()) =>
            {
                true
            }
            Value::Struct(_, fields) => fields.iter().any(|(_, v)| self.needs_drop(v)),
            Value::Variant(_, _, fields) => fields.iter().any(|v| self.needs_drop(v)),
            Value::Closure(c) => c.env.iter().any(|(_, v)| self.needs_drop(v)),
            Value::Slots(values) => values.iter().any(|v| self.needs_drop(v)),
            _ => false,
        }
    }

    /// Checks that local `l` of frame `fr`, just given its value, has
    /// refinement `r`, and keeps it, for what's assigned to it.
    fn refine(&mut self, fr: &Frame, l: crate::mir::Local, r: &'p crate::mir::Refinement) {
        let env: Vec<(&str, &Value)> = (r.env.iter())
            .map(|(n, place)| (n.as_str(), self.memory.get(&self.ptr(fr, place))))
            .collect();
        let parts: Vec<(&'p str, &'p Expr)> = (r.parts.iter())
            .map(|(binder, pred)| (binder.as_str(), pred))
            .collect();
        let refined = self.refined_at(&parts, &env, false);
        let p = self.ptr(fr, &crate::mir::Place::local(l));
        let name = fr.body.locals[l.0].name.as_deref().unwrap_or("_");
        refined.check(self, self.memory.get(&p), &format_args!("`{name}`"));
        self.refined.insert((p.slot, p.generation), refined);
    }

    /// What each `old(..)` in the invariants of the loops of `fr`'s body
    /// is, now that it's called: of its parameters, as they are.
    fn entry_olds(&self, fr: &Frame<'p>) -> HashMap<NodeId, PredValue, FxBuild> {
        let found = self.olds_in(fr.body);
        if found.is_empty() {
            return HashMap::default();
        }
        let env: Vec<(String, Value)> = (1..=fr.body.params)
            .filter_map(|l| {
                let name = fr.body.locals[l].name.clone()?;
                let p = fr.slots[l].as_ref()?;
                Some((name, self.memory.get(p).clone()))
            })
            .collect();
        let at_entry = Refined {
            parts: Vec::new(),
            env,
            measured: Measured::default(),
        };
        (found.iter())
            .map(|&(old, x)| (old.id, at_entry.eval(self, x, "", &Value::Unit)))
            .collect()
    }

    /// Each `old(..)` in the invariants of the loops of `body`, or in what
    /// they end by, and what it's of, found the first time it's asked (`body_olds`).
    fn olds_in(&self, body: &'p crate::mir::Body) -> Olds<'p> {
        fn olds<'e>(e: &'e Expr, out: &mut Vec<(&'e Expr, &'e Expr)>) {
            match &e.kind {
                ExprKind::Call(f, args)
                    if args.len() == 1
                        && matches!(&f.kind, ExprKind::Var(n, t) if n == "old" && t.is_empty()) =>
                {
                    out.push((e, &args[0]))
                }
                _ => e.children().into_iter().for_each(|c| olds(c, out)),
            }
        }
        let key: *const crate::mir::Body = body;
        if let Some(found) = self.body_olds.borrow().get(&key) {
            return found.clone();
        }
        let mut found = Vec::new();
        for s in body.blocks.iter().flat_map(|b| &b.stmts) {
            if let crate::mir::StmtKind::Holds(r) | crate::mir::StmtKind::Down(r) = s.kind {
                for (_, pred) in &body.refinements[r].parts {
                    olds(pred, &mut found);
                }
            }
        }
        let found: Olds<'p> = found.into();
        self.body_olds.borrow_mut().insert(key, found.clone());
        found
    }

    /// Stops the program, as the checker is wrong, unless loop invariant
    /// `r` holds of the variables it names, now, at the loop's head.
    fn holds(&mut self, fr: &Frame<'p>, r: &'p crate::mir::Refinement) {
        let refined = self.at_head(fr, r);
        for part in &refined.parts {
            if let PredValue::Bool(false) = refined.eval(self, part.pred, part.binder, &Value::Unit)
            {
                unsound(&format!(
                    "a loop's invariant `{}` doesn't hold at its head",
                    crate::pretty::expr_text(part.pred)
                ));
            }
        }
    }

    /// Stops the program, as the checker is wrong, unless what the loop at
    /// whose head frame `fr` is ends by, refinement `r` of its body, is less
    /// than it was the last time round, if it's been round
    /// (docs/138-ends.md).
    fn down(&self, fr: &mut Frame<'p>, r: usize) {
        let refined = self.at_head(fr, &fr.body.refinements[r]);
        let now: Vec<i128> = (refined.parts.iter())
            .map(|p| refined.eval(self, p.pred, p.binder, &Value::Unit).int())
            .collect();
        if let Some(was) = fr.downs.get(&r)
            && !less(&now, was)
        {
            unsound(&format!(
                "what a loop ends by, `{}`, was {was:?} at its head, and then {now:?}",
                texts(refined.parts.iter().map(|p| p.pred))
            ));
        }
        fr.downs.insert(r, now);
    }

    /// As `what`, of which nothing says that it ends, is called: stops the
    /// program, as the checker is wrong, if a function that says it does is
    /// being run. What it runs, by whatever way, a drop's or a comparison's
    /// glue too, says so as well (lemma E3 of docs/138-ends.md).
    fn may_end(&self, what: &str) {
        if let Some(f) = self.ending.last() {
            unsound(&format!(
                "`{}` says it ends, but calls `{what}`, of which nothing says so",
                f.name.name
            ));
        }
    }

    /// As function `decl`, which says it ends, by `ends`, is called with
    /// `env`: stops the program, as the checker is wrong, unless what it
    /// ends by is less than in the call of it that this one is in, if it's
    /// in one; and one that ends by nothing is in none. One it's in only by
    /// glue is a value's part's, as the `discard` of a list in a list's
    /// is, which says nothing (lemma E5 of docs/138-ends.md).
    fn goes_down(&mut self, decl: &'p FnDecl, ends: &'p crate::ast::Ends, env: &[(&str, &Value)]) {
        let parts: Vec<(&str, &Expr)> = ends.by.iter().map(|e| ("", e)).collect();
        let now: Vec<i128> = match parts.is_empty() {
            true => Vec::new(),
            false => {
                let refined = self.refined_at(&parts, env, false);
                (refined.parts.iter())
                    .map(|p| refined.eval(self, p.pred, p.binder, &Value::Unit).int())
                    .collect()
            }
        };
        let glue = self.glue_calls;
        let calls = self.going.entry(std::ptr::from_ref(decl)).or_default();
        if let Some((at, was)) = calls.last()
            && *at == glue
            && !less(&now, was)
        {
            unsound(&format!(
                "`{}` says it ends, but calls itself, and what it ends by was {was:?}, and then \
                 {now:?}",
                decl.name.name
            ));
        }
        calls.push((glue, now));
    }

    /// Refinement `r` of the body frame `fr` is of, a loop's invariant or
    /// what it ends by, of the variables it names, now, at the loop's head.
    fn at_head(&self, fr: &Frame<'p>, r: &'p crate::mir::Refinement) -> Refined<'p> {
        let env: Vec<(&str, &Value)> = (r.env.iter())
            .map(|(n, place)| (n.as_str(), self.memory.get(&self.ptr(fr, place))))
            .collect();
        let parts: Vec<(&'p str, &'p Expr)> = (r.parts.iter())
            .map(|(binder, pred)| (binder.as_str(), pred))
            .collect();
        let mut refined = self.refined_at(&parts, &env, false);
        (refined.measured).extend(fr.olds.iter().map(|(id, v)| (*id, v.clone())));
        refined
    }

    /// What guess `g` of `fr`'s body is of, now: of a count
    /// (docs/123-counts-inferred.md), its variable's value, plus what its
    /// loop's iterator has left at most, if it's of a count up, or minus
    /// that, of one down; of a value (docs/130-one-way.md), the value, or
    /// its measure. Nothing, where there's no value there yet: a variable
    /// declared before the loop and first given a value in it, which
    /// nothing reads until then, or one moved out of and not yet given
    /// another, which nothing reads either.
    fn guess_sum(&self, fr: &Frame, g: &crate::mir::Guess) -> Option<i128> {
        use crate::mir::GuessOf;
        let at = self.peek(fr, &g.var)?;
        let value = self.memory.get(&at);
        match &g.of {
            GuessOf::Count { iter, most } => {
                let Value::Int(v, _) = value else {
                    return None;
                };
                let it = self.ptr(fr, &crate::mir::Place::local(*iter));
                let most = self.measure(most, self.memory.get(&it)).int();
                Some(if g.up { v + most } else { v - most })
            }
            GuessOf::Value => match value {
                Value::Int(v, _) => Some(*v),
                _ => None,
            },
            GuessOf::Measure(m) => match value {
                Value::Moved => None,
                v => Some(self.measure(m, v).int()),
            },
        }
    }

    /// Where `place` is in `fr`, if there's a value there: as `ptr`, but
    /// reading nothing that's moved, or not yet given a value, and checking
    /// no refinement on the way, as a guess's check only looks.
    fn peek(&self, fr: &Frame, place: &crate::mir::Place) -> Option<Ptr> {
        use crate::mir::Proj;
        let mut p = fr.slots[place.local.0].clone()?;
        for proj in &place.proj {
            if let Some(range) = p.range
                && let Some(q) = slice_part(&p, range, *proj)
            {
                p = q;
                continue;
            }
            p = match (proj, self.memory.get(&p)) {
                (Proj::Deref, Value::Ref(q) | Value::Box(q)) => q.clone(),
                (Proj::Field(i), Value::Struct(..) | Value::Closure(_) | Value::Slots(_)) => {
                    p.field(*i)
                }
                _ => return None,
            };
        }
        Some(p)
    }

    /// The loop guess `g` of `fr`'s body is of starts: what it's of is
    /// kept, as it is now, for `guessed`.
    fn starts(&self, fr: &mut Frame, g: usize) {
        match self.guess_sum(fr, &fr.body.guesses[g]) {
            Some(sum) => fr.starts.insert(g, sum),
            None => fr.starts.remove(&g),
        };
    }

    /// Stops the program, as the checker is wrong, unless guess `g` of
    /// `fr`'s body holds now, at its loop's head: an invariant the checker
    /// guessed, assumed there and kept, so one it proved wherever the loop
    /// goes round again. A count has moved by no more than what its
    /// iterator had left at most has gone down, since the loop started; a
    /// value has gone only the way guessed.
    fn guessed(&self, fr: &Frame, g: usize) {
        use crate::mir::GuessOf;
        let guess = &fr.body.guesses[g];
        let (Some(&start), Some(now)) = (fr.starts.get(&g), self.guess_sum(fr, guess)) else {
            return;
        };
        if guess.holds(now, start) {
            return;
        }
        let name = &guess.name;
        unsound(&match &guess.of {
            GuessOf::Count { .. } => {
                let (way, op) = match guess.up {
                    true => ("up", "plus"),
                    false => ("down", "minus"),
                };
                format!(
                    "the invariant guessed of a `for`, that `{name}` goes {way} by at most one with \
                     each value its iterator gives, doesn't hold at the loop's head: `{name}` {op} \
                     what the iterator has left at most was {start} as the loop started, and is \
                     {now}"
                )
            }
            GuessOf::Value | GuessOf::Measure(_) => {
                let way = if guess.up { "up" } else { "down" };
                format!(
                    "the invariant guessed of a loop, that `{name}` only goes {way}, doesn't hold \
                     at the loop's head: it was {start} as the loop started, and is {now}"
                )
            }
        });
    }

    /// Does the value at `v` match `pat`?
    /// Does the value at `v` match `pat`, in frame `fr`?
    fn matches(&self, fr: &Frame, pat: &crate::mir::Pat, v: &Ptr) -> bool {
        use crate::mir::Pat;
        let in_range = |lo: &Option<i128>, hi: &Option<i128>, m: i128| {
            lo.is_none_or(|lo| lo <= m) && hi.is_none_or(|hi| m <= hi)
        };
        match (pat, self.memory.get(v)) {
            (Pat::Any, _) => true,
            (Pat::Deref(pat), Value::Ref(q)) => self.matches(fr, pat, q),
            (Pat::Range(lo, hi), Value::Int(m, _)) => in_range(lo, hi, *m),
            (Pat::Range(lo, hi), Value::Char(c)) => in_range(lo, hi, i128::from(u32::from(*c))),
            (Pat::Bool(b), Value::Bool(c)) => b == c,
            (Pat::Str(s), v @ Value::Ref(..)) => self.bytes(v) == s.as_bytes(),
            // A const's value, by the language's own `==`.
            (Pat::Eq(l), v) => {
                let c = self.ptr(fr, &crate::mir::Place::local(*l));
                match (v, self.memory.get(&c)) {
                    (Value::Int(m, _), Value::Int(n, _)) => m == n,
                    (Value::Char(a), Value::Char(b)) => a == b,
                    (Value::Bool(a), Value::Bool(b)) => a == b,
                    (v @ Value::Ref(..), c @ Value::Ref(..)) => self.bytes(v) == self.bytes(c),
                    (v, c) => unsound(&format!("comparing `{v}` with a const's `{c}`")),
                }
            }
            (Pat::Variant(i, pats), Value::Variant(ty, name, _)) => {
                self.enums[ty.as_str()].variants[*i].name.name == *name
                    && (pats.iter().enumerate()).all(|(j, p)| self.matches(fr, p, &v.field(j)))
            }
            (Pat::Struct(fields), Value::Struct(..)) => fields
                .iter()
                .all(|(j, p)| self.matches(fr, p, &v.field(*j))),
            (Pat::Array(pats), Value::Slots(values)) => {
                if pats.len() != values.len() {
                    unsound("an array pattern of another length");
                }
                (pats.iter().enumerate()).all(|(j, p)| self.matches(fr, p, &v.field(j)))
            }
            (Pat::Slice(front, back), Value::Slots(_)) => {
                let Some((lo, len)) = v.range else {
                    unsound("a slice's pattern of what isn't a slice")
                };
                let last = back.as_ref().map_or(&[][..], |back| &back[..]);
                let named = front.len() + last.len();
                let long = match back {
                    None => len == named,
                    Some(_) => len >= named,
                };
                let at = |i: usize| Ptr {
                    range: None,
                    ..v.field(lo + i)
                };
                long && (front.iter().enumerate()).all(|(i, p)| self.matches(fr, p, &at(i)))
                    && (last.iter().enumerate())
                        .all(|(i, p)| self.matches(fr, p, &at(len - last.len() + i)))
            }
            (Pat::Or(alts), _) => alts.iter().any(|alt| self.matches(fr, alt, v)),
            (_, Value::Moved) => unsound("matching a value that was moved"),
            (pat, v) => unsound(&format!("pattern {pat:?} can't apply to `{v}`")),
        }
    }
    /// Runs intrinsic `which`, whose copy is `copy`, on `args`, called at
    /// `span`.
    fn intrinsic(
        &mut self,
        which: Intrinsic,
        copy: &str,
        args: Vec<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        match which {
            // A device's memory is the machine's: there's none here
            // (docs/40-extern.md, I). Without an address, there's nothing to
            // read or write.
            Intrinsic::Volatile(VolatileOp::At) => {
                let message = "`Volatile::at` names an address of the machine's, which the \
                               interpreter hasn't got: build the program, with `t build`, to \
                               run it";
                Err(self.panic(span, message))
            }
            Intrinsic::Volatile(VolatileOp::Read | VolatileOp::Write) => {
                unsound("a volatile value the interpreter never made")
            }
            Intrinsic::Ptr(op) => self.address_op(op, copy, args, span),
            Intrinsic::GpuPtx => unsound("`core::gpu::ptx` called, not lowered to its PTX"),
            Intrinsic::SizeOf => {
                let t = (self.exe.intrinsic_targs(copy).first())
                    .unwrap_or_else(|| unsound("`size_of` of no type"));
                Ok(self.usize_of(self.plain_size(t)))
            }
            Intrinsic::CStrFromPtr => {
                let block = self.unsafe_op();
                let [Value::Addr(at)] =
                    <[Value; 1]>::try_from(args).unwrap_or_else(|_| unsound("checked arity"))
                else {
                    unsound("`from_ptr` of what isn't an address")
                };
                let what = "`CStr::from_ptr`".to_string();
                let u8 = TypeExpr {
                    kind: TypeExprKind::Named("u8".into(), Vec::new()),
                    span,
                    id: crate::ast::NodeId(0),
                };
                let (p, lo, len) = self.run_at(span, block, &what, at, &u8)?;
                let zero = (lo..lo + len)
                    .find(|i| matches!(self.memory.get(&p.field(*i)), Value::Int(0, IntTy::U8)));
                let Some(end) = zero else {
                    let why = format!("{what}, but there's no 0 in the {len} bytes it points to");
                    return Err(self.broken(span, block, why));
                };
                let bytes = Value::Ref(p.slice(lo, end + 1 - lo));
                let name = crate::check::CSTR.to_string();
                Ok(Value::Struct(name, vec![("bytes".to_string(), bytes)]))
            }
            // The interpreter says `mul_add` isn't the machine's own, so
            // core's math works out its exact products as Dekker's, which
            // the C backend then does only where the machine has no fused
            // multiply-add: both ways are run by the tests (docs/106-math-speed.md).
            Intrinsic::Float(FloatOp::Fused) => Ok(Value::Bool(false)),
            Intrinsic::Float(FloatOp::MulAdd) => {
                let [x, a, b] =
                    <[Value; 3]>::try_from(args).unwrap_or_else(|_| unsound("checked arity"));
                let (Value::Float(x, t), Value::Float(a, _), Value::Float(b, _)) = (x, a, b) else {
                    unsound("`mul_add` of what isn't a float")
                };
                Ok(Value::Float(floats::mul_add(x, a, b, t), t))
            }
            Intrinsic::Float(op) => {
                let [x] = <[Value; 1]>::try_from(args).unwrap_or_else(|_| unsound("checked arity"));
                let ret = &self.fns[copy].ret;
                Ok(match (op, x) {
                    (FloatOp::ToBits(wide), Value::Float(b, t)) => {
                        let u = if wide { IntTy::U64 } else { IntTy::U32 };
                        if (t == FloatTy::F64) != wide {
                            unsound("`to_bits` of the other float type");
                        }
                        Value::Int(i128::from(b), u)
                    }
                    (FloatOp::FromBits(wide), Value::Int(b, _)) => {
                        let t = if wide { FloatTy::F64 } else { FloatTy::F32 };
                        let b = u64::try_from(b).unwrap_or_else(|_| unsound("bits"));
                        Value::Float(b, t)
                    }
                    (FloatOp::Sqrt, Value::Float(b, t)) => Value::Float(floats::sqrt(b, t), t),
                    (FloatOp::Nearest, Value::Int(n, _)) => {
                        let t = float_ty(ret);
                        Value::Float(floats::nearest(n, t), t)
                    }
                    (FloatOp::NearestF64, Value::Float(b, FloatTy::F64)) => {
                        let t = float_ty(ret);
                        Value::Float(floats::nearest_f64(b, t), t)
                    }
                    (op, x) => unsound(&format!("`{op:?}` of `{x}`")),
                })
            }
            Intrinsic::WrappingMul => {
                let [a, b] =
                    <[Value; 2]>::try_from(args).unwrap_or_else(|_| unsound("checked arity"));
                let (Value::Int(a, t), Value::Int(b, u)) = (a, b) else {
                    unsound("`wrapping_mul` of what isn't an integer")
                };
                if t != u {
                    unsound("`wrapping_mul` of two integer types");
                }
                Ok(self.int_of(self.wrap(a.wrapping_mul(b), t), t))
            }
            Intrinsic::Wrap => {
                let [Value::Int(x, _)] =
                    <[Value; 1]>::try_from(args).unwrap_or_else(|_| unsound("checked arity"))
                else {
                    unsound("`wrap` of what isn't an integer")
                };
                let u = int_ty(&self.fns[copy].ret);
                Ok(self.int_of(self.wrap(x, u), u))
            }
            Intrinsic::Least | Intrinsic::Greatest => {
                let t = int_ty(&self.fns[copy].ret);
                let (lo, hi) = self.range(t);
                Ok(Value::Int(
                    if which == Intrinsic::Least { lo } else { hi },
                    t,
                ))
            }
            Intrinsic::Message(op) => self.message(op, args, span),
            Intrinsic::Stdin(op) => Ok(self.stdin(op, args)),
            Intrinsic::Output(out, op) => Ok(self.output(out, op, args)),
            Intrinsic::Args(op) => Ok(self.args(op, args)),
            Intrinsic::Env(op) => Ok(self.env(op, copy, args)),
            Intrinsic::Fs(op) => Ok(self.fs(op, copy, args)),
            Intrinsic::ReadFile(op) => Ok(self.read_file(op, args)),
            Intrinsic::ReadDir(op) => Ok(self.read_dir(op, args)),
            Intrinsic::Clock(op) => Ok(self.clock(op, args)),
            Intrinsic::EntropyFill => Ok(self.entropy(args)),
            Intrinsic::UnsafeAsMut | Intrinsic::UnsafeAsRef => Ok(self.unsafe_cell(args)),
            Intrinsic::Atomic(op) => {
                // What another thread does with it can be seen here, and what
                // this one does there.
                self.turn()?;
                Ok(self.atomic(op, args))
            }
            Intrinsic::Spin => {
                self.turn()?;
                Ok(Value::Unit)
            }
            Intrinsic::Sleep => self.sleep(args),
            Intrinsic::Wake { all } => {
                self.turn()?;
                self.wake(all, args);
                Ok(Value::Unit)
            }
            Intrinsic::ThreadStart => self.start(args, span),
            Intrinsic::ThreadJoin => self.join(args),
            // The machine's, as a compiled program's is: 0 if it can't say,
            // which `Threads::available` makes 1.
            Intrinsic::ThreadsAvailable => {
                let n = std::thread::available_parallelism().map_or(0, |n| n.get());
                Ok(self.usize_of(n))
            }
            Intrinsic::Slots(op) => Ok(self.arena(op, args)),
            Intrinsic::RawBuf(op) => self.raw_buf(op, args, span),
            // A string is its bytes.
            Intrinsic::StrAsBytes => {
                let [s] = <[Value; 1]>::try_from(args).unwrap_or_else(|_| unsound("arity"));
                Ok(s)
            }
            Intrinsic::StrLen => Ok(self.slice(SliceOp::Len, copy, args)),
            Intrinsic::Slice(op) => Ok(self.slice(op, copy, args)),
            Intrinsic::Array(op) => Ok(self.array(op, args)),
            // No slots: of any type, as there's nothing there.
            Intrinsic::EmptySlice { .. } => Ok(Value::Ref(self.nowhere.slice(0, 0))),
            Intrinsic::OutOfMemory => Err(self.out_of_memory(span, "out of memory")),
            // `f(0)`, `f(1)`, .., each made in place, as many as the copy's
            // array type says, calling `f` where it is. On a panic, what's
            // made is forgotten: the program is aborting.
            Intrinsic::ArrayFromFn => {
                let [f] = <[Value; 1]>::try_from(args).unwrap_or_else(|_| unsound("arity"));
                let n = match &self.fns[copy].ret.kind {
                    TypeExprKind::Array(_, n) => match n.kind {
                        TypeExprKind::Nat(n) => n as usize,
                        _ => unsound("`from_fn` of an array of no length"),
                    },
                    _ => unsound("`from_fn` makes an array"),
                };
                let mut values = Vec::new();
                for i in 0..n {
                    values.push(self.call(f.clone(), vec![self.usize_of(i)], span)?);
                }
                Ok(Value::Slots(values))
            }
            // Aborts, saying why.
            Intrinsic::Panic => {
                let [why] = <[Value; 1]>::try_from(args).unwrap_or_else(|_| unsound("panic arity"));
                let why = self.text(&why);
                Err(self.panics(span, format!("panicked: {why}")))
            }
            // The same bytes: a `str`'s are UTF-8, which is what it adds.
            Intrinsic::FromUtf8Unchecked => {
                let [b] = <[Value; 1]>::try_from(args).unwrap_or_else(|_| unsound("arity"));
                let block = self.unsafe_op();
                if std::str::from_utf8(&self.bytes(&b)).is_err() {
                    let why = "`str::from_utf8_unchecked` of bytes that aren't UTF-8".to_string();
                    return Err(self.broken(span, block, why));
                }
                Ok(b)
            }
            // Exchanges two values, making and throwing away none.
            Intrinsic::Swap => {
                let [a, b] = <[Value; 2]>::try_from(args).unwrap_or_else(|_| unsound("swap arity"));
                let (Value::Ref(p), Value::Ref(q)) = (&a, &b) else {
                    unsound(&format!("`swap` of `{a}` and `{b}`"))
                };
                let x = std::mem::replace(self.memory.get_mut(p), Value::Moved);
                let y = std::mem::replace(self.memory.get_mut(q), x);
                if let Value::Moved = y {
                    unsound("`swap` of a value that was moved, or of a place with itself");
                }
                *self.memory.get_mut(p) = y;
                Ok(Value::Unit)
            }
        }
    }

    /// The intrinsic method `op` of `core::panic::Message`, the message
    /// `panic_with` writes, with arguments `args`. There's only ever one
    /// being written: `fmt` into it can't panic, so can't start another.
    fn message(&mut self, op: MessageOp, args: Vec<Value>, span: Span) -> Result<Value, Error> {
        match (op, args.as_slice()) {
            (MessageOp::New, []) => {
                self.message.clear();
                Ok(Value::Struct("core::panic::Message".into(), Vec::new()))
            }
            (MessageOp::PushStr, [_, s]) => {
                let s = self.text(s);
                self.message.push_str(&s);
                Ok(Value::Unit)
            }
            (MessageOp::PushChar, [_, Value::Char(c)]) => {
                self.message.push(*c);
                Ok(Value::Unit)
            }
            (MessageOp::Abort, [_]) => {
                let why = std::mem::take(&mut self.message);
                Err(self.panics(span, format!("panicked: {why}")))
            }
            _ => unsound(&format!(
                "`Message::{}` of the wrong arguments",
                Intrinsic::Message(op).name()
            )),
        }
    }

    /// An intrinsic method of `std::io::Stdin`, with arguments `args`.
    fn stdin(&mut self, op: StdinOp, args: Vec<Value>) -> Value {
        match (op, args.as_slice()) {
            (StdinOp::Read, [_, buf]) => {
                let Value::Ref(
                    p @ Ptr {
                        range: Some((lo, len)),
                        ..
                    },
                ) = buf
                else {
                    unsound("`os_read` into something that isn't a slice")
                };
                let mut bytes = vec![0; *len];
                let r = loop {
                    match self.term.read(&mut bytes) {
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                        r => break r,
                    }
                };
                let n = match r {
                    Ok(n) => n.min(*len),
                    Err(e) => return Value::Int(i128::from(io_failure(&e)), IntTy::U64),
                };
                let (p, lo) = (p.clone(), *lo);
                let Value::Slots(slots) = self.memory.get_mut(&p) else {
                    unsound("a slice that isn't of slots")
                };
                for (i, &b) in bytes[..n].iter().enumerate() {
                    slots[lo + i] = Value::Int(i128::from(b), IntTy::U8);
                }
                Value::Int(n as i128, IntTy::U64)
            }
            (StdinOp::IsTerminal, [_]) => Value::Bool(self.term.is_terminal(None)),
            (StdinOp::RawEnter, [_]) => {
                // Only one `Raw` lives at a time, as it holds the one
                // `Stdin` by `&mut` (lemma T3 of docs/49-time-entropy-terminal.md).
                if self.term.raw_on() {
                    unsound("raw mode entered twice");
                }
                status(self.term.raw_enter())
            }
            (StdinOp::RawLeave, [_]) => {
                self.term.raw_leave();
                Value::Unit
            }
            (StdinOp::Wait, [_, Value::Int(deadline, _)]) => {
                match self.term.wait(*deadline as u64) {
                    Ok(ready) => Value::Int(i128::from(ready), IntTy::U64),
                    Err(e) => Value::Int(i128::from(io_failure(&e)), IntTy::U64),
                }
            }
            _ => unsound(&format!("`Stdin`'s `{op:?}` of the wrong arguments")),
        }
    }

    /// An intrinsic method of `std::io::Stdout` or `Stderr`, `out`, with
    /// arguments `args`.
    fn output(&mut self, out: Output, op: OutputOp, args: Vec<Value>) -> Value {
        let err = out == Output::Stderr;
        let done = match (op, args.as_slice()) {
            (OutputOp::Write, [_, buf]) => {
                let bytes = self.bytes(buf);
                self.term.write(err, &bytes)
            }
            (OutputOp::Flush, [_]) => self.term.flush(err),
            (OutputOp::IsTerminal, [_]) => return Value::Bool(self.term.is_terminal(Some(err))),
            (OutputOp::Size, [_]) => {
                let r = match self.term.size(err) {
                    Ok((cols, rows)) => u64::from(cols) << 16 | u64::from(rows),
                    Err(e) => io_failure(&e),
                };
                return Value::Int(i128::from(r), IntTy::U64);
            }
            _ => unsound(&format!("`{out:?}`'s `{op:?}` of the wrong arguments")),
        };
        let r = match done {
            Ok(()) => 0,
            Err(e) => io_failure(&e),
        };
        Value::Int(i128::from(r), IntTy::U64)
    }

    /// An intrinsic method of `std::time::Clock`, with arguments `args`.
    fn clock(&mut self, op: ClockOp, args: Vec<Value>) -> Value {
        match (op, args.as_slice()) {
            (ClockOp::Now, [_]) => Value::Int(i128::from(self.term.now()), IntTy::U64),
            (ClockOp::SleepUntil, [_, Value::Int(deadline, _)]) => {
                self.term.sleep_until(*deadline as u64);
                Value::Unit
            }
            (ClockOp::UnixTime, [_]) => Value::Int(
                i128::from(self.term.unix_time().unwrap_or(u64::MAX)),
                IntTy::U64,
            ),
            _ => unsound(&format!("`Clock`'s `{op:?}` of the wrong arguments")),
        }
    }

    /// `std::entropy::Entropy::os_fill`, with arguments `args`.
    fn entropy(&mut self, args: Vec<Value>) -> Value {
        let [_, buf] = args.as_slice() else {
            unsound("`os_fill` of the wrong arguments")
        };
        let Value::Ref(
            p @ Ptr {
                range: Some((lo, len)),
                ..
            },
        ) = buf
        else {
            unsound("`os_fill` into something that isn't a slice")
        };
        let (p, lo, len) = (p.clone(), *lo, *len);
        let mut bytes = vec![0; len];
        if let Err(e) = self.term.fill_entropy(&mut bytes) {
            return Value::Int(i128::from(io_failure(&e)), IntTy::U64);
        }
        let Value::Slots(slots) = self.memory.get_mut(&p) else {
            unsound("a slice that isn't of slots")
        };
        for (i, &b) in bytes.iter().enumerate() {
            slots[lo + i] = Value::Int(i128::from(b), IntTy::U8);
        }
        Value::Int(0, IntTy::U64)
    }

    /// An intrinsic method of `std::fs::Fs`, whose copy is `copy`, with
    /// arguments `args`. A `ReadFile` is a struct of one field the program
    /// can't name, its number in the terminal's open files.
    fn fs(&mut self, op: FsOp, copy: &str, args: Vec<Value>) -> Value {
        match (op, args.as_slice()) {
            (FsOp::Open, [_, path]) => {
                let path = self.text(path);
                let TypeExprKind::Named(result, _) = &self.fns[copy].ret.kind else {
                    unsound("`Fs::os_open` gives a `Result`")
                };
                let result = result.clone();
                match self.term.open(&path) {
                    Ok(n) => {
                        let file = Value::Struct(
                            "std::fs::ReadFile".into(),
                            vec![("file".into(), self.usize_of(n))],
                        );
                        Value::Variant(result, "Ok".into(), vec![file])
                    }
                    Err(e) => Value::Variant(
                        result,
                        "Err".into(),
                        vec![Value::Int(i128::from(io_failure(&e)), IntTy::U64)],
                    ),
                }
            }
            (FsOp::Write, [_, path, bytes, Value::Bool(append)]) => {
                let (path, bytes) = (self.text(path), self.bytes(bytes));
                status(self.term.write_file(&path, &bytes, *append))
            }
            (FsOp::Remove, [_, path]) => {
                let path = self.text(path);
                status(self.term.remove(&path))
            }
            (FsOp::ReadDir, [_, path]) => {
                let path = self.text(path);
                let TypeExprKind::Named(result, _) = &self.fns[copy].ret.kind else {
                    unsound("`Fs::os_read_dir` gives a `Result`")
                };
                let result = result.clone();
                match self.term.read_dir(&path) {
                    Ok(listing) => {
                        self.dirs.push(Some((listing, 0)));
                        let dir = Value::Struct(
                            "std::fs::ReadDir".into(),
                            vec![("dir".into(), self.usize_of(self.dirs.len() - 1))],
                        );
                        Value::Variant(result, "Ok".into(), vec![dir])
                    }
                    Err(e) => Value::Variant(
                        result,
                        "Err".into(),
                        vec![Value::Int(i128::from(io_failure(&e)), IntTy::U64)],
                    ),
                }
            }
            (FsOp::Metadata, [_, path, Value::Bool(follow), Value::Ref(len)]) => {
                let (path, follow, len) = (self.text(path), *follow, len.clone());
                let r = match self.term.metadata(&path, follow) {
                    Ok((kind, n)) => {
                        *self.memory.get_mut(&len) = Value::Int(i128::from(n), IntTy::U64);
                        u64::from(kind)
                    }
                    Err(e) => io_failure(&e),
                };
                Value::Int(i128::from(r), IntTy::U64)
            }
            _ => unsound(&format!("`Fs`'s `{op:?}` of the wrong arguments")),
        }
    }

    /// An intrinsic method of `std::fs::ReadDir`, with arguments `args`. A
    /// `ReadDir` is a struct of one field the program can't name, its
    /// number in `dirs`.
    fn read_dir(&mut self, op: ReadDirOp, args: Vec<Value>) -> Value {
        let number = |interp: &Self, v: &Value| -> usize {
            let v = match v {
                Value::Ref(p) => interp.memory.get(p),
                v => v,
            };
            match v {
                Value::Struct(_, fields) => match fields.as_slice() {
                    [(_, Value::Int(n, _))] => *n as usize,
                    _ => unsound("a `ReadDir` without its number"),
                },
                v => unsound(&format!("`{v}` as a `ReadDir`")),
            }
        };
        match (op, args.as_slice()) {
            (ReadDirOp::Next, [dir]) => {
                let dir = number(self, dir);
                let Some(Some((listing, at))) = self.dirs.get_mut(dir) else {
                    unsound("a `ReadDir` gone on with after it was dropped")
                };
                let r = match listing.get(*at) {
                    None => 0,
                    Some((name, kind)) => {
                        *at += 1;
                        match kind {
                            Ok(kind) => u64::from(*kind) << 32 | name.len() as u64,
                            Err(e) => io_failure(e),
                        }
                    }
                };
                Value::Int(i128::from(r), IntTy::U64)
            }
            (ReadDirOp::Name, [dir, buf]) => {
                let dir = number(self, dir);
                let Some(Some((listing, at))) = self.dirs.get(dir) else {
                    unsound("a `ReadDir`'s name read after it was dropped")
                };
                let name = match at.checked_sub(1) {
                    Some(i) => listing[i].0.clone(),
                    None => Vec::new(),
                };
                let Value::Ref(
                    p @ Ptr {
                        range: Some((lo, len)),
                        ..
                    },
                ) = buf
                else {
                    unsound("`os_name` into something that isn't a slice")
                };
                let (p, lo, len) = (p.clone(), *lo, *len);
                let Value::Slots(slots) = self.memory.get_mut(&p) else {
                    unsound("a slice that isn't of slots")
                };
                for (i, &b) in name.iter().take(len).enumerate() {
                    slots[lo + i] = Value::Int(i128::from(b), IntTy::U8);
                }
                Value::Unit
            }
            (ReadDirOp::Close, [dir]) => {
                let dir = number(self, dir);
                match self.dirs.get_mut(dir) {
                    Some(d @ Some(_)) => *d = None,
                    _ => unsound("a `ReadDir` dropped twice, or never read"),
                }
                Value::Unit
            }
            _ => unsound(&format!("`ReadDir`'s `{op:?}` of the wrong arguments")),
        }
    }

    /// An intrinsic method of `std::fs::ReadFile`, with arguments `args`.
    fn read_file(&mut self, op: ReadFileOp, args: Vec<Value>) -> Value {
        // The number of the file `v` is, or a reference to one.
        let number = |interp: &Self, v: &Value| -> usize {
            let v = match v {
                Value::Ref(p) => interp.memory.get(p),
                v => v,
            };
            match v {
                Value::Struct(_, fields) => match fields.as_slice() {
                    [(_, Value::Int(n, _))] => *n as usize,
                    _ => unsound("a `ReadFile` without its number"),
                },
                v => unsound(&format!("`{v}` as a `ReadFile`")),
            }
        };
        match (op, args.as_slice()) {
            (ReadFileOp::Read, [file, buf]) => {
                let file = number(self, file);
                let Value::Ref(
                    p @ Ptr {
                        range: Some((lo, len)),
                        ..
                    },
                ) = buf
                else {
                    unsound("`os_read` into something that isn't a slice")
                };
                let (p, lo, len) = (p.clone(), *lo, *len);
                let mut bytes = vec![0; len];
                let n = match self.term.read_file(file, &mut bytes) {
                    Ok(n) => n.min(len),
                    Err(e) => return Value::Int(i128::from(io_failure(&e)), IntTy::U64),
                };
                let Value::Slots(slots) = self.memory.get_mut(&p) else {
                    unsound("a slice that isn't of slots")
                };
                for (i, &b) in bytes[..n].iter().enumerate() {
                    slots[lo + i] = Value::Int(i128::from(b), IntTy::U8);
                }
                Value::Int(n as i128, IntTy::U64)
            }
            (ReadFileOp::Close, [file]) => {
                let file = number(self, file);
                self.term.close(file);
                Value::Unit
            }
            _ => unsound(&format!("`ReadFile`'s `{op:?}` of the wrong arguments")),
        }
    }

    /// A method of `std::env::Args`, with arguments `args`.
    fn args(&mut self, op: ArgsOp, args: Vec<Value>) -> Value {
        let all = self.term.args();
        match (op, args.as_slice()) {
            (ArgsOp::Program, [_]) => {
                let s = all[0].clone();
                Value::Ref(self.literal(s.as_bytes()))
            }
            (ArgsOp::Len, [_]) => self.usize_of(all.len() - 1),
            (ArgsOp::Index, [_, i]) => {
                let i = usize::try_from(int(i.clone())).unwrap_or_else(|_| unsound("an index"));
                let s = (all.get(i + 1).cloned())
                    .unwrap_or_else(|| unsound("an argument past the last"));
                Value::Ref(self.literal(s.as_bytes()))
            }
            _ => unsound(&format!("`Args`'s `{op:?}` of the wrong arguments")),
        }
    }

    /// A method of `std::env::Env`, whose copy is `copy`, with arguments
    /// `args`.
    fn env(&mut self, op: EnvOp, copy: &str, args: Vec<Value>) -> Value {
        match (op, args.as_slice()) {
            (EnvOp::Len, [_]) => self.usize_of(self.term.env().len()),
            (EnvOp::Index, [_, i]) => {
                let i = usize::try_from(int(i.clone())).unwrap_or_else(|_| unsound("an index"));
                let (name, value) = (self.term.env().get(i).cloned())
                    .unwrap_or_else(|| unsound("a variable past the last"));
                let pair = &self.fns[copy].ret;
                let TypeExprKind::Tuple(_) = &pair.kind else {
                    unsound("`Env::index` gives a pair")
                };
                let pair = pair.to_string();
                let name = Value::Ref(self.literal(name.as_bytes()));
                let value = Value::Ref(self.literal(value.as_bytes()));
                Value::Struct(pair, vec![("0".into(), name), ("1".into(), value)])
            }
            _ => unsound(&format!("`Env`'s `{op:?}` of the wrong arguments")),
        }
    }

    /// Where static `symbol` is, used, as it is, by a function that says
    /// `with global`, as must all those running.
    fn static_place(&mut self, symbol: &str) -> Ptr {
        // A const's value, promoted to the one copy there is of it
        // (`mono::promote`), is no global: it never changes.
        if self.fns.get(symbol).is_none_or(|f| f.is_static()) {
            self.effect("global");
        }
        if let Some(p) = self.statics.get(symbol) {
            return p.clone();
        }
        let value = self
            .call(
                Value::Fn(symbol.to_string(), None),
                Vec::new(),
                Span::new(0, 0),
            )
            .unwrap_or_else(|_| unsound(&format!("static `{symbol}`'s value failed")));
        let p = self.memory.alloc(value, false);
        self.statics.insert(symbol.to_string(), p.clone());
        p
    }

    /// Where the literal of bytes `bytes` is: a slice of `u8`s, which a
    /// string literal is too.
    fn literal(&mut self, bytes: &[u8]) -> Ptr {
        if let Some(p) = self.literals.get(bytes) {
            return p.clone();
        }
        let slots = bytes
            .iter()
            .map(|&b| Value::Int(i128::from(b), IntTy::U8))
            .collect();
        let p = self
            .memory
            .alloc(Value::Slots(slots), false)
            .slice(0, bytes.len());
        self.literals.insert(bytes.to_vec(), p.clone());
        p
    }

    /// The bytes of the slice of `u8`s `v` is a reference to: a `&[u8]` or
    /// a `&str`.
    fn bytes(&self, v: &Value) -> Vec<u8> {
        let Value::Ref(
            p @ Ptr {
                range: Some((lo, len)),
                ..
            },
        ) = v
        else {
            unsound(&format!("`{v}` as a slice of bytes"))
        };
        let Value::Slots(slots) = self.memory.get(p) else {
            unsound("a slice that isn't of slots")
        };
        slots[*lo..lo + len]
            .iter()
            .map(|v| match v {
                Value::Int(n, IntTy::U8) => *n as u8,
                v => unsound(&format!("`{v}` as a byte")),
            })
            .collect()
    }

    /// The text of string `v`, a `&str`, which is UTF-8.
    fn text(&self, v: &Value) -> String {
        String::from_utf8(self.bytes(v)).unwrap_or_else(|_| unsound("a `str` that isn't UTF-8"))
    }

    /// Runs an array's intrinsic method `op` on `args`: the first a
    /// reference to its values, all of them.
    fn array(&mut self, op: ArrayOp, args: Vec<Value>) -> Value {
        let name = Intrinsic::Array(op).name();
        let this = args
            .into_iter()
            .next()
            .unwrap_or_else(|| unsound("array arity"));
        let Value::Ref(p @ Ptr { range: None, .. }) = &this else {
            unsound(&format!("`{name}` of `{this}`, which isn't an array"))
        };
        let Value::Slots(values) = self.memory.get(p) else {
            unsound(&format!("`{name}` of `{this}`, which isn't an array"))
        };
        let len = values.len();
        match op {
            ArrayOp::Len => self.usize_of(len),
            ArrayOp::AsSlice | ArrayOp::AsMutSlice => Value::Ref(p.slice(0, len)),
        }
    }

    /// Runs a slice's intrinsic method `op`, whose copy is `copy`, on
    /// `args`. Each checks what it's given against the slice's length, so
    /// none can fail: it's what it says in `core/slice.t`.
    fn slice(&mut self, op: SliceOp, copy: &str, args: Vec<Value>) -> Value {
        let name = Intrinsic::Slice(op).name();
        let mut args = args.into_iter();
        let this = args.next().unwrap_or_else(|| unsound("slice arity"));
        let Value::Ref(
            p @ Ptr {
                range: Some((lo, len)),
                ..
            },
        ) = &this
        else {
            unsound(&format!("`{name}` of `{this}`, which isn't a slice"))
        };
        let (p, lo, len) = (p.clone(), *lo, *len);
        // The copy of `Option` it returns.
        let option = || -> String {
            let TypeExprKind::Named(option, _) = &self.fns[copy].ret.unrefined().kind else {
                unsound(&format!("`{name}` returns an `Option`"))
            };
            option.clone()
        };
        let index = |v: Option<Value>, max: usize| {
            let i = int(v.unwrap_or_else(|| unsound("slice arity")));
            usize::try_from(i).ok().filter(|i| *i <= max)
        };
        let made = match op {
            SliceOp::Len => return self.usize_of(len),
            SliceOp::ByteLen => {
                let elem = match self.exe.intrinsic_sig(copy).and_then(|(ps, _)| ps.first()) {
                    Some(Type::Ref(_, _, s)) => match &**s {
                        Type::Slice(t) => self.plain_size(t),
                        t => unsound(&format!("`byte_len` of a `{t}`")),
                    },
                    _ => unsound("`byte_len` of what isn't a slice"),
                };
                return self.usize_of(len * elem);
            }
            // Its refinement says `i < len()`, so it's the checker's bug
            // if it isn't.
            SliceOp::Index | SliceOp::IndexMut => {
                let Some(i) = index(args.next(), len).filter(|i| *i < len) else {
                    unsound(&format!("`{name}` out of range of a slice of {len}"))
                };
                return Value::Ref(Ptr {
                    range: None,
                    ..p.field(lo + i)
                });
            }
            SliceOp::Get | SliceOp::GetMut => {
                let i = index(args.next(), len).filter(|i| *i < len);
                i.map(|i| {
                    Value::Ref(Ptr {
                        range: None,
                        ..p.field(lo + i)
                    })
                })
            }
            // Its refinement says `mid <= len()`.
            SliceOp::Cut | SliceOp::CutMut => {
                let Some(mid) = index(args.next(), len) else {
                    unsound(&format!("`{name}` out of range of a slice of {len}"))
                };
                let pair = self.fns[copy].ret.unrefined();
                let TypeExprKind::Tuple(_) = &pair.kind else {
                    unsound(&format!("`{name}` returns a pair"))
                };
                let head = Value::Ref(p.slice(lo, mid));
                let tail = Value::Ref(p.slice(lo + mid, len - mid));
                let fields = vec![("0".into(), head), ("1".into(), tail)];
                return Value::Struct(pair.to_string(), fields);
            }
            // Its refinement says `src.len() == len()`, and the borrows that
            // the two are a `&mut` and a `&` alive at once, that they share
            // no values, which a compiled program's copy counts on.
            SliceOp::CopyFrom => {
                let src = args.next().unwrap_or_else(|| unsound("slice arity"));
                let Value::Ref(
                    q @ Ptr {
                        range: Some((from, n)),
                        ..
                    },
                ) = &src
                else {
                    unsound(&format!("`{name}` from `{src}`, which isn't a slice"))
                };
                if *n != len {
                    unsound(&format!("`{name}` from a slice of {n} into one of {len}"));
                }
                let shared = q.slot == p.slot && q.generation == p.generation && q.path == p.path;
                if shared && *from < lo + len && lo < from + n {
                    unsound(&format!("`{name}` between slices that share values"));
                }
                for i in 0..len {
                    let v = self.memory.get(&Ptr {
                        range: None,
                        ..q.field(from + i)
                    });
                    *self.memory.get_mut(&Ptr {
                        range: None,
                        ..p.field(lo + i)
                    }) = v.clone();
                }
                return Value::Unit;
            }
        };
        let option = option();
        match made {
            Some(v) => Value::Variant(option, "Some".into(), vec![v]),
            None => Value::Variant(option, "None".into(), Vec::new()),
        }
    }

    /// Runs `Unsafe::as_mut` or `as_ref` on `args`, a `&Unsafe<T>`: a
    /// reference to its one field, what's in it. That nothing else reaches
    /// it while the reference lives is the caller's obligation (`unsafe`,
    /// lemma U5 of docs/46-unsafe-cell.md).
    fn unsafe_cell(&mut self, args: Vec<Value>) -> Value {
        let [Value::Ref(p)] = <[Value; 1]>::try_from(args).unwrap_or_else(|_| unsound("arity"))
        else {
            unsound("`Unsafe::as_mut` of what isn't a reference")
        };
        if !self.is_unsafe_cell(&p) {
            unsound(&format!(
                "`Unsafe::as_mut` of `{}`, which isn't an `Unsafe`",
                self.memory.get(&p)
            ));
        }
        Value::Ref(p.field(0))
    }

    /// Is what `p` points to an `Unsafe`: a struct of type
    /// `core::cell::Unsafe::<..>`, by its copy's name?
    fn is_unsafe_cell(&self, p: &Ptr) -> bool {
        matches!(self.memory.get(p), Value::Struct(ty, _)
            if ty.split("::<").next() == Some(crate::check::UNSAFE))
    }

    /// Where what's in an atomic is, `this` being the `&Atomic<T>` its method
    /// `name` is called with: an atomic is a struct of an `Unsafe` of it.
    fn in_atomic(&self, name: &str, this: Option<Value>) -> Ptr {
        let Some(Value::Ref(p)) = this else {
            unsound(&format!("`Atomic::{name}` of what isn't a reference"))
        };
        let cell = p.field(0);
        if !self.is_unsafe_cell(&cell) {
            unsound(&format!(
                "`Atomic::{name}` of `{}`, which isn't an atomic",
                self.memory.get(&p)
            ));
        }
        cell.field(0)
    }

    /// Runs `Atomic`'s intrinsic method `op` on `args`: a `&Atomic<T>`,
    /// and its `T`s. An atomic is a struct whose one field is an `Unsafe`
    /// of what's in it, written here through a `&`, which only what's in an
    /// `Unsafe` may be. There's one thread, so each is one step anyway: the
    /// orderings are a C compiler's business (lemma Y7 of
    /// docs/38-statics.md).
    fn atomic(&mut self, op: AtomicOp, args: Vec<Value>) -> Value {
        let name = Intrinsic::Atomic(op).name();
        let mut args = args.into_iter();
        let at = self.in_atomic(name, args.next());
        let old = self.memory.get(&at).clone();
        let args: Vec<Value> = args.collect();
        let int = |v: &Value| match v {
            Value::Int(n, t) => (*n, *t),
            _ => unsound(&format!(
                "`Atomic::{name}` of `{v}`, which isn't an integer"
            )),
        };
        let new = match (op, args.as_slice()) {
            (AtomicOp::Load, []) => return old,
            (AtomicOp::Swap, [v]) => v.clone(),
            (AtomicOp::CompareSwap, [current, new]) => match old == *current {
                true => new.clone(),
                false => return old,
            },
            (AtomicOp::FetchAnd | AtomicOp::FetchOr | AtomicOp::FetchXor, [Value::Bool(b)]) => {
                let Value::Bool(a) = old else {
                    unsound("`Atomic<bool>` of what isn't a `bool`")
                };
                Value::Bool(match op {
                    AtomicOp::FetchAnd => a & b,
                    AtomicOp::FetchOr => a | b,
                    _ => a ^ b,
                })
            }
            (
                AtomicOp::FetchAnd
                | AtomicOp::FetchOr
                | AtomicOp::FetchXor
                | AtomicOp::FetchAdd
                | AtomicOp::FetchSub,
                [v],
            ) => {
                let ((a, t), (b, u)) = (int(&old), int(v));
                if t != u {
                    unsound("`Atomic` of two integer types");
                }
                let n = match op {
                    AtomicOp::FetchAnd => a & b,
                    AtomicOp::FetchOr => a | b,
                    AtomicOp::FetchXor => a ^ b,
                    AtomicOp::FetchAdd => self.wrap(a + b, t),
                    _ => self.wrap(a - b, t),
                };
                self.int_of(n, t)
            }
            _ => unsound(&format!("`Atomic::{name}` of {} arguments", args.len())),
        };
        if self.taken_apart(&old) {
            unsound("an atomic whose value was moved out");
        }
        *self.memory.get_mut(&at) = new;
        old
    }

    /// Runs an arena's `Slots`' intrinsic method `op` on `args`. Each value put in
    /// gets a heap slot of its own, which nothing frees before the arena
    /// is dropped, so a reference `alloc` hands out stays good until then
    /// (lemmas R1 and R2 of docs/23-arenas.md), and dangles after, which
    /// the generations of slots catch.
    fn arena(&mut self, op: SlotsOp, args: Vec<Value>) -> Value {
        let name = Intrinsic::Slots(op).name();
        // Where the boxes of the arena that `self`, a `&Arena`, points to are.
        let boxes = |this: &Interp, v: &Value| -> Ptr {
            let Value::Ref(p) = v else {
                unsound(&format!("`Slots::{name}` of `{v}`"))
            };
            match this.memory.get(p) {
                Value::Arena(q) => q.clone(),
                other => unsound(&format!("`Slots::{name}` of `{other}`")),
            }
        };
        let mut args = args.into_iter();
        let mut arg = || args.next().unwrap_or_else(|| unsound("`Arena` arity"));
        match op {
            SlotsOp::New => Value::Arena(self.memory.alloc(Value::Slots(Vec::new()), true)),
            SlotsOp::Alloc => {
                let q = boxes(self, &arg());
                let v = arg();
                self.effect("alloc");
                let p = self.memory.alloc(v, true);
                match self.memory.get_mut(&q) {
                    Value::Slots(values) => values.push(Value::Box(p.clone())),
                    other => unsound(&format!("an `Arena` of `{other}`")),
                }
                Value::Ref(p)
            }
            SlotsOp::Len => {
                let q = boxes(self, &arg());
                match self.memory.get(&q) {
                    Value::Slots(values) => self.usize_of(values.len()),
                    other => unsound(&format!("an `Arena` of `{other}`")),
                }
            }
        }
    }

    /// Runs `RawBuf`'s intrinsic method `op` on `args`, called at `span`.
    /// Its slots are a `Slots` on the heap, so a reference to one is into
    /// that, and `grow` and `free` leave it dangling, as they would a
    /// compiled program's. Each unsafe one checks its obligations, as
    /// `alloc/raw.t` says them, and stops the program if they're broken,
    /// blaming the `unsafe` block that said they were kept.
    fn raw_buf(&mut self, op: RawBufOp, args: Vec<Value>, span: Span) -> Result<Value, Error> {
        let name = Intrinsic::RawBuf(op).name();
        /// More slots than this is running out of memory.
        const MAX_SLOTS: i128 = 1 << 20;
        // The buffer that `self`, a `&RawBuf` or `&mut RawBuf`, points to.
        let buf = |this: &Interp, v: &Value| -> Ptr {
            let Value::Ref(p) = v else {
                unsound(&format!("`RawBuf::{name}` of `{v}`"))
            };
            match this.memory.get(p) {
                Value::RawBuf(q) => q.clone(),
                other => unsound(&format!("`RawBuf::{name}` of `{other}`")),
            }
        };
        let slots = |this: &Interp, q: &Ptr| -> usize {
            match this.memory.get(q) {
                Value::Slots(slots) => slots.len(),
                other => unsound(&format!("a `RawBuf` of `{other}`")),
            }
        };
        let mut args = args.into_iter();
        let mut arg = || args.next().unwrap_or_else(|| unsound("`RawBuf` arity"));
        match op {
            RawBufOp::New => {
                let cap = int(arg());
                self.effect("alloc");
                if cap > MAX_SLOTS {
                    return Err(self.out_of_memory(span, format!("out of memory for {cap} slots")));
                }
                let slots = vec![Value::Moved; usize::try_from(cap).unwrap_or(0)];
                Ok(Value::RawBuf(self.memory.alloc(Value::Slots(slots), true)))
            }
            // No slots, so nothing to allocate: a compiled program's would
            // be a dangling pointer. It's on the heap here only so that
            // the leak check sees it freed, as every buffer must be.
            RawBufOp::Empty => Ok(Value::RawBuf(
                self.memory.alloc(Value::Slots(Vec::new()), true),
            )),
            RawBufOp::Cap => {
                let q = buf(self, &arg());
                Ok(self.usize_of(slots(self, &q)))
            }
            RawBufOp::Grow => {
                let this = arg();
                let (q, extra) = (buf(self, &this), int(arg()));
                // Both are `usize`s, so their sum fits in an `i128`.
                let new_cap = slots(self, &q) as i128 + extra;
                self.effect("alloc");
                if new_cap > MAX_SLOTS {
                    let message = format!("out of memory for {new_cap} slots");
                    return Err(self.out_of_memory(span, message));
                }
                // Somewhere new, so that what pointed into the old slots
                // dangles.
                let Value::Slots(mut slots) = self.memory.free(&q, true) else {
                    unreachable!("checked by `slots`")
                };
                slots.resize(new_cap as usize, Value::Moved);
                let moved = self.memory.alloc(Value::Slots(slots), true);
                let Value::Ref(p) = this else {
                    unreachable!("checked by `buf`")
                };
                *self.memory.get_mut(&p) = Value::RawBuf(moved);
                Ok(Value::Unit)
            }
            RawBufOp::Slice | RawBufOp::SliceMut => {
                let block = self.unsafe_op();
                let q = buf(self, &arg());
                let (lo, hi) = (int(arg()), int(arg()));
                let cap = slots(self, &q);
                let what = format!("`RawBuf::{name}` of slots {lo}..{hi}");
                // That half is its type's, `{ l: i64 | l >= 0 }`.
                if lo < 0 {
                    unsound(&format!("{what}, but {lo} isn't `>= 0`"));
                }
                if hi > cap as i128 {
                    let why = format!("{what}, but the buffer has {cap}");
                    return Err(self.broken(span, block, why));
                }
                if lo > hi {
                    let why = format!("{what}, which is no range: {lo} > {hi}");
                    return Err(self.broken(span, block, why));
                }
                let (lo, hi) = (lo as usize, hi as usize);
                if let Some(i) =
                    (lo..hi).find(|i| matches!(self.memory.get(&q.field(*i)), Value::Moved))
                {
                    let why = format!("{what}, but slot {i} is uninitialised");
                    return Err(self.broken(span, block, why));
                }
                Ok(Value::Ref(q.slice(lo, hi - lo)))
            }
            RawBufOp::Write | RawBufOp::Read => {
                let block = self.unsafe_op();
                let this = arg();
                let (q, i) = (buf(self, &this), int(arg()));
                let cap = slots(self, &q);
                let what = format!("`RawBuf::{name}` of slot {i}");
                // That half is its type's, `{ i: i64 | i >= 0 }`.
                if i < 0 {
                    unsound(&format!("{what}, which isn't `>= 0`"));
                }
                if i >= cap as i128 {
                    let why = format!("{what}, but it has {cap} slots");
                    return Err(self.broken(span, block, why));
                }
                let slot = q.field(i as usize);
                let filled = !matches!(self.memory.get(&slot), Value::Moved);
                match (op, filled) {
                    (RawBufOp::Write, true) => {
                        Err(self.broken(span, block, format!("{what}, which is initialised")))
                    }
                    (RawBufOp::Write, false) => {
                        *self.memory.get_mut(&slot) = arg();
                        Ok(Value::Unit)
                    }
                    (_, false) => {
                        Err(self.broken(span, block, format!("{what}, which is uninitialised")))
                    }
                    _ => Ok(std::mem::replace(self.memory.get_mut(&slot), Value::Moved)),
                }
            }
            RawBufOp::CopyIn => {
                let block = self.unsafe_op();
                let this = arg();
                let (q, at, src) = (buf(self, &this), int(arg()), arg());
                let Value::Ref(
                    s @ Ptr {
                        range: Some((from, n)),
                        ..
                    },
                ) = &src
                else {
                    unsound(&format!(
                        "`RawBuf::{name}` from `{src}`, which isn't a slice"
                    ))
                };
                let (from, n) = (*from, *n);
                let cap = slots(self, &q);
                let what = format!("`RawBuf::{name}` of slots {at}..{}", at + n as i128);
                // That half is its type's, `{ a: i64 | a >= 0 }`.
                if at < 0 {
                    unsound(&format!("{what}, but {at} isn't `>= 0`"));
                }
                if at + n as i128 > cap as i128 {
                    let why = format!("{what}, but the buffer has {cap}");
                    return Err(self.broken(span, block, why));
                }
                let at = at as usize;
                if let Some(i) =
                    (at..at + n).find(|i| !matches!(self.memory.get(&q.field(*i)), Value::Moved))
                {
                    let why = format!("{what}, but slot {i} is initialised");
                    return Err(self.broken(span, block, why));
                }
                for i in 0..n {
                    let v = self.memory.get(&Ptr {
                        range: None,
                        ..s.field(from + i)
                    });
                    *self.memory.get_mut(&q.field(at + i)) = v.clone();
                }
                Ok(Value::Unit)
            }
            RawBufOp::Free => {
                let block = self.unsafe_op();
                let Value::RawBuf(q) = arg() else {
                    unsound("`RawBuf::free` of something else")
                };
                let Value::Slots(slots) = self.memory.get(&q) else {
                    unsound("a `RawBuf` of something else")
                };
                if let Some(i) = slots.iter().position(|v| !matches!(v, Value::Moved)) {
                    let why = format!("`RawBuf::free` with slot {i} initialised");
                    return Err(self.broken(span, block, why));
                }
                self.memory.free(&q, true);
                Ok(Value::Unit)
            }
        }
    }

    /// The innermost `unsafe` block being run, at an unsafe operation:
    /// there must be one, around where the function or closure calling it
    /// is, or where one that called it is, and every function on the way
    /// must say `with unsafe`, or the checker let through what it shouldn't
    /// have (see docs/09-unsafe.md).
    fn unsafe_op(&self) -> Span {
        for site in self.sites.iter().rev() {
            let inside = |b: &&Span| b.start <= site.span.start && site.span.end <= b.end;
            if let Some(block) = site.unsafe_blocks.iter().find(inside) {
                return *block;
            }
            let Some(f) = site.f else { continue };
            let says = self.fns[f]
                .effects
                .iter()
                .flat_map(|e| &e.items)
                .any(|e| e.to_string() == "unsafe");
            if !says {
                unsound(&format!(
                    "`{f}` doesn't say `with unsafe`, but it's running an unsafe operation"
                ));
            }
        }
        unsound("an unsafe operation with no `unsafe` block around it")
    }

    /// Runs `op` of `core::ffi::Ptr`, whose copy is `copy`, on `args`, at
    /// `span`. An address here is only one `to` or `to_first` made, of T's
    /// values, or null: only reading through one keeps the obligations,
    /// which are checked as `RawBuf`'s are (lemma F2 of docs/112-ffi.md).
    fn address_op(
        &mut self,
        op: PtrOp,
        copy: &str,
        args: Vec<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        let mut args = args.into_iter();
        let mut arg = || args.next().unwrap_or_else(|| unsound("checked arity"));
        let addr = |v: Value| match v {
            Value::Addr(at) => at,
            v => unsound(&format!("an address that's `{v}`")),
        };
        let name = format!("`Ptr::{}`", Intrinsic::Ptr(op).name());
        let f = self.fns[copy];
        // The `T` of `&T`, or of `&[T]`, a parameter or a result.
        let under = |t: &TypeExpr| -> TypeExpr {
            match &t.stripped().kind {
                TypeExprKind::Ref(_, _, inner) => match &inner.kind {
                    TypeExprKind::Slice(e) if op != PtrOp::To => (**e).clone(),
                    _ => (**inner).clone(),
                },
                _ => unsound(&format!("{name} of `{t}`, which isn't a reference")),
            }
        };
        match op {
            PtrOp::Null => Ok(Value::Addr(None)),
            PtrOp::IsNull => Ok(Value::Bool(addr(arg()).is_none())),
            PtrOp::Cast => Ok(Value::Addr(addr(arg()))),
            PtrOp::To | PtrOp::ToFirst => match arg() {
                Value::Ref(p) => {
                    let param = f.params.first().unwrap_or_else(|| unsound("checked arity"));
                    Ok(Value::Addr(Some((p, Pointee(Box::new(under(&param.ty)))))))
                }
                v => unsound(&format!("{name} of `{v}`, which isn't a reference")),
            },
            PtrOp::Read => {
                let block = self.unsafe_op();
                let want = f.ret.stripped();
                let (p, lo, _) = self.run_at(span, block, &name, addr(arg()), &want)?;
                let one = match p.range {
                    Some(_) => Ptr { range: None, ..p }.field(lo),
                    None => p,
                };
                if matches!(self.memory.get(&one), Value::Moved) {
                    let why = format!("{name} of a value that's been moved out");
                    return Err(self.broken(span, block, why));
                }
                Ok(self.read(&one, false))
            }
            PtrOp::Slice => {
                let block = self.unsafe_op();
                let at = addr(arg());
                let n = match arg() {
                    Value::Int(n, _) => n as usize,
                    v => unsound(&format!("a length that's `{v}`")),
                };
                if n == 0 {
                    return Ok(Value::Ref(self.nowhere.slice(0, 0)));
                }
                let what = format!("{name} of {n}");
                let want = under(&f.ret);
                let (p, lo, len) = self.run_at(span, block, &what, at, &want)?;
                if n > len {
                    let why = format!("{what}, but only {len} are there");
                    return Err(self.broken(span, block, why));
                }
                Ok(Value::Ref(p.slice(lo, n)))
            }
            // What's at an address the interpreter has is a value of T's,
            // which nothing may write but through a `&mut`.
            PtrOp::SliceMut | PtrOp::Write => {
                let block = self.unsafe_op();
                let at = addr(arg());
                if op == PtrOp::SliceMut && matches!(arg(), Value::Int(0, _)) {
                    return Ok(Value::Ref(self.nowhere.slice(0, 0)));
                }
                let why = match at {
                    None => format!("{name} of a null address"),
                    Some(_) => format!(
                        "{name} of an address `Ptr::to` or `to_first` gave, of a value of T's, \
                         which only a `&mut` may change"
                    ),
                };
                Err(self.broken(span, block, why))
            }
        }
    }

    /// Where the values at address `at` are, for `what`, an unsafe
    /// operation at `span` in `block` that takes them to be `want`s: the
    /// `Slots` they're in, the first, and how many there are from it on.
    /// Null is a broken obligation, as is one that dangles, or one of
    /// values of another type than `want`, as a `cast` can make, but for
    /// lifetimes and refinements.
    fn run_at(
        &mut self,
        span: Span,
        block: Span,
        what: &str,
        at: Option<(Ptr, Pointee)>,
        want: &TypeExpr,
    ) -> Result<(Ptr, usize, usize), Error> {
        let Some((p, there)) = at else {
            return Err(self.broken(span, block, format!("{what} of a null address")));
        };
        let slot = &self.memory.slots[p.slot];
        if !slot.live || slot.generation != p.generation {
            let why = format!("{what} of an address of a value that's gone");
            return Err(self.broken(span, block, why));
        }
        if !same_type(&there.0, want) {
            let why = format!("{what} of `{want}`s, but it's an address of `{}`s", there.0);
            return Err(self.broken(span, block, why));
        }
        match p.range {
            Some((lo, len)) => Ok((p, lo, len)),
            None => Ok((p, 0, 1)),
        }
    }

    /// The error of an unsafe operation at `span` whose obligation is
    /// broken, `why`, in `unsafe` block `block`. Not a soundness bug of the
    /// checker's, but of the code in the block: it stops the program, as a
    /// panic does.
    fn broken(&mut self, span: Span, block: Span, why: String) -> Error {
        self.panic(span, format!("unsafe code broke its obligation: {why}"))
            .with_note(
                block,
                "in this `unsafe` block, which says its obligations are kept",
            )
    }

    /// The values `reach` gets to from `v`, from its node `n`, into `out`:
    /// following each step a value has, each reference once.
    fn reach(
        &self,
        v: &Value,
        reach: &[crate::ast::Reach],
        n: usize,
        out: &mut Vec<Value>,
        seen: &mut HashSet<(usize, usize, u64, usize)>,
    ) {
        use crate::ast::ReachStep;
        let Some(node) = reach.get(n) else {
            return;
        };
        if node.here && !matches!(v, Value::Moved) {
            out.push(v.clone());
        }
        let each = |vals: &[Value], next: usize, out: &mut Vec<Value>, seen: &mut HashSet<_>| {
            for w in vals {
                if !matches!(w, Value::Moved) {
                    self.reach(w, reach, next, out, seen);
                }
            }
        };
        for (step, next) in &node.steps {
            match (step, v) {
                (ReachStep::Field(name), Value::Struct(_, fields)) => {
                    if let Some((_, w)) = fields.iter().find(|(f, _)| f == name) {
                        self.reach(w, reach, *next, out, seen);
                    }
                }
                (ReachStep::Variant(name, j), Value::Variant(_, variant, fields))
                    if variant == name =>
                {
                    if let Some(w) = fields.get(*j) {
                        self.reach(w, reach, *next, out, seen);
                    }
                }
                (ReachStep::Deref, Value::Ref(p) | Value::Box(p)) => {
                    if !seen.insert((*next, p.slot, p.generation, p.path.len())) {
                        continue;
                    }
                    match p.range {
                        // A slice's: those values of the slots it's in.
                        Some((lo, len)) => {
                            let whole = Ptr {
                                range: None,
                                ..p.clone()
                            };
                            if let Value::Slots(vals) = self.memory.get(&whole)
                                && let Some(part) = vals.get(lo..lo + len)
                            {
                                let part = Value::Slots(part.to_vec());
                                self.reach(&part, reach, *next, out, seen);
                            }
                        }
                        None => {
                            let w = self.memory.get(p).clone();
                            self.reach(&w, reach, *next, out, seen);
                        }
                    }
                }
                (ReachStep::Elems, Value::Slots(vals)) => each(vals, *next, out, seen),
                (ReachStep::Slots, Value::RawBuf(p)) => {
                    if let Value::Slots(vals) = self.memory.get(p).clone() {
                        each(&vals, *next, out, seen);
                    }
                }
                (ReachStep::Arena, Value::Arena(p)) => {
                    if let Value::Slots(boxes) = self.memory.get(p).clone() {
                        for b in boxes {
                            if let Value::Box(q) = b {
                                let w = self.memory.get(&q).clone();
                                self.reach(&w, reach, *next, out, seen);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Stops the program, as the checker is wrong, unless struct value
    /// `v`, just `what`, has the refinements of its fields.
    fn check_fields(&self, v: &Value, what: &str) {
        let Value::Struct(name, fields) = v else {
            return;
        };
        let Some(decl) = self.structs.get(name.as_str()) else {
            return;
        };
        for (j, f) in decl.fields.iter().enumerate() {
            // A field moved out leaves the struct partly there: a
            // refinement of a field that's gone, or about one, says
            // nothing until the struct is whole again (and the checker
            // proves it again when a field is put back).
            if fields[..=j].iter().any(|(_, v)| matches!(v, Value::Moved)) {
                continue;
            }
            // A refinement of what's in a field can name the field itself
            // (docs/60-refined-type-arguments.md).
            let env: Vec<(&str, &Value)> = (fields[..=j].iter())
                .map(|(n, v)| (n.as_str(), v))
                .collect();
            if let Some(r) = self.type_refined(&f.ty, &env, false) {
                r.check(
                    self,
                    &fields[j].1,
                    &format_args!("field `{}` of a `{name}` {what}", f.name.name),
                );
            }
        }
    }

    /// Stops the program, as the checker is wrong, unless enum value `v`,
    /// just `what`, has the refinements of its variant's fields. A field's
    /// can name the fields before it by their binders: those of their
    /// refinements of the whole field, which have no ways into it.
    fn check_variant(&self, v: &Value, what: &str) {
        let Value::Variant(name, variant, values) = v else {
            return;
        };
        let Some(decl) = self.enums.get(name.as_str()) else {
            return;
        };
        let Some(vdecl) = decl.variants.iter().find(|d| d.name.name == *variant) else {
            return;
        };
        let mut env: Vec<(&str, &Value)> = Vec::new();
        for (j, f) in vdecl.fields.iter().enumerate() {
            if values[..=j].iter().any(|v| matches!(v, Value::Moved)) {
                return;
            }
            if let Some(r) = self.type_refined(f, &env, false) {
                r.check(
                    self,
                    &values[j],
                    &format_args!("field {j} of a `{name}::{variant}` {what}"),
                );
            }
            for (_, binder, pred) in f.refinements() {
                let whole = !self.measures.ways.contains_key(&pred.id)
                    && !self.measures.reach.contains_key(&pred.id);
                if whole {
                    env.push((binder.name.as_str(), &values[j]));
                }
            }
        }
    }

    /// `==` on the values at `p` and `q`: numbers, `bool`s, characters or
    /// `()`. Monomorphisation made every other `==` a call of what compares
    /// it, a type's own `eq` or its glue (see `mono/glue.rs`).
    fn equal(&self, p: &Ptr, q: &Ptr) -> bool {
        match (self.memory.get(p), self.memory.get(q)) {
            // IEEE's `==`: not the same value's (docs/101-floats.md).
            (Value::Float(a, t), Value::Float(b, u)) if t == u => {
                floats::compare(BinOp::Eq, *a, *b, *t)
            }
            (a @ (Value::Int(..) | Value::Bool(_) | Value::Char(_) | Value::Unit), b) => a == b,
            (a, b) => unsound(&format!(
                "`==` of `{a}` and `{b}`, left after monomorphising"
            )),
        }
    }

    /// `o as t`, if a float is converted or converted to: the same number,
    /// or the message of the panic if there's none (docs/101-floats.md).
    fn float_cast(&self, v: Value, t: &crate::types::Type) -> Result<Value, String> {
        use crate::types::Type;
        match (v, t) {
            (Value::Float(x, from), Type::Float(to)) => floats::to_float(x, from, *to)
                .map(|y| Value::Float(y, *to))
                .ok_or_else(|| floats::not_as(from, &to.a())),
            (Value::Float(x, from), Type::Int(to)) => {
                let (lo, hi) = self.range(*to);
                match floats::to_int(x, from) {
                    Some(n) if (lo..=hi).contains(&n) => Ok(Value::Int(n, *to)),
                    _ => Err(floats::not_as(from, &to.a())),
                }
            }
            (Value::Int(n, _), Type::Float(to)) => floats::of_int(n, *to)
                .map(|y| Value::Float(y, *to))
                .ok_or_else(|| format!("`as` failed: {n} isn't {} exactly", to.a())),
            (v, t) => unsound(&format!("`{v}` as `{t}`")),
        }
    }

    /// Stops the program, as the checker is wrong, if it proved the
    /// operator at `id` can't panic: it's about to.
    fn not_proved(&self, id: NodeId) {
        if self.proved.contains(&id) {
            unsound("an operator the checker proved can't panic is panicking");
        }
    }

    /// `l op r`, for the operator `e`: in ℤ, as long as the result fits in
    /// their type.
    fn arith(
        &mut self,
        op: BinOp,
        l: Value,
        r: Value,
        id: NodeId,
        span: Span,
    ) -> Result<Value, Error> {
        let (Value::Int(l, t), Value::Int(r, u)) = (&l, &r) else {
            unsound(&format!("`{op}` of `{l}` and `{r}`"))
        };
        let shift = matches!(op, BinOp::Shl | BinOp::Shr);
        if shift && *u != IntTy::U32 {
            unsound(&format!("`{op}` by {}", u.a()));
        }
        if !shift && t != u {
            unsound(&format!("`{op}` of {} and {}", t.a(), u.a()));
        }
        let (l, r, t) = (*l, *r, *t);
        let (lo, hi) = self.range(t);
        let n = match op {
            // Bit by bit, which `i128`'s operators are, on two's
            // complement: the result is in `t` (`int_of` checks).
            BinOp::BitAnd => return Ok(self.int_of(l & r, t)),
            BinOp::BitOr => return Ok(self.int_of(l | r, t)),
            BinOp::BitXor => return Ok(self.int_of(l ^ r, t)),
            // Rounding down, as `i128`'s `>>` does. Past 126 bits, every
            // integer of any type is 0, or -1 if it's negative.
            BinOp::Shr => return Ok(self.int_of(l >> r.min(127), t)),
            // Times 2^r, which overflows `i128` past 126 bits but for 0.
            BinOp::Shl if l == 0 => Some(0),
            BinOp::Shl if r >= 127 => None,
            BinOp::Shl => l.checked_mul(1 << r),
            BinOp::Lt => return Ok(Value::Bool(l < r)),
            BinOp::Le => return Ok(Value::Bool(l <= r)),
            BinOp::Gt => return Ok(Value::Bool(l > r)),
            BinOp::Ge => return Ok(Value::Bool(l >= r)),
            BinOp::Div | BinOp::Rem if r == 0 => {
                self.not_proved(id);
                return Err(self.panics(span, "division by zero"));
            }
            BinOp::Add => l.checked_add(r),
            BinOp::Sub => l.checked_sub(r),
            BinOp::Mul => l.checked_mul(r),
            BinOp::Div => l.checked_div(r),
            // Its result would fit, as it's 0, but it's an overflow on a
            // machine, which divides to find it.
            BinOp::Rem if l == lo && r == -1 => None,
            BinOp::Rem => l.checked_rem(r),
            BinOp::Eq | BinOp::Ne | BinOp::And | BinOp::Or => unreachable!("handled in eval"),
        };
        match n.filter(|n| (lo..=hi).contains(n)) {
            Some(n) => Ok(Value::Int(n, t)),
            None => {
                self.not_proved(id);
                Err(self.panics(span, "integer overflow"))
            }
        }
    }
}

/// Is `name`, a struct value's type, a tuple's: `(i64, bool)`?
fn is_tuple(name: &str) -> bool {
    name.starts_with('(')
}

/// Does pattern `p`, of a measure's `match`, which only says which variant
/// a value is, match variant `variant`?
fn variant_matches(p: &crate::ast::Pattern, variant: &str) -> bool {
    use crate::ast::PatternKind;
    match &p.kind {
        PatternKind::Wild => true,
        PatternKind::Variant(_, _, v, _) => v.name == variant,
        PatternKind::Or(alts) => alts.iter().any(|a| variant_matches(a, variant)),
        _ => false,
    }
}

/// The type of what an address is of, as `Ptr::to` or `to_first` says,
/// which a `cast` doesn't change. Two addresses are equal if their places
/// are, whatever types they're said to be of.
#[derive(Debug, Clone)]
pub struct Pointee(Box<TypeExpr>);

impl PartialEq for Pointee {
    fn eq(&self, _: &Pointee) -> bool {
        true
    }
}

/// Are `a` and `b` the same type, but for lifetimes and refinements, which
/// say nothing of how a value is laid out? What an address made of `a`s
/// may be read as (docs/112-ffi.md).
fn same_type(a: &TypeExpr, b: &TypeExpr) -> bool {
    use TypeExprKind as K;
    let all = |xs: &[TypeExpr], ys: &[TypeExpr]| {
        let types = |ts: &[TypeExpr]| -> Vec<TypeExpr> {
            (ts.iter())
                .filter(|t| !matches!(t.kind, K::Lifetime(_)))
                .cloned()
                .collect()
        };
        let (xs, ys) = (types(xs), types(ys));
        xs.len() == ys.len() && xs.iter().zip(&ys).all(|(x, y)| same_type(x, y))
    };
    match (&a.kind, &b.kind) {
        (K::Refined(_, a, _), _) => same_type(a, b),
        (_, K::Refined(_, b, _)) => same_type(a, b),
        (K::Named(m, xs), K::Named(n, ys)) => m == n && all(xs, ys),
        (K::Ref(_, m, x), K::Ref(_, n, y)) => m == n && same_type(x, y),
        (K::Slice(x), K::Slice(y)) => same_type(x, y),
        (K::Array(x, m), K::Array(y, n)) => same_type(x, y) && same_type(m, n),
        (K::Tuple(xs), K::Tuple(ys)) => all(xs, ys),
        (K::Nat(m), K::Nat(n)) => m == n,
        (K::Unit, K::Unit) | (K::Never, K::Never) => true,
        (K::Fn(..), K::Fn(..)) => a.to_string() == b.to_string(),
        _ => false,
    }
}
