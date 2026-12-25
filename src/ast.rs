//! The abstract syntax tree: what the parser produces and the checker reads.
//!
//! Note that `TypeExpr` (a type as *written* in the source) is separate from
//! `types::Type` (a type as the checker *understands* it). The checker turns
//! one into the other and rejects names that don't mean anything.

use crate::error::Span;
use crate::types::comma_list;
use std::fmt;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Program {
    /// Every module: the crate root first, which is the whole file, then
    /// each `mod` in the order its name is written. Every item says which
    /// one it's in by its index here (see docs/06d-modules.md).
    pub mods: Vec<ModDecl>,
    /// The root module of the core library, by its index in `mods`, once
    /// it's loaded (see `load.rs`). It's a package of its own: a module
    /// tree beside the crate root's, whose items' symbols start `core::`.
    pub core: Option<usize>,
    /// The root modules of the libraries built into the compiler, the
    /// core library's first, in the order they're loaded: each a package
    /// the same way, whose items' symbols start with its name, `alloc::`.
    pub libraries: Vec<usize>,
    /// The packages of the program's own, from the `t.toml`s (see
    /// docs/26-packages.md): those it depends on, in the order they're
    /// checked, each after those it depends on, and then the crate root's
    /// last. Each is a package the same way as a library, whose items'
    /// symbols start with the name its dependents give it.
    pub packages: Vec<Package>,
    /// The `use`s of every module, in order.
    pub uses: Vec<UseDecl>,
    pub types: Vec<TypeDecl>,
    pub traits: Vec<TraitDecl>,
    pub impls: Vec<ImplDecl>,
    pub fns: Vec<FnDecl>,
    /// Doc comments that aren't before anything they can document, in
    /// order. The checker warns about each.
    pub stray_docs: Vec<DocComment>,
    /// What it's built for: it can use only the libraries that provides
    /// (see docs/39-freestanding.md).
    pub target: crate::Target,
    /// The id the next node made gets (see `NodeId`).
    pub next_id: u32,
    /// The operators the checker proved can't panic, by node (see
    /// `check/refine.rs`): empty until it has, and kept by `lift` and
    /// `mono` for the interpreter, which checks it.
    pub proved: std::collections::HashSet<NodeId>,
    /// The measures, kept the same way, for the interpreter to check
    /// refinements that use them.
    pub measures: Measures,
    /// The functions of the libraries that declare no function or type in
    /// their bodies, by their names' and bodies' nodes: `all_fns` and
    /// `all_types` needn't look in those for any, which most of the time
    /// they'd spend on a small program goes to. Each library's are added
    /// once it's read, before it's checked (`check::check_libraries`), and
    /// a program starts from the libraries' `Program`, so it has them, by
    /// the same nodes. Only the parser declares anything in a body, so each
    /// stays as it was read. Asked only of the libraries' functions, so a
    /// program read without them, whose nodes start where theirs do, never
    /// has one of its own taken for one of theirs.
    pub(crate) flat: Arc<Flat>,
}

/// What the checker found of measures (see docs/21-measures.md), for the
/// interpreter: what each use of one in a predicate, or in a measure's
/// body, calls, and what each is.
#[derive(Debug, Clone, Default)]
pub struct Measures {
    /// By the node of the call: the measure's symbol, how many `*`s its
    /// receiver goes through, and then the `&` or `&mut`, if there's one.
    pub calls: std::collections::HashMap<NodeId, (String, usize, Option<bool>), crate::fx::FxBuild>,
    /// By symbol: its body, or `None` for an intrinsic.
    pub bodies: std::collections::HashMap<String, Option<Expr>, crate::fx::FxBuild>,
    /// By the node of a refinement's predicate that's of a type argument
    /// of an enum: the ways to each part of the value it's of, as the
    /// variant and field of each enum on the way (see
    /// docs/53-refined-type-arguments.md). One of the whole value isn't
    /// in it.
    pub ways: std::collections::HashMap<NodeId, Vec<Vec<(String, usize)>>, crate::fx::FxBuild>,
    /// By the node of a refinement's predicate that's *carried*, of every
    /// value at a position no way through enums gets to: how to get from a
    /// value of the type it's in to each of those values (see `Reach` and
    /// docs/60-refined-type-arguments.md).
    pub reach: std::collections::HashMap<NodeId, Vec<Reach>, crate::fx::FxBuild>,
    /// By the node of a function's name: its free type parameters, of
    /// which what it gives is what it was given (see `Free` and
    /// docs/55-free-theorems.md), for the interpreter to check.
    pub free: std::collections::HashMap<NodeId, Vec<Free>, crate::fx::FxBuild>,
    /// The nodes of the fields and measure calls in predicates that are of
    /// what's behind a `&mut`, which may change: in a postcondition, only
    /// those are found at return; the rest are what they were at the call.
    pub behind_mut: std::collections::HashSet<NodeId, crate::fx::FxBuild>,
    /// The nodes of the `==`s and `!=`s in predicates of whole values that
    /// aren't integers or `bool`s, which are equal if they're the same
    /// value, as the logic sees values (see docs/85-values-in-predicates.md).
    pub values: std::collections::HashSet<NodeId, crate::fx::FxBuild>,
    /// By the node of a measure's call, in a predicate or a measure's
    /// body: the type of what it's a measure of, its `Self`, as it's
    /// written there, in terms of that signature's or impl's type
    /// parameters. A trait's measure is the impl's for that type, which
    /// monomorphisation finds (see docs/86-trait-contracts.md).
    pub recv: std::collections::HashMap<NodeId, crate::types::Type, crate::fx::FxBuild>,
    /// The measures that are traits' methods, by symbol: the trait, and
    /// the method's name.
    pub of_trait: std::collections::HashMap<String, (String, String), crate::fx::FxBuild>,
    /// The measures what each is depends on the type it's of: traits',
    /// and those whose bodies call one, maybe of a value of one of their
    /// type parameters' types (`Checker::depends_on_type`).
    pub typed: std::collections::HashSet<String, crate::fx::FxBuild>,
}

/// One node of the way to the values at a position of a value (see
/// `Measures::reach`): whether a value got to here is one, and the steps
/// from here, each to another node. A recursive type's is a cycle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reach {
    pub here: bool,
    pub steps: Vec<(ReachStep, usize)>,
}

/// A step from a value to values in it (see `Reach`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReachStep {
    /// A struct's or a tuple's field, by name.
    Field(String),
    /// A variant's field, if it's that variant.
    Variant(String, usize),
    /// What a reference or a box points to; of a slice's or a string's,
    /// its values.
    Deref,
    /// Each of an array's or a slice's values.
    Elems,
    /// Each value a `RawBuf`'s slots hold.
    Slots,
    /// Each value an arena holds.
    Arena,
}

/// A *free* type parameter of a function: one that only marker traits
/// bound, and that its parameters and result have only whole or as a
/// variant's field of an enum, so the function can't make a value of it,
/// only move, copy and drop those it's given (docs/55-free-theorems.md).
/// Each way to a value of it is the variant and field of each enum on the
/// way, as `Measures::ways` are; none for the whole value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Free {
    pub name: String,
    /// The ways to its values in the parameters, each with its parameter's
    /// index (the receiver's is 0).
    pub params: Vec<(usize, Vec<(String, usize)>)>,
    /// The ways to its values in the result: each is one of the values
    /// the parameters' ways get to, of the variants they're of.
    pub result: Vec<Vec<(String, usize)>>,
}

impl Program {
    /// An id no node of the program has yet, for a node made after parsing.
    pub fn fresh_id(&mut self) -> NodeId {
        self.next_id += 1;
        NodeId(self.next_id - 1)
    }

    /// Is module `m` the root of a package of its own, a library built
    /// into the compiler or one the program depends on, rather than a
    /// module of the crate root's?
    pub fn is_package_root(&self, m: usize) -> bool {
        m != ROOT && (self.libraries.contains(&m) || self.packages.iter().any(|p| p.root == m))
    }

    /// Takes out the items after `at`, those of the packages after one,
    /// so it can be checked as if they weren't read yet, as each package's
    /// are after those before it in every list (see `Counts`); `append`
    /// puts them back.
    pub fn split_off(&mut self, at: Counts) -> Rest {
        Rest {
            mods: self.mods.split_off(at.mods),
            uses: self.uses.split_off(at.uses),
            types: self.types.split_off(at.types),
            traits: self.traits.split_off(at.traits),
            impls: self.impls.split_off(at.impls),
            fns: self.fns.split_off(at.fns),
            stray_docs: self.stray_docs.split_off(at.stray_docs),
        }
    }

    /// Puts back what `split_off` took out.
    pub fn append(&mut self, mut rest: Rest) {
        self.mods.append(&mut rest.mods);
        self.uses.append(&mut rest.uses);
        self.types.append(&mut rest.types);
        self.traits.append(&mut rest.traits);
        self.impls.append(&mut rest.impls);
        self.fns.append(&mut rest.fns);
        self.stray_docs.append(&mut rest.stray_docs);
    }

    /// Is the program a library, which starts in `lib.t` and has no
    /// `main`?
    pub fn is_library(&self) -> bool {
        self.packages.last().is_some_and(|p| p.library)
    }
}

/// The items of the packages after one, taken out of a program while it's
/// checked (see `Program::split_off`).
#[derive(Debug)]
pub struct Rest {
    mods: Vec<ModDecl>,
    uses: Vec<UseDecl>,
    types: Vec<TypeDecl>,
    traits: Vec<TraitDecl>,
    impls: Vec<ImplDecl>,
    fns: Vec<FnDecl>,
    stray_docs: Vec<DocComment>,
}

/// A package of the program's own: its first file's module, and what it
/// depends on.
#[derive(Debug, Clone)]
pub struct Package {
    /// Its root module: the crate root, for the one the program starts in.
    pub root: usize,
    /// How many items there were before its own (see `Counts`).
    pub from: Counts,
    /// The packages it depends on, each by the name its `t.toml` gives it,
    /// and their root modules: what a path in it can start with, beside
    /// the built-in libraries' names.
    pub deps: Vec<(String, usize)>,
    /// Does it start in `lib.t`, as a library, rather than in `main.t`?
    pub library: bool,
    /// The libraries built in that a path in it can start with, beside
    /// core, which every package has: those its `t.toml` lists in
    /// `libraries`, or, with no `t.toml`, all of them (see
    /// docs/35-libraries.md).
    pub libraries: Vec<String>,
    /// The C libraries its `t.toml` says a program built with it links, by
    /// name: `cuda` for `-lcuda` (docs/112-ffi.md).
    pub links: Vec<String>,
    /// Its `t.toml`, if it has one.
    pub manifest: Option<Manifest>,
}

/// What a package's `t.toml` lists, and where, for what's said about it.
#[derive(Debug, Clone)]
pub struct Manifest {
    /// Where its text starts.
    pub start: usize,
    /// Each library and package it lists, by name, and where the name is:
    /// libraries first.
    pub names: Vec<(String, Span)>,
    /// How many of `names` are libraries'.
    pub libraries: usize,
    /// Its `libraries` list, if it has one.
    pub list: Option<Span>,
    /// Does it list programs, which the package's dependencies and
    /// libraries are for together, so one program alone needn't use each?
    pub shared: bool,
}

/// How many of each kind of item a program has, in its lists and in
/// `Program::all_fns` and `all_types`: as a package's checking starts, those
/// of the packages before it, so its own are the ones after (see
/// `Program::counts`). The crate root, module 0, is the exception: it's
/// there before any package is read, and it's the program's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub mods: usize,
    pub uses: usize,
    pub types: usize,
    pub traits: usize,
    pub impls: usize,
    pub fns: usize,
    pub stray_docs: usize,
    pub all_fns: usize,
    pub all_types: usize,
}

/// Which node of the AST an `Expr`, `Pattern`, `Ident`, `TypeExpr` or
/// `Lambda` is, unique in the program: the parser numbers each as it makes
/// it, and whatever makes one later takes a fresh one
/// (`Program::fresh_id`). What the checker learns about a node is by its
/// id, not its span, which a node made up by desugaring may share with
/// others, nor its address, which only lasts as long as the AST it's in.
/// `lift` and monomorphisation copy ids: an id names a node as written, so
/// each copy of a generic function's body for a type has the facts of the
/// one checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

/// A `///` doc comment, of one or more lines in a row, before the `fn`,
/// `struct`, `enum`, field or variant it documents. Or a `//!` one, at the
/// start of the module it documents, before anything else in it.
#[derive(Debug, Clone)]
pub struct DocComment {
    pub lines: Vec<DocLine>,
    /// Is it `//!`?
    pub inner: bool,
}

#[derive(Debug, Clone)]
pub struct DocLine {
    /// What's after the `///` or `//!`, as written: `/// Adds one.` is
    /// `" Adds one."`.
    pub text: String,
    /// The whole line, `///` and all.
    pub span: Span,
}

impl DocComment {
    /// From the start of its first line to the end of its last.
    pub fn span(&self) -> Span {
        let (first, last) = (&self.lines[0], &self.lines[self.lines.len() - 1]);
        first.span.to(last.span)
    }

    /// The text as Markdown: the lines, without the indentation they all
    /// share, as rustdoc does.
    pub fn markdown(&self) -> String {
        let indent = self
            .lines
            .iter()
            .map(|l| &l.text)
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.len() - l.trim_start().len())
            .min()
            .unwrap_or(0);
        let lines: Vec<&str> = self
            .lines
            .iter()
            .map(|l| l.text.get(indent..).unwrap_or(""))
            .collect();
        lines.join("\n")
    }
}

/// `#[allow(dead_code, unused_variables)]` before a `fn`, `struct`, `enum`,
/// field, variant or `mod`: no warnings of those lints in it; or
/// `#[warn(..)]`: warnings of those, even those off unless asked for. As
/// `#![allow(..)]` or `#![warn(..)]` at the top of a module, in all of it
/// (see `allow.rs`). Which names are lints isn't checked until
/// `allow::apply`.
#[derive(Debug, Clone)]
pub struct Allow {
    /// From the `#` to the `]`.
    pub span: Span,
    pub lints: Vec<Ident>,
    /// `warn`, not `allow`?
    pub warn: bool,
}

