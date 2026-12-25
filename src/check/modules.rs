//! Modules: which item each path names (step 6d, see docs/06d-modules.md).
//!
//! A module is a namespace: the items declared in it, and those its `use`s
//! bring in. It's *hermetic*: nothing of the modules around it is in scope
//! in it, so `helper` in `mod m` never means the crate root's `helper`,
//! which it can name as `super::helper` or `crate::helper`. So a module
//! means the same wherever it sits.
//!
//! Each module has two namespaces: *types*, for structs, enums, traits and
//! modules, and *values*, for functions. A name can be in both, like a
//! module `main` and a function `main`.
//!
//! An item is visible in the module it's declared in and in the modules
//! in that; if it's `pub`, anywhere in its package; and if it's `export`,
//! in other packages too (see docs/24-visibility.md). A path is resolved
//! segment by segment, each of which must be visible where the path is
//! written. A `use` binds a name like an item declared there, private
//! unless it's `pub use` or `export use`, and can't make more of what it
//! names than it is. What's exported must be reachable from its package's
//! root through what's exported alone (`exports_reachable`), so a
//! package's interface is what its root says.
//!
//! Resolving is a function of the program, not of the order of anything
//! (lemma M1 of the docs): with no glob imports, a name in a module is one
//! item or one `use`, or two in different namespaces. A `use` can name a
//! path through another `use`, so they're resolved on demand, and one that
//! needs itself is an error, so resolving ends.
//!
//! This runs before checking, and leaves what it learns in the program as
//! well as in `Modules`: the parser can't tell `a::f(1)`, a call of a
//! function in a module, from `Shape::Dot(p)`, a variant, nor `a::Point`
//! from the projection `T::Item`, so those are rewritten to say which they
//! are. A trait is named by its *symbol* from here on: `Show` at the crate
//! root, `shapes::Show` in a module, so every reference to a trait,
//! whatever path it was written as, says which one it is.
//!
//! The core library is a package of its own (step 6e, see
//! docs/06e-core.md): a module tree beside the crate root's, whose root is
//! `core`. A path can start with `core` anywhere, as it can with `crate`,
//! which in the core library means its root. Neither package's modules are
//! in the other's: `super` can't leave a package, and its private items are
//! its own. The alloc library is a package the same way, whose root is
//! `alloc`, and which uses the core library's. Every module also sees the
//! *prelude*, what `core::prelude`
//! brings in, after its own items and `use`s: a name a module declares or
//! imports itself always wins, so adding to the prelude never changes what
//! a program means.
//!
//! Two expressions are only sugar, which this rewrites into what they mean,
//! naming the core library's items by their symbols, so that a program's
//! own `Option` can't change them (lemma C4 of the docs): `a..b` is
//! `core::ops::Range::new(a, b)`, `a..=b` is
//! `core::ops::RangeInclusive::new(a, b)`, and a `for` loop is a `loop`
//! (see `Rewrite::for_loop`).

use super::meant::Meant;
use crate::ast::*;
use crate::error::{Edit, Error, Fix, Lint, Span, Warning};
use crate::traits::DERIVABLE;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

/// An item, by where it is in the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Item {
    /// By its index in `Program::mods`.
    Mod(usize),
    /// By its index in `Program::types`.
    Type(usize),
    /// By its index in `Program::traits`.
    Trait(usize),
    /// A top-level function, by its `FnId`: its index in `Program::all_fns`.
    Fn(usize),
    /// A variant, by its enum's index in `Program::types` and its own
    /// among the enum's variants. It's in no module's namespace by
    /// itself, only where a `use` brings it in (step 45).
    Variant(usize, usize),
}

/// A name in a module's namespace: an item declared there, or brought in
/// by a `use`.
#[derive(Debug, Clone)]
pub(crate) struct Binding {
    pub(crate) item: Item,
    /// The module it's declared or imported in.
    pub(crate) module: usize,
    /// How far it's seen from there.
    pub(crate) level: Level,
    /// The `use` it's from, by its index in `Modules::imports`, if it is.
    pub(crate) import: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Module {
    pub(crate) parent: Option<usize>,
    /// What the symbols of the items in it start with: nothing at the crate
    /// root, `a::b::` in `mod b` in `mod a`.
    pub(crate) prefix: String,
    /// Its path from the crate root, for messages: `a::b`.
    pub(crate) path: String,
    pub(crate) types: HashMap<String, Binding>,
    pub(crate) values: HashMap<String, Binding>,
}

impl Module {
    /// What each name in its namespace `ns` is.
    pub(crate) fn names(&self, ns: Ns) -> &HashMap<String, Binding> {
        match ns {
            Ns::Types => &self.types,
            Ns::Values => &self.values,
        }
    }
}

/// What a path in a pattern names (`Rewrite::pattern_path`).
enum Named {
    /// Variant `.1` of enum `.0`.
    Variant(usize, usize),
    /// A const, or a const parameter.
    Const,
}

/// The error for a const written with fields, `N(x)`.
fn no_fields(name: &Ident) -> Error {
    Error::ty(
        name.span,
        format!(
            "`{}` is a const, not a variant: it has no fields",
            name.name
        ),
    )
}

/// Which rewrite made a node, for `Rewrite::made_at`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Made {
    Try,
    Format,
    Else,
}

/// Which `let` an `else` arm made up by `Rewrite::if_let` is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ElseOf {
    /// An `if let`, and whether it has an `else` written.
    IfLet(bool),
    WhileLet,
    LetElse,
}

/// Where a `let` is among a chain's conditions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChainAt {
    First,
    Between,
    Last,
}

impl ElseOf {
    /// What it is, for messages: "`if let`".
    pub(crate) fn what(self) -> &'static str {
        match self {
            ElseOf::IfLet(_) => "`if let`",
            ElseOf::WhileLet => "`while let`",
            ElseOf::LetElse => "`let .. else`",
        }
    }
}

/// A name a `use` brings in, and whether anything uses it.
#[derive(Clone, Debug)]
pub(crate) struct Import {
    pub(crate) name: Ident,
    /// The whole `use`, for a fix that removes it, if it brings in only
    /// this.
    pub(crate) alone: Option<Span>,
    /// How far it's seen: a `pub use` or `export use` is for other
    /// modules to use.
    pub(crate) level: Level,
    pub(crate) used: Cell<bool>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Modules {
    pub(crate) mods: Vec<Module>,
    /// What each path with a `::` refers to, by its node: one to a type
    /// where a type is written (`a::Point`, by the type), in a struct
    /// literal or pattern (by its name), and one to a function where one is
    /// used (by the expression).
    pub(crate) paths: HashMap<NodeId, Item>,
    /// The const items, by `FnId`: their index in `Program::all_fns`.
    pub(crate) consts: HashSet<usize>,
    /// The statics, the same way.
    pub(crate) statics: HashSet<usize>,
    /// The name of each struct or enum by its index in `Program::types`,
    /// and its variants' if it's an enum, for `use`s of them.
    pub(crate) enums: Vec<(String, Option<Vec<String>>)>,
    /// Each name of a const item written as a length, `[u8; SIZE]` or
    /// `Ring<u8, SIZE>`, by the node of the type it's written as: the
    /// const's `FnId` (see docs/36-consts.md).
    pub(crate) lengths: HashMap<NodeId, (usize, Span)>,
    /// Where each `?` is, which is where the calls it means are
    /// (`Rewrite::try_expr`), for saying what's wrong with them in terms of
    /// the `?`.
    ///
    /// This, `formats` and `elses` say which nodes a rewrite made by where
    /// they are, not by node: what asks is often the borrow checker, which
    /// has only where a drop or move is. That's sound as no two of them,
    /// nor anything written, share a place: a `?`'s is empty, at the `?`;
    /// a format string's is its hole's or its own, inside the string; an
    /// `else`'s is its `let`'s. `Rewrite::made_at` checks that.
    pub(crate) tries: HashSet<Span>,
    /// Where each hole of a format string is, which is where the call of
    /// `core::fmt::display` or `debug` it means is named, and where each
    /// format string is, where its calls of `cat` are (`Rewrite::format`):
    /// names the program doesn't have, with nothing to show or rename.
    pub(crate) formats: HashSet<Span>,
    /// The expression of each hole of a format string in the program's
    /// own code, for `format_hole_effects` (`Checker::hole_effects`).
    pub(crate) holes: Vec<Span>,
    /// The `else` arm of the `match` each `if let`, `while let` and `let ..
    /// else` means, by where its pattern is, the `let` (`Rewrite::if_let`):
    /// for saying what's wrong with it in terms of what was written.
    pub(crate) elses: HashMap<Span, ElseOf>,
    /// Where each `let` of a chain of several conditions is among them, by
    /// where it is (`Rewrite::if_chain`): for the lint of one that always
    /// matches, which only one at an end is.
    pub(crate) chain_lets: HashMap<Span, ChainAt>,
    /// The pattern of each closure parameter written as one, by its node,
    /// which the `let` `Rewrite::param_patterns` makes takes apart: for
    /// saying what's wrong with it as what was written.
    pub(crate) closure_params: HashSet<NodeId>,
    /// The call of `core::iter::IntoIterator::into_iter` each `for` makes
    /// of its head, by its node (`Rewrite::for_loop`): of an iterator, it
    /// is the iterator itself, and the borrow checker leaves it out.
    pub(crate) for_heads: HashSet<NodeId>,
    /// The pattern each `for` binds its iterator with, by its node
    /// (`Rewrite::for_loop`): for saying what's wrong with the iterator as
    /// the `for`'s, whether it's named or not.
    pub(crate) for_iterators: HashSet<NodeId>,
    /// The `match` each `for` makes of what `next` gives, by its node
    /// (`Rewrite::for_loop`), whose first arm's pattern is `Some` of the
    /// `for`'s: for saying a pattern that can fail to match is the `for`'s.
    pub(crate) for_steps: HashSet<NodeId>,
    /// The pattern, `_`, of the `let _: ! = ..` each `let .. else` puts its
    /// `else` in, for saying what's wrong if it can finish.
    pub(crate) must_leave: HashSet<NodeId>,
    pub(crate) imports: Vec<Import>,
    /// The symbol of each trait, by its index in `Program::traits`.
    pub(crate) trait_symbols: Vec<String>,
    /// Where each module ends: before its `}`, or at the end of the file.
    pub(crate) ends: Vec<usize>,
    /// The last segment of the path of each name a `use` brings in, and
    /// what it names: something in each namespace.
    pub(crate) leaf_items: Vec<(Ident, Vec<Item>)>,
    /// The first segment of each path that names a module, and the module,
    /// for hovers. Not the segments after it, whose spans aren't kept.
    pub(crate) module_refs: Vec<(Span, usize)>,
    /// The core library's root module, and its prelude.
    pub(crate) core: Option<usize>,
    /// The root modules of the libraries built into the compiler, as
    /// `Program::libraries`.
    pub(crate) libraries: Vec<usize>,
    /// The packages each of the program's packages depends on, by the
    /// root module of each, as `Program::packages` has them: by name, the
    /// first segment of a path in it.
    pub(crate) deps: HashMap<usize, Vec<(String, usize)>>,
    /// The libraries built in, beside core, that each package's paths can
    /// start with, by its root module: those it lists. A package not here
    /// was put together by hand, not by `load`, and has them all.
    pub(crate) uses: HashMap<usize, Vec<String>>,
    /// The `t.toml` of each package that has one, by its root module.
    pub(crate) manifests: HashMap<usize, crate::ast::Manifest>,
    /// What the program is built for, which provides some of the
    /// libraries (see docs/39-freestanding.md).
    pub(crate) target: crate::Target,
    pub(crate) prelude: Option<usize>,
    /// Warnings about what's rewritten here: empty ranges.
    pub(crate) warnings: Vec<Warning>,
    /// Where each item is declared, and how far it's seen from there.
    decls: HashMap<Item, (usize, Level)>,
    /// Each name each `use` brings in, and how far resolving it has got:
    /// a later package's paths can go through an earlier one's `pub use`.
    leaves: Vec<Leaf>,
    states: Vec<State>,
}

/// A path written in the program, for resolving it and for what it may have
/// meant if it names nothing.
#[derive(Clone, Copy)]
pub(super) struct Asked<'a> {
    /// The module it's written in.
    pub(super) from: usize,
    pub(super) path: &'a [Ident],
    /// The namespace its last segment is looked up in, if only in one.
    pub(super) ns: Option<Ns>,
    /// Is it written whole, not as part of a `use` with a group, whose
    /// start is other paths' too?
    pub(super) alone: bool,
}

/// Which namespace a name is looked up in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Ns {
    Types,
    Values,
}

impl Ns {
    pub(super) fn other(self) -> Ns {
        match self {
            Ns::Types => Ns::Values,
            Ns::Values => Ns::Types,
        }
    }
}

impl Modules {
    /// Can a path written in module `from` name module `m`: is each module
    /// it's in seen from there, and its package one that `from`'s lists, or
    /// its own?
    pub(crate) fn nameable(&self, mut m: usize, from: usize) -> bool {
        while let Some(parent) = self.mods[m].parent {
            let (_, level) = self.decls[&Item::Mod(m)];
            if !self.visible(parent, level, from) {
                return false;
            }
            m = parent;
        }
        m == self.package_root(from)
            || self.package_named(from, &self.mods[m].path) == Some(m)
                && self.unlisted(from, m).is_none()
    }

    /// The binding of `name` in module `m`'s namespace `ns`, noting that
    /// its `use`, if it has one, is used.
    fn get(&self, m: usize, name: &str, ns: Ns) -> Option<&Binding> {
        let table = |m: usize| self.mods[m].names(ns);
        let b = table(m)
            .get(name)
            .or_else(|| table(self.prelude?).get(name))?;
        if let Some(i) = b.import {
            self.imports[i].used.set(true);
        }
        Some(b)
    }

    /// What type name `name` means at the level of module `m`: the struct
    /// or enum it's declared or imported as there, if it is.
    pub(crate) fn type_named(&self, m: usize, name: &str) -> Option<usize> {
        match self.get(m, name, Ns::Types)?.item {
            Item::Type(k) => Some(k),
            _ => None,
        }
    }

    /// What function name `name` means at the level of module `m`, if
    /// anything.
    pub(crate) fn fn_named(&self, m: usize, name: &str) -> Option<usize> {
        match self.get(m, name, Ns::Values)?.item {
            Item::Fn(i) => Some(i),
            _ => None,
        }
    }

    /// Is trait `symbol` in scope in module `m`: declared or imported
    /// there, or brought in by the prelude?
    pub(crate) fn trait_in_scope(&self, m: usize, symbol: &str) -> bool {
        self.trait_binding(m, symbol).is_some()
    }

    /// The binding that puts trait `symbol` in scope in module `m`, if any:
    /// its own, or else the prelude's.
    fn trait_binding(&self, m: usize, symbol: &str) -> Option<&Binding> {
        let of = |m: usize| {
            self.mods[m]
                .types
                .values()
                .find(|b| matches!(b.item, Item::Trait(k) if self.trait_symbols[k] == symbol))
        };
        of(m).or_else(|| of(self.prelude?))
    }

    /// Notes that trait `symbol` was used in module `m`: its `use`, if
    /// that's how it's in scope.
    pub(crate) fn use_trait(&self, m: usize, symbol: &str) {
        if let Some(i) = self.trait_binding(m, symbol).and_then(|b| b.import) {
            self.imports[i].used.set(true);
        }
    }

    /// The shortest path to trait `symbol` from module `m`, for a `use`
    /// that brings it in: its symbol from the crate root, which is a path
    /// from it, or else that after `crate::`.
    pub(crate) fn path_to_trait(&self, m: usize, symbol: &str) -> String {
        match m {
            _ if is_library_symbol(symbol) => symbol.to_string(),
            ROOT => symbol.to_string(),
            _ => format!("crate::{symbol}"),
        }
    }

    /// The path of the core library's public function `name`, if there's
    /// exactly one, in a module of its own that's public: `core::mem::swap`
    /// for `swap`.
    pub(crate) fn core_fn(&self, name: &str) -> Option<String> {
        let core = self.core?;
        let found: Vec<&Module> = self
            .mods
            .iter()
            .enumerate()
            .filter(|&(m, _)| m != core && self.in_core(m))
            .map(|(_, module)| module)
            .filter(|module| {
                module
                    .values
                    .get(name)
                    .is_some_and(|b| b.level == Level::Export && b.import.is_none())
            })
            .collect();
        match found[..] {
            [module] => Some(format!("{}{name}", module.prefix)),
            _ => None,
        }
    }

    /// The path of the public struct or enum `name`, or trait if it's
    /// `a_trait`, of a library built into the compiler, if there's exactly
    /// one, declared where it is: `alloc::boxed::Box` for `Box`, `std::Os`
    /// for `Os`, `core::fmt::Display` for `Display`.
    pub(crate) fn library_type_or_trait(&self, name: &str, a_trait: bool) -> Option<String> {
        let found: Vec<&Module> = (self.mods.iter().enumerate())
            .filter(|&(m, _)| self.in_library(m))
            .map(|(_, module)| module)
            .filter(|module| {
                module.types.get(name).is_some_and(|b| {
                    b.level == Level::Export
                        && b.import.is_none()
                        && match b.item {
                            Item::Type(_) => !a_trait,
                            Item::Trait(_) => a_trait,
                            _ => false,
                        }
                })
            })
            .collect();
        match found[..] {
            [module] => Some(format!("{}{name}", module.prefix)),
            _ => None,
        }
    }

    /// The root of the package module `m` is in: the crate root, or the
    /// core library's.
    pub(crate) fn package_root(&self, mut m: usize) -> usize {
        while let Some(p) = self.mods[m].parent {
            m = p;
        }
        m
    }

