//! Monomorphisation: turns a checked program with generics into one
//! without, by making a copy of each generic function, struct and enum for
//! each list of type arguments it's used with. `id(1)` and `id(true)` call
//! two different functions, `id::<i64>` and `id::<bool>`, each of which
//! is plain non-generic code. See docs/04-generics.md.
//!
//! The copies are named after what they're copies of, like `id::<i64>` and
//! `Option::<i64>`. No name in the source can look like that, so they can't
//! clash with anything.
//!
//! The checker has already worked out the type arguments of every use of
//! something generic (`Info::instances`). In a generic function those can
//! mention its own type parameters; the copy for `T = i64` substitutes
//! `i64` for them, and so on down. It finishes because the checker rejects
//! polymorphic recursion.
//!
//! It works on a program with no nested functions or local types left (see
//! `lift.rs`), so everything has a name of its own.
//!
//! A call of a trait's method, like `<Show>::show` at `Self = T`, becomes a
//! call of the impl's: once `T` is known, as it is in each copy, trait
//! resolution finds the one impl of `Show` for it (see `traits.rs`), and the
//! copy is of that impl's `show`, or the trait's default if it has none.
//! It's named after the type and trait, as `<Point as Show>::show`, and an
//! inherent method's after the type, as `<Point>::len`. Traits and impls
//! are gone after this: all that's left of them is plain functions, and
//! which types are `Copy` and `Eq`, which each type's copy says with a
//! `#[derive(..)]`. What the program doesn't spell out, dropping a value
//! and `==` of a built-in or derived `Eq`, becomes *glue*: MIR functions
//! written here, per type (`glue.rs`). A `drop` in a body is of its type's
//! drop glue, left out where that does nothing; an `==` of what isn't a
//! number, `bool`, character or `()` calls the type's own `eq` or its glue,
//! as `<` calls `Ord`'s method.
//!
//! An opaque type, `impl Fn(i64) -> i64` in a function's return type, is
//! replaced by the type it stands for, in the copy at the type arguments
//! it's at (`Projections::reveal`). That's sound for the same reason as for
//! a trait's method: the checker only let callers rely on its bounds, which
//! that type implements, by the impls it'll find here.
//!
//! What a function does is its MIR (`mir.rs`), which the borrow checker
//! built and checked at the function's own types, and kept: each copy is a
//! copy of that, with the copy's types, and calls of what's generic naming
//! the copies they call (`Cx::body`). A closure's MIR is copied with the
//! function it's in. Nothing about control flow changes, so what the
//! borrow checker proved of the generic body holds of every copy. The
//! drops the body's drop elaboration worked out (`borrowck/drops.rs`) are
//! copied too: they depend only on what's moved, which is the same in
//! every copy.
//!
//! The interpreter runs what comes out of here, and `t mono` prints it.

use crate::ast::*;
use crate::check::{self, Info, Instance};
use crate::error::Span;
use crate::traits::{COPY, DEBUG, DISCARD, EQ, FnKind, ORD};
use crate::traits::{Projections, Source};
use crate::types::{Params, Region, Subst, Type};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

mod glue;
mod promote;
pub(crate) use glue::{glue_name, is_glue};

/// A lifted, monomorphised program, ready for the interpreter.
pub struct Executable {
    program: Program,
    /// The MIR of each function's copy that has a body, and each
    /// closure's, by name (see `Mono::bodies`).
    bodies: HashMap<String, crate::mir::Body>,
    /// For `main` and each test that gives back a `Result`, by symbol,
    /// the copy of `std::rt::report` that reports its error.
    reports: HashMap<String, String>,
    /// For `main` and each test, by symbol, the drop glue of what it gives
    /// back, if dropping that does anything.
    entry_drops: HashMap<String, String>,
    /// What's in each struct, enum and closure type the bodies use, by its
    /// copy's name (`mangle`): what a backend lays out (`Shape`).
    shapes: HashMap<String, Shape>,
    /// Every type the bodies use, of a local or named by a statement, and
    /// every type in those and that their structs, enums and closures hold,
    /// once each: where `size::too_big` looks for one too big for memory.
    types: Vec<Type>,
    /// The body each closure type runs, by the type's copy's name: what a
    /// backend calls, where the interpreter looks at the closure's value.
    closure_bodies: HashMap<String, String>,
    /// The types of the parameters and result of each copy of an
    /// intrinsic or import, by name: what a backend implements.
    intrinsic_sigs: HashMap<String, (Vec<Type>, Type)>,
    /// The type arguments of each copy of an intrinsic, by name, as its
    /// type parameters are declared: what `size_of::<T>()` is of, which
    /// neither its parameters nor its result say.
    intrinsic_targs: HashMap<String, Vec<Type>>,
    /// Which intrinsic each copy of one is, by name.
    intrinsics: HashMap<String, crate::intrinsic::Intrinsic>,
    /// The functions that say they `end` and have no type parameters: they
    /// do whoever calls them, as they're given no impls.
    ends_alone: HashSet<String>,
    /// For each copy of an impl's method of a trait whose method says what
    /// it asks and gives, by name: that method's declaration, at the
    /// copy's types, whose contract the copy has too
    /// (docs/86-trait-contracts.md), for the interpreter to check.
    inherited: HashMap<String, FnDecl>,
    /// For each copy of an impl's method, or of a trait's default body,
    /// of a method with laws its type keeps, by name: each law's
    /// declaration, at the copy's types (docs/88-iterator-laws.md), for
    /// the interpreter to check.
    laws: HashMap<String, Vec<FnDecl>>,
    /// Whether any body copied makes a call only for what it proves
    /// (`mir::Body::unrun`), whether it was left out or not.
    unrun: bool,
}

/// Whether copies are made with the calls their bodies make only for what
/// they prove, `by f(x);` (docs/139-by.md), which aren't run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Unrun {
    /// Without them: what runs.
    Left,
    /// With them, and copies of what they call: to look at, as
    /// `size::too_big` does, and not to run.
    Kept,
}

/// What a struct, enum or closure type holds, at a copy's types, for a
/// backend to lay out: its fields' types, in order; for an enum, each
/// variant's name and fields'; for a type of the libraries' own that holds
/// nothing a program can see (a `RawBuf`, an `Arena`, a stream), nothing,
/// as only intrinsics look inside.
#[derive(Debug, Clone)]
pub(crate) enum Shape {
    Struct(Vec<Type>),
    Enum(Vec<(String, Vec<Type>)>),
    Closure(Vec<Type>),
    Intrinsic,
}

impl Executable {
    pub fn program(&self) -> &Program {
        &self.program
    }

    pub fn into_program(self) -> Program {
        self.program
    }

    /// Whether any body copied makes a call only for what it proves.
    pub(crate) fn has_unrun(&self) -> bool {
        self.unrun
    }

    /// The MIR body of copy `name`, of a function or a closure.
    pub(crate) fn body(&self, name: &str) -> Option<&crate::mir::Body> {
        self.bodies.get(name)
    }

    /// The names of the copies that have bodies.
    pub(crate) fn body_names(&self) -> impl Iterator<Item = &String> {
        self.bodies.keys()
    }

    /// Every body, with its copy's name, to change: for a test to make a
    /// program the checker never passed, and see the interpreter stop it.
    #[cfg(test)]
    pub(crate) fn bodies_mut(&mut self) -> impl Iterator<Item = (&String, &mut crate::mir::Body)> {
        self.bodies.iter_mut()
    }

    /// The same, with its name, as long as the body lives.
    pub(crate) fn body_named(&self, name: &str) -> Option<(&str, &crate::mir::Body)> {
        let (name, b) = self.bodies.get_key_value(name)?;
        Some((name.as_str(), b))
    }

    /// The copy of `std::rt::report` for the error that `entry`, `main`
    /// or a test, gives back, if it gives back a `Result`.
    pub fn report(&self, entry: &str) -> Option<&str> {
        self.reports.get(entry).map(String::as_str)
    }

    /// The drop glue of what `entry`, `main` or a test, gives back, if
    /// dropping that does anything.
    pub(crate) fn entry_drop(&self, entry: &str) -> Option<&str> {
        self.entry_drops.get(entry).map(String::as_str)
    }

    /// What struct, enum or closure type `t` holds.
    pub(crate) fn shape(&self, t: &Type) -> Option<&Shape> {
        match t {
            Type::Adt(name, _, args) => self.shapes.get(&mangle(name, args)),
            _ => None,
        }
    }

    /// Every type the bodies use, and every type in those (`types`).
    pub(crate) fn types(&self) -> &[Type] {
        &self.types
    }

    /// The types of the parameters and result of intrinsic copy `name`.
    pub(crate) fn intrinsic_sig(&self, name: &str) -> Option<&(Vec<Type>, Type)> {
        self.intrinsic_sigs.get(name)
    }

    /// The type arguments of intrinsic copy `name`.
    pub(crate) fn intrinsic_targs(&self, name: &str) -> &[Type] {
        self.intrinsic_targs.get(name).map_or(&[], Vec::as_slice)
    }

    /// The trait's method's declaration, whose contract copy `name` has
    /// too, if it's an impl's method of a trait whose method has one.
    pub(crate) fn inherited(&self, name: &str) -> Option<&FnDecl> {
        self.inherited.get(name)
    }

    /// The laws copy `name` keeps, declared at its types, if it's an
    /// impl's method, or a trait's default body, of a method with some its
    /// type keeps (docs/88-iterator-laws.md).
    pub(crate) fn laws(&self, name: &str) -> &[FnDecl] {
        self.laws.get(name).map_or(&[], Vec::as_slice)
    }

    /// Does `name` say that it ends, and have no type parameters, so that it
    /// does whoever calls it (lemma E3 of docs/138-ends.md)?
    pub(crate) fn ends_alone(&self, name: &str) -> bool {
        self.ends_alone.contains(name)
    }

    /// Which intrinsic copy `name` is a copy of, if it's one.
    pub(crate) fn intrinsic(&self, name: &str) -> Option<crate::intrinsic::Intrinsic> {
        self.intrinsics.get(name).copied()
    }

    /// The body closure type `t` runs, if a value of it is ever made.
    pub(crate) fn closure_body(&self, t: &Type) -> Option<&str> {
        match t {
            Type::Adt(name, _, args) => self.closure_bodies.get(&mangle(name, args)),
            _ => None,
        }
        .map(String::as_str)
    }
}

/// What `t mono` prints: the structs and enums made, then each function,
/// its MIR for a body, and after it the closures made in it.
impl std::fmt::Display for Executable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.render_only(&|_| true))
    }
}

impl Executable {
    /// What `t mono` prints of the structs, enums and functions whose names
    /// `keep` says.
    pub fn render_only(&self, keep: &dyn Fn(&str) -> bool) -> String {
        use std::fmt::Write;
        let mut f = String::new();
        let types = Program {
            fns: Vec::new(),
            types: (self.program.types.iter())
                .filter(|d| keep(&d.name().name))
                .cloned()
                .collect(),
            ..self.program.clone()
        };
        let types = types.to_string();
        f.push_str(&types);
        let mut first = types.trim().is_empty();
        let f = &mut f;
        for d in self.program.fns.iter().filter(|d| keep(&d.name.name)) {
            if !std::mem::take(&mut first) {
                f.push('\n');
            }
            let name = &d.name.name;
            let Some(body) = self.bodies.get(name) else {
                let _ = writeln!(f, "{}", crate::pretty::fn_text(d).trim_end());
                continue;
            };
            let head = crate::pretty::fn_head(d);
            let _ = write!(f, "{head}{{\n{}}}\n", body.render("    ", self));
            let mut closures: Vec<(&String, &crate::mir::Body)> = (self.bodies.iter())
                .filter(|(c, _)| c.starts_with(&format!("{name}::{{closure#")))
                .collect();
            closures.sort_by_key(|(c, _)| c.as_str());
            for (c, b) in closures {
                let _ = write!(f, "\nclosure {c} {{\n{}}}\n", b.render("    ", self));
            }
        }
        // Then the glue, by name, of the types kept.
        let mut glue: Vec<(&String, &crate::mir::Body)> = (self.bodies.iter())
            .filter(|(g, b)| is_glue(g) && b.locals.get(1).is_some_and(|l| keeps(&l.ty, keep)))
            .collect();
        glue.sort_by_key(|(g, _)| g.as_str());
        for (g, b) in glue {
            if !std::mem::take(&mut first) {
                f.push('\n');
            }
            let _ = write!(f, "glue {g} {{\n{}}}\n", b.render("    ", self));
        }
        std::mem::take(f)
    }
}

/// Does `keep` say to show the glue of a value of type `t`: of a struct or
/// enum it keeps, through references, boxes, arrays and slices, or of a
/// closure?
fn keeps(t: &Type, keep: &dyn Fn(&str) -> bool) -> bool {
    match t {
        Type::Adt(name, _, _) if crate::types::is_closure(name) => true,
        Type::Adt(name, _, args) => keep(&mangle(name, args)),
        Type::Ref(_, _, inner) | Type::Box(inner) | Type::Slice(inner) | Type::Array(inner, _) => {
            keeps(inner, keep)
        }
        _ => true,
    }
}

impl crate::mir::Names for Executable {
    fn field(&self, ty: &str, i: usize) -> Option<String> {
        self.program.types.iter().find_map(|d| match d {
            TypeDecl::Struct(s) if s.name.name == ty => Some(s.fields.get(i)?.name.name.clone()),
            _ => None,
        })
    }

    fn variant(&self, ty: &str, i: usize) -> Option<String> {
        self.program.types.iter().find_map(|d| match d {
            TypeDecl::Enum(e) if e.name.name == ty => Some(e.variants.get(i)?.name.name.clone()),
            _ => None,
        })
    }
}

/// `prog`, which has been checked and lifted, without generics.
///
/// Nothing a copy does can be wrong where the generic function wasn't: the
/// checker checked it for every type its type parameters could be, and
/// what a copy does depends on its types only through the impls the bounds
/// said there were.
pub fn monomorphise(prog: crate::lift::Lifted<'_>) -> Executable {
    let mut mono = Mono::new(&prog.program, prog.info);
    let program = mono.run();
    executable(mono, program)
}