/// The crate root's index in `Program::mods`.
pub const ROOT: usize = 0;

/// How far an item can be seen (see docs/24-visibility.md): with no
/// keyword, in its module and the modules in it; `pub`, in its package;
/// `export`, in every package that uses its package too, as part of the
/// package's interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Vis {
    #[default]
    Private,
    /// `pub`, written there.
    Pub(Span),
    /// `export`, written there.
    Export(Span),
}

/// How far a `Vis` reaches, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Module,
    Package,
    Export,
}

impl Vis {
    pub fn level(self) -> Level {
        match self {
            Vis::Private => Level::Module,
            Vis::Pub(_) => Level::Package,
            Vis::Export(_) => Level::Export,
        }
    }

    /// Where its keyword is, if it has one.
    pub fn span(self) -> Option<Span> {
        match self {
            Vis::Private => None,
            Vis::Pub(at) | Vis::Export(at) => Some(at),
        }
    }

    /// Is it seen outside its module: `pub` or `export`?
    pub fn is_public(self) -> bool {
        self != Vis::Private
    }

    pub fn is_export(self) -> bool {
        matches!(self, Vis::Export(_))
    }

    /// Its keyword, with a space after it, or nothing.
    pub fn keyword(self) -> &'static str {
        match self {
            Vis::Private => "",
            Vis::Pub(_) => "pub ",
            Vis::Export(_) => "export ",
        }
    }
}

/// `mod geometry { .. }`: a module, a namespace of its own for the items in
/// it. Those items are in the flat lists of `Program`, each saying which
/// module it's in, as is each `mod` in it.
#[derive(Debug, Clone)]
pub struct ModDecl {
    pub doc: Option<DocComment>,
    /// The `#[allow(..)]`s and `#[warn(..)]`s before `mod`.
    pub allows: Vec<Allow>,
    /// The `#![allow(..)]`s and `#![warn(..)]`s at the top of it, after its
    /// `//!` doc comment: in its file, for one in a file of its own.
    pub inner_allows: Vec<Allow>,
    /// From the `pub` or `mod` to the `}` or `;`; for the crate root, the
    /// whole file.
    pub span: Span,
    /// `crate` for the crate root.
    pub name: Ident,
    /// The module it's in: `None` only for the crate root.
    pub parent: Option<usize>,
    pub vis: Vis,
    /// Is it `mod name;`, in a file of its own? Its items are in that file
    /// (see `load.rs`).
    pub in_file: bool,
}

/// `use a::b;`, `pub use a::{b, c as d};`: names from other modules,
/// usable in this one as if declared in it.
#[derive(Debug, Clone)]
pub struct UseDecl {
    /// From the `pub` or `use` to the `;`.
    pub span: Span,
    /// The module it's in.
    pub module: usize,
    pub vis: Vis,
    pub tree: UseTree,
}

/// What a `use` names: `a::b`, `a::b as c`, or `a::{b, c::d}`, a path
/// before a group of more.
#[derive(Debug, Clone)]
pub struct UseTree {
    /// The segments as written: `crate`, `super` and `self` among them.
    pub path: Vec<Ident>,
    pub kind: UseKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum UseKind {
    /// The path names one item, the last segment, maybe with `as` and
    /// another name for it here.
    Name(Option<Ident>),
    /// `{b, c as d}` after the path and its `::`.
    Group(Vec<UseTree>),
}

impl UseTree {
    /// Each name it brings in: the path to it, and the name it's given.
    /// Each name it brings in: the path to it as written, and the name.
    /// `self` in a group, `a::{self}`, is a leaf of its own, the `bool`
    /// set: its path is the group's, `a`, and its name is `self`, or the
    /// one after its `as`.
    pub fn leaves(&self) -> Vec<(Vec<&Ident>, &Ident, bool)> {
        let mut out = Vec::new();
        self.collect(&mut Vec::new(), &mut out);
        out
    }

    fn collect<'a>(
        &'a self,
        prefix: &mut Vec<&'a Ident>,
        out: &mut Vec<(Vec<&'a Ident>, &'a Ident, bool)>,
    ) {
        let len = prefix.len();
        if let (UseKind::Name(alias), [me]) = (&self.kind, &self.path[..])
            && me.name == "self"
            && len > 0
        {
            out.push((prefix.clone(), alias.as_ref().unwrap_or(me), true));
            return;
        }
        prefix.extend(&self.path);
        match &self.kind {
            UseKind::Name(alias) => {
                if let Some(last) = prefix.last().copied() {
                    out.push((prefix.clone(), alias.as_ref().unwrap_or(last), false));
                }
            }
            UseKind::Group(trees) => trees.iter().for_each(|t| t.collect(prefix, out)),
        }
        prefix.truncate(len);
    }
}

/// `struct Point { x: i64, y: i64 }` or `enum Shape { Circle(i64), Empty }`,
/// or `type Meters = i64;`, a type alias.
#[derive(Debug, Clone)]
pub enum TypeDecl {
    Struct(StructDecl),
    Enum(EnumDecl),
    Alias(AliasDecl),
}

impl TypeDecl {
    pub fn name(&self) -> &Ident {
        match self {
            TypeDecl::Struct(s) => &s.name,
            TypeDecl::Enum(e) => &e.name,
            TypeDecl::Alias(a) => &a.name,
        }
    }

    pub fn doc(&self) -> Option<&DocComment> {
        match self {
            TypeDecl::Struct(s) => s.doc.as_ref(),
            TypeDecl::Enum(e) => e.doc.as_ref(),
            TypeDecl::Alias(a) => a.doc.as_ref(),
        }
    }

    pub fn allows(&self) -> &[Allow] {
        match self {
            TypeDecl::Struct(s) => &s.allows,
            TypeDecl::Enum(e) => &e.allows,
            TypeDecl::Alias(a) => &a.allows,
        }
    }

    /// The module it's in.
    pub fn module(&self) -> usize {
        match self {
            TypeDecl::Struct(s) => s.module,
            TypeDecl::Enum(e) => e.module,
            TypeDecl::Alias(a) => a.module,
        }
    }

    /// It, moved to the crate root.
    pub fn at_root(self) -> TypeDecl {
        match self {
            TypeDecl::Struct(s) => TypeDecl::Struct(StructDecl { module: ROOT, ..s }),
            TypeDecl::Enum(e) => TypeDecl::Enum(EnumDecl { module: ROOT, ..e }),
            TypeDecl::Alias(a) => TypeDecl::Alias(AliasDecl { module: ROOT, ..a }),
        }
    }

    pub fn vis(&self) -> Vis {
        match self {
            TypeDecl::Struct(s) => s.vis,
            TypeDecl::Enum(e) => e.vis,
            TypeDecl::Alias(a) => a.vis,
        }
    }

    /// From the `struct` or `enum` to the `}`, or from the `type` to the
    /// `;`.
    pub fn span(&self) -> Span {
        match self {
            TypeDecl::Struct(s) => s.span,
            TypeDecl::Enum(e) => e.span,
            TypeDecl::Alias(a) => a.span,
        }
    }

    pub fn generics(&self) -> &Generics {
        match self {
            TypeDecl::Struct(s) => &s.generics,
            TypeDecl::Enum(e) => &e.generics,
            TypeDecl::Alias(a) => &a.generics,
        }
    }

    pub fn type_params(&self) -> &[Ident] {
        &self.generics().types
    }

    pub fn derives(&self) -> &[Derive] {
        match self {
            TypeDecl::Struct(s) => &s.derives,
            TypeDecl::Enum(e) => &e.derives,
            TypeDecl::Alias(_) => &[],
        }
    }

    /// The `#[derive(..)]` of trait `name` on it, if it has one.
    pub fn derive_of(&self, name: &str) -> Option<&Ident> {
        self.derives()
            .iter()
            .flat_map(|d| &d.names)
            .find(|n| n.name == name)
    }

    /// What the `#[derive(..)]` of trait `name` says it needs, if it says:
    /// `where T: Discard` after it.
    pub fn derive_where(&self, name: &str) -> Option<&Where> {
        self.derives().iter().find_map(|d| {
            let i = d.names.iter().position(|n| n.name == name)?;
            d.wheres[i].as_ref()
        })
    }
}

/// `<'a, 'b: 'a, T: Show + 'a>` after the name of a function, struct or
/// enum, or after `impl`: lifetime parameters first, then type parameters,
/// each maybe with lifetimes it must outlive and, for a type parameter,
/// traits it must implement.
#[derive(Debug, Clone, Default)]
pub struct Generics {
    /// With their `'`: `'a`.
    pub lifetimes: Vec<Ident>,
    /// Type parameters, and effect parameters among them: the `e` of `fn
    /// apply<effect e, F: Fn() with e>(f: F) with e`. An effect parameter
    /// is a type parameter of a kind of its own, standing for a set of
    /// effects (`Type::Effects`), so it's instantiated, substituted and
    /// monomorphised as one is.
    pub types: Vec<Ident>,
    /// Which of `types` are effect parameters, by id: those declared with
    /// `effect`. The keyword says the kind, never the case of the name.
    pub effects: Vec<NodeId>,
    /// Which of `types` are `unsized`, by id: those declared `unsized D`,
    /// which may stand for a type with no size known when compiled, `str`
    /// or a slice, as well as any other. Such a parameter is only ever
    /// behind a reference (see docs/57-unsized-parameters.md).
    pub unsized_: Vec<NodeId>,
    /// Which of `types` are const parameters, by id, each with the type
    /// written after its `:`: those declared `const N: usize`, which stand
    /// for a length, a `Type::Nat`.
    pub consts: Vec<(NodeId, TypeExpr)>,
    /// `'b: 'a` and `T: Show + 'a`, in the order written, each with what's
    /// before its `:` and the lifetimes and traits after it. Lifetimes start
    /// with a `'`, and traits don't.
    pub bounds: Vec<(Ident, Vec<BoundItem>)>,
    /// From the `<` to the `>`, if they're there.
    pub span: Option<Span>,
    /// A function's or impl's `where` clause: `where Self: Discard, I::Item: Eq`,
    /// each bound with the type before its `:`, which can be more than a
    /// type parameter's name.
    pub wheres: Vec<(TypeExpr, Vec<BoundItem>)>,
    /// From the `where` to the end of its last bound, if it's there.
    pub where_span: Option<Span>,
}

/// What a type argument for a parameter is, by the parameter's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgKind {
    /// A type with a size: what a plain type parameter stands for.
    Sized,
    /// Any type, `str` and slices too: for an `unsized` parameter.
    Unsized,
    /// A length, for a const parameter.
    Length,
}

impl Generics {
    pub fn is_empty(&self) -> bool {
        self.lifetimes.is_empty() && self.types.is_empty()
    }

    /// Is `p`, one of `types`, an effect parameter?
    pub fn is_effect(&self, p: &Ident) -> bool {
        self.effects.contains(&p.id)
    }

    /// Is `p`, one of `types`, an `unsized` type parameter?
    pub fn is_unsized(&self, p: &Ident) -> bool {
        self.unsized_.contains(&p.id)
    }

    /// The names of the `unsized` type parameters.
    pub fn unsized_names(&self) -> Vec<String> {
        self.types
            .iter()
            .filter(|p| self.is_unsized(p))
            .map(|p| p.name.clone())
            .collect()
    }

    /// Is `p`, one of `types`, a const parameter?
    pub fn is_const(&self, p: &Ident) -> bool {
        self.consts.iter().any(|(id, _)| *id == p.id)
    }

    /// For each of `types`, what a type argument for it is: a type with a
    /// size, any type (for an `unsized` one), or a length.
    pub fn arg_kinds(&self) -> Vec<ArgKind> {
        (self.types.iter())
            .map(|p| match (self.is_const(p), self.is_unsized(p)) {
                (true, _) => ArgKind::Length,
                (_, true) => ArgKind::Unsized,
                _ => ArgKind::Sized,
            })
            .collect()
    }

    /// The names of the const parameters.
    pub fn const_names(&self) -> Vec<String> {
        self.types
            .iter()
            .filter(|p| self.is_const(p))
            .map(|p| p.name.clone())
            .collect()
    }

    /// The names of the effect parameters.
    pub fn effect_names(&self) -> Vec<String> {
        self.types
            .iter()
            .filter(|p| self.is_effect(p))
            .map(|p| p.name.clone())
            .collect()
    }

    /// The bounds on `name`, a lifetime or type parameter: lifetimes and
    /// traits.
    pub fn bounds_of(&self, name: &str) -> Vec<&BoundItem> {
        self.bounds
            .iter()
            .filter(|(p, _)| p.name == name)
            .flat_map(|(_, b)| b)
            .collect()
    }
}

/// What's after a `:` in a bound: a lifetime, or a trait, maybe saying
/// something of its associated types, as in `Iter<Item = i64>` or
/// `Iter<Item: Discard>`.
#[derive(Debug, Clone)]
pub struct BoundItem {
    pub name: Ident,
    pub assoc: Vec<AssocBound>,
    /// `(i64, bool) -> i64` after `Fn`, `FnMut` or `FnOnce`: the
    /// parameters and result of a call, as in a function type.
    pub sig: Option<(Vec<TypeExpr>, Option<Box<TypeExpr>>)>,
    /// `with e` after an `Fn` bound's signature: what its calls may do, at
    /// most. With `sig` but without this, they can do nothing.
    pub effects: Option<EffectSet>,
    /// From the name to the `>`, or just the name.
    pub span: Span,
}