    /// Is module `m` in the core library?
    pub(crate) fn in_core(&self, m: usize) -> bool {
        Some(self.package_root(m)) == self.core
    }

    /// Is module `m` in a library built into the compiler, the core
    /// library or the alloc library?
    pub(crate) fn in_library(&self, m: usize) -> bool {
        self.libraries.contains(&self.package_root(m))
    }

    /// The root module of the library `name`, if it's one built in, as a
    /// path can start with: `core` or `alloc`.
    pub(crate) fn library(&self, name: &str) -> Option<usize> {
        (self.libraries.iter().copied()).find(|&m| self.mods[m].path == name)
    }

    /// The root module of the package called `name` where module `from`
    /// is, as a path there can start with: a library built in, or one its
    /// package's `t.toml` names. Not one of those's: what a package
    /// depends on is its own business.
    pub(crate) fn package_named(&self, from: usize, name: &str) -> Option<usize> {
        let deps = self.deps.get(&self.package_root(from));
        let dep = deps.and_then(|d| d.iter().find(|(n, _)| n == name));
        self.library(name).or(dep.map(|&(_, m)| m))
    }

    /// The names of the packages a path in module `from` can start with.
    pub(crate) fn packages_named(&self, from: usize) -> Vec<&str> {
        let deps = self
            .deps
            .get(&self.package_root(from))
            .into_iter()
            .flatten();
        let libraries = self.libraries.iter().filter(|&&l| self.nameable(l, from));
        (deps.map(|(name, _)| name.as_str()))
            .chain(libraries.map(|&l| self.mods[l].path.as_str()))
            .collect()
    }

    /// The library built in whose root is `root`, if it's one that a path
    /// in module `from` can't start with, as its package doesn't list it.
    pub(crate) fn unlisted(&self, from: usize, root: usize) -> Option<&str> {
        let name = self.mods[root].path.as_str();
        let listed = match self.uses.get(&self.package_root(from)) {
            Some(uses) => uses.iter().any(|u| u == name),
            None => true,
        };
        (self.libraries.contains(&root) && Some(root) != self.core && !listed).then_some(name)
    }

    /// Is `inner` module `outer` or in it?
    pub(crate) fn within(&self, inner: usize, outer: usize) -> bool {
        let mut m = Some(inner);
        while let Some(i) = m {
            if i == outer {
                return true;
            }
            m = self.mods[i].parent;
        }
        false
    }

    /// Can code in module `from` see something declared in module
    /// `module`, which is seen as far as `level`?
    pub(crate) fn visible(&self, module: usize, level: Level, from: usize) -> bool {
        match level {
            Level::Module => self.within(from, module),
            Level::Package => self.package_root(from) == self.package_root(module),
            Level::Export => true,
        }
    }

    /// Why something declared in `module`, seen as far as `level`, can't be
    /// seen somewhere, for messages: "is private to `a::b`", "isn't
    /// exported by `core`".
    pub(crate) fn hidden_by(&self, module: usize, level: Level) -> String {
        match level {
            Level::Module => format!("is private to {}", self.describe(module)),
            _ => format!("isn't exported by {}", self.describe_package(module)),
        }
    }

    /// Is module `m` in a package the program depends on?
    pub(crate) fn in_dependency(&self, m: usize) -> bool {
        let root = self.package_root(m);
        root != ROOT && !self.libraries.contains(&root)
    }

    /// The package module `m` is in, for messages: "`core`", "the crate".
    pub(crate) fn describe_package(&self, m: usize) -> String {
        match self.package_root(m) {
            ROOT => "the crate".into(),
            root => format!("`{}`", self.mods[root].path),
        }
    }

    /// `m` for messages: "`a::b`", or "the crate root".
    pub(crate) fn describe(&self, m: usize) -> String {
        match m {
            ROOT => "the crate root".into(),
            m => format!("`{}`", self.mods[m].path),
        }
    }

    /// Module `m`'s path as code would write it from anywhere: `crate`,
    /// `crate::a::b`, `core`, `alloc::list`.
    pub(crate) fn full_path(&self, m: usize) -> String {
        // A library's start with its name already, as a dependency's do.
        match (self.package_root(m) != ROOT, self.mods[m].path.as_str()) {
            (true, path) => path.to_string(),
            (false, "") => "crate".to_string(),
            (false, path) => format!("crate::{path}"),
        }
    }
}

/// The symbol of trait `t`: its name, after its module's path if it's not
/// at the crate root.
fn trait_symbol(mods: &[Module], t: &TraitDecl) -> String {
    format!("{}{}", mods[t.module].prefix, t.name.name)
}

/// Resolves the paths of the package of `prog` whose items come after
/// `from` (see `Counts`), rewriting them as the module docs say, in
/// `modules`, what resolving those before left. Theirs stay as they are.
pub(crate) fn resolve(
    prog: &mut Program,
    modules: &mut Modules,
    from: Counts,
) -> Result<(), Error> {
    let mut r = Resolver {
        m: std::mem::take(modules),
    };
    let result = r.package(prog, from);
    *modules = r.m;
    result
}

impl Resolver {
    fn package(&mut self, prog: &mut Program, from: Counts) -> Result<(), Error> {
        let r = self;
        for (i, m) in prog.mods.iter().enumerate().skip(r.m.mods.len()) {
            let (prefix, path) = match m.parent {
                None => (String::new(), String::new()),
                Some(p) => {
                    let path = match p {
                        ROOT => m.name.name.clone(),
                        p => format!("{}::{}", r.m.mods[p].path, m.name.name),
                    };
                    (format!("{path}::"), path)
                }
            };
            debug_assert_eq!(i, r.m.mods.len());
            // A library's root is a package's: no module is around it.
            let parent = match prog.is_package_root(i) {
                true => None,
                false => m.parent,
            };
            r.m.mods.push(Module {
                parent,
                prefix,
                path,
                ..Module::default()
            });
        }
        r.m.core = prog.core;
        r.m.libraries = prog.libraries.clone();
        r.m.deps = (prog.packages.iter())
            .map(|p| (p.root, p.deps.clone()))
            .collect();
        r.m.uses = (prog.packages.iter())
            .map(|p| (p.root, p.libraries.clone()))
            .chain(r.m.libraries.iter().map(|&l| {
                let uses = crate::load::library_uses(&r.m.mods[l].path);
                (l, uses.iter().map(|u| u.to_string()).collect())
            }))
            .collect();
        r.m.manifests = (prog.packages.iter())
            .filter_map(|p| Some((p.root, p.manifest.clone()?)))
            .collect();
        r.m.target = prog.target;
        r.declare(prog, from)?;
        r.imports(prog, from)?;
        if r.m.prelude.is_none() {
            r.m.prelude = prog
                .core
                .and_then(|c| match r.m.mods[c].types.get("prelude") {
                    Some(Binding {
                        item: Item::Mod(p), ..
                    }) => Some(*p),
                    _ => None,
                });
        }
        let symbols: Vec<String> = prog.traits[from.traits..]
            .iter()
            .map(|t| trait_symbol(&r.m.mods, t))
            .collect();
        r.m.ends = prog
            .mods
            .iter()
            .map(|m| match m.parent {
                None => m.span.end,
                Some(_) => m.span.end - 1,
            })
            .collect();
        r.m.trait_symbols.extend(symbols.iter().cloned());
        let all = r.m.trait_symbols.clone();
        let variants = prog
            .types
            .iter()
            .map(|d| match d {
                TypeDecl::Enum(d) => Some(
                    d.variants
                        .iter()
                        .map(|v| (v.name.name.clone(), v.fields.len()))
                        .collect(),
                ),
                TypeDecl::Struct(_) | TypeDecl::Alias(_) => None,
            })
            .collect();
        let mut w = Rewrite {
            r,
            symbols: &all,
            module: ROOT,
            params: Vec::new(),
            interface: None,
            next_id: prog.next_id,
            variants,
            in_pred: false,
            locals: Vec::new(),
        };
        let rewritten = w.program(prog, from);
        // What's rewritten stays rewritten, ids and all, even past an error.
        prog.next_id = w.next_id;
        rewritten?;
        for (t, symbol) in prog.traits[from.traits..].iter_mut().zip(symbols) {
            t.name.name = symbol;
        }
        r.exports_reachable(prog, from)
    }

    /// Checks that each item of the package that's exported can be named
    /// by other packages: that some path from its package's root reaches
    /// it through exported modules and `export use`s alone. So what a
    /// package exports is what's reachable that way, which is what its
    /// root says, and nothing exported is hidden where only its own
    /// modules see it (see docs/24-visibility.md).
    fn exports_reachable(&self, prog: &Program, from: Counts) -> Result<(), Error> {
        let mut items: Vec<(Item, usize, &Ident, &str)> = Vec::new();
        for (i, m) in prog.mods.iter().enumerate().skip(from.mods.max(1)) {
            if m.vis.is_export() && !prog.is_package_root(i) {
                let parent = m.parent.expect("not a root");
                items.push((Item::Mod(i), parent, &m.name, "module "));
            }
        }
        for (k, d) in prog.types.iter().enumerate().skip(from.types) {
            if d.vis().is_export() {
                items.push((Item::Type(k), d.module(), d.name(), ""));
            }
        }
        for (k, t) in prog.traits.iter().enumerate().skip(from.traits) {
            if t.vis.is_export() {
                items.push((Item::Trait(k), t.module, &t.name, "trait "));
            }
        }
        let fns = prog.all_fns().into_iter().enumerate().skip(from.all_fns);
        for (i, (f, parent, method)) in fns {
            if f.vis.is_export() && parent.is_none() && method.is_none() {
                items.push((Item::Fn(i), f.module, &f.name, ""));
            }
        }
        items.sort_by_key(|(_, _, name, _)| name.span.start);
        let mut reached: HashSet<Item> = HashSet::new();
        let mut done: HashSet<usize> = HashSet::new();
        for &(_, module, ..) in &items {
            let mut todo = vec![self.m.package_root(module)];
            while let Some(m) = todo.pop() {
                if !done.insert(m) {
                    continue;
                }
                let table = self.m.mods[m]
                    .types
                    .values()
                    .chain(self.m.mods[m].values.values());
                for b in table.filter(|b| b.level == Level::Export) {
                    reached.insert(b.item);
                    if let Item::Mod(inner) = b.item {
                        todo.push(inner);
                    }
                }
            }
        }
        let Some(&(_, module, name, what)) =
            items.iter().find(|(item, ..)| !reached.contains(item))
        else {
            return Ok(());
        };
        // The outermost module on the way that isn't exported.
        let mut hidden = module;
        let mut m = Some(module);
        while let Some(i) = m {
            if self.m.mods[i].parent.is_some() && !prog.mods[i].vis.is_export() {
                hidden = i;
            }
            m = self.m.mods[i].parent;
        }
        let hidden = self.m.mods[hidden]
            .path
            .rsplit("::")
            .next()
            .unwrap_or_default();
        Err(Error::ty(
            name.span,
            format!(
                "{what}`{}` is exported, but other packages can't name it: module `{hidden}` isn't \
                 exported, and no `export use` names it",
                name.name
            ),
        ))
    }
}

/// A name a `use` brings in, as written.
#[derive(Clone, Debug)]
struct Leaf {
    module: usize,
    path: Vec<Ident>,
    name: Ident,
    vis: Vis,
    decl: Span,
    /// `self` in a group, `a::{self}`: the leaf names module `a` (its
    /// `path`), and only that, in the types namespace. `name` is the
    /// `self` (or its `as`), named after `a`.
    module_only: bool,
}

/// How far resolving a `use` has got.
#[derive(Clone, Debug)]
enum State {
    Todo,
    Doing,
    /// What its path names, in each namespace.
    Done(Option<Binding>, Option<Binding>),
}

struct Resolver {
    m: Modules,
}

impl Resolver {
    /// Puts each item in its module's namespace.
    fn declare(&mut self, prog: &Program, from: Counts) -> Result<(), Error> {
        let mut items: Vec<(usize, &Ident, Level, Item, Ns)> = Vec::new();
        for (i, m) in prog.mods.iter().enumerate().skip(from.mods.max(1)) {
            // A library isn't a module of the crate root's.
            if prog.is_package_root(i) {
                continue;
            }
            let parent = m.parent.expect("not the crate root");
            // As a library's name can't be a module's (see `parser.rs`).
            let deps = self.m.deps.get(&self.m.package_root(parent));
            if deps.is_some_and(|d| d.iter().any(|(n, _)| *n == m.name.name)) {
                return Err(Error::syntax(
                    m.name.span,
                    format!(
                        "a module can't be called `{}`: that's the name of a package this one \
                         depends on",
                        m.name.name
                    ),
                ));
            }
            items.push((parent, &m.name, m.vis.level(), Item::Mod(i), Ns::Types));
        }
        self.m.enums.truncate(from.types);
        for d in &prog.types[from.types..] {
            let variants = match d {
                TypeDecl::Enum(d) => Some(d.variants.iter().map(|v| v.name.name.clone()).collect()),
                TypeDecl::Struct(_) | TypeDecl::Alias(_) => None,
            };
            self.m.enums.push((d.name().name.clone(), variants));
        }
        for (k, d) in prog.types.iter().enumerate().skip(from.types) {
            items.push((
                d.module(),
                d.name(),
                d.vis().level(),
                Item::Type(k),
                Ns::Types,
            ));
        }
        for (k, t) in prog.traits.iter().enumerate().skip(from.traits) {
            items.push((t.module, &t.name, t.vis.level(), Item::Trait(k), Ns::Types));
        }
        let fns = prog.all_fns().into_iter().enumerate().skip(from.all_fns);
        for (i, (f, ..)) in
            fns.filter(|(_, (_, parent, method))| parent.is_none() && method.is_none())
        {
            items.push((f.module, &f.name, f.vis.level(), Item::Fn(i), Ns::Values));
            if f.is_const() {
                self.m.consts.insert(i);
            }
            if f.is_static() {
                self.m.statics.insert(i);
            }
        }
        items.sort_by_key(|(_, name, ..)| name.span.start);
        for &(module, _, level, item, _) in &items {
            self.m.decls.insert(item, (module, level));
        }
        for (module, name, level, item, ns) in items {
            let binding = Binding {
                item,
                module,
                level,
                import: None,
            };
            let table = match ns {
                Ns::Types => &mut self.m.mods[module].types,
                Ns::Values => &mut self.m.mods[module].values,
            };
            if let Some(old) = table.insert(name.name.clone(), binding) {
                return Err(already(name, old.item, item));
            }
        }
        Ok(())
    }

    /// Resolves every `use`, then adds the names they bring in to their
    /// modules.
    fn imports(&mut self, prog: &Program, from: Counts) -> Result<(), Error> {
        let first = self.m.leaves.len();
        for u in &prog.uses[from.uses..] {
            for (path, name, module_only) in u.tree.leaves() {
                let mut name = name.clone();
                if module_only && name.name == "self" {
                    let last = path.last().expect("a group has a path before it");
                    name.name = last.name.clone();
                }
                self.m.leaves.push(Leaf {
                    module: u.module,
                    path: path.into_iter().cloned().collect(),
                    name,
                    vis: u.vis,
                    decl: u.span,
                    module_only,
                });
            }
        }
        self.m.states.resize(self.m.leaves.len(), State::Todo);
        for i in first..self.m.leaves.len() {
            self.leaf(i)?;
        }
        for (i, leaf) in self.m.leaves.iter().enumerate().skip(first) {
            let alone = self.m.leaves.iter().filter(|l| l.decl == leaf.decl).count() == 1;
            self.m.imports.push(Import {
                name: leaf.name.clone(),
                alone: alone.then_some(leaf.decl),
                level: leaf.vis.level(),
                used: Cell::new(false),
            });
            let State::Done(types, values) = &self.m.states[i] else {
                unreachable!("every `use` is resolved");
            };
            let items = [types, values].into_iter().flatten().map(|b| b.item);
            let last = leaf.path[leaf.path.len() - 1].clone();
            let items: Vec<Item> = items.collect();
            // `{self}` names the module too, where an editor points.
            if leaf.module_only {
                self.m.leaf_items.push((leaf.name.clone(), items.clone()));
            }
            self.m.leaf_items.push((last, items));
            for (target, ns) in [(types, Ns::Types), (values, Ns::Values)] {
                let Some(target) = target else {
                    continue;
                };
                let binding = Binding {
                    item: target.item,
                    module: leaf.module,
                    level: leaf.vis.level(),
                    import: Some(i),
                };
                let module = &mut self.m.mods[leaf.module];
                let table = match ns {
                    Ns::Types => &mut module.types,
                    Ns::Values => &mut module.values,
                };
                let name = &leaf.name;
                match table.get(&name.name) {
                    Some(old) if old.import.is_some() => {
                        return Err(Error::ty(
                            name.span,
                            format!("`{}` is imported twice", name.name),
                        ));
                    }
                    Some(_) => {
                        return Err(Error::ty(
                            name.span,
                            format!("`{}` is already defined in this module", name.name),
                        ));
                    }
                    None => {
                        table.insert(name.name.clone(), binding);
                    }
                }
            }
        }
        Ok(())
    }

