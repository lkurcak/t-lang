//! The type checker. This is the simply typed lambda calculus (STLC) with base
//! types `i64`, `bool`, `()` and function types, plus `let`, `if` and
//! recursive functions (step 1), plus structs, enums and `match`
//! (step 2, see docs/02-adts.md), plus closures, nested functions and types,
//! and type inference (step 3, see docs/03-inference.md), plus generics
//! (step 4, see docs/04-generics.md), plus references, boxes, mutation and
//! moves (step 5, see docs/05-ownership.md), plus `return`, `break`,
//! `continue`, `loop` and the never type `!` (see
//! docs/05.1-control-flow.md), plus traits, impls and methods (step 6,
//! see docs/06-traits.md, and `check/traits.rs`), plus opaque types, `impl
//! Fn(i64) -> i64` in a return type (see docs/06c.1-opaque-types.md), plus
//! modules, resolved before anything else (step 6d, see
//! docs/06d-modules.md, and `check/modules.rs`).
//! Whether a program uses its
//! references and moved values correctly is checked after its types are,
//! by the borrow checker (`borrowck`), from what `typed` records here.
//!
//! Each case of `check` and `synth` (`check/expr.rs`, and the patterns,
//! paths and closures they reach) is an implementation of a *typing rule*,
//! written above it in the usual inference-rule notation:
//!
//! ```text
//!   premise 1    premise 2
//!   ---------------------- (Rule-Name)
//!        conclusion
//! ```
//!
//! read as "if the premises hold, the conclusion holds". The judgment
//! `Γ ⊢ e : T` reads "in context Γ, expression e has type T", where the
//! context Γ maps variable names to their types (here: `locals` + `scopes`).
//!
//! Every rule is *syntax-directed*: for each form of expression
//! exactly one rule applies, so the rules can be read directly as a recursive
//! algorithm. That's not true of every type system (see docs/01-stlc.md).
//!
//! Where a rule needs a type the program doesn't write down, like the `T` of
//! the parameter in `|x| x + 1`, the checker makes up a *type variable* and
//! works out what it must be from how it's used: `unify`.
//!
//! This file has the passes over the program and the checker's state; the
//! rest is in `check/`:
//!
//! - `modules.rs`, `names.rs`, `scope.rs`: what names refer to
//! - `adts.rs`: structs and enums; `traits.rs` and `traits/`: traits and impls
//! - `generics.rs`: written types, type parameters, polymorphic recursion
//! - `opaque.rs`: `impl Trait` return types
//! - `expr.rs`, `patterns.rs`, `paths.rs`, `closures.rs`: the typing rules
//! - `unify.rs`, `effects.rs`: type variables and effect sets
//! - `info.rs`, `typed.rs`: what checking records for later passes
//! - `lints.rs`: warnings

mod adts;
mod closures;
mod consts;
mod effects;
mod ends;
mod expr;
mod externs;
mod generics;
mod infer;
mod info;
mod ints;
mod kernels;
mod lints;
pub(crate) mod modules;
mod names;
mod opaque;
mod parallel;
mod paths;
mod patterns;
mod refine;
pub use refine::{Work, work};
mod scope;
mod sizes;
mod traits;
pub(crate) mod typed;
mod unify;
mod variants;
mod written;

pub(crate) use closures::is_result_lifetime;
pub(crate) use expr::{first_use, result_span};
pub(crate) use generics::{
    AliasDef, Kind, Lifetimes, ProjNames, TypeName, resolve, resolve_effects, resolve_refined,
    unsized_slice,
};
pub use info::{Info, Instance, Note, NoteKind, Test};
pub(crate) use refine::Known;
pub use scope::source_name;

use crate::ast::*;
use crate::error::{Error, Fix, Span, Warning};
use crate::mono::Unrun;
use crate::traits::{DEBUG, EQ, ORD};
use crate::traits::{Pred, Traits};
use crate::types::{Adts, Params, Region, Scheme, Type};
use adts::{adt_names, each_adt};
use expr::Target;
use info::Defs;
use lints::{Uses, unused, unused_doc};
use names::{Scoped, TypeDef};
use opaque::{opaques_in, opaques_of};
use scope::{FnDef, FnId, FnScope};
use std::collections::{HashMap, HashSet};
use typed::{Bind, Typed};
use unify::Var;

/// The symbol of the alloc library's arena `Slots`, the intrinsic type an
/// `Arena` keeps its values in, in an `Unsafe`: it owns them, as a
/// `RawBuf` does, and each has a box of its own, which stays where it is
/// as more are put in (lemma U6 of docs/46-unsafe-cell.md).
pub const ARENA_SLOTS: &str = "alloc::arena::Slots";

/// The symbol of the core library's `Unsafe`: the one type whose contents
/// may change while a `&` to it lives. A struct, whose one field is private
/// to `core::cell`, but invariant in its parameter, which its field doesn't
/// show, as its intrinsic `as_mut` lends a `&mut T` from a `&` (lemma U2 of
/// docs/46-unsafe-cell.md), and what isn't *frozen* (U3). Every other type
/// that changes through a `&`, `Cell`, `Atomic`, `Volatile`, `Mutex`,
/// `Arena` or a library's own, has one in it, and so is too.
pub const UNSAFE: &str = "core::cell::Unsafe";

/// The sink type parameter of a derived `Debug`'s `fmt`, in the graph of
/// what monomorphisation copies: a name no program can write.
const DERIVED_SINK: &str = "{W}";

/// The symbol of the alloc library's `Box`, which is `Type::Box`.
pub const BOX: &str = "alloc::boxed::Box";

/// The symbol of `core::ffi::Ptr`, an address C gives or keeps
/// (docs/112-ffi.md), which may cross to C.
pub const PTR: &str = "core::ffi::Ptr";

/// The symbol of `core::ffi::CStr`, a C string, which may cross to C, and
/// is the type of a literal `c"..."`.
pub const CSTR: &str = "core::ffi::CStr";

/// The symbol of `core::gpu::ptx`, the PTX of the kernels of the package
/// that calls it, which can only be called (docs/114-kernels.md).
pub(crate) const GPU_PTX: &str = "core::gpu::ptx";

pub(crate) use externs::PLATFORM_HOOKS;

/// The symbol of the core library's `Iterator`, which a `for` loop uses.
pub(crate) const ITERATOR: &str = "core::iter::Iterator";

/// The const parameters `g` declares.
fn consts(g: &Generics) -> Vec<Ident> {
    g.types.iter().filter(|p| g.is_const(p)).cloned().collect()
}

/// That only the built-in libraries can declare an intrinsic, written at
/// `at`.
pub(super) fn not_library(at: Span) -> Error {
    Error::ty(
        at,
        "only `core`, `alloc` and `std` can declare an intrinsic: what it does is what the \
         checker trusts",
    )
}

/// What reading and checking the libraries built into the compiler left,
/// which every program's checking starts from (see docs/14-packages.md):
/// their files, their items, with their paths resolved, and an empty crate
/// root, and what the checker knows of them.
///
/// Checking a program sees nothing of most of their bodies, which only
/// running or lowering it needs: their MIR, which operators were proved
/// not to panic, and that their borrows and proofs hold, which the tests
/// of the compiler check of these libraries, which are part of it. So
/// those are only typed (`Checker::only_typed`): for `check_typed`, and for
/// `check_lowered`, which checks in full those lowering reaches. `check`
/// has them all checked in full, from that, if it's ever asked for.
pub struct Libraries {
    pub sources: crate::source::Sources,
    pub prog: Program,
    /// What checking them left, with the bodies that a program's checking
    /// sees nothing of only typed. Behind a lock only as it has cells in
    /// it, which each program's checking clones.
    typed: std::sync::OnceLock<std::sync::Mutex<Checker>>,
    /// What checking them in full leaves.
    full: std::sync::OnceLock<std::sync::Mutex<Checker>>,
}

/// The libraries, read once, as they're the same for every program.
static LIBRARIES: std::sync::OnceLock<Libraries> = std::sync::OnceLock::new();

impl Libraries {
    /// The libraries, read and checked, `typed` (see `Libraries`) or not,
    /// as the tests check them.
    fn read(typing: bool) -> Libraries {
        let (sources, prog, cx) = check_libraries(typing);
        let (typed, full) = (std::sync::OnceLock::new(), std::sync::OnceLock::new());
        let _ = match typing {
            true => typed.set(std::sync::Mutex::new(cx)),
            false => full.set(std::sync::Mutex::new(cx)),
        };
        Libraries {
            sources,
            prog,
            typed,
            full,
        }
    }

    /// What checking them left, with bodies only typed (`typed`).
    fn typed(&self) -> &std::sync::Mutex<Checker> {
        self.typed.get_or_init(|| {
            let (_, prog, cx) = check_libraries(true);
            debug_assert_eq!(prog.next_id, self.prog.next_id, "the same libraries");
            std::sync::Mutex::new(cx)
        })
    }

    /// What checking them in full leaves (`full`): if they were checked
    /// typed first, as `libraries` checks them, that, with the bodies only
    /// typed checked in full.
    fn full(&self) -> &std::sync::Mutex<Checker> {
        self.full.get_or_init(|| {
            let mut cx = self.typed().lock().expect("never poisoned").clone();
            if let Err(e) = cx.finish_library_bodies(&self.prog) {
                panic!("the libraries don't check: {}", e.render_in(&self.sources));
            }
            share_notes(&mut cx);
            cx.keep_library_graphs();
            std::sync::Mutex::new(cx)
        })
    }
}

/// The libraries, read and checked, each against those before it: core
/// alone, then alloc. Only once, as they're the same for every program.
pub fn libraries() -> &'static Libraries {
    LIBRARIES.get_or_init(|| Libraries::read(true))
}

/// The libraries, read and checked, each against those before it, with
/// the bodies that a program's checking sees nothing of only typed if
/// `typing` (see `Libraries`).
fn check_libraries(typing: bool) -> (crate::source::Sources, Program, Checker) {
    let (mut sources, mut prog) = crate::load::empty();
    let mut cx = Checker::new();
    cx.typing_libraries = typing;
    for library in crate::load::LIBRARIES {
        let from = prog.counts();
        let checked = crate::load::library(&mut prog, &mut sources, library).and_then(|root| {
            // Before it's checked, so that its checking needn't look in
            // every body for functions and types declared there.
            prog.flat = std::sync::Arc::new(crate::ast::flat_fns(&prog));
            cx.package(&mut prog, root, from)
        });
        // Shared from here on: no copy made for checking the next one's
        // bodies at once copies them (`check/parallel.rs`).
        share_notes(&mut cx);
        if let Err(e) = checked {
            panic!(
                "the {} library doesn't check: {}",
                library.0,
                e.render_in(&sources)
            );
        }
    }
    cx.typing_libraries = false;
    // Its own business, as `check_files` says.
    cx.warnings.clear();
    share_notes(&mut cx);
    cx.keep_library_graphs();
    (sources, prog, cx)
}

/// Moves the notes `cx` has of its own to those of the libraries, shared by
/// every program's checking (`Info::library_notes`), which then copies
/// none of them.
fn share_notes(cx: &mut Checker) {
    let own = std::mem::take(&mut cx.info.own_notes);
    let mut notes = std::mem::take(&mut cx.info.library_notes);
    std::sync::Arc::make_mut(&mut notes).extend(own);
    cx.info.library_notes = notes;
}

/// Type-checks `prog`, adding any warnings to `warnings`, in source order.
/// Those found before an error are kept, and so is what was learned about
/// the program up to it. Resolving its paths first rewrites it, as
/// `check/modules.rs` says.
///
/// Its libraries are `libraries()`'s, as `load` reads them, so only the
/// program's packages are checked here, against what checking them left:
/// those it depends on, each against those before it, which are those it
/// depends on (see `load.rs`), then the crate root's.
pub fn check(prog: &mut Program, warnings: &mut Vec<Warning>) -> (Info, Result<(), Error>) {
    check_with(prog, warnings, LibraryBodies::All)
}

/// `check`, with the libraries' bodies that a program's checking sees
/// nothing of only typed (see `Libraries`): the same errors and warnings,
/// for checking a program alone, but not what running or lowering it
/// needs. Unless working out a const needs what one of those bodies does,
/// which it then checks in full.
pub fn check_typed(prog: &mut Program, warnings: &mut Vec<Warning>) -> (Info, Result<(), Error>) {
    check_with(prog, warnings, LibraryBodies::Typed)
}

/// `check_typed`, then, if it checks, `prog` lowered (`mono::lowered`):
/// what it makes is what `check` and lowering make, the libraries' bodies
/// it reaches each checked in full as lowering comes to it, and only those.
/// So what's run of them is checked as it was, and the rest are never
/// checked in full, which the compiler's tests do once for every program
/// (`libraries_check_the_same_every_way`). A program reaches a tenth of
/// them (`docs/120-reached-bodies.md`).
pub fn check_lowered(
    prog: &mut Program,
    warnings: &mut Vec<Warning>,
) -> (Info, Result<crate::mono::Executable, Error>) {
    let (mut cx, result) = check_in(libraries(), prog, warnings, LibraryBodies::Reached);
    let result = result.and_then(|()| {
        let lifted = crate::lift::lift_program(prog, &cx.info);
        // The program's consts, which may fail, and the libraries' written
        // as lengths, which every copy of a type with one needs at once;
        // the rest as lowering comes to them. Not those other programs'
        // lowering worked out (`LIBRARY_CONSTS`): what it finds of each
        // program is the same whatever was lowered before it.
        let lengths: HashSet<&String> = cx.info.lengths.values().collect();
        let which = cx.consts_to_work_out(|f| {
            !cx.modules.in_library(f.module) || lengths.contains(&f.symbol)
        });
        cx.work_out_sized(prog, &lifted, &which)?;
        let prog = &*prog;
        let mut finish = |cx: &mut Checker, needs: &crate::mono::Needs| {
            if let Err(e) = cx.finish_library_fns(prog, &needs.bodies) {
                unreachable!("the libraries don't check: {}", e.message);
            }
            let consts: Vec<String> = needs.consts.iter().cloned().collect();
            // A program's own were worked out as it was checked: these are
            // a library's, which never fail.
            if let Err(e) = cx.work_out(prog, &lifted, &consts) {
                unreachable!("a library's const fails: {}", e.message);
            }
        };
        // A type too big for memory may be made only at a copy's types, of
        // what's called only for what it proves too: that a slice's length
        // fits an `isize` rests on it (lemma B4 of docs/139-by.md). What
        // runs is then lowered without those.
        let mut lower = |roots: Option<Vec<String>>| {
            let mut made = |unrun| {
                let roots = roots.clone();
                crate::mono::lowered(&lifted, &mut cx, |cx| &cx.info, &mut finish, roots, unrun)
            };
            let exe = made(Unrun::Kept);
            crate::size::too_big(&exe)?;
            Ok::<_, Error>(match exe.has_unrun() {
                true => made(Unrun::Left),
                false => exe,
            })
        };
        let exe = lower(None)?;
        // The kernels of each package whose PTX it wants are lowered on
        // their own as it's built (`crate::gpu::ptx`), and may reach what
        // the rest doesn't: what they reach is checked in full here.
        for package in crate::gpu::wanted(&exe).into_keys() {
            lower(Some(crate::gpu::kernels_of(prog, &lifted, package)))?;
        }
        Ok(exe)
    });
    (cx.info, result)
}

/// How much of the libraries' bodies is checked in full for checking a
/// program (see `Libraries`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LibraryBodies {
    /// All of them: `check`.
    All,
    /// Those a program's checking sees something of: `check_typed`.
    Typed,
    /// Those, and those lowering it reaches: `check_lowered`.
    Reached,
}

/// A copy of what checking the libraries left (`checker`, their `full` or
/// their `typed`), for checking a program to go on from.
///
/// From the one behind the lock if no other thread holds it, as a process
/// that checks on one thread always finds it. Else from one of the copies
/// of it kept here, taken out for as long as copying it takes and made if
/// there's none left: so threads checking many programs at once, as the
/// compiler's tests do, copy at once, each from its own, and as many are
/// made as ever copy at once. Kept here and not by each thread, as a
/// program may be checked on a thread started for it alone. Nothing writes
/// to the one behind the lock, so a copy of it never falls behind.
fn start(checker: &std::sync::Mutex<Checker>, full: bool) -> Checker {
    static COPIES: [std::sync::Mutex<Vec<Checker>>; 2] = [
        std::sync::Mutex::new(Vec::new()),
        std::sync::Mutex::new(Vec::new()),
    ];
    match checker.try_lock() {
        Ok(cx) => return cx.clone(),
        Err(std::sync::TryLockError::WouldBlock) => {}
        Err(std::sync::TryLockError::Poisoned(_)) => panic!("never poisoned"),
    }
    let copies = &COPIES[usize::from(full)];
    let kept = copies.lock().expect("never poisoned").pop();
    let copy = kept.unwrap_or_else(|| checker.lock().expect("never poisoned").clone());
    let cx = copy.clone();
    copies.lock().expect("never poisoned").push(copy);
    cx
}

/// `check`, or `check_typed`, as `bodies` says.
fn check_with(
    prog: &mut Program,
    warnings: &mut Vec<Warning>,
    bodies: LibraryBodies,
) -> (Info, Result<(), Error>) {
    check_against(libraries(), prog, warnings, bodies)
}