impl BoundItem {
    /// The types written in it: what its equality bounds say, what an
    /// `Fn` bound's calls take and give, and the types whose associated
    /// effects its effects are.
    pub fn types(&self) -> Vec<&TypeExpr> {
        let eqs = self.assoc.iter().flat_map(|a| match &a.kind {
            AssocBoundKind::Eq(t) => vec![t],
            AssocBoundKind::Bounds(_) => Vec::new(),
            AssocBoundKind::Effects(e) => e.types().collect(),
        });
        let sig = self
            .sig
            .iter()
            .flat_map(|(ps, ret)| ps.iter().chain(ret.as_deref()));
        let effects = self.effects.iter().flat_map(EffectSet::types);
        eqs.chain(sig).chain(effects).collect()
    }

    /// `types`, to change.
    pub fn types_mut(&mut self) -> Vec<&mut TypeExpr> {
        let eqs = self.assoc.iter_mut().flat_map(|a| match &mut a.kind {
            AssocBoundKind::Eq(t) => vec![t],
            AssocBoundKind::Bounds(_) => Vec::new(),
            AssocBoundKind::Effects(e) => e.types_mut().collect(),
        });
        let sig = self
            .sig
            .iter_mut()
            .flat_map(|(ps, ret)| ps.iter_mut().chain(ret.as_deref_mut()));
        let effects = self.effects.iter_mut().flat_map(EffectSet::types_mut);
        eqs.chain(sig).chain(effects).collect()
    }

    /// A lifetime, or a trait with nothing said of its associated types.
    pub fn plain(name: Ident) -> BoundItem {
        BoundItem {
            span: name.span,
            name,
            assoc: Vec::new(),
            sig: None,
            effects: None,
        }
    }
}

/// As written: `Show`, `Iter<Item = i64>`, `Fn(i64) -> i64`.
impl fmt::Display for BoundItem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.name.name)?;
        if let Some((params, ret)) = &self.sig {
            write!(f, "({})", comma_list(params))?;
            if let Some(ret) = ret {
                write!(f, " -> {ret}")?;
            }
        }
        if let Some(e) = &self.effects {
            write!(f, " {e}")?;
        }
        if !self.assoc.is_empty() {
            let assoc: Vec<String> = self
                .assoc
                .iter()
                .map(|a| match &a.kind {
                    AssocBoundKind::Eq(t) => format!("{} = {t}", a.name.name),
                    AssocBoundKind::Effects(e) => format!("{} = {}", a.name.name, e.braced()),
                    AssocBoundKind::Bounds(ts) => {
                        let ts: Vec<&str> = ts.iter().map(|t| t.name.as_str()).collect();
                        format!("{}: {}", a.name.name, ts.join(" + "))
                    }
                })
                .collect();
            write!(f, "<{}>", assoc.join(", "))?;
        }
        Ok(())
    }
}

/// `Item = i64` or `Item: Discard + Show` in a trait bound.
#[derive(Debug, Clone)]
pub struct AssocBound {
    pub name: Ident,
    pub kind: AssocBoundKind,
}

#[derive(Debug, Clone)]
pub enum AssocBoundKind {
    /// `Item = i64`: an *equality bound*. Of an associated effect, `e =
    /// panic`, what's written is a type until the checker sees `e` is an
    /// effect.
    Eq(TypeExpr),
    /// `Item: Discard + Show`: the traits it implements.
    Bounds(Vec<Ident>),
    /// `e = {alloc}`: what an associated effect may be at most (see
    /// docs/68.1-effect-bindings.md).
    Effects(EffectSet),
}

/// `#[derive(Discard, Copy, Eq)]` before a struct or enum: implementations
/// of those traits, worked out from its fields. They're the only traits
/// that can be derived.
#[derive(Debug, Clone)]
pub struct Derive {
    /// From the `#` to the `]`.
    pub span: Span,
    pub names: Vec<Ident>,
    /// For each name, the `where` after it, if there is one.
    pub wheres: Vec<Option<Where>>,
}

/// `where T: Discard, U: Eq` after a derived trait: what its impl needs,
/// written down rather than worked out from the fields.
#[derive(Debug, Clone)]
pub struct Where {
    /// From the `where` to the end of the last bound.
    pub span: Span,
    /// As in `Generics::bounds`, but only of type parameters.
    pub bounds: Vec<(Ident, Vec<BoundItem>)>,
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub doc: Option<DocComment>,
    pub allows: Vec<Allow>,
    /// From the `struct` to the `}`, without the doc comment or attributes.
    pub span: Span,
    /// The module it's in.
    pub module: usize,
    pub vis: Vis,
    pub name: Ident,
    /// Its lifetime parameters, type parameters and bounds.
    pub generics: Generics,
    /// `#[derive(Copy)]`, say: its values are copied rather than moved.
    pub derives: Vec<Derive>,
    pub fields: Vec<Param>,
    /// Where its `#[intrinsic]` is, if it's one: a type a built-in library
    /// declares with no fields, whose values only the compiler makes and
    /// looks inside, by the intrinsic methods of its impl (see
    /// `intrinsic::IntrinsicType`).
    pub intrinsic: Option<Span>,
}

/// `type Nodes<'a> = Arena<Expr<'a>>;`: another name for a type. Wherever
/// it's written, it means what it stands for, with its parameters replaced
/// by the arguments written there (see docs/25-type-aliases.md).
#[derive(Debug, Clone)]
pub struct AliasDecl {
    pub doc: Option<DocComment>,
    pub allows: Vec<Allow>,
    /// From the `type` to the `;`.
    pub span: Span,
    pub module: usize,
    pub vis: Vis,
    pub name: Ident,
    /// Its lifetime, type and const parameters, which have no bounds.
    pub generics: Generics,
    /// What it stands for.
    pub ty: TypeExpr,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub doc: Option<DocComment>,
    pub allows: Vec<Allow>,
    /// From the `enum` to the `}`, without the doc comment or attributes.
    pub span: Span,
    pub module: usize,
    pub vis: Vis,
    pub name: Ident,
    pub generics: Generics,
    pub derives: Vec<Derive>,
    pub variants: Vec<Variant>,
}

/// A piece of a format string: text, or a hole, `{p.x}` or `{n + 1:?}`,
/// with the expression it holds.
#[derive(Debug, Clone)]
pub enum FmtPiece {
    Text(String),
    Hole {
        value: Expr,
        /// How it's written: `{x}`, `{x:?}`, `{x:x}`, `{x:08x}`, `{x:05}`,
        /// or any of the first three with a width, `{x:>8}` or `{x:*<w$?}`.
        spec: FmtSpec,
        /// For a width from a variable, `{x:>w$}`: the variable, as an
        /// expression, where its name is in the hole.
        width: Option<Box<Expr>>,
        /// From the `{` to the `}`.
        span: Span,
    },
}

/// How a hole of a format string writes its value: what follows the `:`,
/// if anything does (docs/76-widths-and-captures.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FmtSpec {
    pub kind: FmtKind,
    /// `{x:>8}`: written in at least 8 characters, with fill on a side.
    pub pad: Option<Box<FmtPad>>,
}

/// How a hole writes its value itself, padded or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FmtKind {
    /// `{x}`: by its `Display`.
    Display,
    /// `{x:?}`: by its `Debug`.
    Debug,
    /// `{x:x}`, or `{x:08x}` for at least 8 digits, with 0s in front: an
    /// integer in hexadecimal, a negative one as its two's complement bits
    /// (docs/73-for-over-collections.md).
    Hex(usize),
    /// `{x:05}`: an integer in decimal, in at least 5 characters, with 0s
    /// after its sign, if it has one.
    Dec(usize),
    /// `{x:.3}`: a float with 3 digits after the point, of its exact value
    /// rounded there (docs/101-floats.md).
    Fixed(usize),
}

/// A hole's width, `{x:*^8}`: its fill, if it's written, a space if not;
/// which side the value goes; and the width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FmtPad {
    pub fill: Option<char>,
    pub align: FmtAlign,
    pub width: FmtWidth,
}

/// Where a value goes in its width: `<`, at the start, `^`, in the middle,
/// or `>`, at the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FmtAlign {
    Left,
    Center,
    Right,
}

/// A width: written, `8`, or a variable's, `w$`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FmtWidth {
    Lit(usize),
    Var(String),
}

impl FmtSpec {
    /// `{x}`.
    pub const DISPLAY: FmtSpec = FmtSpec {
        kind: FmtKind::Display,
        pad: None,
    };

    /// What's written after the `:`, if anything.
    pub fn suffix(&self) -> String {
        let mut out = String::new();
        if let Some(p) = &self.pad {
            out.extend(p.fill);
            out.push(match p.align {
                FmtAlign::Left => '<',
                FmtAlign::Center => '^',
                FmtAlign::Right => '>',
            });
            match &p.width {
                FmtWidth::Lit(n) => out.push_str(&n.to_string()),
                FmtWidth::Var(w) => {
                    out.push_str(w);
                    out.push('$');
                }
            }
        }
        match self.kind {
            FmtKind::Display => {}
            FmtKind::Debug => out.push('?'),
            FmtKind::Hex(0) => out.push('x'),
            FmtKind::Hex(n) => out.push_str(&format!("0{n}x")),
            FmtKind::Dec(n) => out.push_str(&format!("0{n}")),
            FmtKind::Fixed(n) => out.push_str(&format!(".{n}")),
        }
        match out.is_empty() {
            true => out,
            false => format!(":{out}"),
        }
    }
}

impl FmtPiece {
    /// The expressions it holds, if it's a hole: its value, and its width
    /// if that's a variable's.
    pub fn exprs(&self) -> Vec<&Expr> {
        match self {
            FmtPiece::Text(_) => Vec::new(),
            FmtPiece::Hole { value, width, .. } => {
                std::iter::once(value).chain(width.as_deref()).collect()
            }
        }
    }
}

/// One case of an enum: `Rect(i64, i64)`, or `Empty` with no fields.
#[derive(Debug, Clone)]
pub struct Variant {
    pub doc: Option<DocComment>,
    pub allows: Vec<Allow>,
    /// From the name to the `)` after the fields, if it has any.
    pub span: Span,
    pub name: Ident,
    pub fields: Vec<TypeExpr>,
}

/// A function: at the top level, in a block, where it's *nested*, or in a
/// `trait` or `impl`, where it's a *method*. A nested `fn` means what it
/// would at the top level, so it can't use the locals around it; only its
/// name is scoped, to the block it's in.
///
/// A method's first parameter can be `self`, `mut self`, `&self` or
/// `&mut self` (or `&'a self`), its *receiver*: a parameter named `self`,
/// of type `Self`, `&Self` or `&mut Self`.
#[derive(Debug, Clone)]
pub struct FnDecl {
    pub doc: Option<DocComment>,
    pub allows: Vec<Allow>,
    /// From the `fn` to the end of the body, without the doc comment or
    /// attributes.
    pub span: Span,
    /// The module it's in, or the one the function it's nested in is in.
    pub module: usize,
    /// Only one in a module, or in an inherent impl, can be other than
    /// private.
    pub vis: Vis,
    pub name: Ident,
    /// `<'a, T>` in `fn id<'a, T>(x: &'a T) -> &'a T`.
    pub generics: Generics,
    pub params: Vec<Param>,
    /// From the `(` before the parameters to the `)` after them.
    pub parens: Span,
    pub ret: TypeExpr,
    /// `with panic` after its result: what calling it may do, or `None`
    /// if nothing's written, which means nothing may happen.
    pub effects: Option<EffectSet>,
    pub body: std::sync::Arc<Expr>,
    /// Where its `#[intrinsic]` is, if it's one: a function `core` declares
    /// with no body, which the compiler provides. Its body here is empty.
    pub intrinsic: Option<Span>,
    /// Where its `#[measure]` is, if it's one: a method of `&self` the
    /// refinement logic can name (see docs/21-measures.md).
    pub measure: Option<Span>,
    /// `ensures self.len() == old(self.len()) + 1`: what it promises to
    /// leave behind its `&mut` parameters, predicates in which their names
    /// mean their values at return and `old(..)` at the call (see
    /// docs/30-postconditions.md).
    pub ensures: Vec<Expr>,
    /// `ends by n` after its effects, or `ends` alone, if it says that a
    /// call of it ends (see docs/138-ends.md).
    pub ends: Option<Ends>,
    /// Its `#[test]`, if it's a test: a function `t test` runs as a
    /// program of its own (see docs/31-tests.md).
    pub test: Option<Test>,
    /// Where its `#[blame_caller]` is, if it has one: an abort directly in
    /// its body is shown where it was called (see
    /// docs/34-blame-caller.md).
    pub blame_caller: Option<Span>,
    /// Where its `#[kernel]` is, if it's a kernel: a function the GPU runs,
    /// a thread for each index, given its own element of each buffer it
    /// writes (see docs/114-kernels.md).
    pub kernel: Option<Span>,
    /// Where its `const` is, if it's a const item, `const N: usize = 4;`:
    /// then it has no parameters, `ret` is the const's type, and `body`
    /// its initializer, which runs while the program is compiled. A use
    /// of its name is its value (see docs/36-consts.md).
    pub konst: Option<Span>,
    /// Is it a static, `static COUNT: Atomic<u32> = ..;`, rather than a
    /// const? Then `konst` is where its `static` is, and it's checked and
    /// worked out as a const is, but a use of its name is a place, the one
    /// the static is, for the whole run (see docs/38-statics.md).
    pub is_static: bool,
    /// Its `extern`, if it's written `extern fn`: a function with the C
    /// calling convention, under its own name. One with no body is an
    /// *import*, a C function T calls; one with a body an *export*, a T
    /// function C can call (see docs/40-extern.md).
    pub ext: Option<Extern>,
}

/// `ends`, or `ends by m, n`, in a function's signature: that a call of it
/// ends, and, for one that can come back to itself, what gets smaller with
/// each call that does (see docs/138-ends.md).
#[derive(Debug, Clone)]
pub struct Ends {
    /// From the `ends` to the end of what it's by.
    pub span: Span,
    /// Integers of the refinement logic, of the parameters as they're
    /// given, compared in order, the first that differs deciding. Empty if
    /// there's no `by`.
    pub by: Vec<Expr>,
}