    /// Resolves `use` leaf `i`, and those it goes through.
    fn leaf(&mut self, i: usize) -> Result<(Option<Binding>, Option<Binding>), Error> {
        match &self.m.states[i] {
            State::Done(t, v) => return Ok((t.clone(), v.clone())),
            State::Doing => {
                return Err(Error::ty(
                    self.m.leaves[i].decl,
                    "these imports go round in a circle: each needs another to say what it is",
                ));
            }
            State::Todo => {}
        }
        self.m.states[i] = State::Doing;
        let leaf = &self.m.leaves[i];
        let (from, path, module_only) = (leaf.module, leaf.path.clone(), leaf.module_only);
        let decl = leaf.decl;
        let alone = self.m.leaves.iter().filter(|l| l.decl == decl).count() == 1;
        let asked = Asked {
            from,
            path: &path,
            ns: None,
            alone,
        };
        let (last, init) = path.split_last().expect("a path has a segment");
        if module_only && matches!(last.name.as_str(), "crate" | "super" | "self") {
            let what = match last.name.as_str() {
                "crate" => "the crate root",
                "self" => "this module",
                _ => "the module around this one",
            };
            let written: Vec<&str> = path.iter().map(|s| s.name.as_str()).collect();
            return Err(Error::ty(
                self.m.leaves[i].name.span,
                format!(
                    "`use {}::{{self}}` would name {what}, which has no name to bring in",
                    written.join("::")
                ),
            ));
        }
        let module = match init.is_empty() {
            // `use name;` can only be of something in this module already,
            // which it would bring in again.
            true => {
                return Err(Error::ty(
                    last.span,
                    format!(
                        "`use {}` names nothing new; start the path with `crate::`, `super::` \
                         or `self::`, or a module",
                        last.name
                    ),
                ));
            }
            false => match self.enum_at(asked)? {
                Some(k) => return self.variant_leaf(i, k, last),
                None => self.modules(asked, init.len())?,
            },
        };
        if last.name == "self" {
            let written: Vec<&str> = init.iter().map(|s| s.name.as_str()).collect();
            return Err(Error::ty(
                last.span,
                format!(
                    "`self` can only start a path, or name the module of a `{{..}}` group of a \
                     `use`: `use {}::{{self}};`",
                    written.join("::")
                ),
            ));
        }
        if matches!(last.name.as_str(), "crate" | "super") {
            return Err(Error::ty(
                last.span,
                format!("`{}` can only start a path", last.name),
            ));
        }
        // `use crate::a;` in the crate root, where `a` is already: it would
        // find itself.
        if module == from && self.m.leaves[i].name.name == last.name {
            return Err(Error::ty(
                last.span,
                format!(
                    "`{}` is already a name in this module; `use` brings in names from \
                     elsewhere",
                    last.name
                ),
            ));
        }
        let types = self.lookup(module, &last.name, Ns::Types)?;
        let values = match module_only {
            true => None,
            false => self.lookup(module, &last.name, Ns::Values)?,
        };
        // `{self}` in a group names the module the group is in, or the
        // enum, whose variants the rest of the group are.
        let group_of = |b: &Binding| match b.item {
            Item::Mod(_) => true,
            Item::Type(k) => self.m.enums[k].1.is_some(),
            _ => false,
        };
        if module_only && !types.as_ref().is_some_and(group_of) {
            return Err(match types {
                Some(_) => Error::ty(
                    last.span,
                    format!("`{}` isn't a module or an enum", last.name),
                ),
                None => no_item(&self.m, asked, module, init.len()),
            });
        }
        let seen = |b: &Option<Binding>| {
            b.as_ref()
                .is_some_and(|b| self.m.visible(b.module, b.level, from))
        };
        let (types, values) = match (seen(&types), seen(&values)) {
            (true, true) => (types, values),
            (true, false) => (types, None),
            (false, true) => (None, values),
            (false, false) => {
                let Some(b) = types.as_ref().or(values.as_ref()) else {
                    return Err(no_item(&self.m, asked, module, init.len()));
                };
                return Err(private(&self.m, &last.name, b, last.span));
            }
        };
        let level = self.m.leaves[i].vis.level();
        let below = [&types, &values]
            .into_iter()
            .flatten()
            .find(|b| b.level < level);
        if let Some(b) = below {
            let message = match (level, b.level) {
                (Level::Export, Level::Package) => format!(
                    "`{}` isn't exported, so `export use` can't export it",
                    last.name
                ),
                (Level::Export, _) => format!(
                    "`{}` is private, so `export use` can't export it",
                    last.name
                ),
                _ => format!(
                    "`{}` is private, so `pub use` can't make it public",
                    last.name
                ),
            };
            return Err(Error::ty(last.span, message));
        }
        if let Some(Binding {
            item: Item::Variant(..),
            ..
        }) = &values
        {
            self.variant_name(i)?;
        }
        self.m.states[i] = State::Done(types.clone(), values.clone());
        Ok((types, values))
    }

    /// The enum that the start of `asked`, the path of a `use`, before its
    /// last segment, names, if it names one: then the last
    /// segment is one of its variants (step 45). Not if it names a module,
    /// or nothing, which `modules` says what's wrong with.
    fn enum_at(&mut self, asked: Asked) -> Result<Option<usize>, Error> {
        let (_, init) = asked.path.split_last().expect("a path has a segment");
        let (ty, before) = init.split_last().expect("it has another");
        if matches!(ty.name.as_str(), "crate" | "super" | "self") {
            return Ok(None);
        }
        let m = match before.is_empty() {
            true => asked.from,
            false => self.modules(asked, before.len())?,
        };
        let Some(b) = self.lookup(m, &ty.name, Ns::Types)? else {
            return Ok(None);
        };
        let Item::Type(k) = b.item else {
            return Ok(None);
        };
        if !before.is_empty() && !self.m.visible(b.module, b.level, asked.from) {
            return Err(private(&self.m, &ty.name, &b, ty.span));
        }
        match &self.m.enums[k].1 {
            Some(_) => {
                // For editors: the enum's name in the path names it.
                self.m.leaf_items.push((ty.clone(), vec![Item::Type(k)]));
                Ok(Some(k))
            }
            None => Err(Error::ty(
                ty.span,
                format!(
                    "`{}` is a struct: a `use` can bring in an enum's variants, not a struct's \
                     fields",
                    ty.name
                ),
            )),
        }
    }

    /// Resolves `use` leaf `i`, whose path ends in variant `last` of enum
    /// `k`: a name in the values namespace, seen as far as its enum is
    /// (lemma V4 of docs/45-variants.md).
    fn variant_leaf(
        &mut self,
        i: usize,
        k: usize,
        last: &Ident,
    ) -> Result<(Option<Binding>, Option<Binding>), Error> {
        let (name, variants) = &self.m.enums[k];
        let variants = variants.as_ref().expect("an enum");
        let Some(v) = variants.iter().position(|v| *v == last.name) else {
            let names = variants.iter().map(String::as_str);
            let e = Error::ty(
                last.span,
                format!("enum `{name}` has no variant `{}`", last.name),
            );
            return Err(Meant::or_not(
                Meant::nearest(&last.name, names, last.span),
                e,
            ));
        };
        if self.m.leaves[i].module_only {
            return Err(Error::ty(
                last.span,
                format!("`{}` isn't a module", last.name),
            ));
        }
        let (module, level) = self.m.decls[&Item::Type(k)];
        let leaf = &self.m.leaves[i];
        if leaf.vis.level() > level {
            let message = match leaf.vis.level() {
                Level::Export if level == Level::Package => format!(
                    "`{}` isn't exported, so `export use` can't export its variants",
                    name
                ),
                Level::Export => format!(
                    "`{}` is private, so `export use` can't export its variants",
                    name
                ),
                _ => format!(
                    "`{}` is private, so `pub use` can't make its variants public",
                    name
                ),
            };
            return Err(Error::ty(last.span, message));
        }
        self.variant_name(i)?;
        let values = Some(Binding {
            item: Item::Variant(k, v),
            module,
            level,
            import: None,
        });
        self.m.states[i] = State::Done(None, values.clone());
        Ok((None, values))
    }

    /// Checks the name `use` leaf `i` gives the variant it brings in:
    /// one that starts with an uppercase letter, so that it's a path in a
    /// pattern, not a new variable (lemma V3 of docs/45-variants.md).
    fn variant_name(&self, i: usize) -> Result<(), Error> {
        let name = &self.m.leaves[i].name;
        if crate::parser::starts_upper(&name.name) {
            return Ok(());
        }
        Err(Error::ty(
            name.span,
            format!(
                "a variant's name starts with an uppercase letter, so it can't be brought in as \
                 `{}`: in a pattern, that would be a new variable",
                name.name
            ),
        ))
    }

    /// The binding of `name` in module `m`, while `use`s are being resolved:
    /// an item declared there, or a `use` there, resolved now if it isn't
    /// yet.
    fn lookup(&mut self, m: usize, name: &str, ns: Ns) -> Result<Option<Binding>, Error> {
        let own = match ns {
            Ns::Types => self.m.mods[m].types.get(name),
            Ns::Values => self.m.mods[m].values.get(name),
        };
        if let Some(b) = own {
            return Ok(Some(b.clone()));
        }
        let leaves: Vec<usize> = (0..self.m.leaves.len())
            .filter(|&i| self.m.leaves[i].module == m && self.m.leaves[i].name.name == name)
            .collect();
        for i in leaves {
            let (types, values) = self.leaf(i)?;
            let target = match ns {
                Ns::Types => types,
                Ns::Values => values,
            };
            if let Some(t) = target {
                let level = self.m.leaves[i].vis.level();
                return Ok(Some(Binding {
                    item: t.item,
                    module: m,
                    level,
                    import: Some(i),
                }));
            }
        }
        Ok(None)
    }

    /// The module that the first `n` segments of `asked` name. Each after
    /// the first must be visible where it's written.
    fn modules(&mut self, asked: Asked, n: usize) -> Result<usize, Error> {
        let from = asked.from;
        let mut m = from;
        for (i, seg) in asked.path[..n].iter().enumerate() {
            m = match seg.name.as_str() {
                "crate" if i == 0 => self.m.package_root(from),
                "self" if i == 0 => from,
                "super" if i == 0 || asked.path[..i].iter().all(|s| s.name == "super") => {
                    match self.m.mods[m].parent {
                        Some(p) => p,
                        None => {
                            return Err(Error::ty(
                                seg.span,
                                "there's no module around this one: `super` at the crate root",
                            ));
                        }
                    }
                }
                "crate" | "self" | "super" => {
                    return Err(Error::ty(
                        seg.span,
                        format!("`{}` can only start a path", seg.name),
                    ));
                }
                name => {
                    let found = self.lookup(m, name, Ns::Types)?;
                    if found.is_none()
                        && i == 0
                        && let Some(library) = self.m.package_named(from, name)
                    {
                        if let Some(name) = self.m.unlisted(from, library) {
                            // Listing it wouldn't help: the target hasn't
                            // got it.
                            if !self.m.target.has(name) {
                                return Err(Error::ty(seg.span, self.m.target.lacks(name)));
                            }
                            let manifest = self.m.manifests.get(&self.m.package_root(from));
                            return Err(unlisted(name, seg.span, manifest));
                        }
                        m = library;
                        self.m.module_refs.push((seg.span, m));
                        continue;
                    }
                    let Some(b) = found else {
                        return Err(match i {
                            0 => Error::ty(seg.span, format!("unknown module `{name}`")),
                            _ => no_item(&self.m, asked, m, i),
                        });
                    };
                    if i > 0 && !self.m.visible(b.module, b.level, from) {
                        return Err(private(&self.m, name, &b, seg.span));
                    }
                    match b.item {
                        Item::Mod(inner) => {
                            if i == 0 {
                                self.m.module_refs.push((seg.span, inner));
                            }
                            inner
                        }
                        _ => {
                            return Err(Error::ty(seg.span, format!("`{name}` isn't a module")));
                        }
                    }
                }
            };
        }
        Ok(m)
    }
}

/// The error for `name` being declared twice in a module, as `old` and
/// then `new`.
fn already(name: &Ident, old: Item, new: Item) -> Error {
    let message = match (old, new) {
        (Item::Type(_), Item::Type(_)) => format!("type `{}` is already defined", name.name),
        (Item::Trait(_), Item::Trait(_)) => format!("trait `{}` is already defined", name.name),
        (Item::Type(_), Item::Trait(_)) => format!("`{}` is already the name of a type", name.name),
        _ => format!("`{}` is already defined", name.name),
    };
    Error::ty(name.span, message)
}

/// The error for a path at `at` starting with library `name`, which its
/// package doesn't list (see docs/35-libraries.md).
/// Its fix lists it, in `manifest`.
pub(crate) fn unlisted(name: &str, at: Span, manifest: Option<&crate::ast::Manifest>) -> Error {
    let mut e = Error::ty(
        at,
        format!("this package's `t.toml` doesn't list the `{name}` library in its `libraries`"),
    );
    // Only a package with a `t.toml` can be missing a library.
    if let Some(manifest) = manifest {
        let edit = match manifest.list {
            Some(list) if manifest.libraries == 0 => {
                crate::error::Edit::insert(list.end - 1, format!("\"{name}\""))
            }
            Some(list) => crate::error::Edit::insert(list.end - 1, format!(", \"{name}\"")),
            None => {
                crate::error::Edit::insert(manifest.start, format!("libraries = [\"{name}\"]\n\n"))
            }
        };
        e.fixes.push(Fix::new(
            format!("list `{name}` in `libraries`"),
            vec![edit],
        ));
    }
    e
}

/// The error for `asked`, whose first `i` segments name module `m`, which
/// has no item by the name of the next.
fn no_item(mods: &Modules, asked: Asked, m: usize, i: usize) -> Error {
    let name = &asked.path[i];
    // What's there by that name, where the other namespace's is wanted.
    if i + 1 == asked.path.len()
        && let Some(ns) = asked.ns
        && let Some(b) = mods.mods[m].names(ns.other()).get(&name.name)
        && mods.visible(b.module, b.level, asked.from)
    {
        let is = match b.item {
            Item::Mod(_) => "a module",
            Item::Type(_) => "a type",
            Item::Trait(_) => "a trait",
            Item::Fn(f) if mods.consts.contains(&f) => "a const",
            Item::Fn(_) => "a function",
            Item::Variant(..) => "a variant",
        };
        let wanted = match ns {
            Ns::Types => "a type",
            Ns::Values => "a value",
        };
        let what = format!("`{}` is {is}, not {wanted}", name.name);
        return Error::ty(name.span, what);
    }
    let what = match m {
        ROOT => "the crate root".to_string(),
        m => format!(
            "`{}`",
            mods.mods[m].path.rsplit("::").next().unwrap_or_default()
        ),
    };
    let e = Error::ty(name.span, format!("{what} has no item `{}`", name.name));
    Meant::or_not(mods.meant_item(asked, m, i), e)
}

/// The error for naming `name`, bound as `b`, at `at`, where it can't be
/// seen.
fn private(mods: &Modules, name: &str, b: &Binding, at: Span) -> Error {
    let what = match b.item {
        Item::Mod(_) => format!("module `{name}`"),
        _ => format!("`{name}`"),
    };
    Error::ty(at, format!("{what} {}", mods.hidden_by(b.module, b.level)))
}

/// The error for `export` at `at` on `member`, a field or method of type
/// `of`, which isn't exported: a member is seen no further than its type.
fn not_exported_member(kind: &str, member: &Ident, of: &Ident, at: Span) -> Error {
    Error::ty(
        at,
        format!(
            "{kind} `{}` can't be exported: `{}` isn't",
            member.name, of.name
        ),
    )
    .with_fix(Fix::new(
        "make it `pub`",
        vec![Edit {
            span: at,
            text: "pub".into(),
        }],
    ))
}

/// Rewrites a program's paths, as the module docs say.
struct Rewrite<'r> {
    r: &'r mut Resolver,
    /// The symbol of each trait.
    symbols: &'r [String],
    /// The module of what's being rewritten.
    module: usize,
    /// The type parameters in scope, innermost last: a name among them
    /// isn't a module.
    params: Vec<String>,
    /// While in the interface of a `pub` or `export` item, what to say of a
    /// type or trait in it that isn't seen as far: "`f` is public, but its
    /// signature names", and how far it's seen.
    interface: Option<(String, Level)>,
    /// `Program::next_id`, while the program is being rewritten: the nodes
    /// made here take ids from it.
    next_id: u32,
    /// The variants of each enum, by its index in `Program::types`, by name
    /// and how many fields each has; `None` for a struct or alias.
    variants: Vec<Option<Vec<(String, usize)>>>,
    /// In a refinement's predicate or an `ensures`, where `old(x)` is
    /// the logic's, not a call: only `x` is rewritten.
    in_pred: bool,
    /// The names of the nested functions of the blocks the walk is in,
    /// which come before what the module's namespace says.
    locals: Vec<String>,
}