/// `check_with`, against `libraries`, which are `libraries()` but for the
/// tests: the same libraries, read and checked again.
fn check_against(
    libraries: &Libraries,
    prog: &mut Program,
    warnings: &mut Vec<Warning>,
    bodies: LibraryBodies,
) -> (Info, Result<(), Error>) {
    let (cx, result) = check_in(libraries, prog, warnings, bodies);
    (cx.info, result)
}

/// `check_against`, with what the checker was left with.
fn check_in(
    libraries: &Libraries,
    prog: &mut Program,
    warnings: &mut Vec<Warning>,
    bodies: LibraryBodies,
) -> (Checker, Result<(), Error>) {
    let full = bodies == LibraryBodies::All;
    let checker = match full {
        true => libraries.full(),
        false => libraries.typed(),
    };
    let mut cx = start(checker, full);
    cx.bodies = test_bodies();
    let packages = match prog.packages.is_empty() {
        // A program put together by hand, not by `load`.
        true => vec![(ROOT, libraries.prog.counts())],
        false => prog.packages.iter().map(|p| (p.root, p.from)).collect(),
    };
    let mut result = Ok(());
    for (i, &(root, from)) in packages.iter().enumerate() {
        // Each package is read before those after it are, but checked as
        // if they weren't yet: its passes are over what's after `from`.
        let rest = packages.get(i + 1).map(|&(_, to)| prog.split_off(to));
        result = cx.package(prog, root, from);
        if let Some(rest) = rest {
            prog.append(rest);
        }
        if result.is_err() {
            break;
        }
    }
    if let Err(e) = &mut result {
        import_fix(prog, &cx.modules, e);
    }
    cx.info.types = cx.defs.types.clone();
    let lib_types = cx.types.iter().map(|t| (&t.symbol, t.module));
    let lib_fns = cx.fns.iter().map(|f| (&f.symbol, f.module));
    cx.info.library_symbols = lib_types
        .chain(lib_fns)
        .filter(|&(_, m)| cx.modules.in_library(m) || cx.modules.in_dependency(m))
        .map(|(s, _)| s.clone())
        .collect();
    // What the interpreter checks of each call: its free theorems.
    cx.info.measures.free = cx.free_table();
    // Which measures are traits', and which depend on the type they're of,
    // which monomorphisation finds each copy of (docs/86-trait-contracts.md).
    cx.measure_tables();
    cx.bodies_into_info();
    // Resolving can fail before every function has a symbol.
    cx.info.lengths = (cx.modules.lengths.iter())
        .filter_map(|(&id, &(i, _))| Some((id, cx.fn_symbols.get(i)?.clone())))
        .collect();
    // Once it all checks, what each const is (see `crate::consts`). Of a
    // check alone, the program's: what a library's are matters only to
    // running a program, and they never fail; those the program's need
    // are worked out as they're needed. Of a check for running it, every
    // one. For lowering it as it's checked, `check_lowered` works them out.
    if result.is_ok() && bodies != LibraryBodies::Reached {
        let full = bodies == LibraryBodies::All;
        if full {
            let kept = LIBRARY_CONSTS.lock().expect("never poisoned");
            for (symbol, (value, body)) in kept.iter() {
                cx.info.const_values.insert(symbol.clone(), value.clone());
                cx.info
                    .mir
                    .insert(crate::mir::Key::Fn(symbol.clone()), body.clone());
            }
        }
        let which = cx.consts_to_work_out(|f| full || !cx.modules.in_library(f.module));
        let lifted = (!which.is_empty()).then(|| crate::lift::lift_program(prog, &cx.info));
        let lifted = lifted.as_ref().unwrap_or(prog);
        result = cx.work_out_sized(prog, lifted, &which);
        if full && result.is_ok() {
            cx.keep_library_consts();
        }
    }
    cx.warnings.sort_by_key(|w| w.span.start);
    warnings.append(&mut cx.warnings);
    prog.next_id = cx.next_id;
    (cx, result)
}

/// The values of the libraries' consts, by symbol, as a program's checking
/// in full has worked them out, with the MIR bodies that give them (see
/// `crate::consts`): each program's would be the same.
type LibraryConsts =
    std::collections::BTreeMap<String, (crate::consts::Value, std::sync::Arc<crate::mir::Body>)>;
static LIBRARY_CONSTS: std::sync::Mutex<LibraryConsts> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Adds to `e`, if it's that a type is unknown that a library has, a fix
/// that imports it, into the innermost module of the program around it:
/// `use alloc::boxed::Box;` for `Box`, which isn't in the prelude.
fn import_fix(prog: &Program, modules: &modules::Modules, e: &mut Error) {
    let Some(name) = (e.message.strip_prefix("unknown type `"))
        .and_then(|rest| rest.strip_suffix('`'))
        .map(str::to_string)
    else {
        return;
    };
    let Some(path) = modules.library_type(&name) else {
        return;
    };
    let around = |s: Span| s.start <= e.span.start && e.span.end <= s.end;
    let Some(m) = (0..prog.mods.len())
        .filter(|&m| !modules.in_library(m) && around(prog.mods[m].span))
        .min_by_key(|&m| prog.mods[m].span.end - prog.mods[m].span.start)
    else {
        return;
    };
    e.message
        .push_str(&format!("; import it with `use {path};`"));
    e.fixes.push(Fix::new(
        format!("import `{name}`"),
        vec![crate::error::Edit::insert(
            modules.ends[m],
            format!("\nuse {path};\n"),
        )],
    ));
}

/// Checks that there's a `main`, and that it takes at most one parameter,
/// which `Checker::main_signature` checks is the `std::Os`.
fn check_main(prog: &Program) -> Result<(), Error> {
    match prog
        .fns
        .iter()
        .find(|f| f.module == ROOT && f.name.name == "main" && !f.is_const())
    {
        None => {
            let start = prog.mods[ROOT].span.start;
            let at = Span::new(start, start);
            Err(Error::ty(at, "program has no `main` function"))
        }
        Some(main) if main.params.len() > 1 => Err(Error::ty(
            main.params[1].name.span,
            "`main` takes nothing, or the `std::Os`, as `fn main(os: Os)`",
        )),
        // Its obligations would be its caller's to keep, and nothing calls
        // it: they'd be kept by no one.
        Some(main)
            if let Some(e) = main
                .effects
                .iter()
                .flat_map(|e| &e.items)
                .find(|e| matches!(&e.kind, EffectKind::Named(n) if n.name == "unsafe")) =>
        {
            Err(Error::ty(
                e.span,
                "`main` can't say `with unsafe`: nothing calls it to keep its obligations",
            ))
        }
        Some(_) => Ok(()),
    }
}

/// A `#[test]` function, as checking its signature found it.
#[derive(Debug, Clone)]
struct TestFn {
    fn_id: FnId,
    symbol: String,
    /// Its name, where it's declared.
    span: Span,
    panics: bool,
    error: Option<Type>,
}

/// A variable in the local context Γ.
#[derive(Debug, Clone)]
struct Local {
    name: String,
    ty: Type,
    /// Declared `mut`?
    mutable: bool,
    /// From the `mut` to the name, if it's `mut`.
    mut_span: Option<Span>,
    /// Bound by reference by match ergonomics, and if so, `&mut`?
    by_ref: Option<bool>,
    /// Where it's bound: one place, or one per alternative of an or-pattern.
    sites: Vec<Site>,
    /// Whether anything has read it, for the unused-variable warning.
    used: bool,
}

/// Where a variable is bound. `shorthand` is for a struct pattern's `P { x }`,
/// which is short for `P { x: x }`, or `P { mut x }`, for `P { x: mut x }`:
/// where the field's pattern starts, at the `mut` of one.
#[derive(Debug, Clone, Copy)]
struct Site {
    span: Span,
    /// The binding pattern, or the parameter's name.
    node: NodeId,
    shorthand: Option<usize>,
}

impl Local {
    fn new(name: &str, ty: Type, span: Span, node: NodeId) -> Local {
        Local {
            name: name.to_string(),
            ty,
            mutable: false,
            mut_span: None,
            by_ref: None,
            sites: vec![Site {
                span,
                node,
                shorthand: None,
            }],
            used: false,
        }
    }

    /// What a `match` arm's guard sees of it, bound by the arm's pattern:
    /// the same variable, to read, as through a `&` (lemma G1 of
    /// docs/129-guards.md). One bound by `&mut` is a `&` there, as what
    /// it points to can't change while the guard looks.
    fn in_guard(&self) -> Local {
        let mut l = self.clone();
        l.mutable = false;
        l.mut_span = None;
        l.used = false;
        if let (Some(true), Type::Ref(r, true, inner)) = (l.by_ref, &l.ty) {
            l.ty = Type::Ref(r.clone(), false, inner.clone());
            l.by_ref = Some(false);
        }
        l
    }

    /// Its id: the node where its name is first bound (see `typed`).
    fn id(&self) -> NodeId {
        self.sites[0].node
    }

    /// Where its name is first bound.
    fn def(&self) -> Span {
        self.sites[0].span
    }

    /// A parameter.
    fn param(name: &Ident, ty: Type) -> Local {
        Local::new(&name.name, ty, name.span, name.id)
    }
}