/// `extern` on a function: where it's written, and which way it goes.
#[derive(Debug, Clone, Copy)]
pub struct Extern {
    pub span: Span,
    /// Has it no body: is it a C function, declared for T to call?
    pub import: bool,
}

impl FnDecl {
    /// The predicates and integers of the refinement logic its signature
    /// has, beside those in its types and its effects: what it `ensures`,
    /// and what it `ends by`.
    pub fn claims(&self) -> impl Iterator<Item = &Expr> {
        (self.ensures.iter()).chain(self.ends.iter().flat_map(|e| &e.by))
    }

    /// Is it an import, `extern fn f(x: u32) -> u32;`: a C function, with
    /// no body in T?
    pub fn is_import(&self) -> bool {
        self.ext.is_some_and(|e| e.import)
    }

    /// Has it no body written in T: is it an intrinsic, or an import?
    pub fn bodiless(&self) -> bool {
        self.intrinsic.is_some() || self.is_import()
    }

    /// Is it a const or static item, not a function?
    pub fn is_const(&self) -> bool {
        self.konst.is_some()
    }

    /// Is it a static item?
    pub fn is_static(&self) -> bool {
        self.is_static
    }

    /// `const` or `static`, as it's declared.
    pub fn item_keyword(&self) -> &'static str {
        match self.is_static {
            true => "static",
            false => "const",
        }
    }
}

/// `#[test]` on a function, or `#[test(panics)]` on one that passes only
/// by panicking.
#[derive(Debug, Clone, Copy)]
pub struct Test {
    /// From the `#` to the `]`.
    pub span: Span,
    pub panics: bool,
}

impl FnDecl {
    /// Its receiver, if it's a method that has one.
    pub fn receiver(&self) -> Option<&Param> {
        self.params.first().filter(|p| p.name.name == "self")
    }
}

/// `trait Show { fn show(&self); }`: a set of methods that types can
/// implement, each in an `impl Show for T`.
#[derive(Debug, Clone)]
pub struct TraitDecl {
    pub doc: Option<DocComment>,
    pub allows: Vec<Allow>,
    /// Where its `#[intrinsic]` is, if it has one: the checker knows the
    /// trait, and gives some types it, as it does `Eq` to `i64`.
    pub intrinsic: Option<Span>,
    /// Where its `sealed` is, if it is: only its own package can implement
    /// it, so what has no impl of it never will (see
    /// docs/29-closed-and-sealed-traits.md).
    pub sealed: Option<Span>,
    /// From the `trait` to the `}`.
    pub span: Span,
    pub module: usize,
    pub vis: Vis,
    pub name: Ident,
    /// `Eq` in `trait Ord: Eq`: traits a type must implement to implement
    /// this one, its *supertraits*.
    pub supers: Vec<Ident>,
    /// `type Item: Discard;`: its associated types.
    pub assoc: Vec<AssocDecl>,
    /// `effect e;`: its associated effects.
    pub effects: Vec<EffectDecl>,
    pub methods: Vec<TraitMethod>,
    /// `law fn next(&mut self) -> .. ensures ..;`: what a supertrait's
    /// method promises of every type implementing this trait too (see
    /// docs/88-iterator-laws.md).
    pub laws: Vec<Law>,
}

/// `law fn next(&mut self) -> { r: .. | .. } ensures ..;` in a trait: a
/// contract on a method of one of its supertraits, or, with `where Self:
/// P`, of trait `P`'s, which every type implementing both keeps. It's
/// written as the method is declared, with what it promises; it has no
/// body, and asks nothing of the parameters.
#[derive(Debug, Clone)]
pub struct Law {
    /// Where its `law` is.
    pub law: Span,
    /// The method as declared, with no body: an empty block where its `;`
    /// is.
    pub decl: FnDecl,
}

/// `type Item;` or `type Item: Discard + Show;` in a trait: a type each
/// impl picks, which the traits after the `:` say it must implement.
#[derive(Debug, Clone)]
pub struct AssocDecl {
    pub doc: Option<DocComment>,
    /// From the `type` to the `;`.
    pub span: Span,
    pub name: Ident,
    pub bounds: Vec<Ident>,
}

/// `type Item = i64;` in an impl: what the trait's associated type is for
/// the impl's type.
#[derive(Debug, Clone)]
pub struct AssocDef {
    pub doc: Option<DocComment>,
    /// From the `type` to the `;`.
    pub span: Span,
    pub name: Ident,
    pub ty: TypeExpr,
}

/// `effect e;` in a trait: effects each impl picks, which the trait's
/// methods can say they have, as `with Self::e`.
#[derive(Debug, Clone)]
pub struct EffectDecl {
    pub doc: Option<DocComment>,
    /// From the `effect` to the `;`.
    pub span: Span,
    pub name: Ident,
}

/// `effect e = {I::e, f};` in an impl: what the trait's associated effect
/// is for the impl's type.
#[derive(Debug, Clone)]
pub struct EffectDef {
    pub doc: Option<DocComment>,
    /// From the `effect` to the `;`.
    pub span: Span,
    pub name: Ident,
    pub effects: EffectSet,
}

/// `with panic`, or `with {alloc, panic}`: what calling a function may do,
/// its *effects*, as a set. `{}` is none.
#[derive(Debug, Clone)]
pub struct EffectSet {
    pub items: Vec<Effect>,
    /// From the `with`, or the `{` of a set after an `=`, to the end.
    pub span: Span,
    /// Is there a `with` before it? There is everywhere but after `effect
    /// e =`.
    pub with: bool,
}

/// `T: Trait`, a bound that what's before it hangs on: after `where` in a
/// loop's invariant, which is said only where it holds, or after `unless`
/// in an effect, which is had only where it doesn't
/// (docs/92-where-a-bound-holds.md).
#[derive(Debug, Clone)]
pub struct Guard {
    pub subject: TypeExpr,
    pub bound: BoundItem,
    /// From the type to the end of the bound.
    pub span: Span,
}

/// One effect: `panic`, `alloc`, an effect parameter `e`, or an associated
/// effect `I::e`, `<I as Iterator>::e`.
#[derive(Debug, Clone)]
pub struct Effect {
    pub kind: EffectKind,
    /// The whole of it, its condition included.
    pub span: Span,
    pub id: NodeId,
    /// `unless T: Trait` after it: it's had only where the bound doesn't
    /// hold, or `None` (see docs/92-where-a-bound-holds.md).
    pub unless: Option<Box<Guard>>,
    /// `if x > 3` after it: when a call has it, a predicate of the
    /// function's parameters as they're given, or `None` if it may have it
    /// whenever (see docs/90-conditional-effects.md).
    pub cond: Option<Box<Expr>>,
}

#[derive(Debug, Clone)]
pub enum EffectKind {
    /// `panic`, `alloc`, or an effect parameter.
    Named(Ident),
    /// `I::e` or `<I as Iterator>::e`: what the impl of the trait for the
    /// type says its associated effect is.
    Proj(Box<TypeExpr>, Option<Ident>, Ident),
}

impl EffectSet {
    /// The types whose associated effects it names: the `I` of `I::e`.
    pub fn types(&self) -> impl Iterator<Item = &TypeExpr> {
        self.items.iter().filter_map(|e| match &e.kind {
            EffectKind::Proj(t, ..) => Some(&**t),
            EffectKind::Named(_) => None,
        })
    }

    /// `types`, to change.
    pub fn types_mut(&mut self) -> impl Iterator<Item = &mut TypeExpr> {
        self.items.iter_mut().filter_map(|e| match &mut e.kind {
            EffectKind::Proj(t, ..) => Some(&mut **t),
            EffectKind::Named(_) => None,
        })
    }

    /// The traits its associated effects are written of, `Iterator` in
    /// `<Enumerate<I> as Iterator>::e`, to resolve.
    pub fn traits_mut(&mut self) -> impl Iterator<Item = &mut Ident> {
        self.items.iter_mut().filter_map(|e| match &mut e.kind {
            EffectKind::Proj(_, tr, _) => tr.as_mut(),
            EffectKind::Named(_) => None,
        })
    }
}

/// `with panic`, `with {alloc, e}`, or `{}` after `effect e =`: in braces
/// unless it's one effect, however it was written, as `t fmt` prints it.
impl EffectSet {
    /// Its items in braces, even one: `{panic}`, as an associated effect's
    /// binding is written, where `panic` alone would be read as a type.
    pub fn braced(&self) -> String {
        let items: Vec<String> = self.items.iter().map(Effect::to_string).collect();
        format!("{{{}}}", items.join(", "))
    }
}

impl fmt::Display for EffectSet {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.with {
            f.write_str("with ")?;
        }
        let items: Vec<String> = self.items.iter().map(Effect::to_string).collect();
        match items.len() != 1 {
            true => write!(f, "{{{}}}", items.join(", ")),
            false => f.write_str(&items[0]),
        }
    }
}

impl fmt::Display for Effect {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match &self.kind {
            EffectKind::Named(n) => f.write_str(&n.name)?,
            EffectKind::Proj(t, Some(tr), name) => {
                write!(f, "<{t} as {}>::{}", tr.name, name.name)?
            }
            EffectKind::Proj(t, None, name) => write!(f, "{t}::{}", name.name)?,
        }
        match &self.cond {
            Some(c) => write!(f, " if {}", crate::pretty::expr_text(c)),
            None => Ok(()),
        }
    }
}

/// A method of a trait: `fn show(&self);`, which each impl must have, or
/// `fn twice(&self) { .. }` with a *default* body, which an impl may leave
/// out to use that.
#[derive(Debug, Clone)]
pub struct TraitMethod {
    /// Without a default, its body is an empty block where the `;` is,
    /// which means nothing.
    pub decl: FnDecl,
    /// Does it have a default?
    pub provided: bool,
}

/// `impl Show for Point { .. }`, an implementation of a trait for a type,
/// or `impl Point { .. }`, an *inherent* impl: methods of the type itself.
/// `impl<T: Show> Show for Option<T> { .. }` implements it for many types.
#[derive(Debug, Clone)]
pub struct ImplDecl {
    pub doc: Option<DocComment>,
    pub allows: Vec<Allow>,
    /// From the `impl` to the `}`.
    pub span: Span,
    pub module: usize,
    pub generics: Generics,
    /// `unsafe impl`: a promise the checker can't check, that the type
    /// is `Send` or `Sync` against what its fields say (see
    /// docs/41-threads.md).
    pub unsafe_: Option<Span>,
    /// The trait, if it implements one.
    pub trait_name: Option<Ident>,
    /// The type it's for, which `Self` means in it.
    pub self_ty: TypeExpr,
    /// `type Item = i64;`: what the trait's associated types are.
    pub assoc: Vec<AssocDef>,
    /// `effect e = panic;`: what the trait's associated effects are.
    pub effects: Vec<EffectDef>,
    pub methods: Vec<FnDecl>,
}

/// Which `impl` or `trait` a method is in, by its index in the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MethodOf {
    Impl(usize),
    Trait(usize),
}

impl Program {
    /// Whether `f`, of a library's package, is one of `flat`'s.
    pub(crate) fn is_flat(&self, f: &FnDecl) -> bool {
        self.flat.contains(&(f.name.id, f.body.id))
    }

    /// The root module of the package module `m` is in: the crate root,
    /// or a library's (see `load.rs`).
    pub fn package_of(&self, mut m: usize) -> usize {
        while let Some(parent) = self.mods[m].parent
            && !self.is_package_root(m)
        {
            m = parent;
        }
        m
    }

    /// How many items of each kind there are so far: where the next
    /// package's start, as each is read after those it depends on (see
    /// `load.rs`).
    pub fn counts(&self) -> Counts {
        Counts {
            mods: self.mods.len(),
            uses: self.uses.len(),
            types: self.types.len(),
            traits: self.traits.len(),
            impls: self.impls.len(),
            fns: self.fns.len(),
            stray_docs: self.stray_docs.len(),
            all_fns: self.all_fns().len(),
            all_types: self.all_types().len(),
        }
    }

    /// The packages, by their root modules, in the order they're checked:
    /// each library's in the order they're loaded, then those the program
    /// depends on, then the crate root's, which depends on them all.
    pub fn package_roots(&self) -> Vec<usize> {
        let deps = self.packages.iter().map(|p| p.root).filter(|&m| m != ROOT);
        self.libraries
            .iter()
            .copied()
            .chain(deps)
            .chain([ROOT])
            .collect()
    }

    /// Every method with a body: package by package (see `package_roots`),
    /// those of each impl in order, then the defaults of each trait.
    pub fn methods(&self) -> Vec<(&FnDecl, MethodOf)> {
        self.package_roots()
            .into_iter()
            .flat_map(|p| self.methods_of(p))
            .collect()
    }

    /// The methods with a body of the package whose root is `package`.
    fn methods_of(&self, package: usize) -> Vec<(&FnDecl, MethodOf)> {
        let impls = self
            .impls
            .iter()
            .enumerate()
            .filter(|(_, d)| self.package_of(d.module) == package)
            .flat_map(|(i, d)| d.methods.iter().map(move |f| (f, MethodOf::Impl(i))));
        let traits = self
            .traits
            .iter()
            .enumerate()
            .filter(|(_, t)| self.package_of(t.module) == package)
            .flat_map(|(i, t)| {
                t.methods
                    .iter()
                    .filter(|m| m.provided)
                    .map(move |m| (&m.decl, MethodOf::Trait(i)))
            });
        impls.chain(traits).collect()
    }

    /// Every function, nested ones too, package by package (see
    /// `package_roots`), so that each package's are a part of the list that
    /// ends where the next's starts: of each, the top-level ones in order,
    /// then the methods (as `methods` gives them), then the ones nested in
    /// those, and so on. Each comes with the index in this list of the
    /// function it's nested in, if it's nested, and which impl or trait
    /// it's a method of, if it is one.
    pub fn all_fns(&self) -> Vec<(&FnDecl, Option<usize>, Option<MethodOf>)> {
        self.fns_of(&self.package_roots())
    }