impl Rewrite<'_> {
    /// An id for a node made here (see `NodeId`).
    fn id(&mut self) -> NodeId {
        self.next_id += 1;
        NodeId(self.next_id - 1)
    }

    fn program(&mut self, prog: &mut Program, from: Counts) -> Result<(), Error> {
        for d in &mut prog.types[from.types..] {
            self.module = d.module();
            self.type_decl(d)?;
        }
        for t in &mut prog.traits[from.traits..] {
            self.module = t.module;
            self.params.push("Self".into());
            let interface = interface_of(t.vis, &format!("trait `{}`", t.name.name), "it names");
            self.interface = interface.clone();
            for s in &mut t.supers {
                self.trait_ref(s)?;
            }
            for a in &mut t.assoc {
                for b in &mut a.bounds {
                    self.trait_ref(b)?;
                }
            }
            self.interface = None;
            for m in &mut t.methods {
                self.function(&mut m.decl, interface.clone())?;
            }
            for l in &mut t.laws {
                self.function(&mut l.decl, interface.clone())?;
            }
            self.params.pop();
        }
        for d in &mut prog.impls[from.impls..] {
            self.module = d.module;
            let params = d.generics.types.len() + 1;
            self.params
                .extend(d.generics.types.iter().map(|p| p.name.clone()));
            self.params.push("Self".into());
            if let Some(t) = &mut d.trait_name {
                self.trait_ref(t)?;
            }
            self.discard_when(d)?;
            // Not `open_effects`: an impl's open bound is a type's (lemma O6
            // of docs/104-open-fn-bounds.md).
            self.generics(&mut d.generics)?;
            self.ty(&mut d.self_ty)?;
            for a in &mut d.assoc {
                self.ty(&mut a.ty)?;
            }
            // What its associated effects are, and the bound each atom of
            // one hangs on, `panic unless I: BoundedIterator`.
            for t in d.effects.iter_mut().flat_map(|e| e.effects.types_mut()) {
                self.ty(t)?;
            }
            for e in &mut d.effects {
                self.effect_traits(&mut e.effects)?;
            }
            for item in d
                .effects
                .iter_mut()
                .flat_map(|e| e.effects.items.iter_mut())
            {
                if let Some(g) = &mut item.unless {
                    self.ty(&mut g.subject)?;
                    self.bound(&mut g.bound)?;
                }
            }
            if d.trait_name.is_none()
                && let Some(at) = d.methods.iter().find_map(|f| match f.vis {
                    Vis::Export(at) => Some((at, &f.name)),
                    _ => None,
                })
                && let TypeExprKind::Named(ty, _) = &d.self_ty.kind
            {
                let item = match self.r.m.paths.get(&d.self_ty.id) {
                    Some(&item) => Some(item),
                    None => self.r.m.get(self.module, ty, Ns::Types).map(|b| b.item),
                };
                if let Some(item @ Item::Type(_)) = item
                    && self.r.m.decls[&item].1 != Level::Export
                {
                    let ty = Ident {
                        name: ty.rsplit("::").next().unwrap_or(ty).to_string(),
                        span: d.self_ty.span,
                        id: d.self_ty.id,
                    };
                    return Err(not_exported_member("method", at.1, &ty, at.0));
                }
            }
            for f in &mut d.methods {
                let interface = signature(f, d.trait_name.is_none());
                self.function(f, interface)?;
            }
            self.params.truncate(self.params.len() - params);
        }
        for f in &mut prog.fns[from.fns..] {
            self.module = f.module;
            let interface = signature(f, true);
            self.function(f, interface)?;
        }
        Ok(())
    }

    /// What path `name`, written in the current module, names in `ns`: the
    /// module its start names, and the binding of its last segment there.
    fn path(&mut self, name: &Ident, ns: Ns) -> Result<Binding, Error> {
        let segs = segments(name);
        let (last, init) = segs.split_last().expect("a path has a segment");
        let from = self.module;
        let asked = Asked {
            from,
            path: &segs,
            ns: Some(ns),
            alone: true,
        };
        let m = self.r.modules(asked, init.len())?;
        let b = match self.r.m.get(m, &last.name, ns) {
            Some(b) => b.clone(),
            None => return Err(no_item(&self.r.m, asked, m, init.len())),
        };
        if !self.r.m.visible(b.module, b.level, from) {
            return Err(private(&self.r.m, &last.name, &b, name.span));
        }
        Ok(b)
    }

    /// Does `name`, a path in the current module, name a module? Not if
    /// it's a type parameter, or isn't a module in the types namespace.
    fn is_module(&mut self, name: &Ident) -> Result<bool, Error> {
        let segs = segments(name);
        let first = &segs[0].name;
        if self.params.contains(first) {
            return Ok(false);
        }
        if matches!(first.as_str(), "crate" | "super" | "self") {
            return Ok(true);
        }
        let Some(b) = self.r.m.get(self.module, first, Ns::Types) else {
            if self.r.m.package_named(self.module, first).is_none() {
                return Ok(false);
            }
            return match segs.len() {
                1 => Ok(true),
                _ => Ok(matches!(self.path(name, Ns::Types)?.item, Item::Mod(_))),
            };
        };
        if !matches!(b.item, Item::Mod(_)) {
            return Ok(false);
        }
        match segs.len() {
            1 => Ok(true),
            _ => Ok(matches!(self.path(name, Ns::Types)?.item, Item::Mod(_))),
        }
    }

    /// Checks that `item`, written as `name` at `at`, can be in the
    /// interface being walked, if it's a `pub` or `export` item's: that
    /// it's seen as far (lemma M5 of docs/06d-modules.md). Otherwise code
    /// that can use the item couldn't write down what it takes or gives.
    fn exposed(&self, item: Item, name: &str, at: Span) -> Result<(), Error> {
        let Some((interface, want)) = &self.interface else {
            return Ok(());
        };
        let (module, level) = self.r.m.decls[&item];
        if level >= *want {
            return Ok(());
        }
        let name = name.rsplit("::").next().unwrap_or(name);
        let why = match level {
            Level::Module => format!("which is private to {}", self.r.m.describe(module)),
            _ => "which isn't exported".to_string(),
        };
        Err(Error::ty(at, format!("{interface} `{name}`, {why}")))
    }

    /// `impl Discard for { v: T | p } { fn discard(self) { .. } }`, impl
    /// `d` once its trait is a symbol: an impl of `DiscardWhen` for `T`,
    /// whose `discard`'s `self` has the refinement, `self: { v: Self | p
    /// }`, which no program can write. So its body is checked knowing `p`
    /// of `self`, and each drop that calls it must prove `p` of what it
    /// drops, as a call would (lemma W1 of docs/80-discard-when.md). Only
    /// `Discard` can be implemented for a refined type: any other trait's
    /// impl is for every value of its type, as an inherent impl's methods
    /// are.
    fn discard_when(&mut self, d: &mut ImplDecl) -> Result<(), Error> {
        let TypeExprKind::Refined(..) = &d.self_ty.kind else {
            return Ok(());
        };
        let Some(t) = d
            .trait_name
            .as_mut()
            .filter(|t| t.name == crate::traits::DISCARD)
        else {
            return Err(Error::ty(
                d.self_ty.span,
                "only `Discard` can be implemented for a refined type, for the values its \
                 refinement holds of: an impl of any other trait is for every value of its type",
            ));
        };
        t.name = crate::traits::DISCARD_WHEN.into();
        let span = d.self_ty.span;
        let refined = std::mem::replace(
            &mut d.self_ty,
            TypeExpr {
                kind: TypeExprKind::Unit,
                span,
                id: NodeId(0),
            },
        );
        let TypeExprKind::Refined(binder, base, pred) = refined.kind else {
            unreachable!("matched above")
        };
        d.self_ty = *base;
        if let TypeExprKind::Refined(..) = d.self_ty.kind {
            return Err(Error::ty(
                d.self_ty.span,
                "an impl of `Discard` for a refined type has one refinement: say both in one, \
                 with `&&`",
            ));
        }
        let receiver = (d.methods.iter_mut())
            .filter(|f| f.name.name == "discard")
            .flat_map(|f| f.params.first_mut())
            .find(|p| p.name.name == "self" && matches!(&p.ty.kind, TypeExprKind::Named(n, a) if n == "Self" && a.is_empty()));
        if let Some(p) = receiver {
            let at = p.ty.span;
            let base = std::mem::replace(
                &mut p.ty,
                TypeExpr {
                    kind: TypeExprKind::Unit,
                    span: at,
                    id: NodeId(0),
                },
            );
            p.ty = TypeExpr {
                kind: TypeExprKind::Refined(binder, Box::new(base), pred),
                span: at,
                id: self.id(),
            };
        }
        Ok(())
    }

    /// A reference to a trait, which from here on names it by its symbol.
    fn trait_ref(&mut self, name: &mut Ident) -> Result<(), Error> {
        if name.name.contains("::") {
            let b = self.path(name, Ns::Types)?;
            match b.item {
                Item::Trait(k) => {
                    self.exposed(b.item, &name.name, name.span)?;
                    name.name = self.symbols[k].clone();
                }
                _ => {
                    return Err(Error::ty(
                        name.span,
                        format!("`{}` isn't a trait", name.name),
                    ));
                }
            }
            return Ok(());
        }
        if let Some(b) = self.r.m.get(self.module, &name.name, Ns::Types)
            && let Item::Trait(k) = b.item
        {
            self.exposed(b.item, &name.name, name.span)?;
            name.name = self.symbols[k].clone();
        }
        Ok(())
    }

    /// A path to a struct or enum, written as `name`: noted, if it's
    /// written with a `::`.
    fn type_path(&mut self, name: &Ident) -> Result<(), Error> {
        if !name.name.contains("::") {
            // A type parameter, or `i64`, or a local type, or one of the
            // module's: only the last can be private, and only it can be
            // in the interface of an item of the module.
            if !self.params.contains(&name.name)
                && let Some(b) = self.r.m.get(self.module, &name.name, Ns::Types)
                && let Item::Type(_) = b.item
            {
                self.exposed(b.item, &name.name, name.span)?;
            }
            return Ok(());
        }
        let b = self.path(name, Ns::Types)?;
        match b.item {
            Item::Type(_) => {
                self.exposed(b.item, &name.name, name.span)?;
                self.r.m.paths.insert(name.id, b.item);
                Ok(())
            }
            _ => Err(Error::ty(
                name.span,
                format!("`{}` isn't a struct or enum", name.name),
            )),
        }
    }

    /// The const item a type written `name`, with no arguments, names, if
    /// it isn't a type: then it's a length (see `Modules::lengths`).
    fn const_length(&mut self, name: &Ident) -> Result<Option<usize>, Error> {
        if self.params.contains(&name.name) {
            return Ok(None);
        }
        let found = match name.name.contains("::") {
            false => match self.r.m.get(self.module, &name.name, Ns::Types) {
                Some(_) => None,
                None => self.r.m.get(self.module, &name.name, Ns::Values).cloned(),
            },
            true => match self.path(name, Ns::Types) {
                Ok(_) => None,
                Err(_) => self.path(name, Ns::Values).ok(),
            },
        };
        match found {
            Some(b)
                if let Item::Fn(i) = b.item
                    && self.r.m.consts.contains(&i) =>
            {
                self.exposed(b.item, &name.name, name.span)?;
                Ok(Some(i))
            }
            _ => Ok(None),
        }
    }

    fn type_decl(&mut self, d: &mut TypeDecl) -> Result<(), Error> {
        let n = d.type_params().len();
        self.params
            .extend(d.type_params().iter().map(|p| p.name.clone()));
        let d_vis = d.vis();
        let interface = match self.interface {
            None => interface_of(d_vis, &format!("`{}`", d.name().name), "it names"),
            Some(_) => None,
        };
        self.interface = interface.clone();
        let derives = match d {
            TypeDecl::Struct(s) => {
                self.generics(&mut s.generics)?;
                for f in &mut s.fields {
                    if let (Vis::Export(at), false) = (f.vis, d_vis.is_export()) {
                        return Err(not_exported_member("field", &f.name, &s.name, at));
                    }
                    // A field is seen no further than its struct.
                    let vis = match interface {
                        Some(_) if f.vis.level() > d_vis.level() => d_vis,
                        Some(_) => f.vis,
                        None => Vis::Private,
                    };
                    let field = format!("field `{}`", f.name.name);
                    self.interface = interface_of(vis, &field, "its type names");
                    self.ty(&mut f.ty)?;
                }
                self.interface = interface;
                &mut s.derives
            }
            TypeDecl::Enum(e) => {
                self.generics(&mut e.generics)?;
                for t in e.variants.iter_mut().flat_map(|v| &mut v.fields) {
                    self.ty(t)?;
                }
                &mut e.derives
            }
            TypeDecl::Alias(a) => {
                self.generics(&mut a.generics)?;
                // Whoever can name it can name what it stands for.
                if interface.is_some() {
                    let what = format!("`{}`", a.name.name);
                    self.interface = interface_of(d_vis, &what, "what it stands for names");
                }
                self.ty(&mut a.ty)?;
                self.interface = None;
                self.params.truncate(self.params.len() - n);
                return Ok(());
            }
        };
        // Each derived trait by its symbol: only core's seven can be, and a
        // name without a path is one of them, whatever's in scope, so
        // deriving needs no import (lemma F4 of docs/43.1-formatting.md).
        for name in derives.iter_mut().flat_map(|d| &mut d.names) {
            let written = name.name.clone();
            if let Some(symbol) = DERIVABLE
                .iter()
                .find(|s| s.rsplit("::").next() == Some(written.as_str()))
            {
                name.name = symbol.to_string();
                continue;
            }
            let a_trait = written.contains("::")
                || matches!(
                    self.r.m.get(self.module, &written, Ns::Types),
                    Some(Binding {
                        item: Item::Trait(_),
                        ..
                    })
                );
            if a_trait {
                self.trait_ref(name)?;
            }
            if !DERIVABLE.contains(&name.name.as_str()) {
                let message = match !a_trait {
                    true => format!(
                        "can't derive `{written}`; only `Copy`, `Debug`, `Discard`, `Eq`, `Ord`, \
                         `Send` and `Sync` can be derived"
                    ),
                    false => format!(
                        "only `core`'s `Copy`, `Debug`, `Discard`, `Eq`, `Ord`, `Send` and `Sync` \
                         can be derived, and `{written}` here is `{}`",
                        match is_library_symbol(&name.name) {
                            true => name.name.clone(),
                            false => format!("crate::{}", name.name),
                        }
                    ),
                };
                return Err(Error::ty(name.span, message));
            }
        }
        for w in derives.iter_mut().flat_map(|d| &mut d.wheres).flatten() {
            for (_, items) in &mut w.bounds {
                for b in items {
                    self.bound(b)?;
                }
            }
        }
        self.interface = None;
        self.params.truncate(self.params.len() - n);
        Ok(())
    }

    fn generics(&mut self, g: &mut Generics) -> Result<(), Error> {
        for (_, items) in &mut g.bounds {
            for b in items {
                if !b.name.name.starts_with('\'') {
                    self.bound(b)?;
                }
            }
        }
        for (subject, items) in &mut g.wheres {
            self.ty(subject)?;
            for b in items {
                if !b.name.name.starts_with('\'') {
                    self.bound(b)?;
                }
            }
        }
        Ok(())
    }

    /// Each `Fn` bound of a function's or a method's that says no `with`
    /// leaves what its calls do open: it gets an effect
    /// parameter of its own, `F::e`, which its calls have, as if `effect
    /// F::e` and `with F::e` were written. So each use decides it by what
    /// its argument's calls do, as it does a written one, and what's
    /// inferred and checked of it is what is of any (lemma O1 of
    /// docs/104-open-fn-bounds.md). Its name can't be written, as no
    /// parameter's can have `::` in it: `F::e` written is the projection
    /// `<F as FnOnce>::e`, which is what `F`'s bound says its calls do, so
    /// it (see `check::traits::bounds`'s `written_calls`).
    ///
    /// Not a type's: a struct can't have effect parameters, and its bound
    /// with no `with` says nothing of its calls' effects (lemma O4). Nor an
    /// impl's, whose copies are made for each type, not each effect
    /// argument: one effect parameter decided where it's used could be
    /// more there than what the type's calls do in the copy (lemma O6).
    fn open_effects(&mut self, g: &mut Generics) {
        let mut open: Vec<(String, Span)> = Vec::new();
        let subjects = (g.bounds.iter_mut())
            .map(|(p, items)| (p.name.clone(), items))
            .chain(g.wheres.iter_mut().map(|(t, items)| (t.to_string(), items)));
        for (subject, items) in subjects {
            for b in items.iter_mut() {
                if b.sig.is_none() || b.effects.is_some() {
                    continue;
                }
                let name = format!("{subject}::e");
                let span = b.span;
                let item = Effect {
                    kind: EffectKind::Named(Ident {
                        name: name.clone(),
                        span,
                        id: self.id(),
                    }),
                    span,
                    id: self.id(),
                    unless: None,
                    cond: None,
                };
                b.effects = Some(EffectSet {
                    items: vec![item],
                    span,
                    with: true,
                });
                // Said twice, `F: Fn() + FnMut()`, it's one parameter, and
                // the checker says it's said twice.
                if !open.iter().any(|(n, _)| *n == name) {
                    open.push((name, span));
                }
            }
        }
        for (name, span) in open {
            let id = self.id();
            g.types.push(Ident { name, span, id });
            g.effects.push(id);
        }
    }

    fn bound(&mut self, b: &mut BoundItem) -> Result<(), Error> {
        self.trait_ref(&mut b.name)?;
        for a in &mut b.assoc {
            match &mut a.kind {
                AssocBoundKind::Bounds(traits) => {
                    for t in traits {
                        self.trait_ref(t)?;
                    }
                }
                AssocBoundKind::Effects(e) => self.effect_traits(e)?,
                AssocBoundKind::Eq(_) => {}
            }
        }
        if let Some(e) = &mut b.effects {
            self.effect_traits(e)?;
        }
        for t in b.types_mut() {
            self.ty(t)?;
        }
        Ok(())
    }

    /// The traits the associated effects in `e` are written of:
    /// `Iterator` in `<Enumerate<I> as Iterator>::e`.
    fn effect_traits(&mut self, e: &mut EffectSet) -> Result<(), Error> {
        for tr in e.traits_mut() {
            self.trait_ref(tr)?;
        }
        Ok(())
    }

    /// Function `f`, whose signature is part of an interface if
    /// `interface` says what to say of a type in it that isn't seen as far.
    fn function(
        &mut self,
        f: &mut FnDecl,
        interface: Option<(String, Level)>,
    ) -> Result<(), Error> {
        let n = f.generics.types.len();
        self.params
            .extend(f.generics.types.iter().map(|p| p.name.clone()));
        let outer = std::mem::replace(&mut self.interface, interface);
        self.generics(&mut f.generics)?;
        self.open_effects(&mut f.generics);
        for p in &mut f.params {
            self.ty(&mut p.ty)?;
        }
        self.ty(&mut f.ret)?;
        for e in f
            .ensures
            .iter_mut()
            .chain(f.ends.iter_mut().flat_map(|e| &mut e.by))
        {
            self.pred(e)?;
        }
        // The types in its effects: `<Enumerate<I> as Iterator>::e` names
        // a type, which may be another module's.
        for t in f.effects.iter_mut().flat_map(EffectSet::types_mut) {
            self.ty(t)?;
        }
        if let Some(e) = &mut f.effects {
            self.effect_traits(e)?;
        }
        for item in (f.effects.iter_mut()).flat_map(|s| s.items.iter_mut()) {
            if let Some(c) = &mut item.cond {
                self.pred(c)?;
            }
            if let Some(g) = &mut item.unless {
                self.ty(&mut g.subject)?;
                self.bound(&mut g.bound)?;
            }
        }
        self.interface = None;
        self.expr(std::sync::Arc::make_mut(&mut f.body))?;
        self.interface = outer;
        self.params.truncate(self.params.len() - n);
        Ok(())
    }

    fn ty(&mut self, t: &mut TypeExpr) -> Result<(), Error> {
        match &mut t.kind {
            TypeExprKind::Refined(_, base, pred) => {
                self.ty(base)?;
                self.pred(pred)?;
            }
            TypeExprKind::Named(name, args) => {
                for a in args.iter_mut() {
                    self.ty(a)?;
                }
                let plain = args.is_empty();
                let name = Ident {
                    name: name.clone(),
                    span: t.span,
                    id: t.id,
                };
                match plain {
                    true if let Some(i) = self.const_length(&name)? => {
                        self.r.m.lengths.insert(name.id, (i, name.span));
                    }
                    _ => self.type_path(&name)?,
                }
            }
            TypeExprKind::Unit | TypeExprKind::Never | TypeExprKind::Lifetime(_) => {}
            TypeExprKind::Fn(params, ret, effects) => {
                for p in params {
                    self.ty(p)?;
                }
                self.ty(ret)?;
                for t in effects.iter_mut().flat_map(EffectSet::types_mut) {
                    self.ty(t)?;
                }
                if let Some(e) = effects {
                    self.effect_traits(e)?;
                }
            }
            TypeExprKind::Ref(_, _, inner) | TypeExprKind::Slice(inner) => self.ty(inner)?,
            TypeExprKind::Array(inner, n) => {
                self.ty(inner)?;
                self.ty(n)?;
            }
            TypeExprKind::Tuple(ts) => {
                for t in ts {
                    self.ty(t)?;
                }
            }
            TypeExprKind::Nat(_) => {}
            TypeExprKind::Proj(..) => {
                // `a::Point`, read as a projection, if `a` is a module.
                if let Some(path) = plain_path(t)
                    && self.is_module(&first_segment(&path))?
                {
                    // `m::SIZE`, a const as a length.
                    if let Some(i) = self.const_length(&path)? {
                        self.r.m.lengths.insert(t.id, (i, t.span));
                        t.kind = TypeExprKind::Named(path.name, Vec::new());
                        return Ok(());
                    }
                    let b = self.path(&path, Ns::Types)?;
                    if !matches!(b.item, Item::Type(_)) {
                        return Err(Error::ty(
                            path.span,
                            format!("`{}` isn't a struct or enum", path.name),
                        ));
                    }
                    self.r.m.paths.insert(t.id, b.item);
                    t.kind = TypeExprKind::Named(path.name, Vec::new());
                    return Ok(());
                }
                let TypeExprKind::Proj(inner, tr, _) = &mut t.kind else {
                    unreachable!("matched above");
                };
                self.ty(inner)?;
                if let Some(tr) = tr {
                    self.trait_ref(tr)?;
                }
            }
            TypeExprKind::Impl(bounds) => {
                for b in bounds {
                    self.bound(b)?;
                }
            }
        }
        Ok(())
    }

    /// Predicate `e`, of a refinement or an `ensures`.
    fn pred(&mut self, e: &mut Expr) -> Result<(), Error> {
        let outer = std::mem::replace(&mut self.in_pred, true);
        let r = self.expr(e);
        self.in_pred = outer;
        r
    }

    fn expr(&mut self, e: &mut Expr) -> Result<(), Error> {
        if self.in_pred
            && let ExprKind::Call(callee, args) = &mut e.kind
            && let ExprKind::Var(name, targs) = &callee.kind
            && name == "old"
            && targs.is_empty()
            && args.len() == 1
        {
            return self.expr(&mut args[0]);
        }
        if let ExprKind::By(call) = &e.kind {
            only_a_call(call)?;
        }
        if let ExprKind::Block(stmts, tail) = &mut e.kind
            && let Some(i) = stmts
                .iter()
                .position(|s| matches!(s, Stmt::Let { els: Some(_), .. }))
        {
            // What its pattern names decides its `else` (`else_pattern`).
            if let Stmt::Let { pat, .. } = &mut stmts[i] {
                self.pattern(pat)?;
            }
            self.let_else(stmts, tail, i, e.span);
        }
        if let ExprKind::IfLet(c, ..) | ExprKind::WhileLet(_, c, ..) = &mut e.kind {
            for cond in &mut c.conds {
                if let Cond::Let(l) = cond {
                    self.pattern(&mut l.pat)?;
                }
            }
        }
        if let ExprKind::As(_, t) = &mut e.kind {
            self.ty(t)?;
        }
        // The bound a clause of an invariant hangs on.
        if let ExprKind::Where(_, g) = &mut e.kind {
            self.ty(&mut g.subject)?;
            self.bound(&mut g.bound)?;
        }
        // A loop's invariant names what any expression can, and
        // `old(x)`, as a predicate does: what a parameter was at the call. A
        // `while let`'s goes onto the `loop` it's rewritten as, and is seen
        // there; a `for`'s is seen with its other parts, below.
        if let ExprKind::While(_, _, Some(inv), _) | ExprKind::Loop(_, Some(inv), _) = &mut e.kind {
            self.pred(inv)?;
        }
        match &mut e.kind {
            ExprKind::IfLet(..) => {
                let ExprKind::IfLet(c, then, els) = std::mem::replace(&mut e.kind, ExprKind::Unit)
                else {
                    unreachable!("matched above");
                };
                e.kind = self.if_chain(*c, *then, els.map(|e| *e), e.span);
                return self.expr(e);
            }
            ExprKind::WhileLet(label, _, _, body) => {
                no_break_value(body, "`while let`", label.as_ref().map(|l| &l.name.name), 0)?;
                let ExprKind::WhileLet(label, c, inv, body) =
                    std::mem::replace(&mut e.kind, ExprKind::Unit)
                else {
                    unreachable!("matched above");
                };
                e.kind = self.while_let(label, *c, inv, *body, e.span);
                return self.expr(e);
            }
            ExprKind::For(f) => {
                self.pattern(&mut f.pat)?;
                self.expr(&mut f.iter)?;
                if let Some(inv) = &mut f.invariant {
                    self.pred(inv)?;
                }
                self.expr(&mut f.body)?;
                no_break_value(&f.body, "`for`", f.label.as_ref().map(|l| &l.name.name), 0)?;
                let ExprKind::For(f) = std::mem::replace(&mut e.kind, ExprKind::Unit) else {
                    unreachable!("matched above");
                };
                e.kind = self.for_loop(*f, e.span);
                return Ok(());
            }
            ExprKind::Index(x, i, ..) => {
                self.expr(x)?;
                self.expr(i)?;
                let ExprKind::Index(x, i, brackets, written) =
                    std::mem::replace(&mut e.kind, ExprKind::Unit)
                else {
                    unreachable!("matched above");
                };
                // `*x.index(i)`, the method named where the `[` is, by no
                // text of its own.
                let method = Ident {
                    name: (if written { "index_mut" } else { "index" }).into(),
                    span: Span::new(brackets.start, brackets.start),
                    id: self.id(),
                };
                let call = Expr {
                    kind: ExprKind::MethodCall(x, method, Vec::new(), vec![*i]),
                    span: e.span,
                    id: self.id(),
                };
                e.kind = ExprKind::Unary(UnOp::Deref, Box::new(call));
                return Ok(());
            }
            ExprKind::Try(x, _) => {
                self.expr(x)?;
                let ExprKind::Try(x, q) = std::mem::replace(&mut e.kind, ExprKind::Unit) else {
                    unreachable!("matched above");
                };
                e.kind = self.try_expr(*x, q);
                return Ok(());
            }
            ExprKind::Format(pieces) => {
                let own = !self.r.m.in_library(self.module);
                for p in pieces.iter_mut() {
                    if let FmtPiece::Hole { value, span, .. } = p {
                        if own {
                            self.r.m.holes.push(value.span);
                            if !is_place(value) {
                                self.r.m.warnings.push(Warning {
                                    notes: Vec::new(),
                                    lint: Lint::FormatHoleExpressions,
                                    span: *span,
                                    message: "this hole holds more than a name or a field of \
                                              one; work it out in a `let` first"
                                        .to_string(),
                                    fixes: Vec::new(),
                                });
                            }
                        }
                        self.expr(value)?;
                    }
                }
                let ExprKind::Format(pieces) = std::mem::replace(&mut e.kind, ExprKind::Unit)
                else {
                    unreachable!("matched above");
                };
                e.kind = self.format(pieces, e.span);
                return Ok(());
            }
            ExprKind::Range(l, r, inclusive) => {
                self.expr(l)?;
                self.expr(r)?;
                if let (Some(a), Some(b)) = (constant(l), constant(r))
                    && a > b
                    && !self.r.m.in_library(self.module)
                {
                    self.r.m.warnings.push(Warning {
                        notes: Vec::new(),
                        lint: Lint::EmptyRanges,
                        span: e.span,
                        message: format!(
                            "this range is empty: `{a}` is after `{b}`, so it never yields \
                             anything"
                        ),
                        fixes: Vec::new(),
                    });
                }
                let range = if *inclusive {
                    "RangeInclusive"
                } else {
                    "Range"
                };
                let ExprKind::Range(l, r, _) = std::mem::replace(&mut e.kind, ExprKind::Unit)
                else {
                    unreachable!("matched above");
                };
                // `core::ops::Range::new(l, r)`, or `RangeInclusive`'s, its
                // type named where it can't be by any other path: just
                // after `l`.
                let ty = Ident {
                    name: format!("core::ops::{range}"),
                    span: Span::new(l.span.end, l.span.end),
                    id: self.id(),
                };
                self.r.m.paths.insert(ty.id, self.core_item("ops", range));
                let new = Ident {
                    name: "new".into(),
                    span: Span::new(r.span.start, r.span.start),
                    id: self.id(),
                };
                e.kind = ExprKind::Variant(ty, Vec::new(), new, vec![*l, *r], true);
                return Ok(());
            }
            ExprKind::Var(name, targs) => {
                for t in targs.iter_mut() {
                    self.ty(t)?;
                }
                if let Some((k, v)) = self.variant_named(name) {
                    let member = self.member(k, v, e.span);
                    no_variant_targs(&member, targs, &self.r.m.enums[k].0)?;
                    e.kind = self.variant_expr(k, v, member, Vec::new(), false);
                    return Ok(());
                }
                if name.contains("::") {
                    let name = Ident {
                        name: name.clone(),
                        span: e.span,
                        id: e.id,
                    };
                    let b = self.path(&name, Ns::Values)?;
                    self.r.m.paths.insert(e.id, b.item);
                }
            }
            ExprKind::Call(callee, args)
                if let ExprKind::Var(name, targs) = &callee.kind
                    && let Some((k, v)) = self.variant_named(name) =>
            {
                let member = self.member(k, v, callee.span);
                no_variant_targs(&member, targs, &self.r.m.enums[k].0)?;
                for a in args.iter_mut() {
                    self.expr(a)?;
                }
                let args = std::mem::take(args);
                e.kind = self.variant_expr(k, v, member, args, true);
                return Ok(());
            }
            ExprKind::Variant(ty, targs, member, args, parens) => {
                for t in targs.iter_mut() {
                    self.ty(t)?;
                }
                for a in args.iter_mut() {
                    self.expr(a)?;
                }
                // Made here, already resolved.
                if self.r.m.paths.contains_key(&ty.id) {
                    return Ok(());
                }
                if self.is_module(ty)? {
                    // `a::f(1)`: a function in a module, not a variant.
                    if let Some(t) = targs.first() {
                        return Err(Error::ty(
                            t.span,
                            "a module has no type arguments; they go after the function",
                        ));
                    }
                    let path = Ident {
                        name: format!("{}::{}", ty.name, member.name),
                        span: ty.span.to(member.span),
                        id: self.id(),
                    };
                    let b = self.path(&path, Ns::Values)?;
                    // `lights::Red`: a variant a module brings in.
                    if let Item::Variant(k, v) = b.item {
                        let member = self.member(k, v, member.span);
                        let args = std::mem::take(args);
                        e.kind = self.variant_expr(k, v, member, args, *parens);
                        return Ok(());
                    }
                    let var = Expr {
                        kind: ExprKind::Var(path.name, Vec::new()),
                        span: path.span,
                        id: self.id(),
                    };
                    // Without `(..)`, it's this expression that's the path.
                    let named = if *parens { var.id } else { e.id };
                    self.r.m.paths.insert(named, b.item);
                    e.kind = match parens {
                        true => ExprKind::Call(Box::new(var), std::mem::take(args)),
                        false => var.kind,
                    };
                    return Ok(());
                }
                if ty.name.contains("::") {
                    let b = self.path(ty, Ns::Types)?;
                    match b.item {
                        Item::Type(_) => {
                            self.r.m.paths.insert(ty.id, b.item);
                        }
                        Item::Trait(k) => ty.name = self.symbols[k].clone(),
                        _ => {}
                    }
                } else if let Some(b) = self.r.m.get(self.module, &ty.name, Ns::Types)
                    && let Item::Trait(k) = b.item
                {
                    ty.name = self.symbols[k].clone();
                }
                return Ok(());
            }
            ExprKind::StructLit(ty, targs, _) => {
                for t in targs.iter_mut() {
                    self.ty(t)?;
                }
                self.type_path(&ty.clone())?;
            }
            ExprKind::MethodCall(_, _, targs, _) => {
                for t in targs.iter_mut() {
                    self.ty(t)?;
                }
            }
            ExprKind::Block(stmts, _) => {
                let outer = self.locals.len();
                for s in stmts.iter() {
                    if let Stmt::Fn(f) = s {
                        self.locals.push(f.name.name.clone());
                    }
                }
                let walked = self.block(e);
                self.locals.truncate(outer);
                return walked;
            }
            ExprKind::Match(_, arms) => {
                for a in arms.iter_mut() {
                    self.pattern(&mut a.pat)?;
                    for cond in a.guard.iter_mut().flat_map(|g| &mut g.conds) {
                        if let Cond::Let(l) = cond {
                            self.pattern(&mut l.pat)?;
                        }
                    }
                }
            }
            ExprKind::Lambda(l) => {
                let l = std::sync::Arc::make_mut(l);
                for p in &mut l.params {
                    if let Some(t) = &mut p.ty {
                        self.ty(t)?;
                    }
                }
                if let Some(t) = &mut l.ret {
                    self.ty(t)?;
                }
                self.param_patterns(l);
            }
            _ => {}
        }
        for c in children_mut(e) {
            self.expr(c)?;
        }
        Ok(())
    }

    /// Block `e`, in the scope of its nested functions.
    fn block(&mut self, e: &mut Expr) -> Result<(), Error> {
        if let ExprKind::Block(stmts, _) = &mut e.kind {
            for s in stmts.iter_mut() {
                match s {
                    Stmt::Let { pat, ty, .. } => {
                        self.pattern(pat)?;
                        if let Some(t) = ty {
                            self.ty(t)?;
                        }
                    }
                    Stmt::Fn(f) => self.function(f, None)?,
                    Stmt::Type(d) => self.type_decl(d)?,
                    Stmt::Expr(_) | Stmt::BlockLike(_) => {}
                }
            }
        }
        for c in children_mut(e) {
            self.expr(c)?;
        }
        Ok(())
    }

    /// The variant an expression `name`, with no `::`, names: one that
    /// starts with an uppercase letter, which no variable's can (lemma V2
    /// of docs/45-variants.md), and isn't a type or const parameter's or a
    /// nested function's, which come first.
    fn variant_named(&self, name: &str) -> Option<(usize, usize)> {
        if !crate::parser::starts_upper(name)
            || name.contains("::")
            || self.params.iter().any(|p| p == name)
            || self.locals.iter().any(|l| l == name)
        {
            return None;
        }
        match self.r.m.get(self.module, name, Ns::Values)?.item {
            Item::Variant(k, v) => Some((k, v)),
            _ => None,
        }
    }

    /// The name of enum `k`'s type, where `member`, one of its variants,
    /// is written by itself: a path from anywhere, its node saying which
    /// enum it is, so it can be named where it isn't in scope.
    fn enum_ident(&mut self, k: usize, at: Span) -> Ident {
        let module = self.r.m.decls[&Item::Type(k)].0;
        let ty = Ident {
            name: format!("{}::{}", self.r.m.full_path(module), self.r.m.enums[k].0),
            span: Span::new(at.start, at.start),
            id: self.id(),
        };
        self.r.m.paths.insert(ty.id, Item::Type(k));
        ty
    }

    /// Variant `v` of enum `k`, named where it's written at `at`: by its
    /// own name, which an `as` may have written another way.
    fn member(&mut self, k: usize, v: usize, at: Span) -> Ident {
        let variants = self.r.m.enums[k].1.as_ref().expect("an enum");
        Ident {
            name: variants[v].clone(),
            span: at,
            id: self.id(),
        }
    }

    /// Variant `v` of enum `k`, written as `member`, as an expression:
    /// with `args` if it's written with `(..)` (`parens`).
    fn variant_expr(
        &mut self,
        k: usize,
        v: usize,
        member: Ident,
        args: Vec<Expr>,
        parens: bool,
    ) -> ExprKind {
        debug_assert_eq!(
            self.r.m.enums[k].1.as_ref().map(|vs| &vs[v]),
            Some(&member.name)
        );
        let ty = self.enum_ident(k, member.span);
        ExprKind::Variant(ty, Vec::new(), member, args, parens)
    }

    /// What format string `f"..."`, its `pieces`, at `span`, means (lemma
    /// F2 of docs/43.1-formatting.md): its pieces, each a `Display`, one
    /// after another, by `core::fmt::cat`, as in
    ///
    /// ```text
    /// f"x = {x}, p = {p.y:?}"
    /// core::fmt::cat("x = ", core::fmt::cat(core::fmt::display(&x),
    ///     core::fmt::cat(", p = ", core::fmt::debug(&p.y))))
    /// ```
    ///
    /// A hole `{x}` borrows the place it names, which must be `Display`,
    /// and `{x:?}` one that must be `Debug`: the call of `display` or
    /// `debug` is the hole, which is where an error about it is. The
    /// library's functions are named by their symbols, so the program's
    /// own names don't change what it means, and it needs no import.
    fn format(&mut self, pieces: Vec<FmtPiece>, span: Span) -> ExprKind {
        let at = Span::new(span.start, span.start);
        let call = |cx: &mut Self, f: &str, args: Vec<Expr>, span: Span| {
            // A hole's call is named where the hole is, so that what's
            // wrong with it is there; `cat`'s, where the whole string is.
            let named = span;
            cx.made_at(named, Made::Format);
            cx.r.m.formats.insert(named);
            let callee = Expr {
                kind: ExprKind::Var(format!("core::fmt::{f}"), Vec::new()),
                span: named,
                id: cx.id(),
            };
            let item = cx.core_value("fmt", f);
            cx.r.m.paths.insert(callee.id, item);
            Expr {
                kind: ExprKind::Call(Box::new(callee), args),
                span,
                id: cx.id(),
            }
        };
        let mut parts: Vec<Expr> = Vec::new();
        for p in pieces {
            parts.push(match p {
                FmtPiece::Text(t) => Expr {
                    kind: ExprKind::Str(t),
                    span: at,
                    id: self.id(),
                },
                FmtPiece::Hole {
                    value,
                    spec,
                    width,
                    span,
                } => {
                    let borrow = Expr {
                        span: value.span,
                        kind: ExprKind::Unary(UnOp::Ref, Box::new(value)),
                        id: self.id(),
                    };
                    let usize = |cx: &mut Self, n: usize| Expr {
                        kind: ExprKind::Int(n as u64, Some(crate::types::IntTy::Usize)),
                        span: at,
                        id: cx.id(),
                    };
                    let inner = match spec.kind {
                        FmtKind::Display => call(self, "display", vec![borrow], span),
                        FmtKind::Debug => call(self, "debug", vec![borrow], span),
                        // `core::fmt::hex(&x, 8usize)`.
                        FmtKind::Hex(n) => {
                            let n = usize(self, n);
                            call(self, "hex", vec![borrow, n], span)
                        }
                        // `core::fmt::dec(&x, 5usize)`.
                        FmtKind::Dec(n) => {
                            let n = usize(self, n);
                            call(self, "dec", vec![borrow, n], span)
                        }
                        // `core::fmt::fixed(&x, 3usize)`.
                        FmtKind::Fixed(n) => {
                            let n = usize(self, n);
                            call(self, "fixed", vec![borrow, n], span)
                        }
                    };
                    // `core::fmt::pad(inner, 8usize, ' ', core::fmt::Align::Right)`,
                    // its width a variable's for `{x:>w$}`.
                    match spec.pad {
                        None => inner,
                        Some(pad) => {
                            let pad = *pad;
                            let width = match (pad.width, width) {
                                (FmtWidth::Lit(n), _) => usize(self, n),
                                (FmtWidth::Var(_), Some(w)) => *w,
                                (FmtWidth::Var(w), None) => unreachable!("width `{w}` was parsed"),
                            };
                            let fill = Expr {
                                kind: ExprKind::Char(pad.fill.unwrap_or(' ')),
                                span: at,
                                id: self.id(),
                            };
                            let align = self.align(pad.align, at);
                            call(self, "pad", vec![inner, width, fill, align], span)
                        }
                    }
                }
            });
        }
        let Some(mut whole) = parts.pop() else {
            return ExprKind::Str(String::new());
        };
        while let Some(p) = parts.pop() {
            whole = call(self, "cat", vec![p, whole], span);
        }
        whole.kind
    }

    /// `core::fmt::Align::Left`, `Center` or `Right`, as `align` says, at
    /// `at`.
    fn align(&mut self, align: FmtAlign, at: Span) -> Expr {
        let ty_id = self.id();
        let item = self.core_item("fmt", "Align");
        self.r.m.paths.insert(ty_id, item);
        let member = match align {
            FmtAlign::Left => "Left",
            FmtAlign::Center => "Center",
            FmtAlign::Right => "Right",
        };
        let ty = Ident {
            name: "core::fmt::Align".into(),
            span: at,
            id: ty_id,
        };
        let member = Ident {
            name: member.into(),
            span: at,
            id: self.id(),
        };
        Expr {
            kind: ExprKind::Variant(ty, Vec::new(), member, Vec::new(), false),
            span: at,
            id: self.id(),
        }
    }

    /// Value `name` of the core library's module `module`, which it has.
    fn core_value(&self, module: &str, name: &str) -> Item {
        let core = self.r.m.core.expect("the core library is loaded");
        let Some(Binding {
            item: Item::Mod(m), ..
        }) = self.r.m.mods[core].types.get(module)
        else {
            unreachable!("the core library has a module `{module}`");
        };
        self.r.m.mods[*m].values[name].item
    }

    /// Item `name` of the core library's module `module`, which it has.
    fn core_item(&self, module: &str, name: &str) -> Item {
        let core = self.r.m.core.expect("the core library is loaded");
        let Some(Binding {
            item: Item::Mod(m), ..
        }) = self.r.m.mods[core].types.get(module)
        else {
            unreachable!("the core library has a module `{module}`");
        };
        self.r.m.mods[*m].types[name].item
    }

    /// What `for pat in iter { body }`, `f`, at `span`, means (lemma C4):
    ///
    /// ```text
    /// match iter {
    ///     mut it => loop {
    ///         match core::iter::Iterator::next(&mut it) {
    ///             core::option::Option::Some(pat) => body,
    ///             core::option::Option::None => break,
    ///         }
    ///     },
    /// }
    /// ```
    ///
    /// with the `for`'s label and invariant on the `loop`, and `it` the
    /// name the `for` gives its iterator (`for x in it: e`), in scope in
    /// the invariant and the body, or else a name no program can write
    /// (lemma N1 of docs/84-counting.md). So `it` is thrown away when the loop ends,
    /// which it can only be if it's `Discard`, and each value `pat` binds is
    /// the body's to use up, by the rules for any variable. `iter` is a
    /// `match`'s scrutinee, not a `let`'s initializer, so its temporaries
    /// (a const's value, a call's result that `.iter()` borrows) go at the
    /// end of the statement the `for` is in, after the loop and after `it`
    /// (lemma F1 of docs/42-patterns-and-loops.md). Nothing about a `for`
    /// needs a rule of its own.
    ///
    /// Each node made here gets an id of its own, which is what the checker
    /// files what it learns about it by. Its span is only where messages
    /// and editors point: one in the `for` or `in`. The variable's is the
    /// iterator's, where an error about it should be.
    /// `|(a, b)| body` is `|p| { let (a, b) = p; body }`, `p` the name the
    /// parser gave the parameter, which no program can write (D4 of
    /// docs/58-tuples.md). The `let`s are walked with the body, after.
    fn param_patterns(&mut self, l: &mut Lambda) {
        let mut lets = Vec::new();
        for p in &mut l.params {
            let Some(pat) = p.pat.take() else {
                continue;
            };
            self.r.m.closure_params.insert(pat.id);
            let at = Span::new(pat.span.start, pat.span.start);
            let init = Expr {
                kind: ExprKind::Var(p.name.name.clone(), Vec::new()),
                span: at,
                id: self.id(),
            };
            lets.push(Stmt::Let {
                pat,
                ty: None,
                init: Some(Box::new(init)),
                els: None,
                span: at,
            });
        }
        if lets.is_empty() {
            return;
        }
        let span = l.body.span;
        let unit = Expr {
            kind: ExprKind::Unit,
            span,
            id: self.id(),
        };
        let body = std::mem::replace(&mut l.body, unit);
        l.body = Expr {
            kind: ExprKind::Block(lets, Some(Box::new(body))),
            span,
            id: self.id(),
        };
    }

    fn for_loop(&mut self, f: ForLoop, span: Span) -> ExprKind {
        let k = f.label.as_ref().map_or(span.start, |l| l.head.end);
        let i = f.in_span.start;
        let at = Span::new;
        // The iterator's variable: the name the `for` gives it, or one no
        // program can write.
        let (name, name_span) = match &f.name {
            Some(n) => (n.name.clone(), n.span),
            None => (FOR_ITERATOR.to_string(), f.iter.span),
        };
        let it = || ExprKind::Var(name.clone(), Vec::new());
        let iter_span = f.iter.span;
        let bind = Pattern {
            kind: PatternKind::Bind(name.clone(), true),
            span: name_span,
            id: self.id(),
        };
        self.r.m.for_iterators.insert(bind.id);
        if let Some(n) = &f.name
            && f.pat.binds().contains(&n.name)
        {
            self.r.m.warnings.push(super::lints::shadowed_iterator(n));
        }
        // A name the program gave the iterator isn't written here: an
        // empty span keeps editors from seeing it (`info::unwritten`).
        let named = usize::from(f.name.is_none());
        let borrow = Expr {
            kind: ExprKind::Unary(
                UnOp::RefMut,
                Box::new(Expr {
                    kind: it(),
                    span: at(i + 1, i + 1 + named),
                    id: self.id(),
                }),
            ),
            span: at(i, i + 1),
            id: self.id(),
        };
        let iterator = &self.symbols[match self.core_item("iter", "Iterator") {
            Item::Trait(k) => k,
            _ => unreachable!("`core::iter::Iterator` is a trait"),
        }];
        let next = Expr {
            kind: ExprKind::Variant(
                Ident {
                    name: iterator.clone(),
                    span: at(k + 2, k + 2),
                    id: self.id(),
                },
                Vec::new(),
                // Where an error about it is: `x` isn't an iterator.
                Ident {
                    name: "next".into(),
                    span: at(iter_span.start, iter_span.start),
                    id: self.id(),
                },
                vec![borrow],
                true,
            ),
            span: at(k, iter_span.end),
            id: self.id(),
        };
        let option = self.core_item("option", "Option");
        let mut variant = |name: &str, pats: Vec<Pattern>, ty: Span, member: Span, span: Span| {
            let ty_id = self.id();
            self.r.m.paths.insert(ty_id, option);
            Pattern {
                kind: PatternKind::Variant(
                    Ident {
                        name: "core::option::Option".into(),
                        span: ty,
                        id: ty_id,
                    },
                    Vec::new(),
                    Ident {
                        name: name.into(),
                        span: member,
                        id: self.id(),
                    },
                    pats,
                ),
                span,
                id: self.id(),
            }
        };
        let some = variant(
            "Some",
            vec![f.pat],
            at(k, k),
            at(k + 3, k + 3),
            at(k, k + 1),
        );
        let none = variant(
            "None",
            Vec::new(),
            at(k + 1, k + 1),
            at(i, i),
            at(k + 1, k + 2),
        );
        let arms = vec![
            Arm {
                pat: some,
                guard: None,
                body: f.body,
            },
            Arm {
                pat: none,
                guard: None,
                body: Expr {
                    kind: ExprKind::Break(None, None),
                    span: at(k + 2, k + 2),
                    id: self.id(),
                },
            },
        ];
        let step = Expr {
            kind: ExprKind::Match(Box::new(next), arms),
            span: at(k, k + 2),
            id: self.id(),
        };
        self.r.m.for_steps.insert(step.id);
        let body = Expr {
            kind: ExprKind::Block(vec![Stmt::BlockLike(step)], None),
            span: at(k + 1, k + 2),
            id: self.id(),
        };
        let looped = Expr {
            kind: ExprKind::Loop(f.label, f.invariant, Box::new(body)),
            span: at(k, k + 3),
            id: self.id(),
        };
        // `core::iter::IntoIterator::into_iter(iter)`, at the head: where
        // an error about it is, `iter` can't be iterated.
        let into = &self.symbols[match self.core_item("iter", "IntoIterator") {
            Item::Trait(k) => k,
            _ => unreachable!("`core::iter::IntoIterator` is a trait"),
        }];
        let head_id = self.id();
        self.r.m.for_heads.insert(head_id);
        let head = Expr {
            kind: ExprKind::Variant(
                Ident {
                    name: into.clone(),
                    span: at(iter_span.start, iter_span.start),
                    id: self.id(),
                },
                Vec::new(),
                Ident {
                    name: "into_iter".into(),
                    span: at(iter_span.start, iter_span.start),
                    id: self.id(),
                },
                vec![f.iter],
                true,
            ),
            span: iter_span,
            id: head_id,
        };
        ExprKind::Match(
            Box::new(head),
            vec![Arm {
                pat: bind,
                guard: None,
                body: looped,
            }],
        )
    }

    /// What `x?`, with its `?` at `q`, means (lemma Q1):
    ///
    /// ```text
    /// match core::ops::Try::branch(x) {
    ///     core::ops::ControlFlow::Continue(v) => v,
    ///     core::ops::ControlFlow::Break(r) => return core::ops::Try::from_residual(r),
    /// }
    /// ```
    ///
    /// with `v` and `r` a name no program can write, and the library's items
    /// named by their symbols, so a program's own `Try` doesn't change it.
    /// The calls are at the `?`, which is where an error about them is: what
    /// `x` is (`branch`), or what the function returns (`from_residual`).
    /// Checks that no other rewrite's nodes are at `span`, where one of
    /// kind `kind` is about to say its are (see `Modules::tries`).
    fn made_at(&self, span: Span, kind: Made) {
        let m = &self.r.m;
        let taken = [
            (Made::Try, m.tries.contains(&span)),
            (Made::Format, m.formats.contains(&span)),
            (Made::Else, m.elses.contains_key(&span)),
        ];
        debug_assert!(
            taken.iter().all(|&(k, at)| k == kind || !at),
            "two rewrites at {span:?}"
        );
    }

    fn try_expr(&mut self, x: Expr, q: Span) -> ExprKind {
        // The names it's made of are at an empty span, at the `?`: where
        // errors about them are, and as names the program doesn't have, with
        // nothing to show or rename (`info::unwritten`).
        let at = Span::new(q.start, q.start);
        self.made_at(at, Made::Try);
        self.r.m.tries.insert(at);
        let try_trait = &self.symbols[match self.core_item("ops", "Try") {
            Item::Trait(k) => k,
            _ => unreachable!("`core::ops::Try` is a trait"),
        }]
        .clone();
        let call = |cx: &mut Self, method: &str, arg: Expr| {
            let name = Ident {
                name: method.into(),
                span: at,
                id: cx.id(),
            };
            Expr {
                kind: ExprKind::Variant(
                    Ident {
                        name: try_trait.clone(),
                        span: at,
                        id: cx.id(),
                    },
                    Vec::new(),
                    name,
                    vec![arg],
                    true,
                ),
                span: q,
                id: cx.id(),
            }
        };
        let var = |cx: &mut Self| Expr {
            kind: ExprKind::Var(TRY_VALUE.into(), Vec::new()),
            span: at,
            id: cx.id(),
        };
        let branch = call(self, "branch", x);
        let control_flow = self.core_item("ops", "ControlFlow");
        let arm = |cx: &mut Self, variant: &str, body: Expr| {
            let ty_id = cx.id();
            cx.r.m.paths.insert(ty_id, control_flow);
            let bind = Pattern {
                kind: PatternKind::Bind(TRY_VALUE.into(), false),
                span: at,
                id: cx.id(),
            };
            let pat = Pattern {
                kind: PatternKind::Variant(
                    Ident {
                        name: "core::ops::ControlFlow".into(),
                        span: at,
                        id: ty_id,
                    },
                    Vec::new(),
                    Ident {
                        name: variant.into(),
                        span: at,
                        id: cx.id(),
                    },
                    vec![bind],
                ),
                span: q,
                id: cx.id(),
            };
            Arm {
                pat,
                guard: None,
                body,
            }
        };
        let value = var(self);
        let go_on = arm(self, "Continue", value);
        let residual = var(self);
        let from_residual = call(self, "from_residual", residual);
        let stop = Expr {
            kind: ExprKind::Return(Some(Box::new(from_residual))),
            span: q,
            id: self.id(),
        };
        let stop = arm(self, "Break", stop);
        ExprKind::Match(Box::new(branch), vec![go_on, stop])
    }

    /// What `if let pat = x { then } else { els }` means (lemma L1 of
    /// step 28), and `while let` and `let .. else` too, as `of` says:
    ///
    /// ```text
    /// match x {
    ///     pat => then,
    ///     other => els,
    /// }
    /// ```
    ///
    /// where `other` matches what `pat` doesn't (`Rewrite::else_pattern`).
    /// Nothing about them needs a rule of its own. The made-up pattern is
    /// where the `let` is, which is where errors about it are, in terms of
    /// what was written (`Modules::elses`).
    /// What `if c1 && .. && cn { then } else { els }`, at `span`, means
    /// (lemma L3 of docs/100-patterns.md): each condition in turn, the
    /// next only where it holds, and `then` where they all do. A `let`
    /// alone is `if_let`'s. With no `else`, every condition that doesn't
    /// hold gives `()`:
    ///
    /// ```text
    /// match x {               // c1 is `let pat = x`
    ///     pat => if c2 { then },
    ///     other => (),
    /// }
    /// ```
    ///
    /// With one, `els` is written once, after them, so a chain of `else
    /// if`s doesn't grow with its length, and what `then` gives is taken
    /// out to it by an `Option`:
    ///
    /// ```text
    /// match (match x { pat => if c2 { Some(then) } else { None }, other => None }) {
    ///     Some(v) => v,
    ///     None => els,
    /// }
    /// ```
    ///
    /// `then` is where every condition holds, which is all the
    /// refinement checker knows there, and `els` where one doesn't, which
    /// it knows nothing of.
    fn if_chain(&mut self, c: Chain, then: Expr, els: Option<Expr>, span: Span) -> ExprKind {
        let of = ElseOf::IfLet(els.is_some());
        let end = Span::new(then.span.end, then.span.end);
        if let [Cond::Let(_)] = &c.conds[..] {
            let Some(Cond::Let(l)) = c.conds.into_iter().next() else {
                unreachable!("matched above");
            };
            let els = els.unwrap_or_else(|| Expr {
                kind: ExprKind::Unit,
                span: end,
                id: self.id(),
            });
            return self.if_let(l, then, els, of);
        }
        self.chain_lets(&c);
        let Some(els) = els else {
            let unit = |cx: &mut Self| {
                Some(Expr {
                    kind: ExprKind::Unit,
                    span: end,
                    id: cx.id(),
                })
            };
            return self
                .nested(c.conds, then, span, &mut |cx| unit(cx), of)
                .kind;
        };
        let at = Span::new(then.span.start, then.span.start);
        let (option, some, none) = self.option_variants();
        let then_span = then.span;
        let member = self.member(option, some, at);
        let some_then = Expr {
            kind: self.variant_expr(option, some, member, vec![then], true),
            span: then_span,
            id: self.id(),
        };
        let mut stop = |cx: &mut Self| {
            let member = cx.member(option, none, at);
            Some(Expr {
                kind: cx.variant_expr(option, none, member, Vec::new(), false),
                span: at,
                id: cx.id(),
            })
        };
        let inner = self.nested(c.conds, some_then, span, &mut stop, of);
        let bind = Pattern {
            kind: PatternKind::Bind(CHAIN_VALUE.into(), false),
            span: at,
            id: self.id(),
        };
        let some_ty = self.enum_ident(option, at);
        let some_member = self.member(option, some, at);
        let none_ty = self.enum_ident(option, at);
        let none_member = self.member(option, none, at);
        let arms = vec![
            Arm {
                pat: Pattern {
                    kind: PatternKind::Variant(some_ty, Vec::new(), some_member, vec![bind]),
                    span: at,
                    id: self.id(),
                },
                guard: None,
                body: Expr {
                    kind: ExprKind::Var(CHAIN_VALUE.into(), Vec::new()),
                    span: at,
                    id: self.id(),
                },
            },
            Arm {
                pat: Pattern {
                    kind: PatternKind::Variant(none_ty, Vec::new(), none_member, Vec::new()),
                    span: at,
                    id: self.id(),
                },
                guard: None,
                body: els,
            },
        ];
        ExprKind::Match(Box::new(inner), arms)
    }

    /// `conds` each in turn around `then`, each with what `stop` makes
    /// where it doesn't hold (no `else` at all, for a `bool`, if `None`):
    /// a `let` as `if_let` has it, as `of` says, and a `bool` as an `if`.
    /// The outermost is at `span`, each inner one from its condition on.
    fn nested(
        &mut self,
        conds: Vec<Cond>,
        then: Expr,
        span: Span,
        stop: &mut dyn FnMut(&mut Self) -> Option<Expr>,
        of: ElseOf,
    ) -> Expr {
        let end = then.span.end;
        let mut body = then;
        for (i, cond) in conds.into_iter().enumerate().rev() {
            let start = match &cond {
                Cond::Let(l) => l.let_span.start,
                Cond::Bool(b) => b.span.start,
            };
            let at = if i == 0 { span } else { Span::new(start, end) };
            let kind = match cond {
                Cond::Let(l) => {
                    let els = stop(self).unwrap_or_else(|| Expr {
                        kind: ExprKind::Unit,
                        span: Span::new(end, end),
                        id: self.id(),
                    });
                    self.if_let(l, body, els, of)
                }
                Cond::Bool(b) => {
                    ExprKind::If(Box::new(b), Box::new(body), stop(self).map(Box::new))
                }
            };
            body = Expr {
                kind,
                span: at,
                id: self.id(),
            };
        }
        body
    }

    /// Notes where each `let` of chain `c` is among its conditions.
    fn chain_lets(&mut self, c: &Chain) {
        let last = c.conds.len() - 1;
        for (i, cond) in c.conds.iter().enumerate() {
            if let Cond::Let(l) = cond {
                let at = match i {
                    0 => ChainAt::First,
                    _ if i == last => ChainAt::Last,
                    _ => ChainAt::Between,
                };
                self.r.m.chain_lets.insert(l.let_span, at);
            }
        }
    }

    /// `core::option::Option`, and its variants `Some` and `None`.
    fn option_variants(&self) -> (usize, usize, usize) {
        let Item::Type(k) = self.core_item("option", "Option") else {
            unreachable!("`core::option::Option` is a type");
        };
        let variants = self.r.m.enums[k].1.as_ref().expect("an enum");
        let at = |name: &str| variants.iter().position(|v| v == name).expect("a variant");
        (k, at("Some"), at("None"))
    }

    fn if_let(&mut self, c: LetCond, then: Expr, els: Expr, of: ElseOf) -> ExprKind {
        let at = c.let_span;
        self.made_at(at, Made::Else);
        self.r.m.elses.entry(at).or_insert(of);
        let other = self.else_pattern(&c.pat, at);
        ExprKind::Match(
            Box::new(c.expr),
            vec![
                Arm {
                    pat: c.pat,
                    guard: None,
                    body: then,
                },
                Arm {
                    pat: other,
                    guard: None,
                    body: els,
                },
            ],
        )
    }

    /// What `'a: while let pat = x { body }`, at `span`, means:
    ///
    /// ```text
    /// 'a: loop {
    ///     match x {
    ///         pat => body,
    ///         other => break,
    ///     }
    /// }
    /// ```
    ///
    /// with `other` as in `Rewrite::if_let`, and the invariant on the
    /// `loop`. Its body can't `break` with a value, as a `while`'s can't,
    /// which the caller checks.
    fn while_let(
        &mut self,
        label: Option<Label>,
        c: Chain,
        inv: Invariant,
        body: Expr,
        span: Span,
    ) -> ExprKind {
        if c.conds.len() > 1 {
            self.chain_lets(&c);
        }
        // Each condition stops the loop where it doesn't hold: a `break`
        // where it starts.
        let starts: Vec<usize> = c
            .conds
            .iter()
            .map(|cond| match cond {
                Cond::Let(l) => l.let_span.start,
                Cond::Bool(b) => b.span.start,
            })
            .collect();
        let mut next = starts.len();
        let mut stop = |cx: &mut Self| {
            next -= 1;
            let at = Span::new(starts[next], starts[next]);
            Some(Expr {
                kind: ExprKind::Break(None, None),
                span: at,
                id: cx.id(),
            })
        };
        let step = self.nested(c.conds, body, span, &mut stop, ElseOf::WhileLet);
        let body = Expr {
            kind: ExprKind::Block(vec![Stmt::BlockLike(step)], None),
            span,
            id: self.id(),
        };
        ExprKind::Loop(label, inv, Box::new(body))
    }

    /// Rewrites the `let .. else` that's statement `i` of a block, at
    /// `span`, with the rest of the block, as what they mean (lemma L2 of
    /// step 28):
    ///
    /// ```text
    /// { before; let pat = x else { els }; after }
    /// ```
    ///
    /// is
    ///
    /// ```text
    /// {
    ///     before;
    ///     match x {
    ///         pat => { after },
    ///         other => { let _: ! = { els }; },
    ///     }
    /// }
    /// ```
    ///
    /// So what `pat` binds is there in `after` and not in `els`, and `els`
    /// can't finish, as it's a `!`. The functions and types declared in
    /// `after` stay in the outer block, all of which they're in scope in;
    /// they can't use the locals around them, so where in it they are
    /// makes no difference to them.
    fn let_else(
        &mut self,
        stmts: &mut Vec<Stmt>,
        tail: &mut Option<Box<Expr>>,
        i: usize,
        span: Span,
    ) {
        let rest = stmts.split_off(i + 1);
        let Some(Stmt::Let {
            pat,
            init: Some(init),
            els: Some(els),
            span: at,
            ..
        }) = stmts.pop()
        else {
            unreachable!("a `let .. else`, which the parser gives a value");
        };
        let (items, after): (Vec<Stmt>, Vec<Stmt>) = rest
            .into_iter()
            .partition(|s| matches!(s, Stmt::Fn(_) | Stmt::Type(_)));
        stmts.extend(items);
        let let_span = Span::new(at.start, at.start + 3);
        self.made_at(let_span, Made::Else);
        self.r.m.elses.insert(let_span, ElseOf::LetElse);
        let after = Expr {
            kind: ExprKind::Block(after, tail.take()),
            span: Span::new(at.end, span.end),
            id: self.id(),
        };
        let never = Pattern {
            kind: PatternKind::Wild,
            span: Span::new(els.span.start, els.span.start),
            id: self.id(),
        };
        self.r.m.must_leave.insert(never.id);
        let leave = Stmt::Let {
            pat: never,
            ty: Some(Box::new(TypeExpr {
                kind: TypeExprKind::Never,
                span: Span::new(els.span.start, els.span.start),
                id: self.id(),
            })),
            span: els.span,
            init: Some(els),
            els: None,
        };
        let els = Expr {
            kind: ExprKind::Block(vec![leave], None),
            span: Span::new(at.end, at.end),
            id: self.id(),
        };
        let c = LetCond {
            let_span,
            pat,
            expr: *init,
        };
        *tail = Some(Box::new(Expr {
            kind: ExprKind::IfLet(
                Box::new(Chain::one(c)),
                Box::new(after),
                Some(Box::new(els)),
            ),
            span: Span::new(at.start, span.end),
            id: self.id(),
        }));
    }

    /// A pattern that matches what `p` doesn't, and takes it apart as far
    /// as `p` looks at it (lemma L3 of step 28): the variants of its enum
    /// that `p` doesn't match whatever is in them, with a `_` for each
    /// field, its struct with `..`, or an array, `[..]`. So it uses up what
    /// it matches, as any pattern of a struct or variant does, and throws
    /// away only what's in it, which no code can name, so that must be
    /// `Discard`. A `_` where it can't tell which enum `p` is of, by its
    /// name at the level of the module (a local type's, or an alias's):
    /// that leaves a linear value unused, which is an error, so it only
    /// rejects more. Matching all `p` doesn't is all it's for: if it's
    /// wrong, the `match` isn't exhaustive, which is an error too.
    ///
    /// Its alternatives all have one span, the `let`'s, which is how the
    /// exhaustiveness checker tells them apart: so one that's never
    /// reached, as `Some(_)` after `Some(0..=255)` of a `u8`, isn't
    /// reported, only all of them, as the arm, when `p` always matches.
    fn else_pattern(&mut self, p: &Pattern, at: Span) -> Pattern {
        let empty = Span::new(at.start, at.start);
        let alts: Vec<&Pattern> = match &p.kind {
            PatternKind::Or(alts) => alts.iter().collect(),
            _ => vec![p],
        };
        let mut kind = PatternKind::Wild;
        match &alts[0].kind {
            PatternKind::Variant(ty, ..)
                if alts.iter().all(
                    |a| matches!(&a.kind, PatternKind::Variant(t, ..) if t.name == ty.name),
                ) =>
            {
                if let Some(variants) = self.variants_of(ty) {
                    let missed: Vec<(String, usize)> = variants
                        .into_iter()
                        .filter(|(name, _)| {
                            !alts.iter().any(|a| match &a.kind {
                                PatternKind::Variant(_, _, v, pats) => {
                                    v.name == *name && !pats.iter().any(|p| self.refutable(p))
                                }
                                _ => false,
                            })
                        })
                        .collect();
                    let mut made: Vec<Pattern> = Vec::new();
                    for (name, n) in missed {
                        let fields = (0..n).map(|_| self.wild(at)).collect();
                        let kind = PatternKind::Variant(
                            self.same_type(ty, empty),
                            Vec::new(),
                            Ident {
                                name,
                                span: empty,
                                id: self.id(),
                            },
                            fields,
                        );
                        made.push(Pattern {
                            kind,
                            span: at,
                            id: self.id(),
                        });
                    }
                    kind = match made.len() {
                        0 => PatternKind::Wild,
                        1 => made.pop().expect("one").kind,
                        _ => PatternKind::Or(made),
                    };
                }
            }
            PatternKind::Struct(ty, ..) if alts.len() == 1 && self.refutable(p) => {
                kind = PatternKind::Struct(self.same_type(ty, empty), Vec::new(), Vec::new(), true);
            }
            // `[..]`: every value of an array, and a slice of any length.
            PatternKind::Array(_) if alts.len() == 1 && self.refutable(p) => {
                let rest = Pattern {
                    kind: PatternKind::Rest(None),
                    span: at,
                    id: self.id(),
                };
                kind = PatternKind::Array(vec![rest]);
            }
            PatternKind::Tuple(pats) if alts.len() == 1 && self.refutable(p) => {
                kind = PatternKind::Tuple(pats.iter().map(|_| self.wild(at)).collect());
            }
            _ => {}
        }
        Pattern {
            kind,
            span: at,
            id: self.id(),
        }
    }

    /// Type name `ty` again, at `at`, as a node of its own: naming what
    /// `ty` was resolved to, if it was (as a variant written by itself
    /// is, by a path that needn't be in scope).
    fn same_type(&mut self, ty: &Ident, at: Span) -> Ident {
        let id = self.id();
        if let Some(&item) = self.r.m.paths.get(&ty.id) {
            self.r.m.paths.insert(id, item);
        }
        Ident {
            name: ty.name.clone(),
            span: at,
            id,
        }
    }

    fn wild(&mut self, at: Span) -> Pattern {
        Pattern {
            kind: PatternKind::Wild,
            span: at,
            id: self.id(),
        }
    }

    /// The variant that `name`, a path in a pattern, names (lemma V3 of
    /// docs/45-variants.md): it must name one, as a name there is never a
    /// new variable. `member` is its last segment, if it has a `::`.
    fn pattern_path(&mut self, name: &Ident, member: Option<&Ident>) -> Result<Named, Error> {
        let last = member.unwrap_or(name);
        let found = match member {
            Some(_) => Some(self.path(name, Ns::Values)?.item),
            None if self.params.contains(&name.name) => return Ok(Named::Const),
            None => self
                .r
                .m
                .get(self.module, &name.name, Ns::Values)
                .map(|b| b.item),
        };
        match found {
            Some(Item::Variant(k, v)) => Ok(Named::Variant(k, v)),
            Some(Item::Fn(i)) if self.r.m.statics.contains(&i) => Err(Error::ty(
                name.span,
                format!(
                    "`{}` is a static: a pattern can't name one, only a value",
                    last.name
                ),
            )),
            Some(Item::Fn(i)) if self.r.m.consts.contains(&i) => Ok(Named::Const),
            Some(Item::Fn(_)) => Err(Error::ty(
                name.span,
                format!("`{}` is a function: a pattern can't name one", last.name),
            )),
            Some(_) | None => Err(self.no_variant(name)),
        }
    }

    /// The error for `name`, a name in a pattern that starts with an
    /// uppercase letter, naming nothing in scope: with a fix that writes
    /// out an enum in scope that has a variant of that name, if one does.
    fn no_variant(&self, name: &Ident) -> Error {
        let mut enums: Vec<&str> = Vec::new();
        for m in [Some(self.module), self.r.m.prelude].into_iter().flatten() {
            for (n, b) in &self.r.m.mods[m].types {
                if let Item::Type(k) = b.item
                    && let Some(vs) = &self.r.m.enums[k].1
                    && vs.contains(&name.name)
                    && !enums.contains(&n.as_str())
                    && self.r.m.get(self.module, n, Ns::Types).map(|b| b.item) == Some(b.item)
                {
                    enums.push(n);
                }
            }
        }
        enums.sort();
        match enums.first() {
            Some(e) => {
                let full = format!("{e}::{}", name.name);
                Error::ty(
                    name.span,
                    format!(
                        "`{}` isn't a variant in scope: write `{full}`, or bring it in with \
                         `use {full};`",
                        name.name
                    ),
                )
                .with_fix(Fix::new(
                    format!("write `{full}`"),
                    vec![Edit::replace(name.span, &full)],
                ))
            }
            None => {
                let lower = crate::naming::snake(&name.name);
                Error::ty(
                    name.span,
                    format!(
                        "`{}` isn't a variant in scope; a variable's name starts with a lowercase \
                         letter, as `{lower}`",
                        name.name
                    ),
                )
                .with_fix(Fix::new(
                    format!("call it `{lower}`"),
                    vec![Edit::replace(name.span, &lower)],
                ))
            }
        }
    }

    /// The variants of the enum `ty` names, as far as the module can tell:
    /// not a local type's, nor an alias's.
    fn variants_of(&mut self, ty: &Ident) -> Option<Vec<(String, usize)>> {
        let k = if let Some(&Item::Type(k)) = self.r.m.paths.get(&ty.id) {
            k
        } else if ty.name.contains("::") {
            match self.path(ty, Ns::Types).ok()?.item {
                Item::Type(k) => k,
                _ => return None,
            }
        } else if self.params.contains(&ty.name) {
            return None;
        } else {
            self.r.m.type_named(self.module, &ty.name)?
        };
        self.variants.get(k)?.clone()
    }

    /// Can `p` fail to match, as far as its shape says? Where it can't
    /// tell, yes: then the `else` an `if let` with it means has an arm that
    /// may never match, which only adds what it throws away.
    fn refutable(&mut self, p: &Pattern) -> bool {
        match &p.kind {
            // Not yet resolved, as where resolving failed: it can't tell.
            PatternKind::Path(..) => true,
            PatternKind::Wild | PatternKind::Bind(..) | PatternKind::Unit => false,
            PatternKind::Int(..)
            | PatternKind::Range(..)
            | PatternKind::Bool(_)
            | PatternKind::Str(_)
            | PatternKind::Const(_) => true,
            PatternKind::Rest(_) => false,
            PatternKind::Variant(ty, _, _, pats) => {
                self.variants_of(ty).is_none_or(|vs| vs.len() != 1)
                    || pats.iter().any(|p| self.refutable(p))
            }
            PatternKind::Struct(_, _, fields, _) => fields.iter().any(|f| self.refutable(&f.pat)),
            PatternKind::Tuple(pats) => pats.iter().any(|p| self.refutable(p)),
            // Of a slice, by its length, but for `[..]`; it can't tell one
            // from an array.
            PatternKind::Array(pats) => {
                !matches!(&pats[..], [p] if matches!(p.kind, PatternKind::Rest(_)))
            }
            PatternKind::Or(alts) => alts.iter().all(|p| self.refutable(p)),
            PatternKind::Ref(p, _) => self.refutable(p),
        }
    }

    fn pattern(&mut self, p: &mut Pattern) -> Result<(), Error> {
        match &mut p.kind {
            PatternKind::Path(name, pats, parens) => {
                for p in pats.iter_mut() {
                    self.pattern(p)?;
                }
                let (k, v) = match self.pattern_path(name, None)? {
                    Named::Variant(k, v) => (k, v),
                    Named::Const => {
                        if *parens {
                            return Err(no_fields(name));
                        }
                        let value = Expr {
                            kind: ExprKind::Var(name.name.clone(), Vec::new()),
                            span: name.span,
                            id: name.id,
                        };
                        return self.const_pattern(p, value);
                    }
                };
                let ty = self.enum_ident(k, name.span);
                let member = self.member(k, v, name.span);
                let pats = std::mem::take(pats);
                p.kind = PatternKind::Variant(ty, Vec::new(), member, pats);
            }
            PatternKind::Variant(ty, targs, member, pats) => {
                for t in targs.iter_mut() {
                    self.ty(t)?;
                }
                for p in pats.iter_mut() {
                    self.pattern(p)?;
                }
                // Made here, already resolved.
                if self.r.m.paths.contains_key(&ty.id) {
                    return Ok(());
                }
                if self.is_module(ty)? {
                    // `lights::Red`: a variant a module brings in.
                    let path = Ident {
                        name: format!("{}::{}", ty.name, member.name),
                        span: ty.span.to(member.span),
                        id: member.id,
                    };
                    if let Some(t) = targs.first() {
                        return Err(Error::ty(
                            t.span,
                            "a module has no type arguments; they go after the enum",
                        ));
                    }
                    let (k, v) = match self.pattern_path(&path, Some(member))? {
                        Named::Variant(k, v) => (k, v),
                        Named::Const => {
                            if !pats.is_empty() {
                                return Err(no_fields(&path));
                            }
                            let value = Expr {
                                kind: ExprKind::Variant(
                                    ty.clone(),
                                    Vec::new(),
                                    member.clone(),
                                    Vec::new(),
                                    false,
                                ),
                                span: path.span,
                                id: self.id(),
                            };
                            return self.const_pattern(p, value);
                        }
                    };
                    *ty = self.enum_ident(k, path.span);
                    *member = self.member(k, v, member.span);
                    return Ok(());
                }
                self.type_path(&ty.clone())?;
            }
            PatternKind::Struct(ty, targs, fields, _) => {
                for t in targs.iter_mut() {
                    self.ty(t)?;
                }
                self.type_path(&ty.clone())?;
                for f in fields {
                    self.pattern(&mut f.pat)?;
                }
            }
            PatternKind::Or(alts) | PatternKind::Array(alts) | PatternKind::Tuple(alts) => {
                for p in alts {
                    self.pattern(p)?;
                }
            }
            PatternKind::Ref(p, _) | PatternKind::Rest(Some(p)) => self.pattern(p)?,
            // Made here, its value resolved as it was made.
            PatternKind::Const(_) => {}
            PatternKind::Wild
            | PatternKind::Bind(..)
            | PatternKind::Int(..)
            | PatternKind::Range(..)
            | PatternKind::Bool(_)
            | PatternKind::Str(_)
            | PatternKind::Unit
            | PatternKind::Rest(None) => {}
        }
        Ok(())
    }

    /// Makes `p`, which names a const or a const parameter, the pattern
    /// that compares with it: with `value`, the expression that names it,
    /// resolved as any other (docs/100-patterns.md).
    fn const_pattern(&mut self, p: &mut Pattern, mut value: Expr) -> Result<(), Error> {
        self.expr(&mut value)?;
        p.kind = PatternKind::Const(Box::new(value));
        Ok(())
    }
}