/// `monomorphise`, of `prog`, lifted from a program whose checking `s`
/// holds, whose `info` gives what it found, where the libraries' bodies
/// that checking it saw nothing of were only typed (`check::check_typed`),
/// and their consts' values not worked out: `finish` checks in full the
/// bodies of the functions it's given, by symbol, and works out the values
/// of the consts, as making copies comes to them. Copies are made in the
/// order they would have been with every body checked and every value
/// known, each waiting until what it needs is (`Mono::drain`), so what's
/// made is what `monomorphise` makes of the program checked in full.
///
/// But for a const whose value a copy needs that wasn't seen before it was
/// made, in a type, or in a predicate: then it's all made again, from the
/// start, with that const's value known. A program's consts, the consts
/// written as lengths, and those a copy's MIR reads or its signature's
/// predicates name are seen (`Mono::consts_read`).
///
/// From `roots`, by symbol, if it's given, as `kernels` makes the GPU's
/// code, rather than from all that isn't generic. With what's made only
/// for what it proves if `unrun` says so, which isn't to be run.
pub(crate) fn lowered<S>(
    prog: &Program,
    s: &mut S,
    info: impl Fn(&S) -> &Info,
    mut finish: impl FnMut(&mut S, &Needs),
    roots: Option<Vec<String>>,
    unrun: Unrun,
) -> Executable {
    let none = Info::default();
    loop {
        let mut mono = Mono::new(prog, info(s));
        mono.blocks = true;
        mono.roots = roots.clone();
        mono.unrun = unrun;
        let mut run = mono.start();
        while mono.drain(&mut run) && mono.missing.borrow().is_empty() {
            let needs = std::mem::take(&mut mono.needs);
            let waiting = mono.rebind(&none);
            finish(s, &needs);
            mono = waiting.rebind(info(s));
            mono.has(&needs);
        }
        let mut missing = mono.missing.take();
        if missing.is_empty() {
            let program = mono.end(run);
            // Working out shapes reads lengths too.
            match executable_of(mono, program) {
                Ok(exe) => return exe,
                Err(m) => missing = m,
            }
        }
        let needs = Needs {
            consts: missing,
            ..Needs::default()
        };
        finish(s, &needs);
        Mono::new(prog, info(s)).has(&needs);
    }
}

/// What a copy needs before it's made (`lowered`): functions' bodies
/// checked in full, by symbol, and consts' values worked out.
#[derive(Default)]
pub(crate) struct Needs {
    pub(crate) bodies: BTreeSet<String>,
    pub(crate) consts: BTreeSet<String>,
}

/// `prog`, which has been checked and lifted, without generics, as far as
/// the kernels `roots`, by symbol, need it: the GPU's code of a package
/// (docs/114-kernels.md), with no `main` and none of the rest.
pub(crate) fn kernels(prog: &crate::lift::Lifted<'_>, roots: Vec<String>) -> Executable {
    let mut mono = Mono::new(&prog.program, prog.info);
    mono.roots = Some(roots);
    let program = mono.run();
    executable(mono, program)
}

/// What `mono` made, `program`, ready to run: each body's consts promoted.
fn executable(mono: Mono<'_, '_>, program: Program) -> Executable {
    match executable_of(mono, program) {
        Ok(exe) => exe,
        Err(missing) => unreachable!("lowered with consts whose values aren't known: {missing:?}"),
    }
}

/// `executable`, or the consts whose values it needed that weren't known.
fn executable_of(mut mono: Mono<'_, '_>, program: Program) -> Result<Executable, BTreeSet<String>> {
    if let Some(f) = mono.unchecked.first() {
        unreachable!(
            "`{f}` was only typed, not checked in full: a program to lower is checked with \
             `check::check`, whose libraries are, or lowered by `check::check_lowered`"
        );
    }
    let consts: HashSet<&str> = (program.fns.iter())
        .filter(|f| f.is_const() && !f.is_static())
        .map(|f| f.name.name.as_str())
        .collect();
    for body in mono.bodies.values_mut() {
        promote::promote(body, &|f| consts.contains(f));
    }
    let (shapes, types) = mono.shapes();
    let missing = mono.missing.take();
    if !missing.is_empty() {
        return Err(missing);
    }
    Ok(Executable {
        program,
        bodies: mono.bodies,
        reports: mono.reports,
        entry_drops: mono.entry_drops,
        shapes,
        types,
        closure_bodies: mono.closure_bodies,
        intrinsic_sigs: mono.intrinsic_sigs,
        intrinsic_targs: mono.intrinsic_targs,
        intrinsics: mono.intrinsics,
        ends_alone: mono.ends_alone,
        inherited: mono.inherited,
        laws: mono.laws,
        unrun: mono.has_unrun,
    })
}

/// `prog`, which has been checked and lifted, without generics, as far as
/// const `root` needs it: only what it reaches, for working out its value
/// (see `crate::consts`). With the consts it needs whose values aren't
/// known yet, as lengths or by calls, and the functions it needs whose
/// bodies were only typed (`Mono::unchecked`): if there are any, what this
/// makes doesn't do what it would, and is only for finding them.
pub(crate) fn rooted(
    prog: &Program,
    info: &Info,
    root: &str,
    unrun: Unrun,
) -> (Executable, Rooted) {
    let mut mono = Mono::new(prog, info);
    mono.unrun = unrun;
    mono.roots = Some(vec![root.to_string()]);
    let program = mono.run();
    let (shapes, types) = mono.shapes();
    let missing = Rooted {
        consts: mono.missing.take(),
        unchecked: std::mem::take(&mut mono.unchecked),
    };
    let exe = Executable {
        program,
        bodies: mono.bodies,
        reports: mono.reports,
        entry_drops: mono.entry_drops,
        shapes,
        types,
        closure_bodies: mono.closure_bodies,
        intrinsic_sigs: mono.intrinsic_sigs,
        intrinsic_targs: mono.intrinsic_targs,
        intrinsics: mono.intrinsics,
        ends_alone: mono.ends_alone,
        inherited: mono.inherited,
        laws: mono.laws,
        unrun: mono.has_unrun,
    };
    (exe, missing)
}

/// What `rooted`'s copy needs first: the consts whose values aren't known
/// yet, and the functions it came to whose bodies were only typed.
pub(crate) struct Rooted {
    pub(crate) consts: BTreeSet<String>,
    pub(crate) unchecked: BTreeSet<String>,
}

/// The name of the copy of the closure made by the lambda with node `id`,
/// in the copy of a function `root`.
pub(crate) fn closure_copy(root: &str, id: NodeId) -> String {
    format!("{root}::{{closure#{}}}", id.0)
}

/// The std library's function that reports the error `main` gives back.
const REPORT: &str = "std::rt::report";

/// The name of the copy of `name` for type arguments `args`. It has the
/// symbols of the types in them, which tell apart types of the same name,
/// where `Type`'s `Display` shows the names as written.
pub(crate) fn mangle(name: &str, args: &[Type]) -> String {
    match args {
        [] => name.to_string(),
        args => {
            let args: Vec<String> = args.iter().map(Type::symbols).collect();
            format!("{name}::<{}>", args.join(", "))
        }
    }
}

/// A copy of a generic function: what it's a copy of, at which type
/// arguments.
struct Copy {
    of: String,
    args: Vec<Type>,
}

/// A function to make copies of: its declaration, all its type parameters
/// (for a method, its impl's or `Self` first), what `Self` is in it, for a
/// method of an impl, and its impl's lifetime parameters.
struct Decl<'p> {
    f: &'p FnDecl,
    params: Params,
    self_ty: Option<Type>,
    lifetimes: Vec<Ident>,
}

/// What a call of a method names, once it's known what type it's of.
enum Target {
    /// Function `.0` at type arguments `.1`, whose copy is called `.2`.
    Fn(String, Vec<Type>, String),
    /// The `eq` of a built-in or derived `Eq`, of the type: `==`.
    Eq(Type),
    /// The `discard` of a built-in or derived `Discard`, of the type:
    /// dropping it, which the interpreter does part by part.
    Discard(Type),
    /// The `fmt` of a derived `Debug`, of the type, into a sink of the
    /// second type.
    Debug(Type, Type),
    /// The `cmp` of a derived `Ord`, of the type.
    Cmp(Type),
}

struct Mono<'p, 'i> {
    prog: &'p Program,
    info: &'i Info,
    arities: HashMap<String, (usize, Vec<crate::ast::ArgKind>)>,
    /// What each type alias stands for, by symbol: a use of one is a use
    /// of that.
    aliases: HashMap<String, std::sync::Arc<check::AliasDef>>,
    fns: HashMap<&'p str, Decl<'p>>,
    types: HashMap<&'p str, &'p TypeDecl>,
    /// Every copy of a generic function so far, by name, and their names in
    /// the order they were first needed.
    copies: HashMap<String, Copy>,
    copy_order: Vec<String>,
    /// Copies of functions and types still to make, in the order they were
    /// first needed.
    fn_queue: Vec<String>,
    type_queue: Vec<(String, Vec<Type>)>,
    /// The copies of each generic type, in that order.
    type_copies: HashMap<String, Vec<Vec<Type>>>,
    /// Whether dropping a value of each type does anything, as worked out
    /// so far (`Cx::needs_drop`).
    needs_drop: HashMap<Type, bool>,
    /// The glue made so far, by name (see `glue.rs`).
    glue_made: HashSet<String>,
    /// The drop glue of what each entry gives back (`Executable::entry_drop`).
    entry_drops: HashMap<String, String>,
    /// What projections stand for, by the impls: in a copy, every type is
    /// known, so every one does.
    proj: Projections,
    /// `Program::next_id`: the nodes made here that weren't in the program
    /// take ids from it. A copy of one that was keeps its id, so the copies
    /// of a generic function share theirs.
    next_id: u32,
    /// The report of each entry's error, by entry (`Executable::report`).
    reports: HashMap<String, String>,
    /// The MIR body of each copy of a function, by its name, and of each
    /// closure, named after the copy of the function it's in, as
    /// `{copy}::{closure#7}`, by its lambda's node: what it does depends on
    /// that copy's type arguments.
    bodies: HashMap<String, crate::mir::Body>,
    /// `Executable::closure_bodies`.
    closure_bodies: HashMap<String, String>,
    /// `Executable::intrinsic_sigs`.
    intrinsic_sigs: HashMap<String, (Vec<Type>, Type)>,
    /// `Executable::intrinsic_targs`.
    intrinsic_targs: HashMap<String, Vec<Type>>,
    /// `Executable::ends_alone`.
    ends_alone: HashSet<String>,
    /// `Executable::intrinsics`.
    intrinsics: HashMap<String, crate::intrinsic::Intrinsic>,
    /// The measure calls the copies' predicates make whose measures depend
    /// on the type they're of, each a new node for the copy's: of which
    /// measure's copy, as `Measures::calls` (`Mono::measure_copy`).
    measure_calls: HashMap<NodeId, (String, usize, Option<bool>)>,
    /// The bodies of the copies of those measures, by name.
    measure_bodies: HashMap<String, Option<Expr>>,
    /// The behind-a-`&mut` ones of those calls (`Measures::behind_mut`).
    measure_behind_mut: HashSet<NodeId>,
    /// `Executable::inherited`.
    inherited: HashMap<String, FnDecl>,
    /// `Executable::laws`.
    laws: HashMap<String, Vec<FnDecl>>,
    /// What to start from, if it's not everything that isn't generic: to
    /// work out a const's value, only what it needs (`crate::consts`).
    /// Then everything is copied only where it's needed.
    roots: Option<Vec<String>>,
    /// The consts whose values were needed, as lengths or by calls, but
    /// aren't known yet, so that they can be worked out first.
    missing: std::cell::RefCell<BTreeSet<String>>,
    /// The functions needed whose bodies were only typed, as the libraries'
    /// are for `check::check_typed` (`Checker::only_typed`): they have no
    /// MIR to copy until they're checked in full.
    unchecked: BTreeSet<String>,
    /// Whether making copies stops at the first of those, or of copies
    /// that need consts whose values aren't known yet (`drain`), rather
    /// than going on without, as for `rooted`.
    blocks: bool,
    /// What the copy it stopped at needs, if it `blocks`.
    needs: Needs,
    /// Whether copies are made with what's made only for what it proves.
    unrun: Unrun,
    /// `Executable::unrun`.
    has_unrun: bool,
}

/// What `Mono::start` started, which `drain` adds to and `end` puts
/// together: the copies made, by name, of functions and of types, the
/// reports of the entries' errors, and what it was started from, if not
/// from everything that isn't generic (`Mono::roots`).
struct Run {
    fns: HashMap<String, FnDecl>,
    types: HashMap<String, TypeDecl>,
    roots: Vec<String>,
    rooted: Option<Vec<String>>,
}

impl<'p, 'i> Mono<'p, 'i> {
    /// The shape of every struct, enum and closure type the bodies use,
    /// and those they hold, by copy name (`Executable::shapes`); and every
    /// type they use, and every type in those, once each
    /// (`Executable::types`).
    fn shapes(&mut self) -> (HashMap<String, Shape>, Vec<Type>) {
        let mut todo: Vec<Type> = Vec::new();
        for b in self.bodies.values() {
            todo.extend(b.locals.iter().map(|l| l.ty.clone()));
            for st in b.blocks.iter().flat_map(|b| &b.stmts) {
                let targs = |f: &str| self.intrinsic_targs.get(f).map_or(&[][..], Vec::as_slice);
                todo.extend(crate::mir::named_types(st, targs).into_iter().cloned());
            }
        }
        let mut shapes = HashMap::new();
        let mut seen = HashSet::new();
        while let Some(t) = todo.pop() {
            if !seen.insert(t.clone()) {
                continue;
            }
            todo.extend(t.parts().cloned());
            let Type::Adt(name, _, args) = &t else {
                continue;
            };
            let s = Subst::default();
            let mut cx = Cx {
                m: &mut *self,
                s: &s,
                params: Params::default(),
            };
            let shape = if crate::types::is_closure(name) {
                Shape::Closure(cx.closure_fields(&t))
            } else if crate::intrinsic::is_intrinsic_type(name) {
                Shape::Intrinsic
            } else if let Some(variants) = cx.variant_types(&t) {
                let TypeDecl::Enum(e) = cx.m.types[name.as_str()] else {
                    unreachable!("variants of an enum")
                };
                let names = e.variants.iter().map(|v| v.name.name.clone());
                Shape::Enum(names.zip(variants).collect())
            } else {
                Shape::Struct(cx.field_types(&t))
            };
            match &shape {
                Shape::Struct(fs) | Shape::Closure(fs) => todo.extend(fs.iter().cloned()),
                Shape::Enum(vs) => todo.extend(vs.iter().flat_map(|(_, fs)| fs.iter().cloned())),
                Shape::Intrinsic => {}
            }
            shapes.insert(mangle(name, args), shape);
        }
        (shapes, seen.into_iter().collect())
    }

    /// `t` with each const in it as a length (`Type::Const`) its value,
    /// or, if that isn't known yet, noted `missing`, and 0 for now: a copy
    /// with that is only made to find what's missing, and never runs.
    fn lengths(&self, t: &Type) -> Type {
        match t {
            Type::Const(symbol) => match self.info.const_values.get(symbol) {
                Some(crate::consts::Value::Int(n)) => {
                    Type::Nat(u64::try_from(*n).expect("a `usize`"))
                }
                Some(v) => unreachable!("a length of `{v:?}`"),
                None => {
                    self.missing.borrow_mut().insert(symbol.clone());
                    Type::Nat(0)
                }
            },
            t => t.map(|p| self.lengths(p)),
        }
    }

    /// An id for a node made here (see `NodeId`).
    fn id(&mut self) -> NodeId {
        self.next_id += 1;
        NodeId(self.next_id - 1)
    }