    /// `all_fns`, but of the program's own packages alone, not of the
    /// libraries built into the compiler: what's about the program alone
    /// needn't go through theirs, which are the same in every program. Each
    /// nested one comes with the index in this list of the one it's in.
    pub fn own_fns(&self) -> Vec<(&FnDecl, Option<usize>, Option<MethodOf>)> {
        self.fns_of(&self.own_roots())
    }

    /// `all_types` of the program's own packages, as `own_fns` is of its
    /// functions: each local one with the index in `own_fns` of the
    /// function it's in.
    pub fn own_types(&self) -> Vec<(&TypeDecl, Option<usize>)> {
        self.types_of(&self.own_roots())
    }

    /// The program's own packages, by their root modules, in the order of
    /// `package_roots`: all but the libraries'.
    fn own_roots(&self) -> Vec<usize> {
        let roots = self.package_roots().into_iter();
        roots.filter(|r| !self.libraries.contains(r)).collect()
    }

    /// `all_fns` of the packages whose roots are `roots`, in that order.
    fn fns_of(&self, roots: &[usize]) -> Vec<(&FnDecl, Option<usize>, Option<MethodOf>)> {
        let mut out: Vec<(&FnDecl, Option<usize>, Option<MethodOf>)> = Vec::new();
        for &p in roots {
            let library = self.libraries.contains(&p);
            let mut i = out.len();
            let fns = self.fns.iter().filter(|f| self.package_of(f.module) == p);
            out.extend(fns.map(|f| (f, None, None)));
            let methods = self.methods_of(p).into_iter();
            out.extend(methods.map(|(f, m)| (f, None, Some(m))));
            while i < out.len() {
                if !(library && self.is_flat(out[i].0)) {
                    let mut fns = Vec::new();
                    nested(&out[i].0.body, Stmt::as_fn, &mut fns);
                    out.extend(fns.into_iter().map(|f| (f, Some(i), None)));
                }
                i += 1;
            }
        }
        out
    }

    /// Every struct and enum, local ones too, package by package (see
    /// `package_roots`): of each, the top-level ones in order, then the ones
    /// declared in each of its functions in `all_fns`, in that order. Each
    /// comes with the index in `all_fns` of the function it's in, if it's
    /// local.
    pub fn all_types(&self) -> Vec<(&TypeDecl, Option<usize>)> {
        self.types_of(&self.package_roots())
    }

    /// `all_types` of the packages whose roots are `roots`, in that order,
    /// each local one with the index in `fns_of(roots)` of the function
    /// it's in.
    fn types_of(&self, roots: &[usize]) -> Vec<(&TypeDecl, Option<usize>)> {
        let fns = self.fns_of(roots);
        let mut out: Vec<(&TypeDecl, Option<usize>)> = Vec::new();
        for &p in roots {
            let library = self.libraries.contains(&p);
            let types = self
                .types
                .iter()
                .filter(|d| self.package_of(d.module()) == p);
            out.extend(types.map(|d| (d, None)));
            for (i, (f, ..)) in fns.iter().enumerate() {
                if self.package_of(f.module) != p || (library && self.is_flat(f)) {
                    continue;
                }
                let mut local = Vec::new();
                nested(&f.body, Stmt::as_type, &mut local);
                out.extend(local.into_iter().map(|d| (d, Some(i))));
            }
        }
        out
    }
}

/// `Program::flat`: hashed with `Fx`, as it's asked of every library
/// function each time a pass goes through them all.
pub(crate) type Flat = std::collections::HashSet<(NodeId, NodeId), crate::fx::FxBuild>;

/// What goes in `Program::flat`, of `prog`, the libraries read so far:
/// each function that declares nothing in its body.
pub(crate) fn flat_fns(prog: &Program) -> Flat {
    let declares = |f: &FnDecl| {
        let (mut fns, mut types) = (Vec::new(), Vec::new());
        nested(&f.body, Stmt::as_fn, &mut fns);
        nested(&f.body, Stmt::as_type, &mut types);
        !fns.is_empty() || !types.is_empty()
    };
    let fns = prog.all_fns().into_iter().map(|(f, ..)| f);
    fns.filter(|f| !declares(f))
        .map(|f| (f.name.id, f.body.id))
        .collect()
}

/// Adds what `item` finds among the statements of the blocks in `e` to
/// `out`, in order, but not in the functions nested in them.
fn nested<'a, T>(e: &'a Expr, item: fn(&'a Stmt) -> Option<&'a T>, out: &mut Vec<&'a T>) {
    if let ExprKind::Block(stmts, _) = &e.kind {
        out.extend(stmts.iter().filter_map(item));
    }
    e.each_child(&mut |c| nested(c, item, out));
}

impl Expr {
    /// The clauses of this, a loop's invariant: each as written, with its
    /// `where` if it has one (`ExprKind::Where`).
    pub fn clauses(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Clauses(clauses) => clauses.iter().collect(),
            _ => vec![self],
        }
    }

    /// What this, a loop's invariant, says of the loop's variables, without
    /// its `ends by`, and what that's by, if it has either: the first is
    /// proved and assumed as an invariant is, the second goes down
    /// (docs/138-ends.md).
    pub fn without_ends(&self) -> (Vec<&Expr>, Option<&[Expr]>) {
        let mut said = self.clauses();
        let ends = match said.last().map(|c| &c.kind) {
            Some(ExprKind::Ends(by)) => {
                said.pop();
                Some(&by[..])
            }
            _ => None,
        };
        (said, ends)
    }

    /// The expressions directly inside this one, in order. Not the bodies
    /// of the functions declared in it, which are separate functions.
    pub fn children(&self) -> Vec<&Expr> {
        let mut out = Vec::new();
        self.each_child(&mut |c| out.push(c));
        out
    }

    /// `f` of each of `children`, in order, without making the list: for
    /// walks of every body, which `children`'s lists would slow.
    pub fn each_child<'a>(&'a self, f: &mut impl FnMut(&'a Expr)) {
        match &self.kind {
            ExprKind::Int(..)
            | ExprKind::Float(..)
            | ExprKind::Bool(_)
            | ExprKind::Char(_)
            | ExprKind::Str(_)
            | ExprKind::ByteStr(_)
            | ExprKind::CStr(_)
            | ExprKind::Unit
            | ExprKind::Var(..)
            | ExprKind::Continue(_) => {}
            ExprKind::Format(pieces) => pieces.iter().flat_map(FmtPiece::exprs).for_each(f),
            ExprKind::Unary(_, x)
            | ExprKind::As(x, _)
            | ExprKind::Where(x, _)
            | ExprKind::Field(x, _)
            | ExprKind::Loop(_, _, x)
            | ExprKind::Unsafe(x)
            | ExprKind::By(x) => f(x),
            ExprKind::Return(x) | ExprKind::Break(_, x) => x.iter().for_each(|x| f(x)),
            ExprKind::Binary(_, l, r) => {
                f(l);
                f(r);
            }
            ExprKind::Call(callee, args) | ExprKind::MethodCall(callee, _, _, args) => {
                f(callee);
                args.iter().for_each(f);
            }
            ExprKind::If(c, then, els) => {
                f(c);
                f(then);
                els.iter().for_each(|e| f(e));
            }
            ExprKind::IfLet(c, then, els) => {
                c.exprs().for_each(&mut *f);
                f(then);
                els.iter().for_each(|e| f(e));
            }
            ExprKind::WhileLet(_, c, _, body) => {
                c.exprs().for_each(&mut *f);
                f(body);
            }
            ExprKind::Block(stmts, tail) => {
                for s in stmts {
                    match s {
                        Stmt::Let { init, els, .. } => {
                            init.iter().for_each(|e| f(e));
                            els.iter().for_each(|e| f(e));
                        }
                        Stmt::Expr(e) | Stmt::BlockLike(e) => f(e),
                        Stmt::Fn(_) | Stmt::Type(_) => {}
                    }
                }
                tail.iter().for_each(|e| f(e));
            }
            ExprKind::StructLit(_, _, inits) => inits.iter().for_each(|i| f(&i.value)),
            ExprKind::Variant(_, _, _, args, ..)
            | ExprKind::Array(args)
            | ExprKind::Clauses(args)
            | ExprKind::Ends(args)
            | ExprKind::Tuple(args) => args.iter().for_each(f),
            ExprKind::Repeat(v, n) => {
                f(v);
                f(n);
            }
            ExprKind::Match(scrutinee, arms) => {
                f(scrutinee);
                for a in arms {
                    a.guard.iter().flat_map(Chain::exprs).for_each(&mut *f);
                    f(&a.body);
                }
            }
            ExprKind::Lambda(l) => f(&l.body),
            ExprKind::Assign(_, l, r)
            | ExprKind::While(_, l, _, r)
            | ExprKind::Range(l, r, _)
            | ExprKind::Index(l, r, ..) => {
                f(l);
                f(r);
            }
            ExprKind::For(each) => {
                f(&each.iter);
                f(&each.body);
            }
            ExprKind::Try(e, _) => f(e),
        }
    }

    /// `f` of each of `children`, in order, each to change if `f` likes:
    /// `each_child`, of what can be changed. With the bodies of functions
    /// declared in it too, unlike `each_child`, so a walk of a function's
    /// body with it reaches every expression the function has.
    pub fn each_child_mut(&mut self, f: &mut impl FnMut(&mut Expr)) {
        match &mut self.kind {
            ExprKind::Int(..)
            | ExprKind::Float(..)
            | ExprKind::Bool(_)
            | ExprKind::Char(_)
            | ExprKind::Str(_)
            | ExprKind::ByteStr(_)
            | ExprKind::CStr(_)
            | ExprKind::Unit
            | ExprKind::Var(..)
            | ExprKind::Continue(_) => {}
            ExprKind::Format(pieces) => {
                for p in pieces {
                    if let FmtPiece::Hole { value, width, .. } = p {
                        f(value);
                        width.iter_mut().for_each(|w| f(w));
                    }
                }
            }
            ExprKind::Unary(_, x)
            | ExprKind::As(x, _)
            | ExprKind::Where(x, _)
            | ExprKind::Field(x, _)
            | ExprKind::Loop(_, _, x)
            | ExprKind::Unsafe(x)
            | ExprKind::By(x)
            | ExprKind::Try(x, _) => f(x),
            ExprKind::Return(x) | ExprKind::Break(_, x) => x.iter_mut().for_each(|x| f(x)),
            ExprKind::Binary(_, l, r)
            | ExprKind::Assign(_, l, r)
            | ExprKind::While(_, l, _, r)
            | ExprKind::Range(l, r, _)
            | ExprKind::Index(l, r, ..)
            | ExprKind::Repeat(l, r) => {
                f(l);
                f(r);
            }
            ExprKind::Call(callee, args) | ExprKind::MethodCall(callee, _, _, args) => {
                f(callee);
                args.iter_mut().for_each(f);
            }
            ExprKind::If(c, then, els) => {
                f(c);
                f(then);
                els.iter_mut().for_each(|e| f(e));
            }
            ExprKind::IfLet(c, then, els) => {
                c.exprs_mut(f);
                f(then);
                els.iter_mut().for_each(|e| f(e));
            }
            ExprKind::WhileLet(_, c, _, body) => {
                c.exprs_mut(f);
                f(body);
            }
            ExprKind::Block(stmts, tail) => {
                for s in stmts {
                    match s {
                        Stmt::Let { init, els, .. } => {
                            init.iter_mut().for_each(|e| f(e));
                            els.iter_mut().for_each(|e| f(e));
                        }
                        Stmt::Expr(e) | Stmt::BlockLike(e) => f(e),
                        Stmt::Fn(d) => f(Arc::make_mut(&mut d.body)),
                        Stmt::Type(_) => {}
                    }
                }
                tail.iter_mut().for_each(|e| f(e));
            }
            ExprKind::StructLit(_, _, inits) => inits.iter_mut().for_each(|i| f(&mut i.value)),
            ExprKind::Variant(_, _, _, args, ..)
            | ExprKind::Array(args)
            | ExprKind::Clauses(args)
            | ExprKind::Ends(args)
            | ExprKind::Tuple(args) => args.iter_mut().for_each(f),
            ExprKind::Match(scrutinee, arms) => {
                f(scrutinee);
                for a in arms {
                    a.guard.iter_mut().for_each(|g| g.exprs_mut(f));
                    f(&mut a.body);
                }
            }
            ExprKind::Lambda(l) => f(&mut Arc::make_mut(l).body),
            ExprKind::For(each) => {
                f(&mut each.iter);
                f(&mut each.body);
            }
        }
    }

    /// Does `name` appear anywhere in this, in the bodies of functions
    /// declared in it too? Whatever it refers to there.
    pub fn mentions(&self, name: &str) -> bool {
        match &self.kind {
            ExprKind::Var(n, _) => n == name,
            ExprKind::Block(stmts, _)
                if stmts
                    .iter()
                    .filter_map(Stmt::as_fn)
                    .any(|f| f.body.mentions(name)) =>
            {
                true
            }
            _ => self.children().iter().any(|c| c.mentions(name)),
        }
    }
}

#[derive(Debug, Clone)]
/// `name: type`. Used for function parameters and struct fields.
pub struct Param {
    /// Only a struct field can have one, or attributes.
    pub doc: Option<DocComment>,
    pub allows: Vec<Allow>,
    /// `mut name: type`, with where the `mut` is: only a function parameter
    /// can be `mut`.
    pub mutable: Option<Span>,
    /// `pub name: type`: only a struct field can be other than private.
    pub vis: Vis,
    pub name: Ident,
    pub ty: TypeExpr,
}

#[derive(Debug, Clone)]
pub struct Ident {
    pub name: String,
    pub span: Span,
    pub id: NodeId,
}

#[derive(Debug, Clone)]
pub struct TypeExpr {
    pub kind: TypeExprKind,
    pub span: Span,
    pub id: NodeId,
}