/// Checks that `member`, a variant written by itself, has no type
/// arguments: they're its enum's, `enum_name`'s, and go after it.
fn no_variant_targs(member: &Ident, targs: &[TypeExpr], enum_name: &str) -> Result<(), Error> {
    let Some(first) = targs.first() else {
        return Ok(());
    };
    let last = &targs[targs.len() - 1];
    let written: Vec<String> = targs.iter().map(|t| t.to_string()).collect();
    Err(Error::ty(
        first.span.to(last.span),
        format!(
            "a variant has no type arguments of its own; write them after its enum: \
             `{enum_name}::<{}>::{}`",
            written.join(", "),
            member.name
        ),
    ))
}

/// The name of the variable a `for` loop keeps its iterator in, which no
/// program can write (see `Rewrite::for_loop`).
pub(crate) const FOR_ITERATOR: &str = "{for}";

/// The name of the variable each arm of what `?` means binds, which no
/// program can write (see `Rewrite::try_expr`).
pub(crate) const TRY_VALUE: &str = "{try}";

/// What the block of a chain with an `else` gives, taken out of the
/// chain's conditions (`Rewrite::if_chain`): no name the program can
/// write.
pub(crate) const CHAIN_VALUE: &str = "{chain}";

/// Checks that no `break` in `e`, the body of a `for` or `while let`
/// (`what`) labelled `label`, if it is, gives that loop a value: it can end
/// without a `break`, so it can only be `()`. `depth` is how many loops in
/// it `e` is, which an unlabelled `break` would be for instead.
fn no_break_value(e: &Expr, what: &str, label: Option<&String>, depth: usize) -> Result<(), Error> {
    match &e.kind {
        ExprKind::Break(l, Some(_)) => {
            let ours = match l {
                Some(l) => Some(&l.name) == label,
                None => depth == 0,
            };
            if ours {
                return Err(Error::ty(
                    e.span,
                    format!(
                        "a `break` with a value only works in a `loop`: a {what} loop can end \
                         without a `break`, and then it has no value to give"
                    ),
                ));
            }
        }
        // A closure's body is a function of its own.
        ExprKind::Lambda(_) => return Ok(()),
        ExprKind::Loop(..) | ExprKind::While(..) | ExprKind::WhileLet(..) | ExprKind::For(_) => {
            for c in e.children() {
                no_break_value(c, what, label, depth + 1)?;
            }
            return Ok(());
        }
        _ => {}
    }
    for c in e.children() {
        no_break_value(c, what, label, depth)?;
    }
    Ok(())
}