/// "1 field", "2 fields".
fn plural(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// Where the ids of the nodes made up checking a package's bodies are
/// (`Checker::own_body`): `BODY_IDS` of them for each function, by its
/// place in `Program::all_fns`, which are its own whatever order bodies
/// are checked in, as `check/parallel.rs` needs. A body that needs more
/// takes them from `Checker::next_id`, which it can't do there.
const BODY_IDS: u32 = 1 << 12;

/// The ids of the nodes made up checking the body of function `i` of
/// `Program::all_fns`, as `BODY_IDS` says: from `3 << 30` on, past the
/// parsed nodes' and those of `LIBRARY_IDS`.
fn body_ids(i: usize) -> Option<(u32, u32)> {
    let start = (3u64 << 30) + i as u64 * u64::from(BODY_IDS);
    let end = start + u64::from(BODY_IDS);
    Some((u32::try_from(start).ok()?, u32::try_from(end).ok()?))
}

/// A function whose body panics as it's checked, for the tests of what
/// checking does with a panic (`check/parallel.rs`).
#[cfg(test)]
pub(crate) const PANICS: &str = "panics_as_its_checked";

/// A function with no ids of its own for the nodes its body makes up, which
/// takes them from the counter: checking at once then checks the package's
/// bodies one at a time (`check/parallel.rs`), as a test asks.
#[cfg(test)]
pub(crate) const MINTS: &str = "makes_up_nodes_from_the_counter";

/// Where the ids of the nodes made up checking library bodies late start
/// (`Checker::finish_library_bodies`), in the libraries' checking: past any
/// program's, which go on from the libraries' parsed nodes'.
const LIBRARY_IDS: u32 = 1 << 31;

/// How a package's bodies are checked: one at a time in order; at once,
/// on as many threads; or at once, on one thread, which checks them in
/// reverse order where what they need allows (see `check/parallel.rs`).
/// What's found is the same, which the tests check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "the tests say how"))]
pub(crate) enum Bodies {
    InOrder,
    AtOnce(usize),
    Reversed,
}

#[cfg(test)]
thread_local! {
    /// How the bodies of the packages checked on this thread are, if the
    /// test says.
    pub(crate) static BODIES: std::cell::Cell<Option<Bodies>> = const { std::cell::Cell::new(None) };
    /// If the test says to try them: of the proofs a walk with guesses
    /// didn't try, as they failed in the walk before it (`Guesses::failed`),
    /// how many were tried on this thread, and how many of those were
    /// proved, which none should be.
    pub(crate) static RETRIED: std::cell::Cell<Option<(usize, usize)>> = const { std::cell::Cell::new(None) };
    /// If the test says to look: how many times the checks against
    /// polymorphic recursion went through a graph on this thread with the
    /// libraries' kept (`keep_library_graphs`), and how what they found
    /// differed from what they find of all of each, worked out again.
    pub(crate) static GRAPHS: std::cell::RefCell<Option<(usize, Vec<String>)>> = const { std::cell::RefCell::new(None) };
}

/// How the tests running on this thread say bodies are checked, if they do.
fn test_bodies() -> Option<Bodies> {
    #[cfg(test)]
    return BODIES.get();
    #[cfg(not(test))]
    None
}

/// What `Checker::scratch` keeps.
struct Scratch {
    here: Span,
    current: Option<FnId>,
    ret: Option<Type>,
    lifetimes: Vec<String>,
    type_params: crate::types::Params,
    self_ty: Option<Type>,
    module: usize,
    in_trait_method: bool,
    in_trait_impl: bool,
    in_discard: bool,
    pred_owner: Option<FnId>,
    diverges: Option<Span>,
    const_decls: Vec<Ident>,
    effect_bounds: Vec<(Type, Type)>,
    env: Vec<crate::traits::Pred>,
    local: Vec<(Type, Type)>,
    vars: usize,
}

/// Where a package's own things start, which `package_passes` sets as it
/// goes into it (see the `Checker` fields of the same names).
#[derive(Clone, Copy)]
struct PackageContext {
    from: Counts,
    leaves_from: usize,
    imports_from: usize,
    refs_from: usize,
    impls_from: usize,
    package: usize,
    spans_from: usize,
}

#[derive(Clone)]
pub(crate) struct Checker {
    /// The ids left of those of the body being checked, `.0` up to `.1`,
    /// if it's one of a package's (`own_body`).
    body_ids: Option<(u32, u32)>,
    /// `Program::next_id`, while checking: the nodes the checker makes up
    /// take ids from it, and the program's goes on from where it got to.
    next_id: u32,
    /// What the packages before the one being checked have, which it comes
    /// after: its own items are the rest (see `Counts`).
    from: Counts,
    /// Where its `use`s' names start in `modules.leaf_items`.
    leaves_from: usize,
    /// Where its `use`s start in `modules.imports`.
    imports_from: usize,
    /// Where its paths' modules start in `modules.module_refs`.
    refs_from: usize,
    /// How many blocks have declared types so far (see `names`).
    blocks: usize,
    /// Where the package being checked has its impls in `traits.impls`:
    /// those before are the packages' before it, which were checked
    /// against everything they could be checked against.
    impls_from: usize,
    /// The root module of the package being checked: what's its own, for
    /// what coherence may take as known (`Knowable::Owned`).
    package: usize,
    /// Where the package being checked starts in the sources: its spans
    /// are after, as each package is read after those before it.
    spans_from: usize,
    /// What every struct and enum is made of, by symbol.
    adts: Adts,
    /// How many lifetime and type arguments each struct and enum takes, by
    /// symbol.
    arities: HashMap<String, (usize, Vec<crate::ast::ArgKind>)>,
    /// What each type alias stands for, by symbol.
    aliases: HashMap<String, std::sync::Arc<AliasDef>>,
    /// Every struct and enum, top-level and local, in the order of
    /// `Program::all_types`.
    types: Vec<TypeDef>,
    /// What each name in a type refers to, by its node (see `names.rs`).
    type_names: HashMap<NodeId, Scoped>,
    /// The symbol of every function, by `FnId`.
    fn_symbols: Vec<String>,
    /// Every function, top-level and nested, by `FnId`: each shared with
    /// the copies of the checker, the libraries' with every program's
    /// checking, until one changes it.
    fns: Vec<std::sync::Arc<FnDef>>,
    /// The `FnId` of each function in `fns`, by its symbol.
    fn_index: HashMap<String, usize>,
    /// Each nested function's id, by the node of its name.
    nested_ids: HashMap<NodeId, FnId>,
    /// The functions in scope, as a stack: those of each block around what's
    /// being checked that declares any. With those of its module and the
    /// built-ins, the global part of the context Γ (see `scope.rs`).
    scopes: Vec<FnScope>,
    /// Which item each path names, and what's in scope in each module (see
    /// `modules.rs`).
    modules: modules::Modules,
    /// The module of what's being checked.
    module: usize,
    /// The function being checked.
    current: Option<FnId>,
    /// The type parameters of the function being checked.
    type_params: crate::types::Params,
    /// Its const parameters, and its impl's, as declared: what a use of
    /// one as a value refers to.
    const_decls: Vec<Ident>,
    /// Its lifetime parameters, elided ones too.
    lifetimes: Vec<String>,
    /// What the borrow checker needs to know about the body being checked,
    /// and the functions nested in it: by its nodes, so of it alone. Each
    /// top-level body starts with what the measures' bodies left
    /// (`fn_body`).
    typed: Typed,
    /// The measure calls of the body being checked whose receivers' types
    /// `info.measures.recv` has, as they were known when each was typed:
    /// worked out once the body's checked.
    recvs: Vec<NodeId>,
    /// What `typed` has of the measures' bodies, which the logic reads
    /// wherever a measure is used.
    measure_typed: Typed,
    /// How to check a package's bodies, if not as `check/parallel.rs`
    /// finds they're worth: for the tests.
    bodies: Option<Bodies>,
    /// The closures in the function being checked whose captures, or the
    /// lifetimes of whose results, are worked out at its end (see
    /// `closures`), innermost first.
    closures: Vec<closures::Pending>,
    /// Why each closure implements only the `Fn` traits it does, by
    /// symbol, for messages: "it moves `b` out".
    closure_why: HashMap<String, String>,
    /// The calls in the function being checked of what isn't a function
    /// type, with the callee's type, and where: how each gets at what it
    /// calls is worked out at its end (`Checker::settle_calls`).
    calls: Vec<(NodeId, Type, Span)>,
    /// The local part of the context Γ, as a stack. Entering a scope pushes,
    /// leaving truncates (see `end_scope`). Searching from the top makes inner
    /// `let`s shadow outer ones.
    locals: Vec<Local>,
    /// Where the function being checked has its locals from. Those below
    /// are of functions it's nested in, which it can't capture.
    barrier: usize,
    /// How to fix a capture by the nested function being checked, if
    /// there's a way, and the index of the first local it works for.
    closure_fix: Option<(usize, Fix)>,
    /// Every type variable, indexed by `Type::Var`'s number.
    vars: Vec<Var>,
    /// Every trait and impl, the built-in ones too.
    traits: Traits,
    /// Where each impl of the program is in `traits.impls`.
    impl_ids: Vec<usize>,
    /// Each method's id, by the node of its name.
    method_ids: HashMap<NodeId, FnId>,
    /// Whether each function, by `FnId`, takes `self`: a method that does.
    receivers: Vec<bool>,
    /// What `Self` is in the function being checked: the type of the impl
    /// it's in, or in a trait, `Self` as a type parameter.
    self_ty: Option<Type>,
    /// Obligations whose types weren't fully known yet when they came up,
    /// like `==` on a value of a type to be inferred. Proved once the
    /// function's types are.
    obligations: Vec<traits::Obligation>,
    /// Unused variables warned about, by index in `warnings`, with their
    /// types: once those are known, one that isn't `Discard` gets no fix
    /// to rename it, which wouldn't help (see `settle_unused`).
    unused: Vec<(usize, Type)>,
    /// What each function checked so far refers to, by `FnId`.
    uses: Vec<Uses>,
    warnings: Vec<Warning>,
    /// Where things are declared, for `info`.
    defs: Defs,
    /// What's been learned about the program.
    info: Info,
    /// Uses of generic things in the function being checked, with type
    /// arguments that may still have variables in them, and where each
    /// is. `finish_notes` moves them to `info`, and the spans to
    /// `instance_at`.
    pending: Vec<(NodeId, Span, Instance)>,
    /// The comparisons `<`, `<=`, `>` and `>=` in the function being
    /// checked, by node, with the type of what they compare: `Ord` calls,
    /// unless that turns out to be an integer type.
    compares: HashMap<NodeId, Type>,
    /// The comparisons `==` and `!=`, by node, with the type of what they
    /// compare: `Eq` calls, unless that turns out to be a floating-point
    /// type, which IEEE's `==` compares (docs/101-floats.md).
    equalities: HashMap<NodeId, Type>,
    /// Where each use in `info.instances` is, by its node: what function
    /// it's in is worked out from that (`no_polymorphic_recursion`).
    instance_at: HashMap<NodeId, Span>,
    /// What a `return` in the code being checked returns from: the type of
    /// the function's or closure's result. `None` in a closure whose result
    /// type is still to be inferred, until a `return` needs it.
    ret: Option<Type>,
    /// The loops around the code being checked, innermost last, up to the
    /// function's start: what a `break` or `continue` there goes to.
    loops: Vec<Target>,
    /// Whether the code checked so far, in the function being checked,
    /// certainly never gets to what comes next, *diverges*: it returns,
    /// breaks out, or loops forever on every path. With where. See
    /// `block`.
    diverges: Option<Span>,
    /// The types a `!` was wanted as while they were still unknown. Those
    /// that nothing else decides by the end of the function are `!`.
    diverging: Vec<Type>,
    /// The trait of each projection written, by its node, as it's worked
    /// out while resolving types (see `Info::projections`).
    proj_traits: std::cell::RefCell<HashMap<NodeId, String>>,
    /// What each `F::e` written is, by its node, as it's worked out while
    /// resolving types (see `Info::written_calls`).
    written_calls: std::cell::RefCell<HashMap<NodeId, Type>>,
    /// Each body's MIR, once the borrow checker has checked it, for
    /// running (see `Info::mir`).
    pub(crate) mir: std::cell::RefCell<HashMap<crate::mir::Key, std::sync::Arc<crate::mir::Body>>>,
    /// The MIR of the function being checked, and of its closures, once
    /// the borrow checker has checked it, but before its effects are
    /// settled: kept in `mir` once they are (`Checker::keep_mir`).
    pub(crate) fresh_mir: std::cell::RefCell<Vec<(crate::mir::Key, crate::mir::Body)>>,
    /// The same bodies as the borrow checker built them, before drops are
    /// elaborated, with their `Notes`: for the refinement checker.
    pub(crate) refine_mir:
        std::cell::RefCell<Vec<(crate::mir::Key, crate::mir::Body, crate::mir::Notes)>>,
    /// Whether impls are being collected: then what a projection on a type
    /// that isn't a parameter stands for isn't known yet, nor whether the
    /// type implements the trait, which `check_impls` sees to.
    collecting: bool,
    /// Where the expression being checked is, for the goals it makes.
    here: Span,
    /// Projections on types not known yet, each waiting for its type to
    /// be, with what it must turn out to be (see `settle`).
    goals: Vec<Goal>,
    /// The symbol of each opaque type, `impl Tr` in a return type, by the
    /// node it's written as.
    opaque_at: HashMap<NodeId, String>,
    /// The function whose signature is being worked out, by symbol and
    /// name: what owns the opaque types in it.
    sig_owner: (String, String),
    /// The type of the impl whose method's signature is being checked, if
    /// it's one: what `Self` is in it.
    sig_self: Option<Type>,
    /// While resolving the signature of an impl's method, whether the
    /// impl is of `DiscardWhen`, whose `discard`'s `self` is refined (see
    /// `modules::Rewrite::discard_when`).
    sig_discard_when: bool,
    /// The trait whose method's signature is being checked, if it's one,
    /// its visibility, as its refinements are seen as far as the trait, and
    /// whether the method has a body, a default.
    sig_trait: Option<(String, Vis, bool)>,
    /// What has effects in the body being checked, the function's or a
    /// closure's (see `effects`).
    effect_sites: Vec<effects::Site>,
    /// Why an operator could not be proved total, at its effect site.
    proof_failures: HashMap<Span, refine::ProofFailure>,
    /// The refinements that couldn't be proved, in the order they were
    /// found: checking goes on as if they had been (`Walk::failed`).
    proof_errors: Vec<Error>,
    /// The warnings, by index, that are said only if no proof failed
    /// before them, which `body_effects` gives: a thread checking bodies at
    /// once doesn't know whether one failed in a body before in the order,
    /// and the replay drops them if one did (`check/parallel.rs`).
    unless_failed: Vec<usize>,
    /// Calls of `Result`'s methods for an `Err`, with the error type, to
    /// see once it's solved whether there can be one (see
    /// `lints::unwrap_infallible`).
    unwraps: Vec<(lints::Unwrap, Type)>,
    /// Statements `e;`, with the type of `e`, to see once it's solved
    /// whether an error is thrown away with it (see
    /// `lints::unused_results`).
    dropped: Vec<(Span, Type)>,
    /// What must hold of effect sets once the function's variables are
    /// solved.
    withins: Vec<effects::Within>,
    /// What the bounds of the function being checked say its associated
    /// effects are at most (`Scheme::effect_bounds`).
    effect_bounds: Vec<(Type, Type)>,
    /// The `unsafe` blocks in the body being checked.
    unsafe_blocks: Vec<Span>,
    /// The effects of each site in an `unsafe` block, by the block, to
    /// tell which have something unsafe in them.
    unsafe_uses: Vec<(Span, Type)>,
    /// Where the closure is whose effects each effect variable is, by its
    /// number, for messages.
    effect_owners: HashMap<u32, Span>,
    /// The variables that stand for effect sets.
    effect_vars: HashSet<u32>,
    /// Is the function being checked a method of an impl of a trait?
    in_trait_impl: bool,
    /// Is it a method of a trait or of a trait's impl, whose effects the
    /// trait says, so never inferred (`infer::infers`)?
    in_trait_method: bool,
    /// Is the body being checked an impl's own `discard`? Then `self`, at
    /// its end, is dropped part by part (lemma D3 of
    /// docs/20-destructors.md).
    pub(crate) in_discard: bool,
    /// The refinements in each function's signature that has any, by
    /// symbol (see `refine`).
    refined: HashMap<String, refine::RefinedSig>,
    /// The effects each function says it has only where a bound doesn't
    /// hold, `panic unless T: Trait`, by symbol
    /// (docs/92-where-a-bound-holds.md).
    unless: HashMap<String, Vec<refine::Unless>>,
    /// What the walks of the function being checked under each of those
    /// bounds found (`Checker::scenario_walks`), for `body_effects`.
    scenarios: Vec<refine::Scenario>,
    /// The effects of the function being walked that the walk is to find
    /// can't happen, under the bound it's walked under.
    scenario_atoms: Vec<Type>,
    /// What each law promises at calls of the method it's of, by the
    /// symbol of the function called: the trait's method, or an impl's
    /// (docs/88-iterator-laws.md).
    law_posts: HashMap<String, Vec<refine::LawPost>>,
    /// The laws each impl's method keeps, by its symbol, with the bounds
    /// of the impl of the law's trait each is for.
    law_checks: HashMap<String, Vec<refine::LawCheck>>,
    /// The measures of traits the predicates of bodies call of types with
    /// closures in them, found before the closures' captures were known:
    /// the function, the type, which must implement the trait, and where
    /// it's called (`Checker::trait_measure`), checked with the function's
    /// refinements.
    measure_bounds: std::cell::RefCell<Vec<(scope::FnId, Type, String, Span)>>,
    /// What the refinement logic knows each const's value is, by symbol,
    /// if it worked it out from its initializer (see `refine::Known`).
    const_values: HashMap<String, refine::Known>,
    /// The refinements of each struct's fields that has any, by symbol.
    field_refined: HashMap<String, refine::RefinedFields>,
    /// The refinements of each enum's variants' fields that has any, by
    /// symbol.
    variant_refined: HashMap<String, refine::RefinedVariants>,
    /// The variants used as values, by the node of the closure each was
    /// made (`Checker::variant_values`), which the checker makes a function
    /// (`Checker::variant_value`).
    variant_values: HashMap<NodeId, variants::VariantValue>,
    /// The refinement of each refined `let`'s variable, by id.
    refined_lets: HashMap<NodeId, refine::Refinement>,
    /// The parameters, of functions and closures, declared with
    /// refinements, by id: a closure captures them whole if it changes
    /// them (`Checker::capture_places`).
    refined_params: HashSet<NodeId>,
    /// The parameters of functions, by id, each with whether it's declared
    /// `mut`. Nothing assigns one that isn't, so what's declared behind
    /// it, if it's a reference, is what its type says, and a closure
    /// changing a field through it captures the field (lemma E1 of
    /// docs/77-method-captures.md).
    fn_params: HashMap<NodeId, bool>,
    /// The parameters of closures, by id. What's declared of one is what
    /// the call it's given to gives it, which only the refinement checker
    /// knows, so a closure in its body that changes a place in it captures
    /// it whole (K2b of docs/79-what-a-capture-splits.md).
    lambda_params: HashSet<NodeId>,
    /// What each name in a refinement's predicate is, by node.
    pred_names: HashMap<NodeId, refine::PredName>,
    /// The predicates written out of an alias, by node: which alias, whose
    /// module their names mean what they do in (see `check/written.rs`).
    alias_preds: HashMap<NodeId, written::Origin>,
    /// The names in predicates written out of an alias that stand for what
    /// its const parameters were given, by node.
    pred_fixed: HashMap<NodeId, written::Fixed>,
    /// Each node of a predicate written out, with the node it's a copy of,
    /// whose path, if it's one, the modules pass resolved.
    copied: HashMap<NodeId, NodeId>,
    /// While a copy of a predicate is checked: which notes nothing, as
    /// what it's a copy of is where it's written (`Checker::note`).
    copy_notes: bool,
    /// The measures, by symbol (see docs/21-measures.md).
    measures: HashMap<String, refine::Measure>,
    /// The measure each `x.m()` in a refinement's predicate is, by node,
    /// with how many `*`s it's through.
    pred_measures: HashMap<NodeId, (String, usize)>,
    /// The field each `x.f` in a refinement's predicate is, by node: how
    /// many `*`s it's through, and its index.
    pred_fields: HashMap<NodeId, (usize, usize)>,
    /// While a signature's or a field's refinements are checked: how far
    /// what it's part of is seen, which a field it names must be seen at
    /// least as far as, and what to say of one that isn't ("`f` is
    /// exported, but its refinement names").
    pred_reach: Option<(String, Level)>,
    /// What the refinement being checked is of, if it's checked more than
    /// once, so it can't name what's behind a `&mut`, which can change in
    /// between: "a result", say.
    pred_again: Option<&'static str>,
    /// In a postcondition (`ensures`, or a result's refinement), which
    /// it is, which parameters are call-scoped `&mut`s, whose values at
    /// return it can name (see `refine::call_scoped`), and which are
    /// lend-framed, of whose values at return it can name the measures free
    /// in the type parameters given (see `refine::lend_framed`).
    pred_post: Option<(&'static str, Vec<bool>, refine::Framed)>,
    /// Inside `old(..)` in a postcondition.
    pred_in_old: bool,
    /// In a loop's invariant, not a refinement: what messages call it.
    pred_invariant: bool,
    /// In a struct's field's refinement, the struct's type parameters:
    /// where a refinement can end `where I: Trait`
    /// (docs/93-invariants-where.md).
    field_where: Option<crate::types::Params>,
    /// The bounds the walk of a body couldn't prove, that refinements of
    /// the fields of structs it's of hang on, each with which field's:
    /// the body is walked again under each (`Checker::scenario_walks`).
    field_asks: std::cell::RefCell<Vec<refine::FieldAsk>>,
    /// The refinements to check once every impl is collected.
    pending_refined: Vec<refine::Pending>,
    /// The function whose refinement is being checked, which uses the
    /// measures it names; `None` for a struct's.
    pred_owner: Option<FnId>,
    /// The measures structs' refinements name, which aren't dead code.
    kept_measures: Vec<FnId>,
    /// The integer literals of the function being checked, in expressions
    /// and patterns, each to be checked to fit in its type once that's
    /// known (`Checker::literals`).
    literals: Vec<Literal>,
    /// The type of what each `!` of the function works on, with where it
    /// is, of those not known when it was checked (`Checker::nots`).
    nots: Vec<(Type, Span)>,
    /// The functions whose effects are being inferred, by `FnId`, whose
    /// group's bodies aren't all checked yet (see `check/infer.rs`).
    inferring: HashSet<usize>,
    /// Whether the libraries' bodies that nothing a program's checking sees
    /// are only typed, not checked in full (`Checker::only_typed`): when
    /// the libraries are checked for `check_typed`.
    typing_libraries: bool,
    /// The library functions whose bodies were only typed, by `FnId`, in
    /// the order they were: `finish_library_bodies` checks them in full.
    typed_only: Vec<usize>,
    /// Of `typed_only`, those not even typed, as they have no type
    /// parameters (`fn_body`).
    untyped: Vec<usize>,
    /// What `package_passes` set for each package checked, by its root
    /// module: so a library body can be checked in full later, as if then.
    package_contexts: Vec<(usize, PackageContext)>,
    /// Every package's tests so far, and where the one being checked's
    /// start.
    tests: Vec<TestFn>,
    tests_from: usize,
    /// The functions of the package being checked that blame their
    /// callers, with where each one's `#[blame_caller]` is: each must be
    /// able to abort, which only its effects, once inferred, say.
    blaming: Vec<(FnId, Span)>,
    /// The `extern fn`s of the package being checked (docs/40-extern.md).
    externs: Vec<externs::ExternFn>,
    /// The kernels of the package being checked (docs/114-kernels.md).
    kernels: Vec<kernels::KernelFn>,
    /// The sites of the body of each of them that's checked, kept for
    /// working out its effects with its group's.
    infer_sites: HashMap<usize, Vec<effects::Site>>,
    /// The sites in holes of format strings, with their effects as far as
    /// they're known at the end of their bodies, for `format_hole_effects`
    /// once every function's effects are (`hole_effects`).
    hole_sites: Vec<effects::Site>,
    /// What the walks found of the calls of functions that say what they
    /// end by, of the package's, in those that do (`ends::Descent`).
    descents: Vec<ends::Descent>,
    /// The functions of groups whose effects wait for another's.
    waiting: Vec<FnId>,
    /// What waits for effects being inferred to be known.
    deferred: Vec<effects::Deferred>,
    /// The effects inferred for each function, by symbol, at its own
    /// parameters.
    inferred: HashMap<String, Type>,
    /// Why each inferred function has each of its effects.
    witnesses: HashMap<(String, Type), infer::Witness>,
    /// What the checks against polymorphic recursion found of the
    /// libraries, once they're checked (`keep_library_graphs`), which a
    /// program's add to.
    library_graphs: Option<std::sync::Arc<traits::LibraryGraphs>>,
}

/// A projection `proj`, `<T as Tr>::Item`, whose type `T` isn't known yet,
/// so that what it stands for isn't, which must turn out to be `is`, for
/// what's at `span`. Working it out only ever goes forward, from `T` to
/// what it stands for, as different types can have the same: `T` is never
/// inferred from it (see `unify`).
#[derive(Debug, Clone)]
pub(super) struct Goal {
    proj: Type,
    is: Type,
    span: Span,
    /// What needs it to be `is`, if something said so: an equality bound
    /// of what's named this.
    who: Option<String>,
}

/// An integer literal, `value`, written at `span`, of type `ty`: in an
/// expression or a pattern. `-` of one is one too, so that the least `i8`
/// can be written `-128`. Or a floating-point one, if `float` holds its
/// text: then it's checked to be finite in its type (docs/101-floats.md).
#[derive(Clone)]
pub(super) struct Literal {
    node: NodeId,
    span: Span,
    value: i128,
    ty: Type,
    float: Option<String>,
}

/// The symbol of the std library's `Os`, which `main` can take.
pub(crate) const OS: &str = "std::Os";

/// The symbol of the std library's `ExitCode`, which `main` can give back:
/// the status the program ends with (docs/136-directories.md).
pub(crate) const EXIT_CODE: &str = "std::ExitCode";

/// The symbol of the core library's `Display`, which the error `main` gives
/// back must implement, to be reported.
pub(crate) const DISPLAY: &str = "core::fmt::Display";

/// The symbol of the core library's `Result`.
pub(crate) const RESULT: &str = "core::result::Result";

/// The symbol of the core library's `Ordering`, what `Ord::cmp` gives.
pub(crate) const ORDERING: &str = "core::cmp::Ordering";

impl Checker {
    /// Checks what `main`, `f`, of type `sig`, takes and gives back. It
    /// takes nothing, or the `std::Os`, which the program starts with: so
    /// every stream the program can use descends from that one value (see
    /// docs/19-std-io.md). It gives back `()`, or a `Result<(), E>` whose
    /// error is reported, so it's `Display`, and then thrown away, so it's
    /// `Discard`; or a `std::ExitCode`, the status it ends with.
    /// Gives back the error type, if it's a `Result`.
    fn main_signature(
        &self,
        f: &FnDecl,
        sig: &crate::types::FnType,
    ) -> Result<Option<Type>, Error> {
        if let ([p], [t]) = (f.params.as_slice(), sig.params.as_slice())
            && !matches!(t, Type::Adt(symbol, ..) if symbol == OS)
        {
            return Err(Error::ty(
                p.ty.span,
                format!("`main` takes nothing, or the `std::Os`, as `fn main(os: Os)`, not `{t}`"),
            ));
        }
        let exit_code = matches!(&*sig.ret, Type::Adt(symbol, ..) if symbol == EXIT_CODE);
        let error = match exit_code {
            true => None,
            false => self.entry_result(f, sig, "`main`", ", or a `std::ExitCode` it ends with")?,
        };
        // What reports the error, and ends with a status, is std's runtime
        // (lemma F4 of docs/39-freestanding.md).
        if (error.is_some() || exit_code) && self.modules.target == crate::Target::Freestanding {
            return Err(Error::ty(
                f.ret.span,
                "on the freestanding target, `main` gives back `()`: what reports an error it \
                 gives back is std's, which a freestanding program hasn't got",
            ));
        }
        Ok(error)
    }

    /// Checks what `f`, of type `sig`, gives back, as a program's start:
    /// `main`, or a test, `what`. It gives back `()`, or a `Result<(), E>`
    /// whose error is reported, so it's `Display`, and then thrown away,
    /// so it's `Discard`. Gives back the error type, if it's a `Result`.
    /// What else it could give back, which its caller has seen to, `or`
    /// says, for the error when it's none of these.
    fn entry_result(
        &self,
        f: &FnDecl,
        sig: &crate::types::FnType,
        what: &str,
        or: &str,
    ) -> Result<Option<Type>, Error> {
        let error = match &*sig.ret {
            Type::Unit => return Ok(None),
            Type::Adt(symbol, _, args) if symbol == RESULT && args[0] == Type::Unit => &args[1],
            t => {
                return Err(Error::ty(
                    f.ret.span,
                    format!(
                        "{what} gives back `()`, or a `Result<(), E>` whose error is \
                         reported{or}, not `{t}`"
                    ),
                ));
            }
        };
        let display =
            self.traits
                .implements(error, DISPLAY, &self.adts.proj.env, &self.adts.proj.local);
        if display.is_err() {
            return Err(Error::ty(
                f.ret.span,
                format!(
                    "the error {what} gives back is written out, so it must be `Display`, and a \
                     `{error}` isn't"
                ),
            ));
        }
        if !self.is_discard(error) {
            return Err(Error::ty(
                f.ret.span,
                format!(
                    "the error {what} gives back is thrown away once it's written out, so it \
                     must be `Discard`, and a `{error}` isn't"
                ),
            ));
        }
        Ok(Some(error.clone()))
    }

    /// Checks test `f`, of type `sig`: it's run as a program of its own,
    /// as `main` is, so it's what `main` can be, but for the `Os`: tests
    /// can't do I/O, so what they do is all in what they give back
    /// (docs/31-tests.md, T2). Gives back its error type, if it gives a
    /// `Result`.
    fn test_signature(
        &self,
        f: &FnDecl,
        sig: &crate::types::FnType,
    ) -> Result<Option<Type>, Error> {
        if let Some(p) = f.params.first() {
            return Err(Error::ty(
                p.name.span,
                "a test takes nothing: it's run as a program of its own, and nothing could give \
                 it what it takes",
            ));
        }
        let g = &f.generics;
        if let Some(p) = g.lifetimes.first().or(g.types.first()) {
            return Err(Error::ty(
                p.span,
                "a test has no generic parameters: it's run as it is, and nothing could say what \
                 they are",
            ));
        }
        let unsafe_effect = (f.effects.iter().flat_map(|e| &e.items))
            .find(|e| matches!(&e.kind, EffectKind::Named(n) if n.name == "unsafe"));
        if let Some(e) = unsafe_effect {
            return Err(Error::ty(
                e.span,
                "a test can't say `with unsafe`: nothing calls it to keep its obligations",
            ));
        }
        self.entry_result(f, sig, "a test", "")
    }

    /// Checks that each test of the package just checked can pass, now
    /// that its effects are known: one that passes only by panicking must
    /// be able to (docs/31-tests.md, T3). The program's own are what `t
    /// test` runs.
    fn tests_known(&mut self, root: usize) -> Result<(), Error> {
        for t in &self.tests[self.tests_from..] {
            let Type::Fn(sig) = &self.fns[t.fn_id.0].scheme.ty else {
                continue;
            };
            let effects = self.with_inferred(&sig.effects);
            if t.panics && !effects.effect_items().contains(&Type::Panic) {
                return Err(Error::ty(
                    t.span,
                    "this test passes only if it panics, and it can't: nothing it does has the \
                     effect `panic`",
                ));
            }
        }
        if root == ROOT {
            self.info.tests = (self.tests[self.tests_from..].iter())
                .map(|t| info::Test {
                    symbol: t.symbol.clone(),
                    span: t.span,
                    panics: t.panics,
                    error: t.error.clone(),
                })
                .collect();
        }
        self.tests_from = self.tests.len();
        Ok(())
    }

    /// Checks that each function of the package just checked that blames
    /// its caller can abort, now that its effects are known: by `panic` or
    /// `alloc`, or by an effect variable, which can stand for a call of
    /// one that blames its caller in turn (docs/34-blame-caller.md, B4).
    /// Otherwise its `#[blame_caller]` could change nothing.
    fn blaming_known(&mut self) -> Result<(), Error> {
        for (id, at) in std::mem::take(&mut self.blaming) {
            let Type::Fn(sig) = &self.fns[id.0].scheme.ty else {
                continue;
            };
            let effects = self.with_inferred(&sig.effects);
            let aborts = (effects.effect_items().iter()).any(|e| {
                matches!(
                    e,
                    Type::Panic | Type::Alloc | Type::Param(_, _) | Type::Proj(..) | Type::Var(_)
                )
            });
            if !aborts {
                return Err(Error::ty(
                    at,
                    "`#[blame_caller]` on a function that can't abort: nothing it does has the \
                     effect `panic` or `alloc`, so there's nothing to blame its caller for",
                ));
            }
        }
        Ok(())
    }

    /// An id for a node the checker makes up (see `NodeId`): of the body
    /// being checked's own, if it has some left (`body_ids`).
    fn fresh_id(&mut self) -> NodeId {
        if let Some((next, end)) = &mut self.body_ids {
            if next < end {
                *next += 1;
                return NodeId(*next - 1);
            }
            self.body_ids = None;
        }
        self.next_id += 1;
        NodeId(self.next_id - 1)
    }

    /// What the measures called since this was last done are of, as it's
    /// known now: what was known as each was typed may have had unknowns
    /// in it (`recvs`).
    fn solve_recvs(&mut self) {
        for id in std::mem::take(&mut self.recvs) {
            if let Some(t) = self.info.measures.recv.get(&id) {
                let t = self.solved(t);
                self.info.measures.recv.insert(id, t);
            }
        }
    }

    /// `fn_body`, for a package's bodies (`bodies`): the ids of the nodes
    /// it makes up are its own (`body_ids`).
    fn own_body(
        &mut self,
        prog: &Program,
        f: (&FnDecl, Option<usize>, Option<MethodOf>),
        i: usize,
    ) -> Result<(), Error> {
        self.body_ids = body_ids(i);
        #[cfg(test)]
        match f.0.name.name.as_str() {
            PANICS => panic!("checking `{PANICS}`, as a test asks"),
            MINTS => self.body_ids = None,
            _ => {}
        }
        let result = self.fn_body(prog, f, i);
        self.body_ids = None;
        result
    }

    /// A checker that knows of nothing but what's built in.
    fn new() -> Checker {
        Checker {
            adts: Adts::new(),
            arities: HashMap::new(),
            aliases: HashMap::new(),
            defs: Defs::default(),
            types: Vec::new(),
            type_names: HashMap::new(),
            fn_symbols: Vec::new(),
            blocks: 0,
            impls_from: 0,
            package: 0,
            spans_from: 0,
            from: Counts::default(),
            leaves_from: 0,
            imports_from: 0,
            refs_from: 0,
            fns: Vec::new(),
            fn_index: HashMap::new(),
            nested_ids: HashMap::new(),
            scopes: Vec::new(),
            current: None,
            type_params: Params::default(),
            const_decls: Vec::new(),
            lifetimes: Vec::new(),
            next_id: 0,
            body_ids: None,
            typed: Typed::default(),
            recvs: Vec::new(),
            measure_typed: Typed::default(),
            bodies: test_bodies(),
            closures: Vec::new(),
            closure_why: HashMap::new(),
            calls: Vec::new(),
            locals: Vec::new(),
            barrier: 0,
            closure_fix: None,
            vars: Vec::new(),
            traits: Traits::new(),
            impl_ids: Vec::new(),
            method_ids: HashMap::new(),
            receivers: Vec::new(),
            self_ty: None,
            obligations: Vec::new(),
            unused: Vec::new(),
            uses: Vec::new(),
            warnings: Vec::new(),
            info: Info::default(),
            pending: Vec::new(),
            compares: HashMap::new(),
            equalities: HashMap::new(),
            instance_at: HashMap::new(),
            ret: None,
            loops: Vec::new(),
            diverges: None,
            diverging: Vec::new(),
            proj_traits: Default::default(),
            written_calls: Default::default(),
            mir: Default::default(),
            fresh_mir: Default::default(),
            refine_mir: Default::default(),
            collecting: false,
            here: Span::new(0, 0),
            goals: Vec::new(),
            opaque_at: HashMap::new(),
            sig_owner: Default::default(),
            sig_self: None,
            sig_discard_when: false,
            sig_trait: None,
            effect_sites: Vec::new(),
            proof_failures: HashMap::new(),
            proof_errors: Vec::new(),
            unless_failed: Vec::new(),
            unwraps: Vec::new(),
            dropped: Vec::new(),
            withins: Vec::new(),
            effect_bounds: Vec::new(),
            unsafe_blocks: Vec::new(),
            unsafe_uses: Vec::new(),
            effect_owners: HashMap::new(),
            effect_vars: HashSet::new(),
            in_trait_impl: false,
            in_trait_method: false,
            in_discard: false,
            refined: HashMap::new(),
            unless: HashMap::new(),
            scenarios: Vec::new(),
            scenario_atoms: Vec::new(),
            law_posts: HashMap::new(),
            law_checks: HashMap::new(),
            measure_bounds: Default::default(),
            const_values: HashMap::new(),
            refined_lets: HashMap::new(),
            refined_params: HashSet::new(),
            fn_params: HashMap::new(),
            lambda_params: HashSet::new(),
            field_refined: HashMap::new(),
            variant_refined: HashMap::new(),
            variant_values: HashMap::new(),
            pred_names: HashMap::new(),
            alias_preds: HashMap::new(),
            pred_fixed: HashMap::new(),
            copied: HashMap::new(),
            copy_notes: false,
            measures: HashMap::new(),
            pred_measures: HashMap::new(),
            pred_fields: HashMap::new(),
            pred_reach: None,
            pred_again: None,
            pred_post: None,
            pred_invariant: false,
            field_where: None,
            field_asks: Default::default(),
            pred_in_old: false,
            pending_refined: Vec::new(),
            pred_owner: None,
            kept_measures: Vec::new(),
            literals: Vec::new(),
            nots: Vec::new(),
            inferring: HashSet::new(),
            typing_libraries: false,
            typed_only: Vec::new(),
            untyped: Vec::new(),
            package_contexts: Vec::new(),
            tests: Vec::new(),
            tests_from: 0,
            blaming: Vec::new(),
            externs: Vec::new(),
            kernels: Vec::new(),
            infer_sites: HashMap::new(),
            hole_sites: Vec::new(),
            descents: Vec::new(),
            waiting: Vec::new(),
            deferred: Vec::new(),
            inferred: HashMap::new(),
            witnesses: HashMap::new(),
            library_graphs: None,
            modules: modules::Modules::default(),
            module: ROOT,
        }
    }

    /// Checks the package of `prog` whose root module is `root`, and whose
    /// items are those after `from` (see `Counts`), against what checking
    /// those before it left. Resolving its paths first rewrites them, as
    /// `check/modules.rs` says.
    fn package(&mut self, prog: &mut Program, root: usize, from: Counts) -> Result<(), Error> {
        let result = self.package_passes(prog, root, from);
        // The proofs that failed, which didn't stop checking, come before
        // what did, if anything did: each is said once.
        let mut failed: Vec<Error> = Vec::new();
        for e in std::mem::take(&mut self.proof_errors)
            .into_iter()
            .chain(result.err())
        {
            let same = |f: &Error| f.span == e.span && f.message == e.message;
            if !failed.iter().any(same) {
                failed.push(e);
            }
        }
        let mut failed = failed.into_iter();
        match failed.next() {
            None => Ok(()),
            Some(mut first) => {
                first.more = failed.collect();
                Err(first)
            }
        }
    }

    /// `package`'s passes, which stop at an error, but not at a failed
    /// proof, which they leave in `proof_errors`.
    fn package_passes(
        &mut self,
        prog: &mut Program,
        root: usize,
        from: Counts,
    ) -> Result<(), Error> {
        self.from = from;
        self.leaves_from = self.modules.leaf_items.len();
        self.imports_from = self.modules.imports.len();
        self.refs_from = self.modules.module_refs.len();
        self.impls_from = self.traits.impls.len();
        self.package = root;
        self.spans_from = prog.mods[root].span.start;
        let context = self.package_context();
        self.package_contexts.push((root, context));
        let resolved = modules::resolve(prog, &mut self.modules, from);
        self.next_id = prog.next_id;
        resolved?;
        let resolved = std::mem::take(&mut self.modules.warnings);
        self.warnings.extend(resolved);
        let stray = &prog.stray_docs[from.stray_docs..];
        self.warnings.extend(stray.iter().map(unused_doc));
        self.fn_symbols = scope::symbols(prog, &self.modules, &self.fn_symbols);
        let (types, type_names) = names::names(
            prog,
            &prog.all_fns(),
            &self.fn_symbols,
            &self.modules,
            from,
            &self.types,
            &mut self.blocks,
        );
        for (id, name) in &type_names {
            if let Scoped::Adt(symbol) = name {
                self.info.symbols.insert(*id, symbol.clone());
            }
        }
        self.defs.add(prog, &types, from);
        self.types.extend(types);
        self.type_names.extend(type_names);
        self.variant_values(prog, from);
        self.next_id = prog.next_id;
        let result = self.program(prog, root);
        self.type_notes(prog);
        result
    }

    /// Warns of each library and package that the `t.toml` of the package
    /// whose root is `root` lists, and that no path in it names, nor a
    /// call of a method the library adds to a type built into the
    /// language, as alloc's `str::replace`: those are the only ways to
    /// reach one (see docs/35-libraries.md, L3, and docs/126-strings.md),
    /// so the package doesn't need it. After the bodies, which say which
    /// methods they call. Not for a package of several programs, whose
    /// `t.toml` lists what they use together: one program alone needn't use
    /// each (docs/133-several-programs.md).
    fn unused_dependencies(&mut self, root: usize) {
        let modules = &self.modules;
        let Some(manifest) = modules.manifests.get(&root) else {
            return;
        };
        if manifest.shared {
            return;
        }
        let mut used: HashSet<usize> = modules.module_refs[self.refs_from..]
            .iter()
            .map(|&(_, m)| m)
            .collect();
        let added = (self.traits.impls.iter())
            .filter_map(|d| d.library.map(|l| (d, l)))
            .flat_map(|(d, l)| d.methods.iter().map(move |(_, s)| (s, l)));
        let named = &self.uses[self.from.all_fns..];
        for (symbol, library) in added {
            let id = self.fn_index.get(symbol.as_str()).copied().map(FnId);
            if !used.contains(&library)
                && id.is_some_and(|id| named.iter().any(|u| u.fns.contains(&id)))
            {
                used.insert(library);
            }
        }
        let deps = modules.deps.get(&root);
        for (i, (name, at)) in manifest.names.iter().enumerate() {
            let library = i < manifest.libraries;
            let target = match library {
                true => modules.library(name),
                false => deps
                    .and_then(|d| d.iter().find(|(n, _)| n == name))
                    .map(|&(_, m)| m),
            };
            if target.is_some_and(|m| !used.contains(&m)) {
                let message = match library {
                    true => format!(
                        "the `{name}` library is in `libraries`, but nothing in this package \
                         names it"
                    ),
                    false => format!(
                        "package `{name}` is in `dependencies`, but nothing in this package names \
                         it"
                    ),
                };
                self.warnings.push(Warning {
                    notes: Vec::new(),
                    lint: crate::error::Lint::UnusedDependencies,
                    span: *at,
                    message,
                    fixes: Vec::new(),
                });
            }
        }
    }

    fn program(&mut self, prog: &Program, root: usize) -> Result<(), Error> {
        self.trait_names(prog)?;
        self.collect_adts(prog)?;
        self.collect_traits(prog)?;
        self.check_aliases(prog)?;
        let fns = prog.all_fns();
        let own = fns.iter().enumerate().skip(self.from.all_fns);
        for (i, (f, ..)) in own.filter(|(_, (.., m))| m.is_some()) {
            self.method_ids.insert(f.name.id, FnId(i));
        }
        self.collect_impls(prog)?;
        self.projections_known(prog);
        self.derive(prog)?;
        // What a bound decides is decided with the derived impls too, as
        // monomorphisation and later packages see them (retrospective 19).
        self.adts.proj.refresh_impls(&self.traits);
        // Before the methods', which have their impl's in them.
        self.bounds_end()?;
        self.signatures(prog, &fns)?;
        self.const_lengths()?;
        self.pending_refinements()?;
        self.impl_measures()?;
        self.inherit_contracts()?;
        self.law_tables()?;
        self.check_impls(prog)?;
        self.info.traits = self.traits.clone();
        self.bodies(prog)?;
        self.unused_dependencies(root);
        self.measure_loops()?;
        self.endings();
        // What comes after is about the whole program, which doesn't check
        // if a proof failed: so it isn't done, as after any other error.
        if !self.proof_errors.is_empty() {
            return Ok(());
        }
        self.zonk_inferred();
        self.hole_effects();
        self.tests_known(root)?;
        self.blaming_known()?;
        self.externs_known()?;
        self.kernels_known()?;
        // What an editor can offer to write, of the program's.
        if root == ROOT {
            for (i, (f, _, method)) in prog
                .all_fns()
                .into_iter()
                .enumerate()
                .skip(self.from.all_fns)
            {
                if infer::infers(prog, f, method)
                    && let Some(t) = self.inferred.get(&self.fns[i].symbol)
                {
                    let fix = effects::inferred_fix(f, t);
                    self.info.inferred_fixes.push((f.name.span, fix));
                }
            }
        }
        // What each closure is is known once the body it's in is, and so
        // what each opaque type stands for.
        self.info.traits.closures = self.traits.closures.clone();
        self.opaque_cycles()?;
        self.info.traits.opaques = self.traits.opaques.clone();
        self.info.opaques = self.opaque_at.clone();
        self.no_polymorphic_recursion()?;
        // A library has no `main`, and nothing in it is dead that a program
        // could use.
        if root == ROOT {
            if !prog.is_library() {
                check_main(prog)?;
            }
            // What's dead depends on the whole program, so only once it all
            // checks.
            self.dead_code(prog);
        }
        let unused = self.modules.imports[self.imports_from..]
            .iter()
            .filter(|i| i.level == Level::Module && !i.used.get());
        self.warnings.extend(unused.map(lints::unused_import));
        // Needs there to be no polymorphic recursion, to end.
        self.infinite_types(prog);
        Ok(())
    }

    /// Pass 1: collects every function's signature first, so bodies can
    /// refer to functions defined later in the file (and to themselves:
    /// recursion). Nested ones too, which can be used anywhere in their
    /// block, and by each other. `fns` are all of them, with the index of the
    /// one each is nested in, if it is (see `Program::all_fns`). Methods
    /// too, which are generic over their impl's type parameters as well as
    /// their own, but aren't in scope anywhere: a call names them through
    /// a type or a value.
    fn signatures(
        &mut self,
        prog: &Program,
        fns: &[(&FnDecl, Option<usize>, Option<MethodOf>)],
    ) -> Result<(), Error> {
        for (i, &(f, parent, method)) in fns.iter().enumerate().skip(self.from.all_fns) {
            let parent = parent.map(FnId);
            if parent.is_none()
                && method.is_none()
                && f.module == ROOT
                && f.name.name == "main"
                && !f.generics.types.is_empty()
            {
                return Err(Error::ty(
                    f.generics.types[0].span,
                    "`main` must not have type parameters: nothing could say what they are",
                ));
            }
            if let Some(at) = f.intrinsic {
                if !self.modules.in_library(f.module) {
                    return Err(not_library(at));
                }
                // A method's is its type's: `alloc::raw::RawBuf::new`.
                let name = match method {
                    Some(MethodOf::Impl(k)) => match &self.traits.impls[self.impl_ids[k]].self_ty {
                        Type::Adt(symbol, ..) => format!("{symbol}::{}", f.name.name),
                        Type::Slice(_) => format!("[T]::{}", f.name.name),
                        Type::Array(..) => format!("[T; N]::{}", f.name.name),
                        t => format!("{t}::{}", f.name.name),
                    },
                    _ => self.fn_symbols[i].clone(),
                };
                let Some(which) = crate::intrinsic::Intrinsic::from_symbol(&name) else {
                    return Err(Error::ty(
                        f.name.span,
                        format!("there's no intrinsic `{name}`"),
                    ));
                };
                self.info
                    .intrinsics
                    .insert(self.fn_symbols[i].clone(), which);
            }
            self.sig_owner = (self.fn_symbols[i].clone(), f.name.name.clone());
            self.const_decls = match method {
                Some(MethodOf::Impl(k)) => consts(&prog.impls[k].generics),
                _ => Vec::new(),
            };
            let scheme = match method {
                Some(MethodOf::Impl(k)) => {
                    let d = self.traits.impls[self.impl_ids[k]].clone();
                    let outer = traits::Outer {
                        params: d.params.clone(),
                        lifetimes: d.lifetimes.clone(),
                        bounds: d.bounds.clone(),
                        preds: d.preds.clone(),
                        eqs: d.local_eqs(),
                        effect_bounds: d.effect_bounds.clone(),
                    };
                    let this = d.trait_name.clone().map(|tr| Pred {
                        ty: Type::Param("Self".into(), false),
                        trait_name: tr,
                    });
                    self.method_scheme(f, &outer, this, Some(&d.self_ty))?
                }
                Some(MethodOf::Trait(k)) => {
                    let tr = &prog.traits[k].name.name;
                    let m = self.traits.method(tr, &f.name.name).expect("collected");
                    m.scheme.clone()
                }
                None => self.fn_scheme(f)?,
            };
            if f.is_const()
                && let Type::Fn(sig) = &scheme.ty
            {
                match f.is_static() {
                    true => self.static_type(f, &sig.ret)?,
                    false => self.const_type(f, &sig.ret)?,
                }
            }
            let mut scheme = match f.ext {
                Some(ext) => self.extern_signature(prog, f, ext, i, scheme)?,
                None => scheme,
            };
            if f.kernel.is_some() {
                self.kernel_signature(f, i, &scheme)?;
            }
            // Effects it doesn't say are its body's, which are inferred
            // with it.
            if infer::infers(prog, f, method) {
                let effects = self.placeholder(&self.fn_symbols[i], &scheme.params);
                if let Type::Fn(sig) = &mut scheme.ty {
                    *sig.effects = effects;
                }
                self.inferring.insert(i);
            }
            if parent.is_none()
                && method.is_none()
                && f.module == ROOT
                && f.name.name == "main"
                && let Type::Fn(sig) = &scheme.ty
            {
                if let Some(at) = f.blame_caller {
                    return Err(Error::ty(
                        at,
                        "`main` can't blame its caller: nothing in the program calls it",
                    ));
                }
                self.info.main_error = self.main_signature(f, sig)?;
            }
            if let Some(at) = f.blame_caller {
                self.blaming.push((FnId(i), at));
            }
            if let Some(test) = f.test
                && let Type::Fn(sig) = &scheme.ty
            {
                let error = self.test_signature(f, sig)?;
                self.tests.push(TestFn {
                    fn_id: FnId(i),
                    symbol: self.fn_symbols[i].clone(),
                    span: f.name.span,
                    panics: test.panics,
                    error,
                });
            }
            let symbol = self.fn_symbols[i].clone();
            self.receivers.push(f.receiver().is_some());
            // Two in a module of the same name are found by resolving names
            // (see `modules.rs`); nested ones, by scope.
            if parent.is_some() {
                self.nested_ids.insert(f.name.id, FnId(i));
            }
            self.info.symbols.insert(f.name.id, symbol.clone());
            self.fn_index
                .entry(symbol.clone())
                .or_insert(self.fns.len());
            self.fns.push(std::sync::Arc::new(FnDef {
                name: f.name.clone(),
                params: f.params.iter().map(|p| p.name.name.clone()).collect(),
                muts: f.params.iter().map(|p| p.mutable.is_some()).collect(),
                symbol,
                scheme,
                parent,
                body: f.body.span,
                module: f.module,
                level: f.vis.level(),
                konst: f.is_const(),
                is_static: f.is_static(),
                ends: f.ends.as_ref().map(|e| (e.span, !e.by.is_empty())),
                ends_at: effects::after_effects(f),
            }));
        }
        self.uses.resize_with(fns.len(), Uses::default);
        Ok(())
    }

    /// The type of function `f`, which isn't a method.
    fn fn_scheme(&mut self, f: &FnDecl) -> Result<Scheme, Error> {
        let params = generics::declare(&f.generics)?;
        let declared = generics::declare_lifetimes(&f.generics.lifetimes)?;
        let bounds = generics::bounds(&f.generics, &declared, &params)?;
        let (preds, eqs, effect_bounds) = self.preds(&f.generics, &params, &declared, true)?;
        self.adts.proj.env = preds.clone();
        self.adts.proj.local = eqs.clone();
        let (param_tys, ret, effects, lifetimes) = self.signature(f, &params, &declared, true)?;
        self.adts.proj.env.clear();
        self.adts.proj.local.clear();
        Ok(Scheme {
            params,
            lifetimes,
            bounds,
            preds,
            eqs,
            effect_bounds,
            ty: Type::func_with(param_tys, ret, effects),
        })
    }

    /// The parameter and return types of `f`, which has type and effect
    /// parameters `params` and declares lifetimes `declared`, its effects,
    /// and its lifetime parameters: those, and one more for each lifetime
    /// its parameters leave out.
    ///
    /// That's *lifetime elision*, as in Rust. A lifetime its return type
    /// leaves out is the one lifetime its parameters have, if they have
    /// exactly one: `fn first(p: &Pair) -> &i64` returns something borrowed
    /// from `p`. Or a method's, if it takes `&self` or `&mut self`: what it
    /// returns is borrowed from that. Otherwise it has to be written.
    ///
    /// Each `impl Tr` in the return type is an opaque type of its own,
    /// generic over all of `f`'s lifetime and type parameters, elided ones
    /// too, which it's defined here as (see `opaque`). Not in a trait's
    /// methods, unless `opaques`.
    fn signature(
        &mut self,
        f: &FnDecl,
        params: &Params,
        declared: &[String],
        opaques: bool,
    ) -> Result<(Vec<Type>, Type, Type, Vec<String>), Error> {
        let mut lts = Lifetimes::Params {
            declared,
            elided: Vec::new(),
        };
        let param_tys = f
            .params
            .iter()
            .map(|p| self.resolve_refined_with(&p.ty, params, &mut lts))
            .collect::<Result<Vec<_>, _>>()?;
        let Lifetimes::Params { elided, .. } = lts else {
            unreachable!()
        };
        let mut inputs: Vec<&Region> = Vec::new();
        for r in param_tys.iter().flat_map(Type::regions) {
            if !inputs.contains(&r) {
                inputs.push(r);
            }
        }
        let input = match (f.receiver(), param_tys.first(), &inputs[..]) {
            // A const's references are to literals, which last as long as
            // the program (see `check/consts.rs`).
            _ if f.is_const() => Ok(Region::Static),
            (Some(_), Some(Type::Ref(r, _, _)), _) => Ok(r.clone()),
            (_, _, [r]) => Ok((*r).clone()),
            _ => Err(inputs.len()),
        };
        let lifetimes: Vec<String> = declared.iter().cloned().chain(elided).collect();
        let mut written = Vec::new();
        opaques_in(&f.ret, &mut written);
        if let Some(t) = written.first()
            && !opaques
        {
            return Err(Error::ty(
                t.span,
                "`impl` types can't be in a trait's methods yet: each impl would pick its own, \
                 as for an associated type",
            ));
        }
        let own = params.without("Self");
        for t in written {
            self.opaque(t, &own, &lifetimes)?;
        }
        let mut lts = Lifetimes::Return { declared, input };
        let ret = self.resolve_refined_with(&f.ret, params, &mut lts)?;
        self.refined_signature(f, &param_tys, &ret, opaques)?;
        let effects = match &f.effects {
            Some(e) => {
                let mut lts = Lifetimes::Assoc {
                    declared: &lifetimes,
                };
                self.resolve_effects_with(e, params, &mut lts)?
            }
            None => Type::no_effects(),
        };
        Ok((param_tys, ret, effects, lifetimes))
    }

    /// Pass 5: checks each function's body against its declared return
    /// type. The methods' too. Nested functions are checked with the
    /// bodies they're in.
    fn bodies(&mut self, prog: &Program) -> Result<(), Error> {
        // Measures first, so that what each is, its body's terms, is known
        // where another body uses it. Then callees first, a group at a
        // time, so that what's inferred of a function's effects is known
        // where it's called (see `check/infer.rs`).
        //
        // The projections' copy of the impls is the program's: a bound's
        // decided by the same impls in a body as in monomorphisation.
        assert!(
            self.adts.proj.same_impls(&self.traits),
            "an impl was added after the projections' copy of them was made"
        );
        let all = prog.all_fns();
        let roots: Vec<usize> = (0..all.len()).map(|i| infer::root(&all, i)).collect();
        let opaque: HashSet<usize> = (self.from.all_fns..all.len())
            .filter(|&i| all[i].1.is_none() && self.returns_opaque(FnId(i)))
            .collect();
        let groups = infer::body_groups(prog, &all, self.from.all_fns, &opaque);
        // The inferred functions of each group, nested ones too, whose
        // effects are worked out once its bodies are checked.
        let mut solving: Vec<Vec<FnId>> = vec![Vec::new(); groups.len()];
        let mut group_of = HashMap::new();
        for (k, g) in groups.iter().enumerate() {
            group_of.extend(g.members.iter().map(|&i| (i, k)));
        }
        for j in (self.from.all_fns..all.len()).filter(|j| self.inferring.contains(j)) {
            if let Some(&k) = group_of.get(&roots[j]) {
                solving[k].push(FnId(j));
            }
        }
        // Those of the signatures', as no body has them.
        self.solve_recvs();
        let kept = self.scratch();
        let jobs = parallel::Jobs {
            prog,
            all: &all,
            roots: &roots,
            groups: &groups,
            solving: &solving,
        };
        match self.bodies_at_once(&jobs) {
            Some(result) => result?,
            None => {
                for (group, members) in groups.iter().zip(&solving) {
                    for &i in &group.members {
                        self.own_body(prog, all[i], i)?;
                    }
                    self.solve_group(members.clone(), false)?;
                }
            }
        }
        // Read only of a body checked at once, by the replay.
        self.unless_failed.clear();
        self.solve_group(Vec::new(), true)?;
        self.inferring.clear();
        self.set_scratch(kept);
        Ok(())
    }

    /// What checking a body leaves behind of its own, which nothing after
    /// the bodies reads: kept from before them, for both ways of checking
    /// them (`bodies`) to leave the same. The type variables of the bodies
    /// too, which are their own: none is left in what's kept of them.
    fn scratch(&self) -> Scratch {
        Scratch {
            here: self.here,
            current: self.current,
            ret: self.ret.clone(),
            lifetimes: self.lifetimes.clone(),
            type_params: self.type_params.clone(),
            self_ty: self.self_ty.clone(),
            module: self.module,
            in_trait_method: self.in_trait_method,
            in_trait_impl: self.in_trait_impl,
            in_discard: self.in_discard,
            pred_owner: self.pred_owner,
            diverges: self.diverges,
            const_decls: self.const_decls.clone(),
            effect_bounds: self.effect_bounds.clone(),
            env: self.adts.proj.env.clone(),
            local: self.adts.proj.local.clone(),
            vars: self.vars.len(),
        }
    }

    /// Back to what `scratch` kept.
    fn set_scratch(&mut self, s: Scratch) {
        self.here = s.here;
        self.current = s.current;
        self.ret = s.ret;
        self.lifetimes = s.lifetimes;
        self.type_params = s.type_params;
        self.self_ty = s.self_ty;
        self.module = s.module;
        self.in_trait_method = s.in_trait_method;
        self.in_trait_impl = s.in_trait_impl;
        self.in_discard = s.in_discard;
        self.pred_owner = s.pred_owner;
        self.diverges = s.diverges;
        self.const_decls = s.const_decls;
        self.effect_bounds = s.effect_bounds;
        self.adts.proj.env = s.env;
        self.adts.proj.local = s.local;
        self.vars.truncate(s.vars);
        self.effect_vars.retain(|&v| (v as usize) < s.vars);
        self.effect_owners.retain(|&v, _| (v as usize) < s.vars);
        self.typed = self.measure_typed.clone();
    }

    /// Whether function `f` returns an opaque type, which it says what it
    /// stands for in its body.
    fn returns_opaque(&self, f: FnId) -> bool {
        fn opaque(t: &Type) -> bool {
            matches!(t, Type::Opaque(..)) || t.parts().any(opaque)
        }
        matches!(&self.fns[f.0].scheme.ty, Type::Fn(sig) if opaque(&sig.ret))
    }

    /// Checks the body of function `i` of `Program::all_fns`, `f`, with
    /// the ones nested in it.
    fn fn_body(
        &mut self,
        prog: &Program,
        (f, parent, method): (&FnDecl, Option<usize>, Option<MethodOf>),
        i: usize,
    ) -> Result<(), Error> {
        {
            // What an intrinsic or a C function does isn't written in T.
            if f.bodiless() || parent.is_some() {
                return Ok(());
            }
            self.self_ty = match method {
                Some(MethodOf::Impl(k)) => {
                    Some(self.traits.impls[self.impl_ids[k]].self_ty.clone())
                }
                _ => None,
            };
            self.in_trait_impl = matches!(
                method,
                Some(MethodOf::Impl(k)) if prog.impls[k].trait_name.is_some()
            );
            self.in_trait_method = self.in_trait_impl || matches!(method, Some(MethodOf::Trait(_)));
            // An impl of `Discard` for a refined type is one of
            // `DiscardWhen` (`modules::Rewrite::discard_when`).
            self.in_discard = matches!(
                method,
                Some(MethodOf::Impl(k))
                    if matches!(
                        self.traits.impls[self.impl_ids[k]].trait_name.as_deref(),
                        Some(crate::traits::DISCARD | crate::traits::DISCARD_WHEN)
                    )
            );
            self.const_decls = match method {
                Some(MethodOf::Impl(k)) => consts(&prog.impls[k].generics),
                _ => Vec::new(),
            };
            let notes = self.info.own_notes.len();
            let full = !(self.typing_libraries && self.only_typed(f, FnId(i)));
            // Of a library function with no type parameters, only typed, a
            // program's checking sees nothing the body's typing gives: every
            // call it makes is at type arguments fixed in its body, so it's
            // no part of polymorphic recursion, and its closures are its
            // own. So it isn't even typed until it's checked in full.
            if !full && self.fns[i].scheme.params.is_empty() && f.generics.consts.is_empty() {
                self.typed_only.push(i);
                self.untyped.push(i);
                return Ok(());
            }
            let result = self.body(f, FnId(i), full);
            self.solve_recvs();
            self.finish_notes(notes, result.is_ok());
            // What's known of its nodes is its own, which no other body
            // reads, but for a measure's, whose body is in the logic
            // (`refine::measure_term`): kept no longer than it's checked.
            match f.measure {
                Some(_) => self.measure_typed = self.typed.clone(),
                None => self.typed = self.measure_typed.clone(),
            }
            if !full {
                // What's noted of it is for an editor, which has the
                // libraries checked in full: noted when they are.
                self.info.own_notes.truncate(notes);
                self.typed_only.push(i);
            }
            result?;
        }
        Ok(())
    }

    /// Whether only the types of `f`'s body, whose id is `id`, are checked
    /// when the libraries are for `check_typed` (see `Libraries`): a library
    /// function's, unless a program's checking, or another library body's,
    /// sees something of its body other than its types: if its effects are
    /// inferred, if it's a const whose value the logic knows, a measure,
    /// whose body is in the logic, or if it returns an opaque type, which
    /// stands for what its body returns. (A check alone works out only the
    /// program's consts' values, and those they need, `check_with`.) What
    /// its types give, a program's checking sees: the calls the body makes,
    /// at which type arguments, which polymorphic recursion is about
    /// (`no_polymorphic_recursion`), and its closures' types, with their
    /// effects, as far as what the body says of them, unproved.
    ///
    /// So checking the rest in full, any of them, later, reads only what
    /// was checked in full already, as it would checking them all: each is
    /// what it would be checked with every library body (`finish_library_fns`,
    /// lemma P1 of docs/119-parallel-bodies.md).
    fn only_typed(&self, f: &FnDecl, id: FnId) -> bool {
        // The logic knows a const's value if it's an integer, a `char` or a
        // `bool` (`refine::Known`), wherever it's named: in a library's
        // bodies, or in a signature a program's proofs read, though the
        // program can't name it. And a static is a place a program may
        // reach, which its library's functions read.
        let known = match &self.fns[id.0].scheme.ty {
            Type::Fn(sig) => matches!(*sig.ret, Type::Int(_) | Type::Char | Type::Bool),
            _ => false,
        };
        let seen_const = f.is_const() && (f.is_static() || f.vis.is_export() || known);
        if !self.modules.in_library(f.module)
            || seen_const
            || f.measure.is_some()
            || self.inferring.contains(&id.0)
        {
            return false;
        }
        fn opaque(t: &Type) -> bool {
            matches!(t, Type::Opaque(..)) || t.parts().any(opaque)
        }
        match &self.fns[id.0].scheme.ty {
            Type::Fn(sig) => !opaque(&sig.ret),
            _ => false,
        }
    }

    /// Checks in full the library bodies that were only typed
    /// (`typed_only`), of `prog`, each as part of its package, as checking
    /// the libraries would have. Their ids are their own, apart from any
    /// program's.
    fn finish_library_bodies(&mut self, prog: &Program) -> Result<(), Error> {
        let typed = std::mem::take(&mut self.typed_only);
        self.untyped.clear();
        self.finish(prog, typed)
    }

    /// Checks in full, of the library bodies only typed (`typed_only`),
    /// those of the functions `symbols`, or of the functions they're nested
    /// in, as `finish_library_bodies` checks them all: what lowering a
    /// program reaches of them (`mono::lowered`), and no more. Checking one
    /// reads of the others only what checking them for `check_typed`
    /// already did (`only_typed`), so each is what it would be checked with
    /// the rest. What's noted of them is for an editor, which has the
    /// libraries checked in full.
    pub(crate) fn finish_library_fns<'s>(
        &mut self,
        prog: &Program,
        symbols: impl IntoIterator<Item = &'s String>,
    ) -> Result<(), Error> {
        let all = prog.all_fns();
        let mut wanted = HashSet::new();
        for s in symbols {
            let Some(mut i) = self.fn_position(s) else {
                continue;
            };
            while let Some(p) = all[i].1 {
                i = p;
            }
            wanted.insert(i);
        }
        let (which, rest) =
            (std::mem::take(&mut self.typed_only).into_iter()).partition(|i| wanted.contains(i));
        self.typed_only = rest;
        self.untyped.retain(|i| !wanted.contains(i));
        let notes = self.info.own_notes.len();
        let result = self.finish(prog, which);
        self.info.own_notes.truncate(notes);
        result
    }

    /// Checks in full the library bodies `typed`, of `typed_only`, as
    /// `finish_library_bodies` says.
    fn finish(&mut self, prog: &Program, typed: Vec<usize>) -> Result<(), Error> {
        if typed.is_empty() {
            return Ok(());
        }
        let here = self.package_context();
        let next_id = self.next_id;
        self.next_id = self.next_id.max(LIBRARY_IDS);
        let warnings = self.warnings.len();
        let all = prog.all_fns();
        let mut result = Ok(());
        for i in typed {
            let root = self.modules.package_root(all[i].0.module);
            if let Some(&(_, c)) = self.package_contexts.iter().find(|(r, _)| *r == root) {
                self.set_package_context(c);
            }
            result = self.fn_body(prog, all[i], i);
            if result.is_err() {
                break;
            }
        }
        if result.is_ok() {
            result = self.solve_group(Vec::new(), true).map(|_| ());
        }
        if result.is_ok()
            && let Some(e) = self.proof_errors.pop()
        {
            result = Err(e);
        }
        self.set_package_context(here);
        self.next_id = match next_id < LIBRARY_IDS {
            true => next_id,
            false => self.next_id,
        };
        // Its own business, as `check_files` says.
        self.warnings.truncate(warnings);
        self.info.traits.closures = self.traits.closures.clone();
        self.bodies_into_info();
        result
    }

    /// What checking bodies leaves in the checker that's for lowering,
    /// moved to `info`: at the end of checking a program, and again once
    /// a library's bodies are checked in full after it.
    fn bodies_into_info(&mut self) {
        self.info.projections.extend(self.proj_traits.take());
        self.info.written_calls.extend(self.written_calls.take());
        self.info.mir.extend(self.mir.take());
    }

    /// Works out the values of consts `which`, by symbol, of `prog`, which
    /// is `lifted` lifted, and of those they need (see `crate::consts`),
    /// checking in full the libraries' bodies only typed that working them
    /// out reaches.
    fn work_out(
        &mut self,
        prog: &Program,
        lifted: &Program,
        which: &[String],
    ) -> Result<(), Error> {
        let consts: Vec<crate::consts::Const> = (self.fns.iter())
            .filter(|f| f.konst)
            .map(|f| {
                let Type::Fn(sig) = &f.scheme.ty else {
                    unreachable!("a const is a function of no parameters to the checker")
                };
                crate::consts::Const {
                    symbol: f.symbol.clone(),
                    name: f.name.name.clone(),
                    span: f.name.span,
                    ty: (*sig.ret).clone(),
                    known: self.const_values.get(&f.symbol).copied(),
                }
            })
            .collect();
        loop {
            match crate::consts::evaluate(lifted, &mut self.info, &self.adts, &consts, which)? {
                crate::consts::Evaluated::Done => return Ok(()),
                // Functions a const needs were only typed: they're checked
                // in full, as running the program would need.
                crate::consts::Evaluated::Unchecked(symbols) => {
                    if let Err(e) = self.finish_library_fns(prog, &symbols) {
                        unreachable!("the libraries don't check: {}", e.message);
                    }
                }
            }
        }
    }

    /// Works out consts `which` as `work_out` does, those written as
    /// lengths first, then refuses a type of the program's own too big for
    /// memory (`too_big`), then works out the rest: a const of such a type
    /// would be made as it's worked out, as the interpreter's slots.
    fn work_out_sized(
        &mut self,
        prog: &Program,
        lifted: &Program,
        which: &[String],
    ) -> Result<(), Error> {
        let lengths: HashSet<&String> = self.info.lengths.values().collect();
        let (first, rest): (Vec<String>, Vec<String>) =
            which.iter().cloned().partition(|c| lengths.contains(c));
        if !first.is_empty() {
            self.work_out(prog, lifted, &first)?;
        }
        self.too_big()?;
        if !rest.is_empty() {
            self.work_out(prog, lifted, &rest)?;
        }
        Ok(())
    }

    /// The consts whose values aren't known yet that `wanted` says to work
    /// out, by symbol.
    fn consts_to_work_out(&self, wanted: impl Fn(&FnDef) -> bool) -> Vec<String> {
        (self.fns.iter())
            .filter(|f| f.konst && !self.info.const_values.contains_key(&f.symbol))
            .filter(|f| wanted(f))
            .map(|f| f.symbol.clone())
            .collect()
    }

    /// Keeps the libraries' consts' values worked out so far, for the next
    /// program's checking in full (`LIBRARY_CONSTS`).
    fn keep_library_consts(&self) {
        let mut kept = LIBRARY_CONSTS.lock().expect("never poisoned");
        for f in self
            .fns
            .iter()
            .filter(|f| f.konst && self.modules.in_library(f.module))
        {
            let value = self.info.const_values.get(&f.symbol);
            let body = (self.info.mir).get(&crate::mir::Key::Fn(f.symbol.clone()));
            if let (Some(value), Some(body)) = (value, body) {
                kept.entry(f.symbol.clone())
                    .or_insert_with(|| (value.clone(), body.clone()));
            }
        }
    }

    /// Where the package being checked starts (`PackageContext`).
    fn package_context(&self) -> PackageContext {
        PackageContext {
            from: self.from,
            leaves_from: self.leaves_from,
            imports_from: self.imports_from,
            refs_from: self.refs_from,
            impls_from: self.impls_from,
            package: self.package,
            spans_from: self.spans_from,
        }
    }

    fn set_package_context(&mut self, c: PackageContext) {
        self.from = c.from;
        self.leaves_from = c.leaves_from;
        self.imports_from = c.imports_from;
        self.refs_from = c.refs_from;
        self.impls_from = c.impls_from;
        self.package = c.package;
        self.spans_from = c.spans_from;
    }

    /// Checks the body of `f`, which has id `id`, top-level or nested: in
    /// full, or (not `full`) only its types (see `only_typed`).
    fn body(&mut self, f: &FnDecl, id: FnId, full: bool) -> Result<(), Error> {
        self.current = Some(id);
        self.module = f.module;
        let scheme = self.fns[id.0].scheme.clone();
        let Type::Fn(sig) = &scheme.ty else {
            unreachable!("a function has a function type")
        };
        let def = self.method_decl(id).unwrap_or(Some(f.name.span));
        let (kind, ty) = match f.is_const() {
            true => (NoteKind::Const(f.name.name.clone()), (*sig.ret).clone()),
            false => (NoteKind::Fn(f.name.name.clone()), scheme.ty.clone()),
        };
        self.note(f.name.span, kind, Some(ty), def);
        // Inside the body its type parameters are in scope, and opaque:
        // `Type::Param` is equal only to itself. Its bounds hold. Each of
        // these that's set here is the function's: `Checker::nested` puts
        // it aside (`scope::Outer`) for the function a nested one is in.
        self.type_params = scheme.params.clone();
        self.const_decls.extend(consts(&f.generics));
        self.lifetimes = scheme.lifetimes.clone();
        self.adts.proj.env = scheme.preds.clone();
        self.adts.proj.local = scheme.eqs.clone();
        self.effect_bounds = scheme.effect_bounds.clone();
        self.goals.clear();
        let scope = self.locals.len();
        for (i, p) in f.params.iter().enumerate() {
            if p.name.name != "_" && f.params[..i].iter().any(|q| q.name.name == p.name.name) {
                return Err(Error::ty(
                    p.name.span,
                    format!("parameter `{}` is declared twice", p.name.name),
                ));
            }
            let ty = sig.params[i].clone();
            self.mention(&ty);
            self.well_formed(&ty, p.ty.span)?;
            let mut local = Local::param(&p.name, ty);
            local.mutable = p.mutable.is_some();
            local.mut_span = p.mutable.map(|m| Span::new(m.start, p.name.span.start));
            if !self.written_out(&p.ty).refinements().is_empty() {
                self.refined_params.insert(local.id());
            }
            self.fn_params.insert(local.id(), local.mutable);
            self.note_binds(std::slice::from_ref(&local), false);
            self.bind(&local);
            self.locals.push(local);
        }
        // A parameter a refinement names is used: by what it says.
        for i in self.named_params(&self.fns[id.0].symbol) {
            self.locals[scope + i].used = true;
        }
        let ret = (*sig.ret).clone();
        self.mention(&ret);
        self.well_formed(&ret, f.ret.span)?;
        let vars = self.vars.len();
        // In its own body, each of its opaque types is the type it stands
        // for, to be inferred, which must have what its bounds say.
        let mut hidden = Vec::new();
        let symbol = self.fns[id.0].symbol.clone();
        let ret = self.hide(&ret, &symbol, &f.name.name, &mut hidden)?;
        self.ret = Some(ret.clone());
        self.loops.clear();
        self.diverges = None;
        self.check(&f.body, &ret)?;
        self.end_scope(scope);
        // Its types first, then the borrow checker, which builds its MIR,
        // then its refinements, and then its effects, which proofs decide
        // of operators: nothing before them depends on what they are (see
        // docs/64-phase-order.md). The borrow checker's warnings come last,
        // as they always did.
        let closures = self.solve_types(vars)?;
        if !full {
            // Its effects, as far as what's within what says, for the
            // types of its closures and of the calls it makes, but not
            // checked: that waits, with its borrows and proofs, for it to
            // be checked in full.
            let _ = self.least_effects(vars);
            self.resettle_closures(&closures);
            self.obligations.clear();
            self.effect_sites.clear();
            self.unwraps.clear();
            self.dropped.clear();
            self.unsafe_blocks.clear();
            self.unsafe_uses.clear();
            return Ok(());
        }
        self.fresh_mir.borrow_mut().clear();
        self.refine_mir.borrow_mut().clear();
        self.reveal_hidden(f, &hidden, true)?;
        let borrowed = crate::borrowck::check(self, f, &symbol, &scheme)?;
        self.solve_effects(vars, f, &closures)?;
        self.reveal_hidden(f, &hidden, false)?;
        for (call, err) in std::mem::take(&mut self.unwraps) {
            if self.solved(&err) == Type::Never {
                self.warnings.push(lints::unwrap_infallible(&call));
            }
        }
        // One that isn't `Discard` can't be thrown away at all, which is
        // an error of its own.
        for (at, t) in std::mem::take(&mut self.dropped) {
            let t = self.solved(&t);
            if let Type::Adt(symbol, _, args) = &t
                && symbol == RESULT
                && args.get(1).is_some_and(|e| *e != Type::Never)
                && self.is_discard(&t)
            {
                self.warnings.push(lints::unused_results(at));
            }
        }
        self.body_effects(f, &sig.effects)?;
        self.warnings.extend(borrowed);
        Ok(())
    }

    /// What the opaque types function `f` returns stand for, `hidden`, by
    /// the variables they were in its body: first, for the borrow checker,
    /// with effects that may not be settled yet, and then (not `first`)
    /// once they are.
    fn reveal_hidden(
        &mut self,
        f: &FnDecl,
        hidden: &[(String, Type)],
        first: bool,
    ) -> Result<(), Error> {
        for (s, var) in hidden {
            let t = self.solution(var);
            let span = self.traits.opaques[s].span;
            if first && t == Type::Never {
                return Err(Error::ty(
                    span,
                    format!(
                        "can't tell what type `{}` returns: it never returns, so nothing \
                             says which type this is",
                        f.name.name
                    ),
                ));
            }
            self.traits.opaques.get_mut(s).expect("defined").hidden = Some(t.clone());
            self.adts.proj.opaques.get_mut(s).expect("defined").hidden = Some(t);
        }
        Ok(())
    }

    /// Keeps the MIR the borrow checker built of the function being
    /// checked, and of its closures, for running, once its effects are
    /// settled: with them in its types (see `borrowck::check`).
    fn keep_mir(&mut self) {
        let fresh = std::mem::take(&mut *self.fresh_mir.borrow_mut());
        let mut mir = self.mir.borrow_mut();
        for (key, mut body) in fresh {
            body.map_types(&mut |t| self.solved(t));
            mir.insert(key, std::sync::Arc::new(body));
        }
    }

    /// What every struct and enum is made of, by symbol.
    /// Checks that `field` of the struct with symbol `symbol` can be seen
    /// here, as its `pub` or `export` says.
    fn field_visible(&self, symbol: &str, field: &Ident) -> Result<(), Error> {
        let Some(def) = self.types.iter().find(|d| d.symbol == symbol) else {
            return Ok(());
        };
        let Some(&(_, level)) = def.fields.iter().find(|(name, _)| *name == field.name) else {
            return Ok(());
        };
        if self.modules.visible(def.module, level, self.module) {
            return Ok(());
        }
        Err(Error::ty(
            field.span,
            format!(
                "field `{}` of `{}` {}",
                field.name,
                source_name(symbol),
                self.modules.hidden_by(def.module, level)
            ),
        ))
    }

    /// Checks that the struct with symbol `symbol`, written at `at` in a
    /// literal or pattern, isn't intrinsic: what's in one is the
    /// compiler's, so a literal would be one with nothing behind it, and a
    /// pattern would use one up without its methods.
    fn not_intrinsic(&self, symbol: &str, at: Span) -> Result<(), Error> {
        match self.types.iter().find(|d| d.symbol == symbol) {
            Some(def) if def.intrinsic.is_some() => Err(Error::ty(
                at,
                format!(
                    "`{}` is intrinsic: only its own functions make one or take one apart",
                    source_name(symbol)
                ),
            )),
            _ => Ok(()),
        }
    }

    /// Is the struct with symbol `symbol` abstract here: does it have
    /// fields that can't be seen? Then code here can only take it apart if
    /// its module says that's fine, by making it `Discard` (see
    /// `moves::abstraction`).
    pub(crate) fn is_abstract(&self, symbol: &str) -> bool {
        self.types.iter().any(|d| {
            d.symbol == symbol
                && (d.fields.iter()).any(|&(_, l)| !self.modules.visible(d.module, l, self.module))
        })
    }

    /// Is `span` a `?`'s, so that what's there is one of the calls it means
    /// (see `modules::Rewrite::try_expr`)?
    pub(crate) fn is_try(&self, span: Span) -> bool {
        self.modules.tries.contains(&span)
    }

    /// Is `span` where the `else` arm of what an `if let`, `while let` or
    /// `let .. else` means is, and if so, of which (see
    /// `modules::Rewrite::if_let`)?
    pub(crate) fn else_of(&self, span: Span) -> Option<modules::ElseOf> {
        self.modules.elses.get(&span).copied()
    }

    /// What a `return` here returns from, for messages: the innermost
    /// closure, or else the function.
    pub(crate) fn returning_from(&self) -> String {
        match (
            self.loops
                .iter()
                .any(|t| matches!(t, expr::Target::Closure)),
            self.current,
        ) {
            (false, Some(f)) => format!("`{}`", self.fns[f.0].name.name),
            _ => "this closure".to_string(),
        }
    }

    /// Is `t` a struct or enum of a library built into the compiler, which
    /// a program can't change?
    pub(crate) fn is_library_type(&self, t: &Type) -> bool {
        let Type::Adt(symbol, ..) = t else {
            return false;
        };
        (self.types.iter()).any(|d| d.symbol == *symbol && self.modules.in_library(d.module))
    }

    /// The module of the struct or enum with symbol `symbol`, for messages.
    /// Is the code being checked in the module that declares struct or
    /// enum `symbol`, or one inside it, where its private fields are seen?
    pub(crate) fn within_module_of(&self, symbol: &str) -> bool {
        self.types
            .iter()
            .any(|d| d.symbol == symbol && self.modules.within(self.module, d.module))
    }

    pub(crate) fn module_of(&self, symbol: &str) -> String {
        let def = self.types.iter().find(|d| d.symbol == symbol);
        self.modules.describe(def.map_or(ROOT, |d| d.module))
    }

    /// `t`, written where a refinement can be, as the refinement checker
    /// read it: with the aliases written out (`check/written.rs`).
    pub(crate) fn as_read<'t>(&'t self, t: &'t TypeExpr) -> &'t TypeExpr {
        self.info.written.get(&t.id).unwrap_or(t)
    }

    pub(crate) fn adts(&self) -> &Adts {
        &self.adts
    }

    /// What the borrow checker needs to know about the bodies checked.
    pub(crate) fn typed(&self) -> &Typed {
        &self.typed
    }

    /// The root module of the package being checked: whose kernels a call
    /// of `core::gpu::ptx` in it gives (docs/114-kernels.md).
    pub(crate) fn package_being_checked(&self) -> usize {
        self.package
    }

    /// `t` with the type variables in it replaced by what they turned out
    /// to be, and each closure type with its regions.
    pub(crate) fn solution(&self, t: &Type) -> Type {
        self.closure_regions(&self.solved(t))
    }

    /// `t`, with each closure type in it with as many regions as the
    /// closure has lifetime parameters, erased. The checker, which ignores
    /// regions, makes them with none, before it knows how many.
    fn closure_regions(&self, t: &Type) -> Type {
        let t = t.map(|p| self.closure_regions(p));
        match t {
            Type::Adt(symbol, regions, args)
                if let Some(c) = self.traits.closures.get(&symbol)
                    && regions.len() != c.lifetimes.len() =>
            {
                Type::Adt(symbol, vec![Region::Erased; c.lifetimes.len()], args)
            }
            t => t,
        }
    }

    /// Every trait, impl and closure.
    pub(crate) fn traits(&self) -> &Traits {
        &self.traits
    }

    /// How each struct and enum varies with its parameters (see
    /// `borrowck::regions::AdtInfo`).
    pub(crate) fn adt_info(&self) -> std::sync::Arc<crate::borrowck::regions::AdtInfo> {
        self.adts.info()
    }

    /// The `FnId` of function `symbol`, if it's one of `fns`.
    fn fn_position(&self, symbol: &str) -> Option<usize> {
        self.fn_index.get(symbol).copied()
    }

    /// Function `symbol`, if it's one of `fns`.
    fn fn_def(&self, symbol: &str) -> Option<&FnDef> {
        self.fn_position(symbol).map(|i| &*self.fns[i])
    }

    /// The type of function `symbol`, which may be a method of a trait.
    pub(crate) fn scheme(&self, symbol: &str) -> &Scheme {
        if let Some(f) = self.fn_def(symbol) {
            return &f.scheme;
        }
        let methods = self.traits.traits.values().flat_map(|t| &t.methods);
        let m = methods.into_iter().find(|m| m.symbol == symbol);
        &m.expect("a function the checker saw").scheme
    }

    /// If function `id` is a method of an impl of a trait, where the
    /// trait declares it, if anywhere: renaming either renames the other.
    fn method_decl(&self, id: FnId) -> Option<Option<Span>> {
        let symbol = &self.fns[id.0].symbol;
        let d = self
            .traits
            .impls
            .iter()
            .find(|d| d.methods.iter().any(|(_, s)| s == symbol))?;
        let name = &self.fns[id.0].name.name;
        Some(self.traits.method(d.trait_name.as_ref()?, name)?.span)
    }

    /// Type `t`, written inside the function being checked, with lifetimes
    /// meaning what they mean there.
    pub(crate) fn written_type(&self, t: &TypeExpr) -> Option<Type> {
        self.resolve(t).ok()
    }

    /// Records local `l` for the borrow checker.
    fn bind(&mut self, l: &Local) {
        let bind = Bind {
            name: l.name.clone(),
            span: l.def(),
            ty: l.ty.clone(),
            mutable: l.mutable,
            mut_span: l.mut_span,
            by_ref: l.by_ref,
        };
        self.typed.binds.insert(l.id(), bind);
        for site in &l.sites {
            self.typed.sites.insert(site.node, l.id());
        }
    }

    /// What the name of type `t` refers to, if it's a struct or enum, an
    /// outer type parameter (see `names.rs`) or an opaque type.
    fn type_name(&self, t: &TypeExpr) -> Option<TypeName> {
        if let Some(&(i, _)) = self.modules.lengths.get(&t.id) {
            return Some(TypeName::Const(self.fn_symbols[i].clone()));
        }
        if let Some(symbol) = self.opaque_at.get(&t.id) {
            let d = &self.traits.opaques[symbol];
            let (lifetimes, params) = (d.lifetimes.clone(), d.params.clone());
            return Some(TypeName::Opaque(symbol.clone(), lifetimes, params));
        }
        match self.type_names.get(&t.id)? {
            Scoped::Adt(symbol) if let Some(def) = self.aliases.get(symbol) => {
                Some(TypeName::Alias(def.clone()))
            }
            Scoped::Adt(symbol) => {
                let (lts, lengths) = self.arities.get(symbol)?.clone();
                Some(TypeName::Adt(symbol.clone(), lts, lengths))
            }
            Scoped::OuterParam(keyword, item) => Some(TypeName::OuterParam(keyword, item.clone())),
        }
    }

    /// The symbol of the struct or enum that the type name written at
    /// `span` refers to, if it's one.
    fn adt_symbol(&self, id: NodeId) -> Option<&str> {
        match self.type_names.get(&id)? {
            Scoped::Adt(symbol) => Some(symbol),
            Scoped::OuterParam(..) => None,
        }
    }

    /// A type written where type parameters `params` are in scope, and
    /// lifetimes mean what `lts` says.
    fn resolve_with(
        &self,
        t: &TypeExpr,
        params: &Params,
        lts: &mut Lifetimes,
    ) -> Result<Type, Error> {
        resolve(
            t,
            &|_, t| self.type_name(t),
            &|s, tr, name, t, k| self.projection(s, tr, name, t, k),
            params,
            lts,
        )
    }

    /// As `resolve_with`, but of a type a refinement can be in: a
    /// function's parameter's or result's, a `let`'s or a field's. It's the
    /// type without its refinements (`generics::resolve_refined`).
    fn resolve_refined_with(
        &self,
        t: &TypeExpr,
        params: &Params,
        lts: &mut Lifetimes,
    ) -> Result<Type, Error> {
        generics::resolve_refined(
            t,
            &|_, t| self.type_name(t),
            &|s, tr, name, t, k| self.projection(s, tr, name, t, k),
            params,
            lts,
        )
    }

    /// As `resolve_with`, but where any type may be, sized or not: the
    /// subject of a bound, or a type argument for an `unsized` parameter.
    fn resolve_unsized_with(
        &self,
        t: &TypeExpr,
        params: &Params,
        lts: &mut Lifetimes,
    ) -> Result<Type, Error> {
        generics::resolve_unsized(
            t,
            &|_, t| self.type_name(t),
            &|s, tr, name, t, k| self.projection(s, tr, name, t, k),
            params,
            lts,
        )
    }

    /// Effects written where type and effect parameters `params` are in
    /// scope, and lifetimes mean what `lts` says.
    fn resolve_effects_with(
        &self,
        e: &EffectSet,
        params: &Params,
        lts: &mut Lifetimes,
    ) -> Result<Type, Error> {
        resolve_effects(
            e,
            &|_, t| self.type_name(t),
            &|s, tr, name, t, k| self.projection(s, tr, name, t, k),
            params,
            lts,
        )
    }

    /// As `type_name`, of a type written inside the function being
    /// checked, or in its signature's refinements: in a method of an impl,
    /// `Self` is the impl's type, as it is in the method's signature, and
    /// in a path, `Self::new()`. A trait's method has `Self` among its type
    /// parameters, as it's any type of the trait's.
    fn type_name_here(&self, name: &str, t: &TypeExpr) -> Option<TypeName> {
        match &self.self_ty {
            Some(s) if name == "Self" => Some(TypeName::This(s.clone())),
            _ => self.type_name(t),
        }
    }

    /// As `resolve_with`, of a type written inside the function being
    /// checked: `Self` is its impl's type, if it's an impl's method.
    fn resolve_here_with(
        &self,
        t: &TypeExpr,
        params: &Params,
        lts: &mut Lifetimes,
    ) -> Result<Type, Error> {
        resolve(
            t,
            &|name, t| self.type_name_here(name, t),
            &|s, tr, name, t, k| self.projection(s, tr, name, t, k),
            params,
            lts,
        )
    }

    /// As `resolve_here_with`, but where any type may be, sized or not: a
    /// type argument for an `unsized` parameter.
    fn resolve_unsized_here_with(
        &self,
        t: &TypeExpr,
        params: &Params,
        lts: &mut Lifetimes,
    ) -> Result<Type, Error> {
        generics::resolve_unsized(
            t,
            &|name, t| self.type_name_here(name, t),
            &|s, tr, name, t, k| self.projection(s, tr, name, t, k),
            params,
            lts,
        )
    }

    /// A type written inside the function being checked.
    fn resolve(&self, t: &TypeExpr) -> Result<Type, Error> {
        let mut lts = Lifetimes::Body {
            declared: &self.lifetimes,
        };
        self.resolve_here_with(t, &self.type_params, &mut lts)
    }

    /// A type written inside the function being checked, where a
    /// refinement can be: a `let`'s.
    fn resolve_refined(&self, t: &TypeExpr) -> Result<Type, Error> {
        let mut lts = Lifetimes::Body {
            declared: &self.lifetimes,
        };
        generics::resolve_refined(
            t,
            &|name, t| self.type_name_here(name, t),
            &|s, tr, name, t, k| self.projection(s, tr, name, t, k),
            &self.type_params,
            &mut lts,
        )
    }

    /// Rejects polymorphic recursion: see `generics::polymorphic_recursion`.
    /// The graph is of everything monomorphisation copies: functions, and
    /// the derived `Eq`s' `eq`s; structs and enums, and impls' associated
    /// types (as `assoc_regular`'s); and each impl's dictionaries, from
    /// which its methods and associated types are reached, with an edge to
    /// one from wherever a proof picks the impl (see `traits/dicts.rs`).
    ///
    /// Invariant: every copy monomorphisation can make is of a use here.
    /// So every call or naming of a generic function a body can make, at
    /// its type arguments, is in `info.instances`: calls, method calls,
    /// paths, and `==`, which calls `<Eq>::eq`; and the impl a trait's
    /// method runs is picked by a proof that's here, at a call on a type
    /// with a head, or where a bound was proved by the impl. So is every
    /// call made by something that isn't a function of the program: a
    /// derived `Eq`'s `==` on each field, below, and a `discard` of its
    /// own, made with each copy of its type (`discard_uses`). And every
    /// type a copy mentions is: in its signature, its instances' type
    /// arguments, and its hidden types. Whatever makes monomorphisation
    /// copy something new must add its uses here too.
    ///
    /// A projection in a type argument, `f::<T::Out>`, can stand for a
    /// type as much bigger than `T` as an impl likes, so an edge through it
    /// has unbounded weight (`generics::polymorphic_recursion`), and any
    /// cycle through it is rejected.
    ///
    /// A closure's type is a type constructor applied to the type parameters
    /// in scope, so passing a closure that holds a `G` where a `G` was, as
    /// `f(|| g())` in `f<G>`, is an edge that grows, like `f::<Box<G>>`.
    /// So is an opaque type, applied to its function's type parameters:
    /// `g(wrap(x))` in `g<T>`, for `wrap<T>(x: T) -> impl Discard`. What it
    /// stands for is a finite type of those, which holds no opaque type
    /// that leads back to it (`opaque_cycles`), so replacing each with
    /// that, as monomorphisation does, makes no more copies than there are
    /// of the opaque types.
    /// What a closure's body uses is in the function it's in, by where it
    /// is, and is copied with it.
    ///
    /// What the libraries add to the graph, which their checking found
    /// (`keep_library_graphs`), is only gone through as far as a program's
    /// uses reach it (`generics::polymorphic_recursion_after`).
    fn no_polymorphic_recursion(&self) -> Result<(), Error> {
        let derived_eq = self.derived_eqs();
        let (dicts, type_dicts) = traits::dict_names(&self.traits.impls);
        let ix = self.index((&dicts, &type_dicts), &derived_eq);
        let nodes = self.assoc_nodes();
        let params = self.graph_params(&ix, &nodes);
        let current = |s| self.current(s);
        let kept = self.library_graphs.as_deref();
        let uses = self.graph_uses(&ix, &nodes, traits::After(kept));
        let Some(g) = kept else {
            return generics::polymorphic_recursion(&uses, &params, &current);
        };
        let found = generics::polymorphic_recursion_after(&g.all, &uses, &params, &current);
        #[cfg(test)]
        {
            let all = self.graph_uses(&ix, &nodes, traits::After(None));
            let full = generics::polymorphic_recursion(&all, &params, &current);
            generics::compare_kept("all", &g.all, &uses, &all, &found, &full);
        }
        found
    }

    /// The node of each derived `Eq`'s `eq`, each derived `Ord`'s `cmp`,
    /// and each derived `Debug`'s `fmt`, by impl, with its type parameters:
    /// not functions of the program, but each does what one would, `==`,
    /// `Ord::cmp` or `Debug::fmt` on each field, so each is a node of its
    /// own. `fmt`'s sink is a parameter no program can name.
    fn derived_eqs(&self) -> Vec<Option<(String, Vec<String>)>> {
        (self.traits.impls.iter())
            .map(|d| {
                let (name, own) = match d.trait_name.as_deref() {
                    Some(EQ) if d.derived => ("Eq>::eq", None),
                    Some(ORD) if d.derived => ("Ord>::cmp", None),
                    Some(DEBUG) if d.derived => ("Debug>::fmt", Some(DERIVED_SINK.to_string())),
                    _ => return None,
                };
                let params = d.params.iter().cloned().chain(own).collect();
                Some((format!("<{} as {name}", d.self_ty.symbols()), params))
            })
            .collect()
    }

    /// The uses of the graph `no_polymorphic_recursion` goes through, of
    /// what's after `after` (`traits::After`), in source order, so the first
    /// one is reported.
    fn graph_uses<'a>(
        &'a self,
        ix: &traits::Index<'a>,
        nodes: &'a [(usize, String, String)],
        after: traits::After,
    ) -> Vec<generics::Use<'a>> {
        let eq = ix.method_symbol(&traits::trait_method_symbol(EQ, "eq"));
        let fmt = (self.traits.traits.contains_key(DEBUG))
            .then(|| ix.method_symbol(&traits::trait_method_symbol(DEBUG, "fmt")));
        let cmp = (self.traits.traits.contains_key(ORD))
            .then(|| ix.method_symbol(&traits::trait_method_symbol(ORD, "cmp")));
        let mut uses = Vec::new();
        let impls = self.traits.impls.iter().enumerate().skip(after.impls());
        for (k, d) in impls {
            let (Some((from, _)), Type::Adt(symbol, ..)) = (&ix.derived_eq[k], &d.self_ty) else {
                continue;
            };
            let tr = d.trait_name.as_deref();
            for (_, f) in traits::fields(&self.adts[symbol].kind) {
                match (tr, fmt, cmp) {
                    (Some(DEBUG), Some(fmt), _) => {
                        let sink = Type::Param(DERIVED_SINK.into(), false);
                        self.call_uses(ix, (from, d.span), fmt, &[f, sink], &mut uses);
                    }
                    (Some(ORD), _, Some(cmp)) => {
                        self.call_uses(ix, (from, d.span), cmp, &[f], &mut uses)
                    }
                    _ => self.call_uses(ix, (from, d.span), eq, &[f], &mut uses),
                }
            }
        }
        // Which function each use is in, from where they are: of those
        // after `after`'s, as theirs are in theirs.
        let fns = &self.fns[after.fns()..];
        for (id, instance) in &self.info.instances {
            let span = &self.instance_at[id];
            // The innermost function it's in.
            let from = fns
                .iter()
                .filter(|f| f.body.start <= span.start && span.end <= f.body.end)
                .min_by_key(|f| f.body.end - f.body.start);
            let Some(from) = from else { continue };
            let mut site = traits::Site::types(ix, &from.symbol, *span, &mut uses);
            match instance {
                Instance::Fn(_, args) => {
                    for t in args {
                        self.mention_uses(&mut site, t);
                    }
                }
                Instance::Adt(name, args) => {
                    let t = Type::Adt(name.clone(), Vec::new(), args.clone());
                    self.mention_uses(&mut site, &t);
                }
            }
            if let Instance::Fn(to, args) = instance {
                self.call_uses(ix, (&from.symbol, *span), to, args, &mut uses);
            }
        }
        // Each function's copies mention the types in its signature.
        for f in fns {
            let mut site = traits::Site::types(ix, &f.symbol, f.name.span, &mut uses);
            self.mention_uses(&mut site, &f.scheme.ty);
        }
        // What an opaque type's hidden type implements was proved in its
        // function, which picked the impls; and its copies mention it.
        for (symbol, o) in &self.traits.opaques {
            let (Some(hidden), Some(from)) = (&o.hidden, ix.fn_symbol(&o.owner)) else {
                continue;
            };
            if self.fn_position(from).is_none_or(|i| i < after.fns()) {
                continue;
            }
            let generic = o.generic(symbol);
            let mut site = traits::Site::new(ix, from, o.span, &mut uses);
            for p in &o.preds {
                let t = replace(&p.ty, &generic, hidden);
                self.proof_uses(&mut site, &t, &p.trait_name);
            }
            self.mention_uses(
                &mut traits::Site::types(ix, from, o.span, &mut uses),
                hidden,
            );
        }
        uses.extend(self.dict_uses(ix, nodes, false, after));
        uses.extend(self.unknown_uses(ix, after));
        uses.extend(self.type_graph(ix, nodes, after));
        uses.extend(self.discard_uses(after));
        uses.sort_by_key(|u| u.span.start);
        uses
    }

    /// Keeps what the checks against polymorphic recursion find of the
    /// libraries `self` has checked, for every program's checking, which
    /// adds to it (`traits::LibraryGraphs`).
    fn keep_library_graphs(&mut self) {
        self.library_graphs = None;
        let derived_eq = self.derived_eqs();
        let (dicts, type_dicts) = traits::dict_names(&self.traits.impls);
        let ix = self.index((&dicts, &type_dicts), &derived_eq);
        let nodes = self.assoc_nodes();
        let params = self.graph_params(&ix, &nodes);
        let all = generics::Kept::new(&self.graph_uses(&ix, &nodes, traits::After(None)), &params);
        let types = self.assoc_uses(&ix, &nodes, traits::After(None));
        let types = generics::Kept::new(&types, &params);
        let graphs = traits::LibraryGraphs::new(self, types, all);
        self.library_graphs = Some(std::sync::Arc::new(graphs));
    }

    /// Is `span` in the package being checked, rather than one before it?
    /// What breaks a rule only with the packages before it is its fault,
    /// as each of those kept the rules on its own.
    pub(super) fn current(&self, span: Span) -> bool {
        span.start >= self.spans_from
    }

    /// What the function being checked refers to.
    fn uses(&mut self) -> &mut Uses {
        let f = self.current.expect("checking outside a function");
        &mut self.uses[f.0]
    }

    /// Notes that the function being checked mentions type `t`.
    fn mention(&mut self, t: &Type) {
        adt_names(t, &mut self.uses().types);
    }

    /// Leaves a scope: drops the locals from `scope` on, warning about any
    /// that were never used. A name starting with `_` says that's on purpose,
    /// and a method that doesn't use `self` can't do without it.
    fn end_scope(&mut self, scope: usize) {
        for local in self.locals.split_off(scope) {
            if !local.used && !local.name.starts_with('_') && local.name != "self" {
                self.unused.push((self.warnings.len(), local.ty.clone()));
                self.warnings.push(unused(&local));
            }
        }
    }

    //   Γ ⊢ e : !
    //  ----------- (T-Never)
    //   Γ ⊢ e : T
    //
    // An expression of type `!` never finishes, so it never gives a value of
    // the wrong type, or any: it can be used as one of any type. That's
    // *ex falso quodlibet*, from nothing, anything.
    //
    // This rule isn't syntax-directed: it applies to any expression. So it's
    // only used where the type wanted is known, as `fits`, rather than by
    // `unify`, which would have to guess.
}