#[derive(Debug, Clone)]
pub enum TypeExprKind {
    /// `i64`, `bool`, a type parameter, a struct or enum with its type
    /// arguments (`Option<i64>`), or a name that doesn't exist (caught by the
    /// checker).
    Named(String, Vec<TypeExpr>),
    /// `()`
    Unit,
    /// `(i64, bool)`: a *tuple*, of two or more types (see
    /// docs/58-tuples.md). `()` is the one with none, `Unit`.
    Tuple(Vec<TypeExpr>),
    /// `fn(i64, bool) -> i64`, or `fn(i64) -> i64 with panic` with the
    /// effects its calls may have.
    Fn(Vec<TypeExpr>, Box<TypeExpr>, Option<EffectSet>),
    /// `&T`, `&'a T`, `&mut T` or `&'a mut T`: a reference, with its
    /// lifetime if it's written, and whether it's `mut`.
    Ref(Option<Ident>, bool, Box<TypeExpr>),
    /// `[T]`, a slice: only right after `&` or `&mut` (see
    /// docs/10-slices.md).
    Slice(Box<TypeExpr>),
    /// `[T; N]`, an array: exactly `N` values of type `T`, where the length
    /// `N` is a `Nat` or a const parameter's name (see docs/22-arrays.md).
    Array(Box<TypeExpr>, Box<TypeExpr>),
    /// `3`, as a length: in an array type, or as a type argument for a
    /// const parameter, `Ring<i64, 3>`.
    Nat(u64),
    /// `'a`, as a lifetime argument: the `'a` of `Holder<'a, i64>`. Lifetime
    /// arguments come before type arguments, and can only be there.
    Lifetime(String),
    /// `!`, the type with no values.
    Never,
    /// `<T as Iter>::Item`, or `T::Item` without the trait: a *projection*,
    /// the type an impl of the trait picks for its associated type, for the
    /// type before the `as`.
    Proj(Box<TypeExpr>, Option<Ident>, Ident),
    /// `impl Fn(i64) -> i64 + Discard`, in a function's return type: some
    /// type the function picks, of which callers only know that it
    /// implements these traits (see docs/06c.1-opaque-types.md).
    Impl(Vec<BoundItem>),
    /// `{ v: i64 | v > 0 }`: a *refinement type*, the values of the base
    /// type `.1` that make the predicate `.2` true of `.0`, the name it
    /// gives the value (see docs/08-refinement-types.md). Only as the whole
    /// type of a parameter, a result, a `let` or a struct's field
    /// (docs/08.1-field-refinements.md), or as a type argument of an enum
    /// there (docs/53-refined-type-arguments.md).
    Refined(Ident, Box<TypeExpr>, Box<Expr>),
}

impl TypeExpr {
    /// Calls `f` with every named type in it, itself included, at any
    /// depth: `Option<Meters>` and `Meters`.
    pub fn each_named(&self, f: &mut impl FnMut(&TypeExpr)) {
        match &self.kind {
            TypeExprKind::Named(_, args) => {
                f(self);
                args.iter().for_each(|a| a.each_named(f));
            }
            TypeExprKind::Unit
            | TypeExprKind::Never
            | TypeExprKind::Lifetime(_)
            | TypeExprKind::Nat(_) => {}
            TypeExprKind::Tuple(ts) => ts.iter().for_each(|t| t.each_named(f)),
            TypeExprKind::Fn(params, ret, effects) => {
                params.iter().for_each(|p| p.each_named(f));
                ret.each_named(f);
                (effects.iter().flat_map(EffectSet::types)).for_each(|t| t.each_named(f));
            }
            TypeExprKind::Ref(_, _, inner)
            | TypeExprKind::Slice(inner)
            | TypeExprKind::Proj(inner, ..)
            | TypeExprKind::Refined(_, inner, _) => inner.each_named(f),
            TypeExprKind::Array(inner, n) => {
                inner.each_named(f);
                n.each_named(f);
            }
            TypeExprKind::Impl(bounds) => {
                (bounds.iter().flat_map(BoundItem::types)).for_each(|t| t.each_named(f));
            }
        }
    }

    /// What it refines, if it's a refinement type, or else itself.
    pub fn unrefined(&self) -> &TypeExpr {
        match &self.kind {
            TypeExprKind::Refined(_, base, _) => base,
            _ => self,
        }
    }

    /// Its binder and predicate, if it's a refinement type.
    pub fn refinement(&self) -> Option<(&Ident, &Expr)> {
        match &self.kind {
            TypeExprKind::Refined(v, _, p) => Some((v, p)),
            _ => None,
        }
    }

    /// The types in it a refinement can be, as written: its type
    /// arguments, a tuple's elements, what a reference points to, and a
    /// slice's or an array's elements (see
    /// docs/60-refined-type-arguments.md).
    pub fn refinable(&self) -> Vec<&TypeExpr> {
        match &self.kind {
            TypeExprKind::Named(_, args) | TypeExprKind::Tuple(args) => args.iter().collect(),
            TypeExprKind::Ref(_, _, inner)
            | TypeExprKind::Slice(inner)
            | TypeExprKind::Array(inner, _) => vec![&**inner],
            _ => Vec::new(),
        }
    }

    /// Every refinement in it that's itself or in the types in it a
    /// refinement can be (`refinable`), at any depth, with where: their
    /// indices from the top, `[]` for its own, `[0, 1]` for the `E` of
    /// `Option<Result<T, E>>`, `[0]` for what a `&T` points to (see
    /// docs/53-refined-type-arguments.md and
    /// docs/60-refined-type-arguments.md).
    pub fn refinements(&self) -> Vec<(Vec<usize>, &Ident, &Expr)> {
        fn go<'t>(
            t: &'t TypeExpr,
            at: &mut Vec<usize>,
            out: &mut Vec<(Vec<usize>, &'t Ident, &'t Expr)>,
        ) {
            // Monomorphisation puts those of type arguments around the
            // type, as the copy it names has none (`mono::Cx::ty`).
            let mut t = t;
            while let TypeExprKind::Refined(v, base, p) = &t.kind {
                out.push((at.clone(), v, p));
                t = base;
            }
            for (i, a) in t.refinable().into_iter().enumerate() {
                at.push(i);
                go(a, at, out);
                at.pop();
            }
        }
        let mut out = Vec::new();
        go(self, &mut Vec::new(), &mut out);
        out
    }

    /// It without the refinements `refinements` finds: the type they
    /// refine.
    pub fn stripped(&self) -> TypeExpr {
        let mut t = self;
        while let TypeExprKind::Refined(_, base, _) = &t.kind {
            t = base;
        }
        if t.refinable().iter().all(|a| a.refinements().is_empty()) {
            return t.clone();
        }
        let kind = match &t.kind {
            TypeExprKind::Named(name, args) => {
                TypeExprKind::Named(name.clone(), args.iter().map(TypeExpr::stripped).collect())
            }
            TypeExprKind::Tuple(args) => {
                TypeExprKind::Tuple(args.iter().map(TypeExpr::stripped).collect())
            }
            TypeExprKind::Ref(l, m, inner) => {
                TypeExprKind::Ref(l.clone(), *m, Box::new(inner.stripped()))
            }
            TypeExprKind::Slice(inner) => TypeExprKind::Slice(Box::new(inner.stripped())),
            TypeExprKind::Array(inner, n) => {
                TypeExprKind::Array(Box::new(inner.stripped()), n.clone())
            }
            k => k.clone(),
        };
        TypeExpr {
            kind,
            span: t.span,
            id: t.id,
        }
    }
}