/// Checks that `e`, what's after `by`, is a call whose parts are values,
/// places and calls. It isn't run, so there's nothing in it to do, no block
/// or closure, and nowhere to go from it, by a `return` or a `?`.
fn only_a_call(e: &Expr) -> Result<(), Error> {
    fn part(e: &Expr) -> Result<(), Error> {
        let fits = matches!(
            &e.kind,
            ExprKind::Int(..)
                | ExprKind::Float(..)
                | ExprKind::Bool(_)
                | ExprKind::Char(_)
                | ExprKind::Str(_)
                | ExprKind::ByteStr(_)
                | ExprKind::CStr(_)
                | ExprKind::Unit
                | ExprKind::Var(..)
                | ExprKind::Field(..)
                | ExprKind::As(..)
                | ExprKind::Binary(..)
                | ExprKind::Call(..)
                | ExprKind::MethodCall(..)
                | ExprKind::Variant(..)
                | ExprKind::Array(_)
                | ExprKind::Tuple(_)
                | ExprKind::Repeat(..)
                | ExprKind::StructLit(..)
                | ExprKind::Range(..)
                | ExprKind::Index(..)
                | ExprKind::Unary(..)
        );
        if !fits {
            return Err(Error::ty(
                e.span,
                "what's after `by` isn't run, so a call there can only be given values, places \
                 and other calls: work this out in a `let` before it",
            ));
        }
        e.children().into_iter().try_for_each(part)
    }
    match &e.kind {
        ExprKind::Call(..) | ExprKind::MethodCall(..) | ExprKind::Variant(_, _, _, _, true) => {
            part(e)
        }
        _ => Err(not_a_call(e.span)),
    }
}