    fn new(prog: &'p Program, info: &'i Info) -> Mono<'p, 'i> {
        Mono {
            prog,
            info,
            arities: prog
                .types
                .iter()
                .filter(|d| !matches!(d, TypeDecl::Alias(_)))
                .map(|d| {
                    let arity = (d.generics().lifetimes.len(), d.generics().arg_kinds());
                    (d.name().name.clone(), arity)
                })
                .collect(),
            aliases: prog
                .types
                .iter()
                .filter_map(|d| match d {
                    TypeDecl::Alias(a) => {
                        Some((a.name.name.clone(), Arc::new(check::AliasDef::new(a))))
                    }
                    _ => None,
                })
                .collect(),
            fns: decls(prog, info),
            types: prog
                .types
                .iter()
                .map(|d| (d.name().name.as_str(), d))
                .collect(),
            copies: HashMap::new(),
            copy_order: Vec::new(),
            fn_queue: Vec::new(),
            type_queue: Vec::new(),
            type_copies: HashMap::new(),
            needs_drop: HashMap::new(),
            glue_made: HashSet::new(),
            entry_drops: HashMap::new(),
            proj: Projections::new(&info.traits),
            next_id: prog.next_id,
            reports: HashMap::new(),
            bodies: HashMap::new(),
            closure_bodies: HashMap::new(),
            intrinsic_sigs: HashMap::new(),
            intrinsic_targs: HashMap::new(),
            intrinsics: HashMap::new(),
            ends_alone: HashSet::new(),
            roots: None,
            missing: Default::default(),
            unchecked: Default::default(),
            blocks: false,
            needs: Needs::default(),
            unrun: Unrun::Left,
            has_unrun: false,
            measure_calls: HashMap::new(),
            measure_bodies: HashMap::new(),
            measure_behind_mut: HashSet::new(),
            inherited: HashMap::new(),
            laws: HashMap::new(),
        }
    }