/// As written: `Option<i64>`, `fn(i64) -> bool`, `()`.
impl fmt::Display for TypeExpr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match &self.kind {
            TypeExprKind::Named(name, args) if args.is_empty() => f.write_str(name),
            TypeExprKind::Named(name, args) => write!(f, "{name}<{}>", comma_list(args)),
            TypeExprKind::Unit => f.write_str("()"),
            TypeExprKind::Fn(params, ret, effects) => {
                write!(f, "fn({}) -> {ret}", comma_list(params))?;
                match effects {
                    Some(e) => write!(f, " {e}"),
                    None => Ok(()),
                }
            }
            TypeExprKind::Ref(lifetime, mutable, t) => {
                f.write_str("&")?;
                if let Some(l) = lifetime {
                    write!(f, "{} ", l.name)?;
                }
                if *mutable {
                    f.write_str("mut ")?;
                }
                write!(f, "{t}")
            }
            TypeExprKind::Slice(t) => write!(f, "[{t}]"),
            TypeExprKind::Tuple(ts) => {
                let ts: Vec<String> = ts.iter().map(TypeExpr::to_string).collect();
                write!(f, "({})", ts.join(", "))
            }
            TypeExprKind::Array(t, n) => write!(f, "[{t}; {n}]"),
            TypeExprKind::Nat(n) => write!(f, "{n}"),
            TypeExprKind::Lifetime(name) => f.write_str(name),
            TypeExprKind::Never => f.write_str("!"),
            TypeExprKind::Proj(t, Some(tr), name) => {
                write!(f, "<{t} as {}>::{}", tr.name, name.name)
            }
            TypeExprKind::Proj(t, None, name) => write!(f, "{t}::{}", name.name),
            TypeExprKind::Impl(bounds) => {
                let bounds: Vec<String> = bounds.iter().map(BoundItem::to_string).collect();
                write!(f, "impl {}", bounds.join(" + "))
            }
            TypeExprKind::Refined(v, base, pred) => {
                write!(
                    f,
                    "{{ {}: {base} | {} }}",
                    v.name,
                    crate::pretty::expr_text(pred)
                )
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
    pub id: NodeId,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    /// An integer literal, `42`: its digits. Its type is worked out from
    /// how it's used; monomorphisation writes it here, for the interpreter.
    /// A byte literal, `b'a'`, is one too, of type `u8`.
    Int(u64, Option<crate::types::IntTy>),
    /// A floating-point literal, `2.5e-3`: as written, without `_`s or
    /// suffix. Its value is the nearest of its type, worked out from how
    /// it's used, as an integer literal's is; monomorphisation writes the
    /// type here (see docs/101-floats.md).
    Float(String, Option<crate::types::FloatTy>),
    Bool(bool),
    /// `'a'`: a character literal.
    Char(char),
    /// `"hi"`: a string literal, a `&'static str`. Its bytes are part of
    /// the program, so they're there as long as it runs, and never change.
    Str(String),
    /// `b"hi"`: a byte string literal, a `&'static [u8]`.
    ByteStr(Vec<u8>),
    /// `c"hi"`: a C string literal, a `core::ffi::CStr<'static>`: its text,
    /// and a 0 after it, which it has nowhere else (docs/112-ffi.md).
    CStr(String),
    /// `f"x = {x}, p = {p.y:?}"`: a format string, a value that's
    /// `Display`, borrowing what its holes name. Resolving rewrites it
    /// into calls of `core::fmt::{cat, display, debug}` (lemma F2 of
    /// docs/43.1-formatting.md), so nothing after sees it.
    Format(Vec<FmtPiece>),
    Unit,
    /// `x`, or `id::<i64>` with type arguments (a *turbofish*) for a generic
    /// function. Every list of type arguments here and below is empty if none
    /// were written, and then the checker infers them.
    Var(String, Vec<TypeExpr>),
    Unary(UnOp, Box<Expr>),
    /// `x as u8`: the same integer, as another integer type.
    As(Box<Expr>, Box<TypeExpr>),
    /// `p where T: Trait`, a clause of a loop's invariant that's said only
    /// where the bound holds (docs/92-where-a-bound-holds.md): a predicate,
    /// never run. Only an invariant has one, as a whole clause.
    Where(Box<Expr>, Box<Guard>),
    /// The clauses of a loop's invariant that has several, `invariant p
    /// invariant q`, each as written: all of them hold. Only an invariant
    /// is one, and no clause is.
    Clauses(Vec<Expr>),
    /// `ends by m, n`, the last clause of a loop's invariant, if it says
    /// one: what gets smaller each time the loop goes round, integers of
    /// the refinement logic, compared in order (docs/138-ends.md). Only an
    /// invariant has one, as a whole clause, and it's never run.
    Ends(Vec<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    /// `x.m(a, b)`, or `x.m::<i64>(a, b)` with type arguments: a call of
    /// method `m` of what `x` is, which gets `x` as its receiver.
    MethodCall(Box<Expr>, Ident, Vec<TypeExpr>, Vec<Expr>),
    /// `if c { .. } else { .. }`; the `else` is optional.
    If(Box<Expr>, Box<Expr>, Option<Box<Expr>>),
    /// `if let pat = e { .. } else { .. }`, or a chain of conditions with
    /// a `let` in it, `if let Some(x) = o && x > 3 { .. }`; the `else` is
    /// optional. Only until paths are resolved, which rewrites it as the
    /// `match` it means (see `check/modules.rs`).
    IfLet(Box<Chain>, Box<Expr>, Option<Box<Expr>>),
    /// `[a, b, c]`: an array of these values, in order.
    Array(Vec<Expr>),
    /// `(a, b)`: a tuple of these values, two or more, in order (see
    /// docs/58-tuples.md). Its fields are read as `t.0`, `t.1`, a `Field`
    /// with the index as its name.
    Tuple(Vec<Expr>),
    /// `[v; n]`: an array of `n` copies of `v`, where `n` is an integer
    /// literal or a const parameter, which the checker makes sure of.
    Repeat(Box<Expr>, Box<Expr>),
    /// `{ stmt; stmt; tail }`; without a tail the block's value is `()`.
    Block(Vec<Stmt>, Option<Box<Expr>>),
    /// `unsafe { .. }`, of a `Block`: it keeps the obligations of the
    /// unsafe operations in it, so it doesn't have the effect `unsafe`
    /// they do (see docs/09-unsafe.md).
    Unsafe(Box<Expr>),
    /// `by f(x)`, a statement or the end of a block: a call made for what it
    /// proves, and never run (docs/139-by.md). The parser takes any
    /// expression, and resolving refuses one that isn't a call.
    By(Box<Expr>),
    /// `Point { x: 1, y: 2 }`, or `Pair::<i64, bool> { .. }`
    StructLit(Ident, Vec<TypeExpr>, Vec<FieldInit>),
    /// `p.x`
    Field(Box<Expr>, Ident),
    /// `Shape::Rect(2, 3)`, `Shape::Empty` with no arguments, or
    /// `Option::<i64>::None` with type arguments. Or a *path*, which looks
    /// the same: `Point::new(1, 2)` calls a method of `Point`, `Show::show(x)`
    /// one of trait `Show`, and `Point::len` with no `(..)` is that method,
    /// as a function value. Only the checker can tell which it is. The
    /// `bool` says whether the `(..)` is there.
    Variant(Ident, Vec<TypeExpr>, Ident, Vec<Expr>, bool),
    /// `match e { pat => e, .. }`
    Match(Box<Expr>, Vec<Arm>),
    /// `|x, y: i64| x + y`. Shared, because the closure values the
    /// interpreter makes from it point to it.
    Lambda(Arc<Lambda>),
    /// `place = value`, or `place += value` and the like with an operator.
    /// The place is a variable, a field or a `*`.
    Assign(Option<BinOp>, Box<Expr>, Box<Expr>),
    /// `while c { .. }`, or `'a: while c { .. }` with a label, maybe with
    /// an `invariant`.
    While(Option<Label>, Box<Expr>, Invariant, Box<Expr>),
    /// `while let pat = e { .. }`, or a chain with a `let` in it, maybe
    /// with a label and an `invariant`. Only until paths are resolved,
    /// which rewrites it as the `loop` it means (see `check/modules.rs`).
    WhileLet(Option<Label>, Box<Chain>, Invariant, Box<Expr>),
    /// `loop { .. }`: runs its body again and again, until a `break`.
    Loop(Option<Label>, Invariant, Box<Expr>),
    /// `for p in it { .. }`. Only until paths are resolved, which rewrites
    /// it as the `loop` it means (see `check/modules.rs`).
    For(Box<ForLoop>),
    /// `a..b`, or `a..=b` where the `bool` says so. Only until paths are
    /// resolved, which rewrites it as a call of `core::ops::Range::new` or
    /// `core::ops::RangeInclusive::new`.
    Range(Box<Expr>, Box<Expr>, bool),
    /// `x[i]`, with the span of the `[..]`. Only until paths are resolved,
    /// which rewrites it as `*x.index(i)`, or `*x.index_mut(i)` where the
    /// `bool` says it's written to: as what's assigned, or what's
    /// borrowed `&mut`, or inside of that (see `check/modules.rs`).
    Index(Box<Expr>, Box<Expr>, Span, bool),
    /// `e?`, with the span of the `?`. Only until paths are resolved,
    /// which rewrites it as the `match` it means (see `check/modules.rs`).
    Try(Box<Expr>, Span),
    /// `return e`, or `return` for `return ()`.
    Return(Option<Box<Expr>>),
    /// `break e` out of a `loop`, giving it the value of `e`, or `break`
    /// out of any loop. Out of the innermost, or with a label, `break 'a`,
    /// out of the one with that label.
    Break(Option<Ident>, Option<Box<Expr>>),
    /// `continue`: on to the next time round the loop, the innermost or
    /// `continue 'a`, the one labelled `'a`.
    Continue(Option<Ident>),
}

/// `let pat = expr`, what an `if let` or `while let` matches.
#[derive(Debug, Clone)]
pub struct LetCond {
    /// Where the `let` is.
    pub let_span: Span,
    pub pat: Pattern,
    pub expr: Expr,
}

/// What an `if` or a `while` with a `let` in it tests: conditions joined
/// by `&&`, worked out in order until one doesn't hold, each a `let` or a
/// `bool` (docs/100-patterns.md). What a `let` binds is there in the
/// conditions after it and in the block. At least one is a `let`, but in a
/// `match` arm's guard, which is a chain whatever it has (`Arm::guard`).
#[derive(Debug, Clone)]
pub struct Chain {
    pub conds: Vec<Cond>,
}

/// One condition of a `Chain`.
#[derive(Debug, Clone)]
pub enum Cond {
    Let(LetCond),
    Bool(Expr),
}

impl Chain {
    /// The chain of the one condition `c`.
    pub fn one(c: LetCond) -> Chain {
        Chain {
            conds: vec![Cond::Let(c)],
        }
    }

    /// `f` of each of `exprs`, to change if it likes.
    pub fn exprs_mut(&mut self, f: &mut impl FnMut(&mut Expr)) {
        for c in &mut self.conds {
            match c {
                Cond::Let(l) => f(&mut l.expr),
                Cond::Bool(e) => f(e),
            }
        }
    }

    /// From its first condition to its last.
    pub fn span(&self) -> Span {
        let at = |c: &Cond| match c {
            Cond::Let(l) => l.let_span.to(l.expr.span),
            Cond::Bool(e) => e.span,
        };
        let first = self.conds.first().map(at).expect("a condition at least");
        let last = self.conds.last().map(at).expect("a condition at least");
        first.to(last)
    }

    /// The expressions in it, in order: each `let`'s value, each `bool`.
    pub fn exprs(&self) -> impl Iterator<Item = &Expr> {
        self.conds.iter().map(|c| match c {
            Cond::Let(l) => &l.expr,
            Cond::Bool(e) => e,
        })
    }
}

/// `for pat in iter { body }`, or with a label.
#[derive(Debug, Clone)]
pub struct ForLoop {
    pub label: Option<Label>,
    pub pat: Pattern,
    /// Where the `in` is.
    pub in_span: Span,
    /// The name of the iterator the loop goes through, if it has one:
    /// `it` in `for x in it: e`, which its invariant and body can use
    /// (docs/84-counting.md).
    pub name: Option<Ident>,
    pub iter: Expr,
    pub invariant: Invariant,
    pub body: Expr,
}

/// A loop's `invariant p`, after its condition (`while c invariant p
/// { .. }`, `loop invariant p { .. }`): a predicate, in the language of
/// refinements, of the variables in scope at the loop, which holds each
/// time the loop is about to go round (docs/54-loop-invariants.md), and
/// maybe `ends by e`, what gets smaller each time round. It's
/// never run, so it isn't among the loop's `children`: like a type's
/// predicate, only what checks predicates, and tools, look at it.
pub type Invariant = Option<Box<Expr>>;

/// `'a:` before a `loop` or `while`, for a `break` or `continue` in it to
/// say which loop it's for.
#[derive(Debug, Clone)]
pub struct Label {
    /// With its `'`: `'a`.
    pub name: Ident,
    /// From the label to the `loop` or `while`, `:` and all.
    pub head: Span,
}

/// An anonymous function: `|x| x + 1`, `|x: i64| -> i64 { x + 1 }`, or `|| 1`
/// with no parameters. Any type left out is inferred. `move |x| ..` takes
/// what it captures by value.
#[derive(Debug, Clone)]
pub struct Lambda {
    pub id: NodeId,
    /// Where the `move` is, if it's there.
    pub moves: Option<Span>,
    pub params: Vec<LambdaParam>,
    pub ret: Option<TypeExpr>,
    pub body: Expr,
    /// The names the body uses but doesn't bind itself: its *free
    /// variables*, which a closure made from it has to capture. Some may be
    /// functions, which need no capturing.
    pub captures: Vec<String>,
}

/// How a closure holds a variable it captures: a reference to it, `&` or
/// `&mut`, or the value, moved or copied in. `Unique` is a `&mut` to a
/// reference that the closure changes what it points to through, which, as
/// for any such reborrow, needs the variable to be unique but not `mut`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capture {
    Ref,
    Unique,
    Mut,
    Value,
}

impl Lambda {
    pub fn new(id: NodeId, params: Vec<LambdaParam>, ret: Option<TypeExpr>, body: Expr) -> Lambda {
        let mut bound: Vec<String> = params.iter().map(|p| p.name.name.clone()).collect();
        let mut captures = Vec::new();
        free_vars(&body, &mut bound, &mut captures);
        Lambda {
            id,
            moves: None,
            params,
            ret,
            body,
            captures,
        }
    }
}

/// Adds the variables `e` uses that aren't in `bound` to `out`, once each.
/// `bound` grows and shrinks with the scopes inside `e`, so a `let` or
/// pattern in there shadows an outer name only where it's in scope.
fn free_vars(e: &Expr, bound: &mut Vec<String>, out: &mut Vec<String>) {
    let mut go = |e: &Expr, bound: &mut Vec<String>| free_vars(e, bound, out);
    match &e.kind {
        ExprKind::Int(..)
        | ExprKind::Float(..)
        | ExprKind::Bool(_)
        | ExprKind::Char(_)
        | ExprKind::Str(_)
        | ExprKind::ByteStr(_)
        | ExprKind::CStr(_)
        | ExprKind::Unit
        | ExprKind::Continue(_) => {}
        // A path, `a::f`, names a function, which needs no capturing.
        ExprKind::Var(name, _) if name.contains("::") => {}
        ExprKind::Format(pieces) => pieces
            .iter()
            .flat_map(FmtPiece::exprs)
            .for_each(|x| go(x, bound)),
        ExprKind::Var(name, _) => {
            if !bound.contains(name) && !out.contains(name) {
                out.push(name.clone());
            }
        }
        ExprKind::Unary(_, x)
        | ExprKind::As(x, _)
        | ExprKind::Where(x, _)
        | ExprKind::Field(x, _)
        | ExprKind::Unsafe(x)
        | ExprKind::By(x) => go(x, bound),
        // An invariant reads what it names, each time round (in checking
        // mode): a closure around the loop captures it, as for any read.
        ExprKind::Loop(_, inv, x) => {
            inv.iter().for_each(|p| go(p, bound));
            go(x, bound);
        }
        ExprKind::Return(x) | ExprKind::Break(_, x) => x.iter().for_each(|x| go(x, bound)),
        ExprKind::Binary(_, l, r) => {
            go(l, bound);
            go(r, bound);
        }
        ExprKind::Call(f, args) | ExprKind::MethodCall(f, _, _, args) => {
            go(f, bound);
            args.iter().for_each(|a| go(a, bound));
        }
        ExprKind::If(c, then, els) => {
            go(c, bound);
            go(then, bound);
            els.iter().for_each(|e| go(e, bound));
        }
        ExprKind::IfLet(c, then, els) => {
            let scope = bound.len();
            for cond in &c.conds {
                match cond {
                    Cond::Let(l) => {
                        go(&l.expr, bound);
                        pattern_binds(&l.pat, bound);
                    }
                    Cond::Bool(e) => go(e, bound),
                }
            }
            go(then, bound);
            bound.truncate(scope);
            els.iter().for_each(|e| go(e, bound));
        }
        ExprKind::WhileLet(_, c, inv, body) => {
            inv.iter().for_each(|p| go(p, bound));
            let scope = bound.len();
            for cond in &c.conds {
                match cond {
                    Cond::Let(l) => {
                        go(&l.expr, bound);
                        pattern_binds(&l.pat, bound);
                    }
                    Cond::Bool(e) => go(e, bound),
                }
            }
            go(body, bound);
            bound.truncate(scope);
        }
        ExprKind::Block(stmts, tail) => {
            let scope = bound.len();
            // A nested `fn`'s name is in scope in the whole block, and its
            // body is a function of its own, which can't capture anything.
            let fns = stmts.iter().filter_map(Stmt::as_fn);
            bound.extend(fns.map(|f| f.name.name.clone()));
            for stmt in stmts {
                match stmt {
                    Stmt::Let {
                        pat, ty, init, els, ..
                    } => {
                        init.iter().for_each(|e| go(e, bound));
                        els.iter().for_each(|e| go(e, bound));
                        // What a refinement names is read when it's
                        // checked, at run time by the interpreter.
                        if let Some((v, pred)) = ty.as_ref().and_then(|t| t.refinement()) {
                            bound.push(v.name.clone());
                            go(pred, bound);
                            bound.pop();
                        }
                        pattern_binds(pat, bound);
                    }
                    Stmt::Expr(e) | Stmt::BlockLike(e) => go(e, bound),
                    Stmt::Fn(_) | Stmt::Type(_) => {}
                }
            }
            tail.iter().for_each(|t| go(t, bound));
            bound.truncate(scope);
        }
        ExprKind::StructLit(_, _, inits) => inits.iter().for_each(|i| go(&i.value, bound)),
        ExprKind::Variant(_, _, _, args, ..)
        | ExprKind::Array(args)
        | ExprKind::Clauses(args)
        | ExprKind::Ends(args)
        | ExprKind::Tuple(args) => args.iter().for_each(|a| go(a, bound)),
        ExprKind::Repeat(v, n) => {
            go(v, bound);
            go(n, bound);
        }
        ExprKind::Match(scrutinee, arms) => {
            go(scrutinee, bound);
            for arm in arms {
                let scope = bound.len();
                pattern_binds(&arm.pat, bound);
                for cond in arm.guard.iter().flat_map(|g| &g.conds) {
                    match cond {
                        Cond::Let(l) => {
                            go(&l.expr, bound);
                            pattern_binds(&l.pat, bound);
                        }
                        Cond::Bool(e) => go(e, bound),
                    }
                }
                go(&arm.body, bound);
                bound.truncate(scope);
            }
        }
        ExprKind::Lambda(l) => {
            let scope = bound.len();
            bound.extend(l.params.iter().map(|p| p.name.name.clone()));
            for p in &l.params {
                p.pat.iter().for_each(|p| pattern_binds(p, bound));
            }
            go(&l.body, bound);
            bound.truncate(scope);
        }
        ExprKind::While(_, l, inv, r) => {
            inv.iter().for_each(|p| go(p, bound));
            go(l, bound);
            go(r, bound);
        }
        ExprKind::Assign(_, l, r) | ExprKind::Range(l, r, _) | ExprKind::Index(l, r, ..) => {
            go(l, bound);
            go(r, bound);
        }
        ExprKind::For(f) => {
            f.invariant.iter().for_each(|p| go(p, bound));
            go(&f.iter, bound);
            let scope = bound.len();
            pattern_binds(&f.pat, bound);
            go(&f.body, bound);
            bound.truncate(scope);
        }
        ExprKind::Try(e, _) => go(e, bound),
    }
}

/// Adds the variables `p` binds to `out`.
fn pattern_binds(p: &Pattern, out: &mut Vec<String>) {
    match &p.kind {
        PatternKind::Bind(name, _) => out.push(name.clone()),
        PatternKind::Variant(_, _, _, pats)
        | PatternKind::Path(_, pats, _)
        | PatternKind::Or(pats)
        | PatternKind::Array(pats)
        | PatternKind::Tuple(pats) => {
            pats.iter().for_each(|p| pattern_binds(p, out));
        }
        PatternKind::Struct(_, _, fields, _) => {
            fields.iter().for_each(|f| pattern_binds(&f.pat, out))
        }
        PatternKind::Ref(p, _) | PatternKind::Rest(Some(p)) => pattern_binds(p, out),
        PatternKind::Wild
        | PatternKind::Int(..)
        | PatternKind::Range(..)
        | PatternKind::Bool(_)
        | PatternKind::Str(_)
        | PatternKind::Unit
        | PatternKind::Rest(None)
        | PatternKind::Const(_) => {}
    }
}

/// The patterns of a tuple's or an array's `arity` values that `pats`
/// names, each with the index of the value it's for: a `..` among them
/// stands for the values the others don't name, which it skips. `None`
/// if `pats` names more than there are, or, without a `..`, fewer.
pub fn rest_fields(pats: &[Pattern], arity: usize) -> Option<Vec<(usize, &Pattern)>> {
    let rest = pats
        .iter()
        .position(|p| matches!(p.kind, PatternKind::Rest(_)));
    let named = pats.len() - usize::from(rest.is_some());
    if named > arity || (rest.is_none() && named < arity) {
        return None;
    }
    Some(
        pats.iter()
            .enumerate()
            .filter(|(_, p)| !matches!(p.kind, PatternKind::Rest(_)))
            .map(|(i, p)| match rest {
                Some(r) if i > r => (i - 1 + arity - named, p),
                _ => (i, p),
            })
            .collect(),
    )
}

/// A `..` among a slice's patterns: what names it, if anything does, and
/// the patterns after it, of the slice's last values.
pub type SliceRest<'p> = (Option<&'p Pattern>, &'p [Pattern]);

/// A slice's patterns, `pats`: those of its first values, and its `..`, if
/// it has one (docs/143-slice-patterns.md).
pub fn slice_parts(pats: &[Pattern]) -> (&[Pattern], Option<SliceRest<'_>>) {
    let at = (pats.iter()).position(|p| matches!(p.kind, PatternKind::Rest(_)));
    let Some(at) = at else {
        return (pats, None);
    };
    let PatternKind::Rest(name) = &pats[at].kind else {
        unreachable!("found by its kind")
    };
    (&pats[..at], Some((name.as_deref(), &pats[at + 1..])))
}

/// Does `pats`, a tuple's or an array's patterns, have a `..`?
pub fn has_rest(pats: &[Pattern]) -> bool {
    pats.iter().any(|p| matches!(p.kind, PatternKind::Rest(_)))
}

#[derive(Debug, Clone)]
pub struct LambdaParam {
    /// Where the `mut` is, if it's `mut`.
    pub mutable: Option<Span>,
    /// The parameter's name; for one written as a pattern, a name no
    /// program can write, which the body's first `let` takes apart.
    pub name: Ident,
    pub ty: Option<TypeExpr>,
    /// `|(a, b)| ..`: the pattern, if the parameter is written as one
    /// other than a name, which must match every value (see
    /// docs/58-tuples.md). Only until paths are resolved, which rewrites
    /// the body as `{ let (a, b) = name; .. }` (see `check/modules.rs`).
    pub pat: Option<Pattern>,
}

#[derive(Debug, Clone)]
pub struct FieldInit {
    pub name: Ident,
    pub value: Expr,
}

#[derive(Debug, Clone)]
pub struct Arm {
    pub pat: Pattern,
    /// `if c`, after the pattern: the arm runs only where the chain holds
    /// too, which is worked out once the pattern has matched, and where it
    /// doesn't, the arms after are tried (docs/129-guards.md). What the
    /// pattern binds is there in it, to read: it's bound once the guard
    /// holds. A guard that's a `bool` is a chain of one.
    pub guard: Option<Chain>,
    pub body: Expr,
}

impl Arm {
    /// The `let`s of its guard, in order.
    pub fn guard_lets(&self) -> impl Iterator<Item = &LetCond> {
        (self.guard.iter().flat_map(|g| &g.conds)).filter_map(|c| match c {
            Cond::Let(l) => Some(l),
            Cond::Bool(_) => None,
        })
    }
}

#[derive(Debug, Clone)]
pub enum Stmt {
    /// `let pat: ty = init;`. The pattern must be irrefutable: `let x = ..`,
    /// `let Point { x, y } = ..`, but not `let Shape::Empty = ..`, unless
    /// it has an `else`.
    Let {
        pat: Pattern,
        /// Boxed, since it's rare and would make every `Stmt` bigger.
        ty: Option<Box<TypeExpr>>,
        /// `None` for `let x;`, a variable given its value later, which
        /// only a variable can be. Boxed, so a `Let` isn't much bigger than
        /// the other statements.
        init: Option<Box<Expr>>,
        /// `let pat = init else { .. };`: the block that runs if `pat`
        /// doesn't match, which must leave the block the `let` is in. Only
        /// until paths are resolved, which rewrites the `let` and the rest
        /// of its block as the `match` they mean (see `check/modules.rs`).
        els: Option<Box<Expr>>,
        /// From the `let` to the `;`.
        span: Span,
    },
    /// `e;`: any type, value discarded.
    Expr(Expr),
    /// An `if`, `match` or block statement with no `;` after it, like
    /// `if c { print(1) }`. As in Rust, it must have type `()`.
    BlockLike(Expr),
    /// `fn helper() { .. }`: a nested function. Its name is in scope in the
    /// whole block, before the `fn` as well as after. Boxed, like `Let`'s
    /// type.
    Fn(Box<FnDecl>),
    /// `struct Point { .. }` or `enum Shape { .. }`: a local type. Like a
    /// nested function, it means what it would at the top level, and its
    /// name is in scope in the whole block.
    Type(Box<TypeDecl>),
}

impl Stmt {
    pub fn as_fn(&self) -> Option<&FnDecl> {
        match self {
            Stmt::Fn(f) => Some(f),
            _ => None,
        }
    }