/// The error for something after `by`, at `span`, that isn't a call.
pub(super) fn not_a_call(span: Span) -> Error {
    Error::ty(
        span,
        "expected a call after `by`: it's made for what it proves, and isn't run",
    )
}

/// The value of `e`, if it's an integer constant: `3` or `-3`.
fn constant(e: &Expr) -> Option<i128> {
    match &e.kind {
        ExprKind::Int(n, _) => Some(i128::from(*n)),
        ExprKind::Unary(UnOp::Neg, x) => constant(x)?.checked_neg(),
        _ => None,
    }
}

/// The segments of path `name`, as the parser joined them (`Parser::path`):
/// the first starts where it does, and the last ends where it does. Those
/// between get the span of the whole, as where each is isn't kept.
fn segments(name: &Ident) -> Vec<Ident> {
    let parts: Vec<&str> = name.name.split("::").collect();
    let n = parts.len();
    parts
        .into_iter()
        .enumerate()
        .map(|(i, part)| {
            let span = match i {
                0 => Span::new(name.span.start, name.span.start + part.len()),
                i if i + 1 == n => Span::new(name.span.end - part.len(), name.span.end),
                _ => name.span,
            };
            Ident {
                name: part.to_string(),
                span,
                id: name.id,
            }
        })
        .collect()
}