/// `t` with each `from` in it replaced by `to`.
fn replace(t: &Type, from: &Type, to: &Type) -> Type {
    match t == from {
        true => to.clone(),
        false => t.map(|p| replace(p, from, to)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The libraries' functions that declare nothing in their bodies, found
    /// as each library is read, before it's checked, are those that do
    /// once they're checked: checking declares nothing in a body.
    #[test]
    fn flat_functions_stay_flat() {
        let mut prog = libraries().prog.clone();
        let flat = std::mem::take(&mut prog.flat);
        assert!(flat.len() > 1000, "{} flat functions", flat.len());
        assert!(
            *flat == crate::ast::flat_fns(&prog),
            "a function declares something once checked"
        );
    }

    impl Checker {
        /// What checking the libraries left, as `base` has it, which a
        /// program's checking must leave as it is: their traits, impls,
        /// opaque types, closures, structs and enums, functions' types and
        /// modules' names. Shown in a fixed order, as hash maps have none.
        pub(in crate::check) fn library_part(&self, base: &Checker) -> Vec<String> {
            let mut out = Vec::new();
            let sorted = |keys: Vec<&String>| {
                let mut keys: Vec<String> = keys.into_iter().cloned().collect();
                keys.sort();
                keys
            };
            for name in sorted(base.traits.traits.keys().collect()) {
                out.push(format!("trait {name}: {:?}", self.traits.traits[&name]));
            }
            for d in &self.traits.impls[..base.traits.impls.len()] {
                out.push(format!("impl {d:?}"));
            }
            for s in sorted(base.traits.opaques.keys().collect()) {
                out.push(format!("opaque {s}: {:?}", self.traits.opaques[&s]));
            }
            for s in sorted(base.traits.closures.keys().collect()) {
                out.push(format!("closure {s}: {:?}", self.traits.closures[&s]));
            }
            for s in sorted(base.adts.keys().collect()) {
                out.push(format!("type {s}: {:?}", self.adts[&s]));
            }
            for f in &self.fns[..base.fns.len()] {
                out.push(format!("fn {}: {:?}", f.symbol, f.scheme));
            }
            // Not the crate root's, which is the program's.
            for m in &self.modules.mods[1..base.modules.mods.len()] {
                for (ns, table) in [("type", &m.types), ("value", &m.values)] {
                    for name in sorted(table.keys().collect()) {
                        let item = table[&name].item;
                        out.push(format!("{} {ns} {name}: {item:?}", m.path));
                    }
                }
            }
            out
        }
    }

    /// Each library is checked on its own, before any program, against
    /// those before it: core alone, then alloc. Checking a program goes on
    /// from there and must leave what's known of them as it was, whether
    /// the program checks or not: else a library would mean something
    /// different with some programs than alone.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "checking is the same everywhere, and this takes a while"
    )]
    fn checking_a_program_leaves_the_libraries_as_they_were() {
        let libraries = libraries();
        let base = libraries.full().lock().unwrap().clone();
        let want = base.library_part(&base);
        assert!(want.len() > 100, "only {} things known", want.len());
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/t");
        let mut paths: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "t"))
            .collect();
        paths.sort();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let failures: Vec<String> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    s.spawn(|| {
                        let base = libraries.full().lock().unwrap().clone();
                        let mut failures = Vec::new();
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(path) = paths.get(i) else {
                                return failures;
                            };
                            let src = std::fs::read_to_string(path).unwrap();
                            let (_, prog) = crate::load::load(path, &src, &crate::no_files);
                            let Ok(mut prog) = prog else {
                                continue;
                            };
                            let mut cx = base.clone();
                            let _ = cx.package(&mut prog, ROOT, libraries.prog.counts());
                            let got = cx.library_part(&base);
                            if let Some((w, g)) = want.iter().zip(&got).find(|(w, g)| w != g) {
                                let name = path.file_name().unwrap().to_string_lossy();
                                failures.push(format!("{name}:\n  was {w}\n  now {g}"));
                            }
                        }
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        });
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// What a program's checking sees of the libraries (`seen`), or also
    /// what running it needs of them: MIR and proofs.
    fn libraries_known(cx: &Checker, seen: bool, untyped: &[Span]) -> Vec<String> {
        let mut out = cx.library_part(cx);
        let mut sorted = |mut v: Vec<String>| {
            v.sort();
            out.extend(v);
        };
        let at = |id| cx.instance_at.get(id);
        let in_untyped = |id| {
            at(id).is_some_and(|s: &Span| {
                (untyped.iter()).any(|b| b.start <= s.start && s.end <= b.end)
            })
        };
        sorted(
            (cx.info.instances.iter())
                .filter(|(id, _)| !in_untyped(id))
                .map(|(id, i)| format!("instance {id:?} {i:?} at {:?}", at(id)))
                .collect(),
        );
        sorted(
            cx.inferred
                .iter()
                .map(|(f, t)| format!("inferred {f} {t:?}"))
                .collect(),
        );
        // A library's const that isn't exported, and whose value the logic
        // doesn't know, no program sees, so it's only typed until the
        // libraries are finished (`only_typed`).
        let seen_const = |c: &String| {
            !seen
                || (cx.fns.iter()).any(|f| {
                    let known = match &f.scheme.ty {
                        Type::Fn(sig) => {
                            matches!(*sig.ret, Type::Int(_) | Type::Char | Type::Bool)
                        }
                        _ => false,
                    };
                    &f.symbol == c && (f.is_static || f.level == crate::ast::Level::Export || known)
                })
        };
        sorted(
            cx.const_values
                .iter()
                .filter(|(c, _)| seen_const(c))
                .map(|(c, k)| format!("const {c} {k:?}"))
                .collect(),
        );
        if !seen {
            sorted(
                cx.info
                    .proved
                    .iter()
                    .map(|id| format!("proved {id:?}"))
                    .collect(),
            );
            // Kept by the checker, or moved to what it tells lowering.
            let mir = cx.mir.borrow();
            sorted(
                (mir.iter().chain(&cx.info.mir))
                    .map(|(k, b)| format!("mir {k:?} {b:?}"))
                    .collect(),
            );
        }
        out
    }

    /// The first difference of `got` from `want`, if there's one.
    fn same(want: &[String], got: &[String], what: &str) {
        if let Some((w, g)) = want.iter().zip(got).find(|(w, g)| w != g) {
            panic!("checked at once: {w}\n{what}: {g}");
        }
        assert_eq!(want.len(), got.len(), "{what}");
    }

    /// The libraries with the bodies that were only typed checked in full
    /// later (`Libraries::full`) are what checking them in full at once
    /// gives: checking a body depends on the others only through what they
    /// declare, and through what's inferred of them, which isn't left for
    /// later.
    #[test]
    fn libraries_typed_then_finished_are_libraries_checked_in_full() {
        let (_, prog, at_once) = check_libraries(false);
        let (_, typed_prog, typed) = check_libraries(true);
        assert_eq!(prog.next_id, typed_prog.next_id, "the same nodes");
        assert!(
            typed.typed_only.len() > 100,
            "only {} typed",
            typed.typed_only.len()
        );
        // What a program's checking sees is there before they're finished:
        // but the calls in the bodies not even typed, which are no part of
        // polymorphic recursion, as they have no type parameters.
        let untyped: Vec<Span> = typed.untyped.iter().map(|&i| typed.fns[i].body).collect();
        assert!(untyped.len() > 100, "only {} not typed", untyped.len());
        let seen = libraries_known(&typed, true, &untyped);
        same(
            &libraries_known(&at_once, true, &untyped),
            &seen,
            "only typed",
        );
        let mut finished = typed;
        finished.finish_library_bodies(&typed_prog).unwrap();
        let known = libraries_known(&finished, false, &[]);
        same(
            &libraries_known(&at_once, false, &[]),
            &known,
            "finished later",
        );
    }

    /// A library function whose effects are inferred is checked in full on
    /// every `t check`, as its effects are what it's found to have
    /// (`Checker::only_typed`). So the libraries' functions that aren't
    /// exported say theirs, as exported ones always do:
    /// `core::float::dec`'s, inferred, took `t check` of an empty program
    /// from 101 ms to 180 (retrospective 20). One that must be checked in
    /// full for another reason, a const's, a measure's, or one that gives
    /// an opaque type, isn't counted.
    #[test]
    fn library_functions_say_their_effects() {
        let (_, prog, typed) = check_libraries(true);
        let mut inferred = Vec::new();
        for (i, (f, parent, method)) in prog.all_fns().into_iter().enumerate() {
            fn opaque(t: &Type) -> bool {
                matches!(t, Type::Opaque(..)) || t.parts().any(opaque)
            }
            let gives_opaque = match &typed.fns[i].scheme.ty {
                Type::Fn(sig) => opaque(&sig.ret),
                _ => true,
            };
            if f.bodiless()
                || parent.is_some()
                || !typed.modules.in_library(f.module)
                || f.is_const()
                || f.measure.is_some()
                || gives_opaque
                || typed.typed_only.contains(&i)
            {
                continue;
            }
            let of = match method {
                Some(MethodOf::Impl(k)) => format!("{}::", prog.impls[k].self_ty),
                _ => String::new(),
            };
            let at = typed.modules.full_path(f.module);
            inferred.push(format!("{at}::{of}{}", f.name.name));
        }
        assert!(
            inferred.is_empty(),
            "{} library functions have their effects inferred, so they're checked in full \
             on every `t check`; say their `with`:\n{}",
            inferred.len(),
            inferred.join("\n")
        );
    }
}