    pub fn as_type(&self) -> Option<&TypeDecl> {
        match self {
            Stmt::Type(d) => Some(d),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
    pub id: NodeId,
}

impl Pattern {
    /// Where the name is, in a binding: `x` in `mut x`.
    pub fn name_span(&self) -> Span {
        match &self.kind {
            PatternKind::Bind(name, _) => Span::new(self.span.end - name.len(), self.span.end),
            _ => self.span,
        }
    }

    /// The variables it binds.
    pub fn binds(&self) -> Vec<String> {
        let mut out = Vec::new();
        pattern_binds(self, &mut out);
        out
    }
}

/// How a literal pattern is written: as an integer, `97`, a byte, `b'a'`,
/// which is a `u8`, or a character, `'a'`. A range is of bytes if either
/// end is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lit {
    Int,
    Byte,
    Char,
}

impl Lit {
    /// Value `n` as a literal of this kind: `97`, `b'a'`, `'a'`.
    pub fn show(self, n: i128) -> String {
        let ch = || u32::try_from(n).ok().and_then(char::from_u32);
        match self {
            Lit::Byte if let Ok(b) = u8::try_from(n) => crate::lexer::byte_literal(b),
            Lit::Char if let Some(c) = ch() => crate::lexer::char_literal(c),
            _ => n.to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum PatternKind {
    /// `_`: matches anything, binds nothing.
    Wild,
    /// `x`: matches anything and names it. `mut x` if the `bool` is set:
    /// then the variable can be changed.
    Bind(String, bool),
    /// A literal: `5`, `b'a'` or `'a'`, by its value; `Lit` says which.
    Int(i128, Lit),
    /// An integer range, with both bounds inclusive: `1..=9` is
    /// `Range(Some(1), Some(9), true)`, `1..10` is `Range(Some(1), Some(9),
    /// false)`, `10..` runs to the greatest value of the type matched, with
    /// no upper bound, and `..=-1` from the least. The `bool` says whether
    /// it was written with `..=`, so suggestions can keep the style. `lo >
    /// hi` means the range is empty, which the checker rejects. Of bytes
    /// or characters too, by their values, as `Lit` says.
    Range(Option<i128>, Option<i128>, bool, Lit),
    Bool(bool),
    Unit,
    /// A string literal, `"help"`: matches a `&str` of the same bytes. The
    /// text is as the literal means it, escapes worked out.
    Str(String),
    /// `Shape::Rect(w, _)`, or `Option::<i64>::Some(x)` with type arguments.
    Variant(Ident, Vec<TypeExpr>, Ident, Vec<Pattern>),
    /// `Point { x, y: 0 }`, or `Point { x, .. }` to ignore the other fields
    /// (the `bool`).
    Struct(Ident, Vec<TypeExpr>, Vec<FieldPat>, bool),
    /// `None`, `Dot(p)` or `MAX`: a name that starts with an uppercase
    /// letter, which in a pattern is always a path, never a new variable
    /// (step 45), with the patterns of its fields in `(..)` if it's written
    /// with them (the `bool`). Resolving rewrites it into the `Variant` it
    /// names (`check::modules`), so the checker never sees one.
    Path(Ident, Vec<Pattern>, bool),
    /// `[a, b, c]`: matches an array of exactly as many values, each
    /// matched by the pattern in its place; and a slice of as many, or, with
    /// a `..` among them, of at least as many as the others
    /// (docs/143-slice-patterns.md).
    Array(Vec<Pattern>),
    /// `(a, b)`: matches a tuple of as many values, each matched by the
    /// pattern in its place.
    Tuple(Vec<Pattern>),
    /// `..` among the patterns of a variant's, a tuple's or an array's
    /// values: as many `_`s as there are values the others don't name,
    /// none or more (docs/100-patterns.md). Only there, and once in each.
    /// A variant's is replaced by its `_`s when paths are resolved
    /// (`check::modules`), as its fields are known by then; a tuple's or
    /// an array's stays, as how many values it has is its type's to say
    /// (`rest_fields`), and a slice's, whose value says it (`slice_parts`).
    ///
    /// `rest @ ..`, only among a slice's: the values it stands for, named,
    /// by a `Bind`, as a slice of their own.
    Rest(Option<Box<Pattern>>),
    /// `N` or `m::N`: a const, or a const parameter, which matches a value
    /// equal to it. A `Path` that names one is resolved into this
    /// (`check::modules`), with the expression that's its value: what
    /// it's compared with is worked out before the match, as that
    /// expression would be (docs/100-patterns.md).
    Const(Box<Expr>),
    /// `Shape::Circle(r) | Shape::Rect(r, _)`: matches if any alternative
    /// does. Every alternative must bind the same variables, at the same types.
    Or(Vec<Pattern>),
    /// `&p`, or `&mut p` if the `bool` is set: matches a reference of that
    /// kind in the value's type, by what it points to, which `p` matches.
    /// What `p` binds, it binds by value, copied out from behind the
    /// reference (docs/129-guards.md).
    Ref(Box<Pattern>, bool),
}

/// `y: 0` in a struct pattern. Plain `x` is short for `x: x`.
#[derive(Debug, Clone)]
pub struct FieldPat {
    pub name: Ident,
    pub pat: Pattern,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    /// `*x`: what reference or box `x` points to.
    Deref,
    /// `&x`: a shared reference to `x`.
    Ref,
    /// `&mut x`: a unique, mutable reference to `x`.
    RefMut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    /// `&`: of integers, bit by bit.
    BitAnd,
    /// `|`: of integers, bit by bit.
    BitOr,
    /// `^`: of integers, bit by bit.
    BitXor,
    /// `<<`: times 2 to the power of the right side, a `u32`.
    Shl,
    /// `>>`: divided by 2 to the power of the right side, rounding down.
    Shr,
}

impl BinOp {
    /// Whether it's one of `&`, `|`, `^`, `<<` and `>>`.
    pub fn bitwise(self) -> bool {
        matches!(
            self,
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr
        )
    }

    /// Whether it's one of `+`, `-`, `*`, `/` and `%`.
    pub fn arith(self) -> bool {
        matches!(
            self,
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem
        )
    }

    /// Whether `self` may be an operand of `outer` without parentheses.
    /// Comparisons and `&&` and `||` take anything that binds more
    /// tightly; arithmetic, by its precedence. But how a bitwise operator
    /// or a shift goes with another, or with arithmetic, has no precedence
    /// to remember: it's said with parentheses, `(a & b) | c`. A chain of
    /// one is fine: `a | b | c`.
    pub fn nests_in(self, outer: BinOp) -> bool {
        if outer.bitwise() {
            self == outer
        } else if outer.arith() {
            !self.bitwise()
        } else {
            true
        }
    }
}

impl fmt::Display for UnOp {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            UnOp::Neg => "-",
            UnOp::Not => "!",
            UnOp::Deref => "*",
            UnOp::Ref => "&",
            UnOp::RefMut => "&mut ",
        })
    }
}

impl BinOp {
    /// The method of `Ord` comparison `self` calls, if it's one.
    pub fn ord_method(self) -> &'static str {
        match self {
            BinOp::Lt => "lt",
            BinOp::Le => "le",
            BinOp::Gt => "gt",
            BinOp::Ge => "ge",
            op => unreachable!("`{op}` isn't an `Ord` comparison"),
        }
    }
}

impl fmt::Display for BinOp {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "&&",
            BinOp::Or => "||",
            BinOp::BitAnd => "&",
            BinOp::BitOr => "|",
            BinOp::BitXor => "^",
            BinOp::Shl => "<<",
            BinOp::Shr => ">>",
        })
    }
}