/// The first segment of path `name`.
fn first_segment(name: &Ident) -> Ident {
    segments(name).swap_remove(0)
}

/// `a::b::C`, if `t` is a chain of projections without traits read from
/// one: as one name, spanning it.
fn plain_path(t: &TypeExpr) -> Option<Ident> {
    match &t.kind {
        TypeExprKind::Named(name, args) if args.is_empty() => Some(Ident {
            name: name.clone(),
            span: t.span,
            id: t.id,
        }),
        TypeExprKind::Proj(inner, None, name) => {
            let inner = plain_path(inner)?;
            Some(Ident {
                name: format!("{}::{}", inner.name, name.name),
                span: inner.span.to(name.span),
                id: t.id,
            })
        }
        _ => None,
    }
}

/// The expressions directly in `e`, to change, as `Expr::children` gives
/// them.
pub(crate) fn children_mut(e: &mut Expr) -> Vec<&mut Expr> {
    match &mut e.kind {
        ExprKind::Int(..)
        | ExprKind::Float(..)
        | ExprKind::Bool(_)
        | ExprKind::Char(_)
        | ExprKind::Str(_)
        | ExprKind::ByteStr(_)
        | ExprKind::CStr(_)
        | ExprKind::Unit
        | ExprKind::Var(..)
        | ExprKind::Continue(_) => Vec::new(),
        ExprKind::Format(pieces) => (pieces.iter_mut())
            .flat_map(|p| match p {
                FmtPiece::Text(_) => Vec::new(),
                FmtPiece::Hole { value, width, .. } => {
                    std::iter::once(value).chain(width.as_deref_mut()).collect()
                }
            })
            .collect(),
        ExprKind::Unary(_, x)
        | ExprKind::As(x, _)
        | ExprKind::Where(x, _)
        | ExprKind::Field(x, _)
        | ExprKind::Loop(_, _, x)
        | ExprKind::Unsafe(x)
        | ExprKind::By(x) => vec![&mut **x],
        ExprKind::Return(x) | ExprKind::Break(_, x) => x.iter_mut().map(|x| &mut **x).collect(),
        ExprKind::Binary(_, l, r)
        | ExprKind::Assign(_, l, r)
        | ExprKind::While(_, l, _, r)
        | ExprKind::Range(l, r, _)
        | ExprKind::Index(l, r, ..) => {
            vec![&mut **l, &mut **r]
        }
        ExprKind::For(f) => vec![&mut f.iter, &mut f.body],
        ExprKind::IfLet(c, then, els) => chain_exprs(c)
            .into_iter()
            .chain([&mut **then])
            .chain(els.as_deref_mut())
            .collect(),
        ExprKind::WhileLet(_, c, _, body) => {
            chain_exprs(c).into_iter().chain([&mut **body]).collect()
        }
        ExprKind::Try(e, _) => vec![e],
        ExprKind::Call(f, args) | ExprKind::MethodCall(f, _, _, args) => {
            std::iter::once(&mut **f).chain(args.iter_mut()).collect()
        }
        ExprKind::If(c, then, els) => [&mut **c, &mut **then]
            .into_iter()
            .chain(els.as_deref_mut())
            .collect(),
        ExprKind::Block(stmts, tail) => stmts
            .iter_mut()
            .flat_map(|s| match s {
                Stmt::Let { init, els, .. } => init
                    .as_deref_mut()
                    .into_iter()
                    .chain(els.as_deref_mut())
                    .collect(),
                Stmt::Expr(e) | Stmt::BlockLike(e) => vec![e],
                Stmt::Fn(_) | Stmt::Type(_) => Vec::new(),
            })
            .chain(tail.as_deref_mut())
            .collect(),
        ExprKind::StructLit(_, _, inits) => inits.iter_mut().map(|i| &mut i.value).collect(),
        ExprKind::Variant(_, _, _, args, ..)
        | ExprKind::Array(args)
        | ExprKind::Clauses(args)
        | ExprKind::Ends(args)
        | ExprKind::Tuple(args) => args.iter_mut().collect(),
        ExprKind::Repeat(v, n) => vec![&mut **v, &mut **n],
        ExprKind::Match(scrutinee, arms) => std::iter::once(&mut **scrutinee)
            .chain(arms.iter_mut().flat_map(|a| {
                let guard = a.guard.as_mut().map_or(Vec::new(), chain_exprs);
                guard.into_iter().chain([&mut a.body])
            }))
            .collect(),
        ExprKind::Lambda(l) => vec![&mut std::sync::Arc::make_mut(l).body],
    }
}

/// What to say of a type in the signature of `f` that isn't seen as far as
/// `f`, if that's part of an interface: if it's `pub` or `export`, and, for
/// a method, `inherent`.
fn signature(f: &FnDecl, inherent: bool) -> Option<(String, Level)> {
    let what = format!("`{}`", f.name.name);
    inherent
        .then(|| interface_of(f.vis, &what, "its signature names"))
        .flatten()
}

/// The interface of `what`, which is seen as `vis` says, if it's `pub` or
/// `export`: what to say of a type in it that isn't seen as far, "`f` is
/// exported, but its signature names", and how far it must be seen.
fn interface_of(vis: Vis, what: &str, names: &str) -> Option<(String, Level)> {
    let is = match vis {
        Vis::Private => return None,
        Vis::Pub(_) => "public",
        Vis::Export(_) => "exported",
    };
    Some((format!("{what} is {is}, but {names}"), vis.level()))
}

/// Is `symbol` an item of a library built into the compiler: does it start
/// with one's name, as `alloc::boxed::Box` does?
pub(crate) fn is_library_symbol(symbol: &str) -> bool {
    let first = symbol.split("::").next().unwrap_or_default();
    crate::load::LIBRARIES
        .iter()
        .any(|(name, ..)| *name == first)
}

/// Is `e` a place a format string's hole could hold before step 44: a
/// name, or a field of one, `p.x.y`?
fn is_place(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Var(name, targs) => targs.is_empty() && !name.contains("::"),
        ExprKind::Field(x, _) => is_place(x),
        _ => false,
    }
}

/// The expressions of chain `c`, in order.
fn chain_exprs(c: &mut Chain) -> Vec<&mut Expr> {
    c.conds
        .iter_mut()
        .map(|cond| match cond {
            Cond::Let(l) => &mut l.expr,
            Cond::Bool(e) => e,
        })
        .collect()
}