    /// This, reading `info` from here on: the same program's, which has
    /// more of the libraries' bodies checked in full, or none at all while
    /// they're checked (`lowered`). Every field is named, so that none is
    /// left behind.
    fn rebind<'j>(self, info: &'j Info) -> Mono<'p, 'j> {
        let mut proj = self.proj;
        // A body checked in full has its closures.
        proj.closures = info.traits.closures.clone();
        Mono {
            prog: self.prog,
            info,
            arities: self.arities,
            aliases: self.aliases,
            fns: self.fns,
            types: self.types,
            copies: self.copies,
            copy_order: self.copy_order,
            fn_queue: self.fn_queue,
            type_queue: self.type_queue,
            type_copies: self.type_copies,
            needs_drop: self.needs_drop,
            glue_made: self.glue_made,
            entry_drops: self.entry_drops,
            proj,
            next_id: self.next_id,
            reports: self.reports,
            bodies: self.bodies,
            closure_bodies: self.closure_bodies,
            intrinsic_sigs: self.intrinsic_sigs,
            intrinsic_targs: self.intrinsic_targs,
            intrinsics: self.intrinsics,
            ends_alone: self.ends_alone,
            measure_calls: self.measure_calls,
            measure_bodies: self.measure_bodies,
            measure_behind_mut: self.measure_behind_mut,
            inherited: self.inherited,
            laws: self.laws,
            roots: self.roots,
            missing: self.missing,
            unchecked: self.unchecked,
            blocks: self.blocks,
            needs: self.needs,
            unrun: self.unrun,
            has_unrun: self.has_unrun,
        }
    }

    /// Checks `info` has what `needs` said was needed: else asking again
    /// would go on forever.
    fn has(&self, needs: &Needs) {
        let checked =
            |f: &&String| (self.info.mir).contains_key(&crate::mir::Key::Fn(f.to_string()));
        if let Some(f) = needs.bodies.iter().find(|f| !checked(f)) {
            unreachable!("`{f}`'s body was checked in full, but has no MIR");
        }
        let known = |c: &&String| self.info.const_values.contains_key(c.as_str());
        if let Some(c) = needs.consts.iter().find(|c| !known(c)) {
            unreachable!("const `{c}` was worked out, but has no value");
        }
    }

    /// The consts whose values a copy of function `f` reads that aren't
    /// known yet: its own, if it's one, which its copy is, those its
    /// signature's predicates name, which a debug build checks, and those
    /// its MIR reads, or has as lengths in its types, and its closures',
    /// which it copies with it. Not those its signature has as lengths, nor
    /// those projections stand for, nor those of predicates in its body:
    /// for those, `lowered` starts over.
    fn consts_read(&self, f: &FnDecl) -> BTreeSet<String> {
        use crate::mir::{Agg, Const, Key, Operand, Rvalue, StmtKind};
        let unknown = |symbol: &str| {
            self.fns.get(symbol).is_some_and(|d| d.f.is_const())
                && !self.info.const_values.contains_key(symbol)
        };
        let out = std::cell::RefCell::new(BTreeSet::new());
        if unknown(&f.name.name) {
            out.borrow_mut().insert(f.name.name.clone());
        }
        fn named(e: &Expr, cx: &Mono, unknown: &dyn Fn(&str) -> bool, out: &mut BTreeSet<String>) {
            if let Some(symbol) = cx.info.pred_consts.get(&e.id)
                && unknown(symbol)
            {
                out.insert(symbol.clone());
            }
            e.each_child(&mut |c| named(c, cx, unknown, out));
        }
        let types = (f.params.iter().map(|p| &p.ty)).chain([&f.ret]);
        for t in types {
            let t = self.info.written.get(&t.id).unwrap_or(t);
            for (_, _, pred) in t.refinements() {
                named(pred, self, &unknown, &mut out.borrow_mut());
            }
        }
        for e in f.claims() {
            named(e, self, &unknown, &mut out.borrow_mut());
        }
        fn lengths(t: &Type, unknown: &dyn Fn(&str) -> bool, out: &mut BTreeSet<String>) {
            if let Type::Const(symbol) = t
                && unknown(symbol)
            {
                out.insert(symbol.clone());
            }
            t.parts().for_each(|p| lengths(p, unknown, out));
        }
        let ty = |t: &Type| lengths(t, &unknown, &mut out.borrow_mut());
        let mut todo = vec![Key::Fn(f.name.name.clone())];
        while let Some(key) = todo.pop() {
            let Some(body) = self.info.mir.get(&key) else {
                continue;
            };
            let read = |o: &Operand| match o {
                Operand::Const(Const::Fn(symbol, args)) => {
                    if unknown(symbol) {
                        out.borrow_mut().insert(symbol.clone());
                    }
                    args.iter().for_each(ty);
                }
                Operand::Const(Const::Static(symbol)) if unknown(symbol) => {
                    out.borrow_mut().insert(symbol.clone());
                }
                Operand::Const(Const::Int(_, t) | Const::Float(_, t)) => ty(t),
                _ => {}
            };
            body.locals.iter().for_each(|l| ty(&l.ty));
            for block in &body.blocks {
                for st in &block.stmts {
                    let value = match &st.kind {
                        StmtKind::Assign { value, .. } => value,
                        StmtKind::Drop(_, t) => {
                            ty(t);
                            continue;
                        }
                        _ => continue,
                    };
                    if let Rvalue::Cast(_, t, _) | Rvalue::Aggregate(_, t, _) = value {
                        ty(t);
                    }
                    match value {
                        Rvalue::Use(o) | Rvalue::Unary(_, o, _) | Rvalue::Cast(o, ..) => read(o),
                        Rvalue::Ref(..) => {}
                        Rvalue::Binary(_, a, b, _) => {
                            read(a);
                            read(b);
                        }
                        Rvalue::Aggregate(k, _, os) => {
                            if let Agg::Closure(id) = k {
                                todo.push(Key::Closure(*id));
                            }
                            os.iter().for_each(read);
                        }
                        Rvalue::Call(c, args) => {
                            read(c);
                            args.iter().for_each(read);
                        }
                    }
                }
                if let Some(crate::mir::Term::Branch(o, ..)) = &block.term {
                    read(o);
                }
            }
        }
        out.into_inner()
    }

    fn run(&mut self) -> Program {
        let mut run = self.start();
        let blocked = self.drain(&mut run);
        debug_assert!(!blocked, "only `lowered` stops for a body");
        self.end(run)
    }

    /// The copies to start from, made, and those they need queued.
    fn start(&mut self) -> Run {
        let prog = self.prog;
        // Non-generic functions and types are where it starts: each is
        // its own one copy, and from them come all the others. But a
        // library's functions are copied only where they're used, as
        // generic ones are, in every program alike, as most use few of
        // them (`fn_const`).
        let mut fns: HashMap<String, FnDecl> = HashMap::new();
        let rooted = self.roots.clone();
        for r in rooted.iter().flatten() {
            self.named_copy(r, Vec::new(), r.clone());
        }
        let library = &self.info.library_symbols;
        let eager = (prog.fns.iter()).filter(|f| {
            rooted.is_none() && f.generics.types.is_empty() && !library.contains(&f.name.name)
        });
        for f in eager {
            fns.insert(
                f.name.name.clone(),
                self.function(f, &Subst::default(), &Params::default(), None),
            );
        }
        // The report of `main`'s error, and each test's, which the
        // interpreter calls.
        let entries = (self.info.main_error.clone())
            .filter(|_| rooted.is_none())
            .map(|e| ("main".to_string(), e))
            .into_iter()
            .chain(
                (self.info.tests.iter())
                    .filter(|_| rooted.is_none())
                    .filter_map(|t| Some((t.symbol.clone(), t.error.clone()?))),
            );
        let entries: Vec<(String, Type)> = entries.collect();
        let mut roots = Vec::new();
        for (entry, e) in entries {
            let report = self.named_copy(REPORT, vec![e.clone()], mangle(REPORT, &[e]));
            self.reports.insert(entry, report.clone());
            roots.push(report);
        }
        let mut types: HashMap<String, TypeDecl> = HashMap::new();
        let adts = prog
            .types
            .iter()
            .filter(|d| !matches!(d, TypeDecl::Alias(_)));
        for d in adts.filter(|d| rooted.is_none() && d.type_params().is_empty()) {
            types.insert(d.name().name.clone(), self.type_decl(d, &[]));
        }
        Run {
            fns,
            types,
            roots,
            rooted,
        }
    }

    /// Makes the copies queued, and those they need in turn, until none
    /// is left; or, if it `blocks`, until one needs a function's body that
    /// was only typed, or the value of a const that isn't known yet
    /// (`needs`): then it says so, with the copy queued again, to be made
    /// where it would have been once they are (`lowered`). Or until one
    /// was made with a const's value it didn't know of (`missing`).
    fn drain(&mut self, run: &mut Run) -> bool {
        let Run { fns, types, .. } = run;
        loop {
            // One made with a const's value it didn't know of first.
            if self.blocks && !self.missing.borrow().is_empty() {
                return true;
            }
            if let Some(name) = self.fn_queue.pop() {
                let copy = &self.copies[&name];
                let d = &self.fns[copy.of.as_str()];
                let (f, params) = (d.f, d.params.clone());
                let symbol = &f.name.name;
                if self.blocks {
                    // What it needs, known before it's made, so it's made
                    // where it would have been.
                    if !f.bodiless()
                        && !(self.info.mir).contains_key(&crate::mir::Key::Fn(symbol.clone()))
                    {
                        self.needs.bodies.insert(symbol.clone());
                    }
                    self.needs.consts = self.consts_read(f);
                    if !self.needs.bodies.is_empty() || !self.needs.consts.is_empty() {
                        self.fn_queue.push(name);
                        return true;
                    }
                }
                let lifetimes = d.lifetimes.clone();
                let self_ty = d.self_ty.clone();
                let mut s = Subst::new(&params, &copy.args.clone());
                if let Some(t) = &self_ty {
                    let t = s.apply(t);
                    s = s.with_type("Self", t);
                }
                let mut decl = self.function(f, &s, &params, Some(&name));
                decl.generics.lifetimes.splice(0..0, lifetimes);
                // Its own type arguments, after its impl's.
                let n = names(&f.generics).as_slice().len();
                let args = &self.copies[&name].args;
                let own = args[args.len() - n.min(args.len())..].to_vec();
                let first = args.first().cloned();
                let symbol = f.name.name.clone();
                if let Some(t) = &self_ty {
                    let self_ty = s.apply(t);
                    if let Some(c) = self.contract(&symbol, &self_ty, &own) {
                        self.inherited.insert(name.clone(), c);
                    }
                }
                // An impl's method, or a trait's default body, whose `Self`
                // is its first type argument.
                let at = match &self_ty {
                    Some(t) => Some(s.apply(t)),
                    None => self.default_of(&symbol).and(first),
                };
                if let Some(self_ty) = at {
                    let laws = self.laws_of(&symbol, &self_ty, &own);
                    if !laws.is_empty() {
                        self.laws.insert(name.clone(), laws);
                    }
                }
                fns.insert(name, decl);
            } else if let Some((name, args)) = self.type_queue.pop() {
                let d = self.types[name.as_str()];
                types.insert(mangle(&name, &args), self.type_decl(d, &args));
            } else {
                return false;
            }
        }
    }

    /// The program the copies make up, once they're all made.
    fn end(&mut self, run: Run) -> Program {
        let prog = self.prog;
        let Run {
            mut fns,
            mut types,
            mut roots,
            rooted,
        } = run;
        // In source order, with each generic one's copies where it was.
        // Doc comments that document nothing don't matter to the program.
        let mut out = Program {
            mods: prog.mods.clone(),
            core: None,
            libraries: Vec::new(),
            packages: Vec::new(),
            uses: Vec::new(),
            types: Vec::new(),
            traits: Vec::new(),
            impls: Vec::new(),
            fns: Vec::new(),
            stray_docs: Vec::new(),
            target: prog.target,
            next_id: self.next_id,
            // The checker's, rather than what lifting copied of them: the
            // libraries' bodies `lowered` stopped for were checked since.
            proved: self.info.proved.clone(),
            measures: self.measures(),
            // It has no libraries, which are all it's asked of.
            flat: Default::default(),
        };
        for d in &prog.types {
            let name = &d.name().name;
            if d.type_params().is_empty() {
                out.types.extend(types.remove(name));
            } else {
                for args in self.type_copies.get(name).into_iter().flatten() {
                    out.types.extend(types.remove(&mangle(name, args)));
                }
            }
        }
        for f in &prog.fns {
            let name = &f.name.name;
            if f.generics.types.is_empty() {
                out.fns.extend(fns.remove(name));
            } else {
                for copy in &self.copy_order {
                    if self.copies[copy].of == *name {
                        out.fns.extend(fns.remove(copy));
                    }
                }
            }
        }
        // Then the methods, in the order they were first needed.
        for copy in &self.copy_order {
            out.fns.extend(fns.remove(copy));
        }
        roots.extend(rooted.into_iter().flatten());
        self.without_unused_core(&mut out, roots);
        out
    }

    /// The measures of the program, with the copies the copies' predicates
    /// call (`measure_copy`).
    fn measures(&self) -> Measures {
        let mut m = self.info.measures.clone();
        m.calls.extend(self.measure_calls.clone());
        m.bodies.extend(self.measure_bodies.clone());
        m.behind_mut.extend(self.measure_behind_mut.iter().copied());
        m
    }

    /// What measure `symbol`, of a value of type `ty`, is in a copy, if it
    /// depends on the type (`Measures::typed`): for a trait's, the impl's
    /// for `ty`, or the trait's default; a copy of its body at its type
    /// parameters' types there, if those matter to it, whose own calls
    /// are as they are at those (docs/86-trait-contracts.md).
    fn measure_copy(&mut self, symbol: &str, ty: &Type) -> Option<String> {
        if !self.info.measures.typed.contains(symbol) {
            return None;
        }
        let traits = &self.info.traits;
        let (of, names, args) = match self.info.measures.of_trait.get(symbol) {
            Some((tr, name)) => match traits.implements(ty, tr, &[], &[]) {
                Ok(Source::Impl(i, args)) if !traits.impls[i].derived => {
                    let d = &traits.impls[i];
                    match d.methods.iter().find(|(n, _)| n == name) {
                        Some((_, s)) => (s.clone(), d.params.as_slice().to_vec(), args),
                        None => (symbol.to_string(), vec!["Self".into()], vec![ty.clone()]),
                    }
                }
                _ => (symbol.to_string(), vec!["Self".into()], vec![ty.clone()]),
            },
            None => {
                let d = (traits.impls.iter()).find(|d| {
                    d.trait_name.is_none() && d.methods.iter().any(|(_, s)| s == symbol)
                })?;
                let mut found = HashMap::new();
                if !crate::traits::matches(&d.self_ty, ty, d.params.as_slice(), &mut found) {
                    return None;
                }
                let names = d.params.as_slice().to_vec();
                let args: Option<Vec<Type>> = names.iter().map(|n| found.get(n).cloned()).collect();
                (symbol.to_string(), names, args?)
            }
        };
        if !self.info.measures.typed.contains(&of) {
            return Some(of);
        }
        // One of a type with no parameters has a copy too, for the calls
        // in its body: `self.a.bit()`, of a field that's a `bool`, is the
        // trait's `bit` until it's `bool`'s here.
        let copy = match args.as_slice() {
            [] => format!("{of} at its type"),
            args => format!("{} at {}", of, mangle("", args)),
        };
        if self.measure_bodies.contains_key(&copy) {
            return Some(copy);
        }
        let body = self.info.measures.bodies.get(&of).cloned().flatten();
        // Before its body's copy: a measure doesn't call itself, of the
        // same value (`Checker::measure_loops`), but may of a field.
        self.measure_bodies.insert(copy.clone(), body.clone());
        if let Some(body) = body {
            let s = Subst::new(&names, &args);
            let mut cx = Cx {
                m: self,
                s: &s,
                params: Params::types(names.clone()),
            };
            let body = *cx.pred(&body);
            self.measure_bodies.insert(copy.clone(), Some(body));
        }
        Some(copy)
    }

    /// The contract trait method `symbol`'s impl's has of its trait's, if
    /// the trait's says anything (D1 of docs/86-trait-contracts.md): the
    /// trait's method's declaration at `Self` = `self_ty` and its own type
    /// parameters `own`, for the interpreter to check of the impl's copy.
    fn contract(&mut self, symbol: &str, self_ty: &Type, own: &[Type]) -> Option<FnDecl> {
        let d =
            (self.info.traits.impls.iter()).find(|d| d.methods.iter().any(|(_, s)| s == symbol))?;
        let tr = d.trait_name.clone()?;
        let name = d.methods.iter().find(|(_, s)| s == symbol)?.0.clone();
        let theirs = self.info.traits.method(&tr, &name)?.symbol.clone();
        let t = self.prog.traits.iter().find(|t| t.name.name == tr)?;
        let f = (t.methods.iter())
            .find(|m| m.decl.name.name == theirs || m.decl.name.name == name)?
            .decl
            .clone();
        self.declared_at(&f, self_ty, own)
    }

    /// The trait and method name of `symbol`, if it's a trait's method:
    /// one with a default body, as a copy of it is.
    fn default_of(&self, symbol: &str) -> Option<(String, String)> {
        (self.info.traits.traits.iter()).find_map(|(tr, t)| {
            let m = t.methods.iter().find(|m| m.symbol == symbol)?;
            Some((tr.clone(), m.name.clone()))
        })
    }

    /// The laws method `symbol` keeps at `Self` = `self_ty` and its own
    /// type parameters `own` (docs/88-iterator-laws.md): an impl's of a
    /// trait's method, or that method's default body. Each law of the
    /// method whose trait `self_ty` implements, declared at those types,
    /// for the interpreter to check of the copy (lemma L6): a default's
    /// too, which `law_default` walked once for every type.
    fn laws_of(&mut self, symbol: &str, self_ty: &Type, own: &[Type]) -> Vec<FnDecl> {
        let of_impl = (self.info.traits.impls.iter())
            .find(|d| d.methods.iter().any(|(_, s)| s == symbol))
            .map(|d| {
                let name = (d.methods.iter()).find(|(_, s)| s == symbol);
                d.trait_name.clone().zip(name.map(|(n, _)| n.clone()))
            });
        let Some((tr, name)) = of_impl.unwrap_or_else(|| self.default_of(symbol)) else {
            return Vec::new();
        };
        let traits = &self.info.traits;
        let mut found: Vec<(String, String)> = (traits.traits.iter())
            .flat_map(|(s, t)| t.laws.iter().map(move |l| (s, l)))
            .filter(|(_, l)| l.of == tr && l.name == name)
            .filter(|(s, _)| traits.implements(self_ty, s, &[], &[]).is_ok())
            .map(|(s, l)| (s.clone(), l.name.clone()))
            .collect();
        found.sort();
        let mut out = Vec::new();
        for (s, name) in found {
            let decl = (self.prog.traits.iter())
                .find(|t| t.name.name == s)
                .and_then(|t| t.laws.iter().find(|l| l.decl.name.name == name))
                .map(|l| l.decl.clone());
            if let Some(f) = decl
                && let Some(law) = self.declared_at(&f, self_ty, own)
            {
                out.push(law);
            }
        }
        out
    }

    /// `f`, a trait's method or law as declared, at `Self` = `self_ty` and
    /// its own type parameters `own`, if it says anything a refinement
    /// can.
    fn declared_at(&mut self, f: &FnDecl, self_ty: &Type, own: &[Type]) -> Option<FnDecl> {
        let refined = |t: &TypeExpr| {
            let written = self.info.written.get(&t.id);
            !written.unwrap_or(t).refinements().is_empty()
        };
        if !f.params.iter().any(|p| refined(&p.ty)) && !refined(&f.ret) && f.ensures.is_empty() {
            return None;
        }
        let mut params = Params::types(vec!["Self".into()]).concat(&names(&f.generics));
        let own_names: Vec<String> = params.as_slice()[1..].to_vec();
        if own_names.len() != own.len() {
            return None;
        }
        let mut all = vec![self_ty.clone()];
        all.extend(own.iter().cloned());
        let s = Subst::new(params.as_slice(), &all);
        params.push_type("Self".into());
        let mut cx = Cx {
            m: self,
            s: &s,
            params,
        };
        Some(FnDecl {
            params: (f.params.iter())
                .map(|p| Param {
                    doc: None,
                    allows: Vec::new(),
                    mutable: p.mutable,
                    vis: Vis::Private,
                    name: p.name.clone(),
                    ty: cx.ty(&p.ty),
                })
                .collect(),
            ret: cx.ty(&f.ret),
            ensures: f.ensures.iter().map(|e| *cx.pred(e)).collect(),
            body: std::sync::Arc::new(Expr {
                kind: ExprKind::Block(Vec::new(), None),
                span: f.body.span,
                id: f.body.id,
            }),
            // Only a body says that it ends.
            ends: None,
            ..f.clone()
        })
    }

    /// `out` without the core library's functions, structs and enums that
    /// are made whether they're used or not, as they aren't generic, and
    /// aren't: they'd only be noise in what `t mono` prints. A copy of
    /// anything generic is only made where it's used.
    /// Those named in `roots` are used, whether anything calls them or not.
    fn without_unused_core(&self, out: &mut Program, roots: Vec<String>) {
        // Copies of the core library's generic types too, which its
        // functions' signatures may make, like `Option<i64>`.
        let lazy = |name: &str| {
            let of = name.split("::<").next().unwrap_or(name);
            // Only the built-in libraries give slices, strings and
            // characters methods, or implement traits for them.
            let builtin = ["<[", "<str", "<char"].iter().any(|p| name.starts_with(p));
            // An inherent method of a library's type, `<alloc::string::String>::new`:
            // not a trait's, whose `eq` `==` may call without naming it.
            let inherent = (name.strip_prefix('<'))
                .and_then(|rest| rest.split_once(">::"))
                .filter(|(ty, _)| !ty.contains(" as "))
                .map(|(ty, _)| ty.split("::<").next().unwrap_or(ty));
            // A copy of a library's generic function, a trait's method of
            // one of its generic types too: `<List::<u8> as Discard>::discard`.
            let copy_of = self.copies.get(name).map(|c| c.of.as_str());
            builtin
                || self.info.library_symbols.contains(name)
                || self.info.library_symbols.contains(of)
                || copy_of.is_some_and(|of| self.info.library_symbols.contains(of))
                || inherent.is_some_and(|ty| self.info.library_symbols.contains(ty))
        };
        let mut used: HashSet<String> = roots.into_iter().collect();
        // What glue calls is used: nothing names glue, but a drop or `==`
        // may run it.
        for (name, body) in &self.bodies {
            if is_glue(name) {
                used::in_body(body, &mut used);
            }
        }
        let mut kept_types: Vec<bool> = out.types.iter().map(|d| !lazy(&d.name().name)).collect();
        let mut kept_fns: Vec<bool> = out.fns.iter().map(|f| !lazy(&f.name.name)).collect();
        let mut seen_types = vec![false; out.types.len()];
        let mut seen_fns = vec![false; out.fns.len()];
        loop {
            let mut changed = false;
            for (i, d) in out.types.iter().enumerate() {
                kept_types[i] |= used.contains(&d.name().name);
                if kept_types[i] && !seen_types[i] {
                    seen_types[i] = true;
                    changed = true;
                    used::in_type_decl(d, &mut used);
                    used.insert(format!("<{} as {DISCARD}>::discard", d.name().name));
                }
            }
            for (i, f) in out.fns.iter().enumerate() {
                kept_fns[i] |= used.contains(&f.name.name);
                if kept_fns[i] && !seen_fns[i] {
                    seen_fns[i] = true;
                    changed = true;
                    used::in_fn(f, &mut used);
                    let name = &f.name.name;
                    let closures = format!("{name}::{{closure#");
                    for (b, body) in &self.bodies {
                        if b == name || b.starts_with(&closures) {
                            used::in_body(body, &mut used);
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let mut keep = kept_types.into_iter();
        out.types.retain(|_| keep.next().unwrap_or(true));
        let mut keep = kept_fns.into_iter();
        out.fns.retain(|_| keep.next().unwrap_or(true));
    }

    /// The name of the copy of function `name` for `args`, `mangled`,
    /// making it if it's new.
    fn named_copy(&mut self, name: &str, args: Vec<Type>, mangled: String) -> String {
        if !self.copies.contains_key(&mangled) {
            self.fn_queue.push(mangled.clone());
            let copy = Copy {
                of: name.to_string(),
                args,
            };
            self.copies.insert(mangled.clone(), copy);
            self.copy_order.push(mangled.clone());
        }
        mangled
    }

    /// The name of the copy of struct or enum `name` for `args`, making it if
    /// it's new.
    fn type_copy(&mut self, name: &str, args: Vec<Type>) -> String {
        let mangled = mangle(name, &args);
        // Rooted, one that isn't generic is made only once it's needed too.
        if !args.is_empty() || self.roots.is_some() {
            let copies = self.type_copies.entry(name.to_string()).or_default();
            if !copies.contains(&args) {
                copies.push(args.clone());
                self.type_queue.push((name.to_string(), args));
            }
        }
        mangled
    }

    /// The copy of `f`, which has type parameters `params`, with them
    /// replaced as `s` says, named `name` (or as it was, if it isn't
    /// generic).
    fn function(&mut self, f: &FnDecl, s: &Subst, params: &Params, name: Option<&str>) -> FnDecl {
        let mut params = params.clone();
        params.push_type("Self".into());
        let mut cx = Cx { m: self, s, params };
        let copy = name.unwrap_or(&f.name.name).to_string();
        if name.is_none() && (f.name.name == "main" || f.test.is_some()) {
            let ret = cx.resolved(&f.ret);
            if cx.needs_drop(&ret) {
                let g = cx.drop_glue(&ret);
                cx.m.entry_drops.insert(copy.clone(), g);
            }
        }
        if f.ends.is_some() && name.is_none() {
            cx.m.ends_alone.insert(copy.clone());
        }
        if !f.bodiless() {
            match cx.m.info.mir.get(&crate::mir::Key::Fn(f.name.name.clone())) {
                Some(b) => {
                    let b = cx.body(b, &copy);
                    cx.m.bodies.insert(copy.clone(), b);
                }
                None => {
                    cx.m.unchecked.insert(f.name.name.clone());
                }
            }
        }
        if f.bodiless() {
            let ps = (f.params.iter())
                .map(|p| cx.resolved(&unrefined(&p.ty)).erased())
                .collect();
            let ret = cx.resolved(&unrefined(&f.ret)).erased();
            cx.m.intrinsic_sigs.insert(copy.clone(), (ps, ret));
            let targs = (f.generics.types.iter())
                .map(|g| s.apply(&Type::Param(g.name.clone(), false)).erased())
                .collect();
            cx.m.intrinsic_targs.insert(copy.clone(), targs);
            if !f.is_import() {
                let which = (cx.m.info.intrinsics.get(&f.name.name).copied())
                    .unwrap_or_else(|| panic!("`{}` is no intrinsic", f.name.name));
                cx.m.intrinsics.insert(copy.clone(), which);
            }
        }
        FnDecl {
            doc: f.doc.clone(),
            allows: f.allows.clone(),
            span: f.span,
            module: ROOT,
            vis: f.vis,
            name: Ident {
                name: name.unwrap_or(&f.name.name).to_string(),
                span: f.name.span,
                id: f.name.id,
            },
            generics: lifetimes_only(&f.generics),
            params: f
                .params
                .iter()
                .map(|p| Param {
                    doc: None,
                    allows: Vec::new(),
                    mutable: p.mutable,
                    vis: Vis::Private,
                    name: p.name.clone(),
                    ty: cx.ty(&p.ty),
                })
                .collect(),
            parens: f.parens,
            ret: cx.ty(&f.ret),
            effects: {
                // What's inferred, if it doesn't say (see `check/infer.rs`).
                // Not what it says `unless` a bound that holds of the
                // copy's types (lemma B8 of docs/92-where-a-bound-holds.md):
                // what else it says may still be that effect there.
                let said = f.effects.as_ref().map(|set| {
                    let mut set = set.clone();
                    set.items.retain(|i| {
                        !cx.m.info.unless.get(&i.id).cloned().is_some_and(|g| {
                            let ty = cx.subst(&g.ty);
                            cx.m.info
                                .traits
                                .implements(&ty, &g.trait_name, &[], &[])
                                .is_ok()
                        })
                    });
                    set
                });
                let effects = match (&said, cx.m.info.inferred.get(&f.name.name)) {
                    (None, Some(t)) => cx.subst(t),
                    (e, _) => cx.resolved_effects(e.as_ref()),
                };
                let mut set = cx.written_effects(&effects, f.span);
                // Each with its condition, if it has one, for the
                // interpreter to check where it's called (lemma C7 of
                // docs/90-conditional-effects.md): only `panic`, `alloc` and
                // `global` can, which are themselves in any copy.
                let conds = (f.effects.iter()).flat_map(|s| &s.items);
                for (item, cond) in conds.filter_map(|i| Some((i, i.cond.as_deref()?))) {
                    let EffectKind::Named(atom) = &item.kind else {
                        continue;
                    };
                    let cond = *cx.pred(cond);
                    let copied = set.iter_mut().flat_map(|s| s.items.iter_mut());
                    for it in copied {
                        if matches!(&it.kind, EffectKind::Named(n) if n.name == atom.name) {
                            it.cond = Some(Box::new(cond.clone()));
                        }
                    }
                }
                set
            },
            // What it does is its MIR (`Mono::bodies`).
            body: std::sync::Arc::new(Expr {
                kind: ExprKind::Block(Vec::new(), None),
                span: f.body.span,
                id: f.body.id,
            }),
            intrinsic: f.intrinsic,
            measure: f.measure,
            test: f.test,
            blame_caller: f.blame_caller,
            kernel: f.kernel,
            konst: f.konst,
            is_static: f.is_static,
            ext: f.ext,
            ensures: f.ensures.iter().map(|e| *cx.pred(e)).collect(),
            ends: f.ends.as_ref().map(|e| Ends {
                span: e.span,
                by: e.by.iter().map(|e| *cx.pred(e)).collect(),
            }),
        }
    }

    /// The copy of struct or enum `d` for type arguments `args`.
    fn type_decl(&mut self, d: &TypeDecl, args: &[Type]) -> TypeDecl {
        let params = names(d.generics());
        let s = Subst::new(&params, args);
        let mut cx = Cx {
            m: self,
            s: &s,
            params,
        };
        let name = Ident {
            name: mangle(&d.name().name, args),
            span: d.name().span,
            id: d.name().id,
        };
        // Whether it's `Discard`, `Copy` and `Eq`, which the checker of what
        // this makes takes the copy's word for.
        let ty = Type::Adt(d.name().name.clone(), Vec::new(), args.to_vec());
        let traits = &cx.m.info.traits;
        let names: Vec<Ident> = [DISCARD, COPY, EQ]
            .into_iter()
            .filter(|tr| traits.implements(&ty, tr, &[], &[]).is_ok())
            .map(|tr| Ident {
                name: tr.rsplit("::").next().expect("a path").into(),
                span: d.name().span,
                id: cx.m.id(),
            })
            .collect();
        // A `discard` of its own is called wherever a value of it is
        // dropped, which nothing names: so it's made with the type.
        if let Ok(Source::Impl(i, _)) = traits.implements(&ty, DISCARD, &[], &[])
            && !traits.impls[i].derived
        {
            let name = format!("<{DISCARD}>::discard");
            if let Target::Fn(of, args, copy) = cx.target(&name, vec![ty.clone()]) {
                cx.m.named_copy(&of, args, copy);
            }
        }
        let derives = match names.is_empty() {
            true => Vec::new(),
            false => vec![Derive {
                span: d.name().span,
                wheres: vec![None; names.len()],
                names,
            }],
        };
        match d {
            TypeDecl::Struct(st) => TypeDecl::Struct(StructDecl {
                doc: st.doc.clone(),
                allows: st.allows.clone(),
                span: st.span,
                module: ROOT,
                vis: st.vis,
                name,
                generics: lifetimes_only(&st.generics),
                derives,
                fields: st
                    .fields
                    .iter()
                    .map(|f| Param {
                        doc: f.doc.clone(),
                        allows: f.allows.clone(),
                        mutable: None,
                        vis: f.vis,
                        name: f.name.clone(),
                        ty: cx.ty(&f.ty),
                    })
                    .collect(),
                intrinsic: st.intrinsic,
            }),
            TypeDecl::Enum(e) => TypeDecl::Enum(EnumDecl {
                doc: e.doc.clone(),
                allows: e.allows.clone(),
                span: e.span,
                module: ROOT,
                vis: e.vis,
                name,
                generics: lifetimes_only(&e.generics),
                derives,
                variants: e
                    .variants
                    .iter()
                    .map(|v| Variant {
                        doc: v.doc.clone(),
                        allows: v.allows.clone(),
                        span: v.span,
                        name: v.name.clone(),
                        fields: v.fields.iter().map(|t| cx.ty(t)).collect(),
                    })
                    .collect(),
            }),
            TypeDecl::Alias(_) => unreachable!("an alias stands for a type, and isn't one"),
        }
    }
}

/// The type, effect and const parameters `g` declares.
fn names(g: &Generics) -> Params {
    Params::new(
        g.types.iter().map(|p| p.name.clone()).collect(),
        g.effect_names(),
    )
    .with_consts(g.const_names())
    .with_unsized(g.unsized_names())
}

/// Every function of `prog`, which checked with `info` and was lifted, by
/// its name: its symbol. Methods too, those of impls and traits' defaults.
fn decls<'p>(prog: &'p Program, info: &Info) -> HashMap<&'p str, Decl<'p>> {
    let mut out: HashMap<&str, Decl> = prog
        .fns
        .iter()
        .map(|f| {
            let d = Decl {
                f,
                params: names(&f.generics),
                self_ty: None,
                lifetimes: Vec::new(),
            };
            (f.name.name.as_str(), d)
        })
        .collect();
    for d in &prog.impls {
        for f in &d.methods {
            let symbol = f.name.name.as_str();
            let def = info
                .traits
                .impls
                .iter()
                .find(|i| i.methods.iter().any(|(_, s)| s == symbol))
                .expect("a method of an impl");
            let params = def.params.concat(&names(&f.generics));
            let decl = Decl {
                f,
                params,
                self_ty: Some(def.self_ty.clone()),
                lifetimes: d.generics.lifetimes.clone(),
            };
            out.insert(symbol, decl);
        }
    }
    for t in &prog.traits {
        for m in t.methods.iter().filter(|m| m.provided) {
            let params = Params::types(vec!["Self".to_string()]).concat(&names(&m.decl.generics));
            let decl = Decl {
                f: &m.decl,
                params,
                self_ty: None,
                lifetimes: Vec::new(),
            };
            out.insert(m.decl.name.name.as_str(), decl);
        }
    }
    out
}

/// `g` without its type parameters, which a copy doesn't have, and the
/// bounds on them. Copies are generic over lifetimes as before.
fn lifetimes_only(g: &Generics) -> Generics {
    Generics {
        lifetimes: g.lifetimes.clone(),
        types: Vec::new(),
        effects: Vec::new(),
        unsized_: Vec::new(),
        consts: Vec::new(),
        bounds: g
            .bounds
            .iter()
            .filter(|(p, _)| p.name.starts_with('\''))
            .cloned()
            .collect(),
        span: g.span,
        wheres: Vec::new(),
        where_span: None,
    }
}

/// Copying one function or type.
struct Cx<'m, 'p, 'i, 's> {
    m: &'m mut Mono<'p, 'i>,
    /// What each type parameter of the one being copied stands for.
    s: &'s Subst,
    /// Its type parameters.
    params: Params,
}

impl Cx<'_, '_, '_, '_> {
    /// A type written in the original, as written in the copy.
    fn ty(&mut self, t: &TypeExpr) -> TypeExpr {
        // A refinement is kept, for the interpreter to check: each one the
        // checker read in it, with the aliases in it written out
        // (`Info::written`). They go around the whole type, as its copy has
        // no type arguments to be in: which parts of the value each is of,
        // the checker says (`Measures::ways`).
        let written = self.m.info.written.get(&t.id);
        let all = written.unwrap_or(t).refinements();
        if !all.is_empty() {
            // What an alias stands for is resolved without them.
            let resolved = self.resolved(&t.stripped());
            let mut out = TypeExpr {
                id: t.id,
                ..self.written(&resolved, t.span)
            };
            for (_, v, pred) in all.into_iter().rev() {
                out = TypeExpr {
                    kind: TypeExprKind::Refined(v.clone(), Box::new(out), self.pred(pred)),
                    span: t.span,
                    id: t.id,
                };
            }
            return out;
        }
        let resolved = self.resolved(t);
        TypeExpr {
            id: t.id,
            ..self.written(&resolved, t.span)
        }
    }

    /// Predicate `e` of a refinement, as it is in the copy: with the length
    /// each const parameter it names is, and each measure it calls that
    /// depends on the type it's of the copy for the type it is here
    /// (`Mono::measure_copy`).
    fn pred(&mut self, e: &Expr) -> Box<Expr> {
        fn go(cx: &mut Cx, e: &mut Expr) {
            // An invariant's clauses, as one predicate: those said in the
            // copy, whose bounds hold of its types
            // (docs/92-where-a-bound-holds.md).
            if let ExprKind::Clauses(clauses) = &mut e.kind {
                let mut all = std::mem::take(clauses).into_iter();
                let mut whole = all.next().expect("an invariant has a clause");
                for c in all {
                    whole = Expr {
                        span: whole.span.to(c.span),
                        kind: ExprKind::Binary(BinOp::And, Box::new(whole), Box::new(c)),
                        id: cx.m.id(),
                    };
                }
                *e = whole;
            }
            if let ExprKind::Where(p, _) = &mut e.kind {
                let said = (cx.m.info.guards.get(&e.id).cloned()).is_some_and(|g| {
                    let ty = cx.subst(&g.ty);
                    cx.m.info
                        .traits
                        .implements(&ty, &g.trait_name, &[], &[])
                        .is_ok()
                });
                *e = match said {
                    true => (**p).clone(),
                    false => Expr {
                        kind: ExprKind::Bool(true),
                        span: e.span,
                        id: e.id,
                    },
                };
            }
            if let ExprKind::MethodCall(..) = &e.kind
                && let Some((symbol, derefs, by)) = cx.m.info.measures.calls.get(&e.id).cloned()
                && let Some(recv) = cx.m.info.measures.recv.get(&e.id).cloned()
            {
                let ty = cx.subst(&recv);
                if let Some(copy) = cx.m.measure_copy(&symbol, &ty)
                    && copy != symbol
                {
                    let id = cx.m.id();
                    if cx.m.info.measures.behind_mut.contains(&e.id) {
                        cx.m.measure_behind_mut.insert(id);
                    }
                    cx.m.measure_calls.insert(id, (copy, derefs, by));
                    e.id = id;
                }
            }
            // `greatest::<T>()`: of the type `T` is in the copy, written
            // there for the interpreter.
            if let Some((_, t)) = cx.m.info.pred_bounds.get(&e.id).cloned()
                && let ExprKind::Call(callee, _) = &mut e.kind
                && let ExprKind::Var(_, targs) = &mut callee.kind
            {
                let t = cx.subst(&t);
                let span = targs[0].span;
                targs[0] = cx.written(&t, span);
                return;
            }
            if let Some(name) = cx.m.info.consts.get(&e.id) {
                if let Type::Nat(n) = cx.subst(&Type::Param(name.clone(), false)) {
                    e.kind = ExprKind::Int(n, Some(crate::types::IntTy::Usize));
                }
                return;
            }
            if let Some(symbol) = cx.m.info.pred_consts.get(&e.id) {
                use crate::consts::Value;
                match cx.m.info.const_values.get(symbol) {
                    Some(Value::Int(n)) => {
                        let lit = |n: i128| ExprKind::Int(n.unsigned_abs() as u64, None);
                        e.kind = match *n < 0 {
                            false => lit(*n),
                            true => ExprKind::Unary(
                                UnOp::Neg,
                                Box::new(Expr {
                                    kind: lit(*n),
                                    span: e.span,
                                    id: e.id,
                                }),
                            ),
                        };
                    }
                    Some(Value::Bool(b)) => e.kind = ExprKind::Bool(*b),
                    Some(Value::Char(c)) => e.kind = ExprKind::Char(*c),
                    Some(v) => unreachable!("a const of `{v:?}` in a predicate"),
                    None => {
                        cx.m.missing.borrow_mut().insert(symbol.clone());
                    }
                }
                return;
            }
            for c in check::modules::children_mut(e) {
                go(cx, c);
            }
        }
        let mut e = e.clone();
        go(self, &mut e);
        Box::new(e)
    }

    /// A type written in the original, as it is in the copy.
    fn resolved(&self, t: &TypeExpr) -> Type {
        self.resolving(|names, proj, params| {
            // Checked: a refinement is only where one can be.
            check::resolve_refined(t, names, proj, params, &mut check::Lifetimes::Any)
        })
    }

    /// Effects written in the original, as they are in the copy: `panic`
    /// and `alloc` only.
    fn resolved_effects(&self, e: Option<&EffectSet>) -> Type {
        match e {
            Some(e) => self.resolving(|names, proj, params| {
                check::resolve_effects(e, names, proj, params, &mut check::Lifetimes::Any)
            }),
            None => Type::no_effects(),
        }
    }

    /// What `go` resolves, given what the names in the original mean, as it
    /// is in the copy.
    fn resolving(
        &self,
        go: impl FnOnce(
            &dyn Fn(&str, &TypeExpr) -> Option<check::TypeName>,
            &check::ProjNames,
            &Params,
        ) -> Result<Type, crate::error::Error>,
    ) -> Type {
        // Everything is at the top level by now, named by its symbol.
        let (arities, aliases) = (&self.m.arities, &self.m.aliases);
        let opaques = &self.m.info.opaques;
        let names = |name: &str, t: &TypeExpr| {
            if let Some(symbol) = self.m.info.lengths.get(&t.id) {
                return Some(check::TypeName::Const(symbol.clone()));
            }
            if let Some(symbol) = opaques.get(&t.id) {
                let d = &self.m.info.traits.opaques[symbol];
                let (lifetimes, params) = (d.lifetimes.clone(), d.params.clone());
                return Some(check::TypeName::Opaque(symbol.clone(), lifetimes, params));
            }
            match self.params.iter().any(|p| p == name) {
                true => None,
                false if let Some(def) = aliases.get(name) => {
                    Some(check::TypeName::Alias(def.clone()))
                }
                false => arities
                    .get(name)
                    .map(|(l, n)| check::TypeName::Adt(name.to_string(), *l, n.clone())),
            }
        };
        let projections = &self.m.info.projections;
        let written_calls = &self.m.info.written_calls;
        let proj = |s: Type, tr: Option<&Ident>, name: &Ident, t: &TypeExpr, _: check::Kind| {
            // A written `F::e` is what the bounds where it's written say,
            // not what the copy's `F` does (`Info::written_calls`).
            if let Some(calls) = written_calls.get(&t.id) {
                return Ok(calls.clone());
            }
            let tr = match tr {
                Some(tr) => tr.name.clone(),
                None => projections[&t.id].clone(),
            };
            Ok(Type::Proj(Box::new(s), tr, name.name.clone()))
        };
        let resolved =
            go(&names, &proj, &self.params).expect("monomorphising a program that checked");
        self.subst(&resolved)
    }

    /// `t`, of the original, as it is in the copy: with the copy's type
    /// arguments, and then as `concrete` says.
    fn subst(&self, t: &Type) -> Type {
        self.concrete(&self.s.apply(t))
    }

    /// `t`, which has no type parameters left in it, as every type in a
    /// copy is written, so that one type has one name:
    ///
    /// - With the effects inferred for each function whose effects a
    ///   function type in it is, as a function item's type says them. First,
    ///   as they may be what an opaque type's or an iterator's calls do.
    /// - With each length a const item is, its value: before projections are
    ///   worked out, as a bound an associated effect hangs on may be of
    ///   `[u8; LEN]`, which is decided only of `[u8; 3]` (retrospective 19),
    ///   and after, as what one is may say `LEN` too.
    /// - With every opaque type replaced by the type it stands for, and
    ///   every projection worked out, as each can be now.
    fn concrete(&self, t: &Type) -> Type {
        let t = self.m.lengths(&self.inferred(t));
        self.m.lengths(&self.m.proj.reveal(&t))
    }

    /// `t` with each function's inferred effects in it what they are.
    fn inferred(&self, t: &Type) -> Type {
        match t {
            Type::Inferred(name, args) => {
                let d = &self.m.fns[name.as_str()];
                let effects = &self.m.info.inferred[name];
                self.inferred(&Subst::new(&d.params, args).apply(effects))
            }
            t => t.map(|p| self.inferred(p)),
        }
    }

    /// The type of each thing closure type `t` captured, which has no type
    /// parameters left in it. The checker worked them out where the closure
    /// is written, so they may name what a type there may: a parameter's
    /// `I::Item`, an opaque type, a length that's a const.
    fn closure_fields(&self, t: &Type) -> Vec<Type> {
        let fields = self.closure_def(t).fields_at(t);
        fields.iter().map(|f| self.concrete(f)).collect()
    }

    /// What closure type `t` takes, gives and does, as `closure_fields`.
    fn closure_sig(&self, t: &Type) -> Type {
        self.concrete(&self.closure_def(t).sig_at(t))
    }

    fn closure_def(&self, t: &Type) -> &crate::traits::ClosureDef {
        let Type::Adt(symbol, ..) = t else {
            unreachable!("a closure type is a struct's")
        };
        &self.m.info.traits.closures[symbol]
    }

    /// The type of each field of struct or enum type `t`, which has no
    /// type parameters left in it.
    fn field_types(&mut self, t: &Type) -> Vec<Type> {
        // A tuple's fields are its values (lemma T1 of docs/58-tuples.md).
        if let Type::Tuple(ts) = t {
            return ts.clone();
        }
        let Type::Adt(name, _, args) = t else {
            unreachable!("fields of `{t}`")
        };
        let d = self.m.types[name.as_str()];
        let params = names(d.generics());
        let s = Subst::new(&params, args);
        let cx = Cx {
            m: &mut *self.m,
            s: &s,
            params,
        };
        let written: Vec<&TypeExpr> = match d {
            TypeDecl::Struct(st) => st.fields.iter().map(|f| &f.ty).collect(),
            TypeDecl::Enum(e) => e.variants.iter().flat_map(|v| &v.fields).collect(),
            TypeDecl::Alias(_) => unreachable!("an alias stands for a type, and isn't one"),
        };
        written
            .into_iter()
            .map(|f| cx.resolved(&unrefined(f)))
            .collect()
    }

    /// How to write `t`, which has no type parameters left in it.
    fn written(&mut self, t: &Type, span: Span) -> TypeExpr {
        let kind = match t {
            Type::Int(t) => TypeExprKind::Named(t.name().into(), Vec::new()),
            Type::Float(t) => TypeExprKind::Named(t.name().into(), Vec::new()),
            Type::Bool => TypeExprKind::Named("bool".into(), Vec::new()),
            Type::Char => TypeExprKind::Named("char".into(), Vec::new()),
            Type::Str => TypeExprKind::Named("str".into(), Vec::new()),
            Type::Unit => TypeExprKind::Unit,
            Type::Never => TypeExprKind::Never,
            Type::Fn(sig) => TypeExprKind::Fn(
                sig.params.iter().map(|p| self.written(p, span)).collect(),
                Box::new(self.written(&sig.ret, span)),
                self.written_effects(&sig.effects, span),
            ),
            // A closure's type can't be written; this is only for showing
            // the program.
            Type::Adt(name, _, args) if crate::types::is_closure(name) => {
                let args: Vec<Type> = args.iter().map(Type::erased).collect();
                for a in args.iter().filter(|a| !matches!(a, Type::Effects(_))) {
                    self.written(a, span);
                }
                TypeExprKind::Named(mangle(name, &args), Vec::new())
            }
            Type::Adt(name, regions, args) => {
                // A copy's fields may need more copies.
                for a in args {
                    self.written(a, span);
                }
                // Lifetimes as written, or none if they were all left out.
                let lifetimes = match regions.iter().all(|r| *r == Region::Erased) {
                    true => Vec::new(),
                    false => regions
                        .iter()
                        .map(|r| TypeExpr {
                            kind: TypeExprKind::Lifetime(region_name(r)),
                            span,
                            id: self.m.id(),
                        })
                        .collect(),
                };
                let copy = self
                    .m
                    .type_copy(name, args.iter().map(Type::erased).collect());
                TypeExprKind::Named(copy, lifetimes)
            }
            Type::Ref(r, m, inner) => {
                let lifetime = match r {
                    Region::Erased => None,
                    Region::Named(n) if n.starts_with("'^") => None,
                    r => Some(Ident {
                        name: region_name(r),
                        span,
                        id: self.m.id(),
                    }),
                };
                TypeExprKind::Ref(lifetime, *m, Box::new(self.written(inner, span)))
            }
            Type::Box(inner) => {
                TypeExprKind::Named(crate::check::BOX.into(), vec![self.written(inner, span)])
            }
            Type::Slice(inner) => TypeExprKind::Slice(Box::new(self.written(inner, span))),
            Type::Tuple(ts) => {
                TypeExprKind::Tuple(ts.iter().map(|t| self.written(t, span)).collect())
            }
            Type::Array(inner, n) => TypeExprKind::Array(
                Box::new(self.written(inner, span)),
                Box::new(self.written(n, span)),
            ),
            Type::Nat(n) => TypeExprKind::Nat(*n),
            Type::Param(_, _)
            | Type::Const(_)
            | Type::Var(_)
            | Type::Proj(..)
            | Type::Opaque(..) => {
                unreachable!("`{t}` left after monomorphising")
            }
            Type::Effects(_)
            | Type::Alloc
            | Type::Panic
            | Type::Global
            | Type::Unsafe
            | Type::Inferred(..) => {
                unreachable!("effects `{t}` written as a type")
            }
        };
        TypeExpr {
            kind,
            span,
            id: self.m.id(),
        }
    }

    /// How to write effects `t`, which are `alloc`, `panic` and `unsafe` only by now:
    /// nothing, if there are none.
    fn written_effects(&mut self, t: &Type, span: Span) -> Option<EffectSet> {
        let items: Vec<Effect> = t
            .effect_items()
            .iter()
            .map(|e| {
                let name = match e {
                    Type::Alloc | Type::Panic | Type::Global | Type::Unsafe => e.to_string(),
                    // An `Inferred` too: none is left once checking is done.
                    e => unreachable!("effect `{e}` left after monomorphising"),
                };
                let id = self.m.id();
                Effect {
                    kind: EffectKind::Named(Ident { name, span, id }),
                    span,
                    id: self.m.id(),
                    cond: None,
                    unless: None,
                }
            })
            .collect();
        if items.is_empty() {
            return None;
        }
        Some(EffectSet {
            items,
            span,
            with: true,
        })
    }

    /// What function `name`, at type arguments `args` with no type
    /// parameters left in them, is: itself, unless it's a trait's method,
    /// which is the method of the impl for its `Self`. Named for its copy.
    fn target(&mut self, name: &str, args: Vec<Type>) -> Target {
        let traits = &self.m.info.traits;
        let of_trait = traits
            .traits
            .iter()
            .find_map(|(t, d)| Some((t.clone(), d.methods.iter().find(|m| m.symbol == name)?)));
        let impl_of = || {
            let d = traits
                .impls
                .iter()
                .find(|d| d.methods.iter().any(|(_, s)| s == name))?;
            let m = d.methods.iter().find(|(_, s)| s == name)?.0.clone();
            Some((d.clone(), m))
        };
        let (tr, method, self_ty, own) = match (of_trait, impl_of()) {
            (Some((tr, m)), _) => {
                let (self_ty, own) = args.split_first().expect("`Self` first");
                (Some(tr), m.name.clone(), self_ty.clone(), own.to_vec())
            }
            (None, Some((d, m))) => {
                let (of_impl, own) = args.split_at(d.params.len());
                let self_ty = Subst::new(&d.params, of_impl).apply(&d.self_ty);
                // A method of an impl of a trait is only called through
                // the trait's, so this is an inherent one.
                (None, m, self_ty, own.to_vec())
            }
            (None, None) => {
                let copy = mangle(name, &args);
                return Target::Fn(name.to_string(), args, copy);
            }
        };
        let header = match &tr {
            Some(tr) => format!("{} as {tr}", self.copy_name(&self_ty)),
            None => self.copy_name(&self_ty),
        };
        let copy = mangle(&format!("<{header}>::{method}"), &own);
        let Some(tr) = tr else {
            return Target::Fn(name.to_string(), args, copy);
        };
        let traits = &self.m.info.traits;
        let found = traits.implements(&self_ty, &tr, &[], &[]);
        // Glue is made only for the traits `has_glue` says have some,
        // whose methods no law can be of (H1 of retrospective 16).
        let glue = match &found {
            Ok(Source::Impl(i, _)) => traits.impls[*i].derived,
            Ok(Source::Builtin) => true,
            _ => false,
        };
        assert!(
            !glue || crate::traits::has_glue(&tr),
            "glue for `{self_ty}: {tr}`, which `has_glue` doesn't say has some"
        );
        match found {
            Ok(Source::Impl(i, impl_args)) if !traits.impls[i].derived => {
                let d = &traits.impls[i];
                match d.methods.iter().find(|(m, _)| *m == method) {
                    Some((_, symbol)) => {
                        let mut args = impl_args;
                        args.extend(own);
                        Target::Fn(symbol.clone(), args, copy)
                    }
                    // The trait's default.
                    None => Target::Fn(name.to_string(), args, copy),
                }
            }
            Ok(Source::Impl(..) | Source::Builtin) if tr == DISCARD => Target::Discard(self_ty),
            Ok(Source::Impl(..) | Source::Builtin) if tr == DEBUG => {
                let w = own.first().expect("`fmt`'s sink").clone();
                Target::Debug(self_ty, w)
            }
            // A derived `Ord`'s `cmp` is glue; its other methods are the
            // trait's defaults, which call it.
            Ok(Source::Impl(..) | Source::Builtin) if tr == ORD => match method.as_str() {
                "cmp" => Target::Cmp(self_ty),
                _ => Target::Fn(name.to_string(), args, copy),
            },
            Ok(Source::Impl(..) | Source::Builtin) => Target::Eq(self_ty),
            r => unreachable!("`{self_ty}: {tr}` in a copy: {r:?}"),
        }
    }

    /// How type `t`, with no type parameters left in it, is named in the
    /// name of a copy of a method: with the names of copies of structs and
    /// enums, as values of them are, and no lifetimes.
    fn copy_name(&mut self, t: &Type) -> String {
        match t {
            Type::Adt(name, _, args) => {
                let args: Vec<Type> = args.iter().map(Type::erased).collect();
                self.written(t, Span::new(0, 0));
                mangle(name, &args)
            }
            Type::Proj(..) => unreachable!("`{t}` left after monomorphising"),
            Type::Ref(_, m, inner) => {
                format!("&{}{}", if *m { "mut " } else { "" }, self.copy_name(inner))
            }
            Type::Box(inner) => format!("Box<{}>", self.copy_name(inner)),
            Type::Slice(inner) => format!("[{}]", self.copy_name(inner)),
            // With its effects: impls for `fn(u32) -> u32` and for
            // `fn(u32) -> u32 with panic` are two (docs/81).
            Type::Fn(sig) => {
                let params: Vec<String> = sig.params.iter().map(|p| self.copy_name(p)).collect();
                let effects = match sig.effects.is_no_effects() {
                    true => String::new(),
                    false => format!(" with {}", crate::types::effects_text(&sig.effects)),
                };
                format!(
                    "fn({}) -> {}{effects}",
                    params.join(", "),
                    self.copy_name(&sig.ret)
                )
            }
            t => t.to_string(),
        }
    }

    /// The copy of MIR body `b`, of the function whose copy is `root` or of
    /// a closure in it: with the copy's types, and calls of what's generic
    /// or of a trait's method naming the copies they call. A closure made
    /// in it gets its copy too.
    fn body(&mut self, b: &crate::mir::Body, root: &str) -> crate::mir::Body {
        use crate::mir::{Agg, Block, Local, LocalDecl, LocalKind, Operand, Place, Rvalue};
        use crate::mir::{Statement, StmtKind};
        let run;
        let b = match b.unrun.is_empty() {
            true => b,
            false => {
                self.m.has_unrun = true;
                run = match self.m.unrun {
                    Unrun::Left => b.without_unrun(),
                    Unrun::Kept => b.clone(),
                };
                &run
            }
        };
        let mut out = b.clone();
        for l in &mut out.locals {
            l.ty = self.subst(&l.ty).erased();
            // No value of a copy has a type with no size: the generic
            // body's values have sizes (`borrowck::sized`), and so do the
            // types its parameters stand for here, those that aren't
            // `unsized` (lemmas U2 and U4 of docs/57-unsized-parameters.md).
            assert!(
                !l.ty.is_unsized(),
                "type soundness violated: a value of `{}`, which has no size, in `{root}`",
                l.ty
            );
            self.copies_in(&l.ty.clone());
        }
        let mut blocks = Vec::new();
        let temp = |out: &mut crate::mir::Body, ty: Type, span: Span| {
            out.locals.push(LocalDecl {
                ty,
                kind: LocalKind::Temp,
                mutable: true,
                name: None,
                span,
                mut_span: None,
                by_ref: None,
                deferred: false,
                of_static: None,
            });
            Local(out.locals.len() - 1)
        };
        for block in &b.blocks {
            let mut stmts = Vec::new();
            for s in &block.stmts {
                // A drop that does nothing at the copy's types goes.
                if let StmtKind::Drop(p, t) = &s.kind {
                    let t = self.subst(t).erased();
                    if self.needs_drop(&t) {
                        self.drop_glue(&t);
                        let kind = StmtKind::Drop(p.clone(), t);
                        stmts.push(Statement { kind, span: s.span });
                    }
                    continue;
                }
                let StmtKind::Assign {
                    place,
                    value,
                    declare,
                } = &s.kind
                else {
                    stmts.push(s.clone());
                    continue;
                };
                // `a == b` of what isn't compared directly calls what
                // compares it, on references, and `a != b` is `!(a == b)`.
                if let Rvalue::Binary(
                    op @ (BinOp::Eq | BinOp::Ne),
                    Operand::Copy(l),
                    Operand::Copy(r),
                    id,
                ) = value
                {
                    let t = self.place_ty(&out.locals, l);
                    if let Some(f) = self.eq_fn(&t) {
                        let r_ty = Type::Ref(Region::Erased, false, Box::new(t));
                        let mut refs = Vec::new();
                        for p in [l, r] {
                            let t = temp(&mut out, r_ty.clone(), s.span);
                            let kind = StmtKind::Assign {
                                place: Place::local(t),
                                value: Rvalue::Ref(0, false, p.clone()),
                                declare: false,
                            };
                            stmts.push(Statement { kind, span: s.span });
                            refs.push(t);
                        }
                        let call = Rvalue::Call(
                            Operand::Const(crate::mir::Const::Fn(f, Vec::new())),
                            refs.iter()
                                .map(|t| Operand::Move(Place::local(*t)))
                                .collect(),
                        );
                        let (dest, not) = match op {
                            BinOp::Eq => (place.clone(), None),
                            _ => {
                                let t = temp(&mut out, Type::Bool, s.span);
                                (Place::local(t), Some(t))
                            }
                        };
                        let kind = StmtKind::Assign {
                            place: dest,
                            value: call,
                            declare: *declare && not.is_none(),
                        };
                        stmts.push(Statement { kind, span: s.span });
                        if let Some(t) = not {
                            let kind = StmtKind::Assign {
                                place: place.clone(),
                                value: Rvalue::Unary(
                                    UnOp::Not,
                                    Operand::Move(Place::local(t)),
                                    *id,
                                ),
                                declare: *declare,
                            };
                            stmts.push(Statement { kind, span: s.span });
                            stmts.push(Statement {
                                kind: StmtKind::Dead(t),
                                span: s.span,
                            });
                        }
                        for t in refs.into_iter().rev() {
                            stmts.push(Statement {
                                kind: StmtKind::Dead(t),
                                span: s.span,
                            });
                        }
                        continue;
                    }
                }
                // A closure called by value whose body takes it by
                // reference: it's put in a temporary, called through a
                // reference to it, and what's left of it dropped after.
                // So is one called directly, as a variable's value.
                let by_value = match value {
                    Rvalue::Call(
                        Operand::Const(crate::mir::Const::Receiver(FnKind::FnOnce)),
                        args,
                    ) => args.first().map(|recv| (recv, &args[1..])),
                    Rvalue::Call(f @ (Operand::Copy(_) | Operand::Move(_)), args) => {
                        Some((f, &args[..]))
                    }
                    _ => None,
                };
                if let Some((recv, rest)) = by_value
                    && let Some(p) = recv.place()
                    && let t = self.place_ty(&out.locals, p)
                    && let Some(kind) = self.by_ref_body(&t)
                {
                    let args = rest;
                    let tmp = temp(&mut out, t.clone(), s.span);
                    let recv = self.operand(recv);
                    let assign = StmtKind::Assign {
                        place: Place::local(tmp),
                        value: Rvalue::Use(recv),
                        declare: false,
                    };
                    stmts.push(Statement {
                        kind: assign,
                        span: s.span,
                    });
                    let m = kind == FnKind::FnMut;
                    let r = temp(
                        &mut out,
                        Type::Ref(Region::Erased, m, Box::new(t.clone())),
                        s.span,
                    );
                    let borrow = StmtKind::Assign {
                        place: Place::local(r),
                        value: Rvalue::Ref(0, m, Place::local(tmp)),
                        declare: false,
                    };
                    stmts.push(Statement {
                        kind: borrow,
                        span: s.span,
                    });
                    let mut ops = vec![Operand::Move(Place::local(r))];
                    ops.extend(args.iter().map(|o| self.operand(o)));
                    let call = StmtKind::Assign {
                        place: place.clone(),
                        value: Rvalue::Call(Operand::Const(crate::mir::Const::Receiver(kind)), ops),
                        declare: *declare,
                    };
                    stmts.push(Statement {
                        kind: call,
                        span: s.span,
                    });
                    stmts.push(Statement {
                        kind: StmtKind::Dead(r),
                        span: s.span,
                    });
                    if self.needs_drop(&t) {
                        self.drop_glue(&t);
                        let kind = StmtKind::Drop(Place::local(tmp), t);
                        stmts.push(Statement { kind, span: s.span });
                    }
                    stmts.push(Statement {
                        kind: StmtKind::Dead(tmp),
                        span: s.span,
                    });
                    continue;
                }
                let value = match value {
                    // `l < r` of what isn't an integer is `Ord`'s method, of
                    // `&l` and `&r`, in temporaries of their own.
                    Rvalue::Binary(_, Operand::Copy(l), Operand::Copy(r), id)
                        if self.m.info.ord_calls.contains(id) =>
                    {
                        let Some(Instance::Fn(symbol, args)) =
                            self.m.info.instances.get(id).cloned()
                        else {
                            unreachable!("a comparison calls an `Ord` method")
                        };
                        let args: Vec<Type> = args.iter().map(|a| self.subst(a).erased()).collect();
                        let r_ty = Type::Ref(Region::Erased, false, Box::new(args[0].clone()));
                        let mut temps = Vec::new();
                        for p in [l, r] {
                            out.locals.push(LocalDecl {
                                ty: r_ty.clone(),
                                kind: LocalKind::Temp,
                                mutable: true,
                                name: None,
                                span: s.span,
                                mut_span: None,
                                by_ref: None,
                                deferred: false,
                                of_static: None,
                            });
                            let t = Local(out.locals.len() - 1);
                            let kind = StmtKind::Assign {
                                place: Place::local(t),
                                value: Rvalue::Ref(0, false, p.clone()),
                                declare: false,
                            };
                            stmts.push(Statement { kind, span: s.span });
                            temps.push(t);
                        }
                        let f = self.fn_const(&symbol, args);
                        let call = Rvalue::Call(
                            Operand::Const(f),
                            temps
                                .iter()
                                .map(|t| Operand::Move(Place::local(*t)))
                                .collect(),
                        );
                        let kind = StmtKind::Assign {
                            place: place.clone(),
                            value: call,
                            declare: *declare,
                        };
                        stmts.push(Statement { kind, span: s.span });
                        for t in temps.into_iter().rev() {
                            let kind = StmtKind::Dead(t);
                            stmts.push(Statement { kind, span: s.span });
                        }
                        continue;
                    }
                    Rvalue::Binary(op, l, r, id) => {
                        Rvalue::Binary(*op, self.operand(l), self.operand(r), *id)
                    }
                    Rvalue::Use(o) => Rvalue::Use(self.operand(o)),
                    Rvalue::Ref(..) => value.clone(),
                    Rvalue::Unary(op, o, id) => Rvalue::Unary(*op, self.operand(o), *id),
                    // A closure used as a function is its glue.
                    Rvalue::Cast(o, t, id) => {
                        let to = self.subst(t).erased();
                        let from = o.place().map(|p| self.place_ty(&out.locals, p));
                        match (from, &to) {
                            (Some(c @ Type::Adt(..)), Type::Fn(_)) => {
                                let glue = self.fn_glue(&c, root);
                                let f = crate::mir::Const::Fn(glue, Vec::new());
                                Rvalue::Use(Operand::Const(f))
                            }
                            _ => Rvalue::Cast(self.operand(o), to, *id),
                        }
                    }
                    Rvalue::Aggregate(k, t, os) => {
                        let t = self.subst(t).erased();
                        if let Agg::Closure(id) = k {
                            self.made_closure(*id, &t, root);
                        }
                        self.copies_in(&t);
                        let os = os.iter().map(|o| self.operand(o)).collect();
                        Rvalue::Aggregate(*k, t, os)
                    }
                    Rvalue::Call(f, args) => Rvalue::Call(
                        self.operand(f),
                        args.iter().map(|o| self.operand(o)).collect(),
                    ),
                };
                let kind = StmtKind::Assign {
                    place: place.clone(),
                    value,
                    declare: *declare,
                };
                stmts.push(Statement { kind, span: s.span });
            }
            blocks.push(Block {
                stmts,
                term: block.term.clone(),
            });
        }
        out.blocks = blocks;
        for r in &mut out.refinements {
            for (_, pred) in &mut r.parts {
                *pred = *self.pred(pred);
            }
        }
        // What a guess's iterator has left at most is its type's `most`
        // here, as a predicate's call of it would be; and a measure of a
        // value, its type's.
        let mut guesses = std::mem::take(&mut out.guesses);
        for g in &mut guesses {
            use crate::mir::GuessOf;
            let (ty, m) = match &mut g.of {
                GuessOf::Count { iter, most } => (self.subst(&b.locals[iter.0].ty), most),
                GuessOf::Measure(m) => (self.place_ty(&out.locals, &g.var), m),
                GuessOf::Value => continue,
            };
            if let Some(copy) = self.m.measure_copy(m, &ty) {
                *m = copy;
            }
        }
        out.guesses = guesses;
        tidy(&mut out);
        out
    }

    /// The type of what's at `place`, in a copy whose locals are `locals`.
    fn place_ty(&mut self, locals: &[crate::mir::LocalDecl], place: &crate::mir::Place) -> Type {
        use crate::mir::Proj;
        let mut t = locals[place.local.0].ty.clone();
        for p in &place.proj {
            t = match (p, &t) {
                (Proj::Deref, Type::Ref(_, _, inner) | Type::Box(inner)) => (**inner).clone(),
                (Proj::Field(_), Type::Array(elem, _))
                | (Proj::Front(_) | Proj::Back(..), Type::Slice(elem)) => (**elem).clone(),
                (Proj::Rest(..), t @ Type::Slice(_)) => t.clone(),
                (Proj::Field(i), Type::Adt(symbol, ..)) if crate::types::is_closure(symbol) => {
                    self.closure_fields(&t)[*i].clone()
                }
                (Proj::Field(i), _) => self.field_types(&t)[*i].clone(),
                (Proj::Variant(v, i), _) => {
                    self.variant_types(&t).expect("an enum")[*v][*i].clone()
                }
                (p, t) => unreachable!("{p:?} of `{t}`"),
            }
            .erased();
        }
        t
    }

    /// Makes the copies of the structs and enums in `t`, which has no type
    /// parameters left in it.
    fn copies_in(&mut self, t: &Type) {
        if let Type::Adt(name, _, args) = t
            && !crate::types::is_closure(name)
        {
            self.m
                .type_copy(name, args.iter().map(Type::erased).collect());
        }
        for p in t.parts() {
            self.copies_in(p);
        }
    }

    /// Makes the copy of the closure made by the lambda with node `id`, in
    /// the copy of a function `root`, if it isn't made yet.
    /// Closure type `t`, made by the lambda with node `id` in `root`, the
    /// copy of a function: its body is copied there, and run by every
    /// closure of the type (`Executable::closure_body`).
    fn made_closure(&mut self, id: NodeId, t: &Type, root: &str) {
        self.closure(id, root);
        if let Type::Adt(name, _, args) = t {
            let body = closure_copy(root, id);
            let copy = mangle(name, args);
            let old = self.m.closure_bodies.insert(copy, body.clone());
            assert!(
                old.is_none_or(|o| o == body),
                "one closure type runs one body"
            );
        }
    }

    fn closure(&mut self, id: NodeId, root: &str) {
        let name = closure_copy(root, id);
        if self.m.bodies.contains_key(&name) {
            return;
        }
        let b = self.m.info.mir[&crate::mir::Key::Closure(id)].clone();
        let b = self.body(&b, root);
        self.m.bodies.insert(name, b);
    }

    /// Operand `o`, in the copy.
    fn operand(&mut self, o: &crate::mir::Operand) -> crate::mir::Operand {
        use crate::mir::{Const, Operand};
        match o {
            Operand::Const(Const::Fn(symbol, args)) => {
                let args = args.iter().map(|a| self.subst(a).erased()).collect();
                Operand::Const(self.fn_const(symbol, args))
            }
            Operand::Const(Const::Int(n, t)) => Operand::Const(Const::Int(*n, self.subst(t))),
            Operand::Const(Const::Float(x, t)) => {
                Operand::Const(Const::Float(x.clone(), self.subst(t)))
            }
            // A static's body makes its value, which is where it is, so
            // it's needed wherever the static is.
            Operand::Const(Const::Static(symbol)) => {
                let Const::Fn(symbol, _) = self.fn_const(symbol, Vec::new()) else {
                    unreachable!("a static is a function of no parameters to the checker")
                };
                Operand::Const(Const::Static(symbol))
            }
            Operand::Const(Const::Param(name)) => {
                match self.subst(&Type::Param(name.clone(), false)) {
                    Type::Nat(n) => Operand::Const(Const::Int(
                        i128::from(n),
                        Type::Int(crate::types::IntTy::Usize),
                    )),
                    t => unreachable!("const parameter `{name}` as `{t}`"),
                }
            }
            o => o.clone(),
        }
    }

    /// Function `symbol` at type arguments `args`, which have no type
    /// parameters left in them, as a value: its copy, or the impl's method,
    /// for a trait's (see `target`), or the glue a built-in or derived
    /// `eq` or `discard` is (see `glue.rs`).
    fn fn_const(&mut self, symbol: &str, args: Vec<Type>) -> crate::mir::Const {
        use crate::mir::Const;
        let method = self.m.fns.get(symbol).is_some_and(|d| d.self_ty.is_some());
        if args.is_empty() && !method {
            // A const whose value isn't known yet would run its initializer.
            if self.m.fns.get(symbol).is_some_and(|d| d.f.is_const())
                && !self.m.info.const_values.contains_key(symbol)
            {
                self.m.missing.borrow_mut().insert(symbol.to_string());
            }
            if self.m.roots.is_some() || self.m.info.library_symbols.contains(symbol) {
                self.m.named_copy(symbol, Vec::new(), symbol.to_string());
            }
            return Const::Fn(symbol.to_string(), Vec::new());
        }
        match self.target(symbol, args) {
            Target::Fn(of, args, copy) => Const::Fn(self.m.named_copy(&of, args, copy), Vec::new()),
            Target::Eq(t) => Const::Fn(self.eq_glue(&t), Vec::new()),
            Target::Discard(t) => Const::Fn(self.drop_glue(&t), Vec::new()),
            Target::Debug(t, w) => Const::Fn(self.debug_glue(&t, &w), Vec::new()),
            Target::Cmp(t) => Const::Fn(self.cmp_glue(&t), Vec::new()),
        }
    }
}

/// Leaves out of a copy what was there only for drops that do nothing at
/// its types, and which monomorphisation left out: a branch on a drop flag
/// to a block that does nothing, the blocks control no longer gets to, and
/// the flags nothing reads. None of that does anything: a branch's operand
/// is a place's value, and a flag is given a constant.
fn tidy(body: &mut crate::mir::Body) {
    use crate::mir::{Bb, Const, Operand, Rvalue, StmtKind, Term};
    // A branch to a block that does nothing but go where the other goes.
    for b in 0..body.blocks.len() {
        if let Some(Term::Branch(_, t, e)) = &body.blocks[b].term {
            let empty = |x: &Bb, y: &Bb| {
                let block = &body.blocks[x.0];
                block.stmts.is_empty() && matches!(block.term, Some(Term::Goto(g)) if g == *y)
            };
            if empty(t, e) || t == e {
                body.blocks[b].term = Some(Term::Goto(*e));
            }
        }
        // A `match` of an open drop each of whose arms does nothing.
        if let Some(Term::Match(_, _, ts)) = &body.blocks[b].term {
            let to = |t: &Bb| {
                let block = &body.blocks[t.0];
                match (&block.term, block.stmts.is_empty()) {
                    (Some(Term::Goto(g)), true) => Some(*g),
                    _ => None,
                }
            };
            let first = ts.first().and_then(to);
            if first.is_some() && ts.iter().all(|t| to(t) == first) {
                body.blocks[b].term = first.map(Term::Goto);
            }
        }
    }
    body.blank_unreached();
    // The locals read: by an operand, a borrow, a `match` or a branch.
    let mut read = vec![false; body.locals.len()];
    for block in &body.blocks {
        for s in &block.stmts {
            if let StmtKind::Assign { place, value, .. } = &s.kind {
                if !place.proj.is_empty() {
                    read[place.local.0] = true;
                }
                if let Rvalue::Ref(_, _, p) = value {
                    read[p.local.0] = true;
                }
                for p in value.operands().into_iter().filter_map(Operand::place) {
                    read[p.local.0] = true;
                }
            } else if let StmtKind::Inspect(p)
            | StmtKind::Consume(p, _)
            | StmtKind::Kept(p)
            | StmtKind::Drop(p, _)
            | StmtKind::Free(p) = &s.kind
            {
                read[p.local.0] = true;
            } else if let StmtKind::Refine(l, _) = &s.kind {
                read[l.0] = true;
            }
        }
        match &block.term {
            Some(Term::Branch(o, ..)) => {
                if let Some(p) = o.place() {
                    read[p.local.0] = true;
                }
            }
            Some(Term::Match(p, pats, _)) => {
                read[p.local.0] = true;
                for l in pats.iter().flat_map(crate::mir::Pat::locals) {
                    read[l.0] = true;
                }
            }
            _ => {}
        }
    }
    for block in &mut body.blocks {
        block.stmts.retain(|s| match &s.kind {
            StmtKind::Assign {
                place,
                value: Rvalue::Use(Operand::Const(Const::Bool(_))),
                ..
            } => !place.proj.is_empty() || read[place.local.0] || place.local.0 == 0,
            _ => true,
        });
    }
    let written = |l: usize, body: &crate::mir::Body| {
        body.blocks
            .iter()
            .flat_map(|b| &b.stmts)
            .any(|s| matches!(&s.kind, StmtKind::Assign { place, .. } if place.local.0 == l))
    };
    let gone: Vec<usize> = (1 + body.params..body.locals.len())
        .filter(|&l| !read[l] && !written(l, body))
        .collect();
    for block in &mut body.blocks {
        block
            .stmts
            .retain(|s| !matches!(&s.kind, StmtKind::Dead(l) if gone.contains(&l.0)));
    }
}

/// `t` without its refinement, if it has one: the type it refines.
pub(crate) fn unrefined(t: &TypeExpr) -> TypeExpr {
    t.stripped()
}

/// How region `r` is written: `'a`, or `'_` for one nobody named.
fn region_name(r: &Region) -> String {
    match r {
        Region::Named(n) if !r.is_elided() && !n.starts_with("'^") => n.clone(),
        Region::Static => "'static".into(),
        _ => "'_".into(),
    }
}

/// The names a monomorphised item uses: of functions, structs and enums.
mod used {
    use crate::ast::*;
    use std::collections::HashSet;

    pub(super) fn in_type_decl(d: &TypeDecl, out: &mut HashSet<String>) {
        match d {
            TypeDecl::Struct(s) => s.fields.iter().for_each(|f| in_type(&f.ty, out)),
            TypeDecl::Enum(e) => e
                .variants
                .iter()
                .flat_map(|v| &v.fields)
                .for_each(|t| in_type(t, out)),
            TypeDecl::Alias(a) => in_type(&a.ty, out),
        }
    }

    /// What MIR body `b` uses: the functions it names, and the structs
    /// and enums of its types.
    pub(super) fn in_body(b: &crate::mir::Body, out: &mut HashSet<String>) {
        use crate::mir::{Const, Operand, Rvalue, StmtKind};
        for l in &b.locals {
            in_ty(&l.ty, out);
        }
        for s in b.blocks.iter().flat_map(|b| &b.stmts) {
            let StmtKind::Assign { value, .. } = &s.kind else {
                continue;
            };
            if let Rvalue::Aggregate(_, t, _) | Rvalue::Cast(_, t, _) = value {
                in_ty(t, out);
            }
            for o in value.operands() {
                match o {
                    Operand::Const(Const::Fn(name, args)) => {
                        out.insert(name.clone());
                        args.iter().for_each(|t| in_ty(t, out));
                    }
                    Operand::Const(Const::Static(name)) => {
                        out.insert(name.clone());
                    }
                    _ => {}
                }
            }
        }
    }

    /// The structs and enums of `t`, by the names of their copies.
    fn in_ty(t: &crate::types::Type, out: &mut HashSet<String>) {
        if let crate::types::Type::Adt(name, _, args) = t {
            out.insert(super::mangle(name, args));
        }
        for p in t.parts() {
            in_ty(p, out);
        }
    }

    pub(super) fn in_fn(f: &FnDecl, out: &mut HashSet<String>) {
        f.params.iter().for_each(|p| in_type(&p.ty, out));
        in_type(&f.ret, out);
    }

    fn in_type(t: &TypeExpr, out: &mut HashSet<String>) {
        match &t.kind {
            TypeExprKind::Named(name, args) => {
                out.insert(name.clone());
                args.iter().for_each(|a| in_type(a, out));
            }
            TypeExprKind::Fn(params, ret, effects) => {
                params.iter().for_each(|p| in_type(p, out));
                in_type(ret, out);
                effects
                    .iter()
                    .flat_map(EffectSet::types)
                    .for_each(|t| in_type(t, out));
            }
            TypeExprKind::Ref(_, _, inner) | TypeExprKind::Slice(inner) => in_type(inner, out),
            TypeExprKind::Tuple(ts) => ts.iter().for_each(|t| in_type(t, out)),
            TypeExprKind::Proj(inner, ..) | TypeExprKind::Refined(_, inner, _) => {
                in_type(inner, out)
            }
            TypeExprKind::Array(inner, n) => {
                in_type(inner, out);
                in_type(n, out);
            }
            TypeExprKind::Impl(_)
            | TypeExprKind::Unit
            | TypeExprKind::Never
            | TypeExprKind::Lifetime(_)
            | TypeExprKind::Nat(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A copy of a trait's default body is checked against the laws its
    /// type keeps, as an impl's method is (lemma L6 of
    /// docs/88-iterator-laws.md): `Iterator::map`'s, at a slice's
    /// iterator, against `ExactSizeIterator`'s law of `map`.
    #[test]
    fn default_bodies_keep_laws() {
        let src = "fn main() {\n    let a = [1u8, 2];\n    let m = a.iter().map(|x: &u8| *x);\n    \
                   let _ = m;\n}\n";
        let checked = crate::check_source(src);
        let program = checked.result.expect("it checks");
        let exe = program.lower();
        let maps: Vec<&String> = (exe.laws.keys()).filter(|k| k.contains("map")).collect();
        assert!(
            maps.iter()
                .any(|k| exe.laws(k).iter().any(|l| l.name.name == "map")),
            "no copy of `map` with its law: {:?}",
            exe.laws.keys().collect::<Vec<_>>()
        );
    }

    /// A call made only for what it proves leaves nothing where it was
    /// (docs/139-by.md): not what it called, nor a variable of the types it
    /// was given, which would take their room on the stack.
    #[test]
    fn what_is_never_run_leaves_nothing() {
        let c = |by: &str| {
            let src = format!(
                "fn low(_a: [u64; 4321], _b: bool) with {{}} ends {{}}\nfn main() with {{}} {{\n    \
                 let n: u32 = 3;\n    {by}low([7; 4321], (n < 7 && n > 1) || n == 4);\n}}\n"
            );
            made(&crate::check_source(&src)).expect("it checks")[1].clone()
        };
        let (run, unrun) = (c(""), c("by "));
        assert!(run.contains("4321") && run.contains("f_low"), "{run}");
        assert!(
            !unrun.contains("4321") && !unrun.contains("f_low"),
            "{unrun}"
        );
    }

    /// Every program of the tests, and every example, lowered as it's
    /// checked (`crate::check_files`), with only the libraries' bodies it
    /// reaches checked in full, as lowering comes to them, and only the
    /// libraries' consts it needs worked out (`lowered`), makes what it
    /// makes lowered once it's checked with every library body checked in
    /// full and every const worked out: the same copies, and the same C, of
    /// a debug build and of a release build, which leaves out the checks
    /// that were proved, and of the GPU's kernels, which are lowered on
    /// their own (`crate::gpu::package_c`). And the same error, if it
    /// doesn't check. With a program whose kernels, a dependency's, reach a
    /// library function the rest of it doesn't: none of the tests' compiles
    /// its kernels.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "lowering is the same everywhere, and this takes a while"
    )]
    fn lowering_what_it_reaches_makes_what_lowering_it_all_makes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut paths: Vec<_> = (["tests/t", "examples"].iter())
            .flat_map(|d| std::fs::read_dir(root.join(d)).unwrap())
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "t"))
            .collect();
        paths.sort();
        let next = AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let failures: Vec<String> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    s.spawn(|| {
                        let mut failures = Vec::new();
                        while let Some(path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) {
                            let src = std::fs::read_to_string(path).unwrap();
                            failures.extend(lowered_both_ways(path, &src, &crate::load::read_file));
                        }
                        failures
                    })
                })
                .collect();
            (handles.into_iter())
                .flat_map(|h| h.join().unwrap())
                .collect()
        });
        // A dependency's functions are copied only as they're used, so its
        // kernels are reached only as they're lowered on their own.
        let dir = std::env::temp_dir().join(format!("t-lang-kernels-{}", std::process::id()));
        let files = [
            (
                "p/t.toml",
                "libraries = [\"std\"]\n\n[dependencies]\nk = { path = \"../k\" }\n",
            ),
            (
                "p/main.t",
                "fn main(os: std::Os) -> Result<(), std::io::Error> {\n    \
                 let mut out = os.stdout;\n    out.line(&k::ptx_len())\n}\n",
            ),
            (
                "k/lib.t",
                "#[kernel]\nexport fn grow(_: usize, o: &mut f32, x: &f32) with {} {\n    \
                 *o = x.exp();\n}\n\nexport fn ptx_len() -> usize {\n    \
                 core::gpu::ptx().text().to_bytes().len()\n}\n",
            ),
        ];
        for (f, text) in files {
            let path = dir.join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let (main, src) = (dir.join("p/main.t"), files[1].1);
        let checked = crate::check_only_files(&main, src, &crate::load::read_file);
        assert!(checked.result.is_ok(), "{:?}", checked.result.err());
        let mut failures = failures;
        failures.extend(lowered_both_ways(&main, src, &crate::load::read_file));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    }

    /// How the program at `path`, whose text is `src`, whose files `read`
    /// reads, lowered as it's checked, differs from it lowered once it's
    /// checked with the libraries in full, each way.
    fn lowered_both_ways(path: &Path, src: &str, read: crate::load::Read) -> Vec<String> {
        let reached = made(&crate::check_files(path, src, read));
        let all = crate::check::LibraryBodies::All;
        let all = made(&crate::check_files_with(
            path,
            src,
            read,
            crate::Target::Hosted,
            all,
        ));
        let name = path.file_name().unwrap().to_string_lossy();
        let (reached, all) = match (reached, all) {
            (Ok(reached), Ok(all)) => (reached, all),
            (reached, all) if reached == all => return Vec::new(),
            (reached, all) => return vec![format!("{name}: {reached:?}\nbut {all:?}")],
        };
        let ways = [
            "the copies",
            "a debug build's C",
            "a release build's C",
            "the kernels' C",
        ];
        let differ = (reached.iter().zip(&all).zip(ways)).filter(|((a, b), _)| a != b);
        differ
            .map(|((a, b), way)| {
                let (line, (a, b)) = (a.lines().zip(b.lines()).enumerate())
                    .find(|(_, (a, b))| a != b)
                    .unwrap_or((0, ("(longer)", "(longer)")));
                format!(
                    "{name}, {way}, line {}:\n  reached: {a}\n  all:     {b}",
                    line + 1
                )
            })
            .collect()
    }

    /// What `checked` makes: its copies, and its C, of a debug build and
    /// of a release build, which leaves out the checks that were proved.
    fn made(checked: &crate::Checked) -> Result<Vec<String>, String> {
        let program = match &checked.result {
            Ok(program) => program,
            Err(e) => return Err(e.render_in(&checked.sources)),
        };
        // What `check_lowered` refuses as it lowers, a type of a copy too
        // big for memory, of the program checked in full too: with what's
        // made only for what it proves.
        if !program.reached {
            let lifted = crate::lift::lift(program);
            let mut mono = super::Mono::new(&lifted.program, lifted.info);
            mono.unrun = super::Unrun::Kept;
            let kept = mono.run();
            if let Err(e) = crate::size::too_big(&super::executable(mono, kept)) {
                return Err(e.render_in(&checked.sources));
            }
        }
        let exe = program.lower();
        // What the kernels are compiled to is another check's.
        let ptx = (crate::gpu::wanted(&exe).into_keys())
            .map(|p| (p, b"kernels\0".to_vec()))
            .collect();
        let options = |release| crate::cgen::Options {
            lines: true,
            target: crate::Target::Hosted,
            release,
        };
        let c = |release| crate::cgen::emit(&exe, &checked.sources, options(release), &ptx);
        let kernels: String = (crate::gpu::wanted(&exe).into_keys())
            .flat_map(|p| [false, true].map(|r| (p, r)))
            .map(|(p, release)| {
                match crate::gpu::package_c(program, p, &checked.sources, options(release)) {
                    Ok((c, params)) => format!("{c}\n{params}\n"),
                    Err(at) => format!("calls `core::gpu::ptx` at {at:?}\n"),
                }
            })
            .collect();
        Ok(vec![exe.to_string(), c(false), c(true), kernels])
    }
}
