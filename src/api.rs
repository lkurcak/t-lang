//! What a library offers, from its doc comments: `t doc`.
//!
//! It's of a program as it's written, before the checker rewrites it, with
//! what each name in it means from the checker's own resolver
//! (`check::modules`). Everything a package exports is an `Entry`: its
//! modules, and in them its types, traits, functions and consts, and in
//! those their methods. `Docs::show` prints one, or lists those a name
//! means, and `Docs::pages` writes them all as Markdown, a page a module,
//! with each name in a doc comment linked to where it's said what it is.
//! See docs/142-library-pages.md.

use crate::ast::*;
use crate::check::meant;
use crate::check::modules::{self, Item, Modules, Ns};
use crate::error::Error;
use crate::examples;
use crate::load::{self, Read};
use crate::pretty;
use crate::source::Sources;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// What the packages of a program export, or the libraries built in.
pub struct Docs {
    entries: Vec<Entry>,
    impls: Vec<ImplOf>,
    /// The entry of each item that has one.
    of_item: HashMap<Item, usize>,
    names: Names,
    pub(crate) sources: Sources,
    /// The packages `pages` writes, by their root modules: the libraries,
    /// or the program's own library.
    written: Vec<usize>,
}

/// Something a package exports.
struct Entry {
    kind: Kind,
    /// The modules it's in, the type or trait, if it's a method, and its
    /// name.
    path: Vec<String>,
    /// Its declaration, up to its body, as `t fmt` prints it.
    code: String,
    doc: Option<DocComment>,
    /// What the `impl` it's in says, if it's the first of its methods.
    before: Option<DocComment>,
    /// The module it's written in, whose names its doc comment uses.
    module: usize,
    /// Its parameters: names in its doc comment that mean those.
    params: Vec<String>,
    /// The type or trait it's a method of.
    of: Option<usize>,
    /// The entry of the module it's shown in, and its place on that page.
    page: usize,
    id: String,
    /// Where it's written.
    at: usize,
    /// Where it comes in its module: where it's written, or where the
    /// `export use` that brings it there is.
    order: usize,
    /// What's in it: a module's items, a type's or a trait's methods.
    has: Vec<usize>,
    /// The impls of a trait, or of traits for a type.
    impls: Vec<usize>,
    /// The types that derive it, of a trait.
    derived: Vec<usize>,
    /// The names a module exports of items that are shown in another.
    elsewhere: Vec<(String, Item)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Module,
    Type,
    /// A type built into the language, `str` or `[T]`, where its methods
    /// are.
    BuiltIn,
    Trait,
    /// A const or a static.
    Const,
    Fn,
    Method,
    /// A trait's method that each impl writes, or its associated type or
    /// effect.
    Asked,
    /// A trait's method that has a body of its own.
    Given,
    Law,
}

/// `impl<T: Eq> Eq for List<T>`, of a trait and a type.
struct ImplOf {
    code: String,
    doc: Option<DocComment>,
    /// What's said of a method of its own, `flush` of a list, by its name.
    methods: Vec<(String, DocComment)>,
    /// `Item` is `T`.
    picks: Vec<String>,
    module: usize,
    trait_: usize,
    /// The type's entry, if it has one.
    of: Option<usize>,
}

/// What each name means, in each module.
struct Names {
    prog: Program,
    modules: Modules,
    /// The top-level functions by their index in `Program::all_fns`, which
    /// is what the resolver knows them by: their index in `Program::fns`.
    fns: HashMap<usize, usize>,
}

/// What a name goes on to: `Ordering::Less`, a variant, or `List::push`, a
/// method.
enum Meant {
    Item(Item),
    /// Something in an item that's a type or a trait.
    Of(Item, String),
}

impl Names {
    /// What `path` names in module `m`, if anything.
    fn meant(&self, m: usize, path: &[&str]) -> Option<Meant> {
        let mods = &self.modules;
        let root = self.prog.package_of(m);
        let named = |m: usize, name: &str, last: bool| {
            let types = mods.mods[m].names(Ns::Types).get(name);
            let values = || mods.mods[m].names(Ns::Values).get(name);
            let found = match last {
                // `panic`, the function and not its module.
                true if types.is_none_or(|b| matches!(b.item, Item::Mod(_))) => values().or(types),
                _ => types,
            };
            found.map(|b| b.item)
        };
        let (first, rest) = path.split_first()?;
        let mut item = match *first {
            "crate" => Item::Mod(root),
            "self" => Item::Mod(m),
            "super" => Item::Mod(self.prog.mods[m].parent?),
            name => named(m, name, rest.is_empty())
                .or_else(|| named(mods.prelude?, name, rest.is_empty()))
                .or_else(|| {
                    let package = mods.package_named(root, name);
                    package.or_else(|| mods.library(name)).map(Item::Mod)
                })?,
        };
        for (i, name) in rest.iter().enumerate() {
            let last = i + 1 == rest.len();
            match item {
                Item::Mod(m) => item = named(m, name, last)?,
                _ if last => return Some(Meant::Of(item, name.to_string())),
                _ => return None,
            }
        }
        Some(Meant::Item(item))
    }

    /// The type `t` is, by its head: an item, or the name of one built in.
    /// What a reference points to, of a reference. `None` for a type
    /// parameter of `g`'s, which is any type, and for what has no name.
    fn head(&self, m: usize, g: &Generics, t: &TypeExpr) -> Option<Result<Item, &'static str>> {
        match &t.kind {
            TypeExprKind::Named(name, _) => {
                if g.types.iter().any(|p| p.name == *name) {
                    return None;
                }
                let path: Vec<&str> = name.split("::").collect();
                match self.meant(m, &path) {
                    Some(Meant::Item(item @ Item::Type(_))) => Some(Ok(item)),
                    _ => BUILT_IN.iter().find(|b| **b == name).map(|b| Err(*b)),
                }
            }
            TypeExprKind::Ref(_, _, inner) | TypeExprKind::Refined(_, inner, _) => {
                self.head(m, g, inner)
            }
            TypeExprKind::Slice(_) => Some(Err(SLICE)),
            TypeExprKind::Array(..) => Some(Err(ARRAY)),
            _ => None,
        }
    }
}

const SLICE: &str = "[T]";
const ARRAY: &str = "[T; N]";
/// The types built into the language that can have methods and a name.
const BUILT_IN: &[&str] = &[
    "str", "char", "bool", "f32", "f64", "i8", "i16", "i32", "i64", "isize", "u8", "u16", "u32",
    "u64", "usize",
];

impl Docs {
    /// Of the libraries built in, core, alloc and std.
    pub fn of_libraries() -> Docs {
        let (sources, read) = load::as_written(None, &load::read_file);
        let docs = read.and_then(|(prog, froms)| Docs::new(prog, froms, sources));
        docs.unwrap_or_else(|e| panic!("the libraries don't resolve: {}", e.message))
    }

    /// Of the program or library that starts at `path`, whose text is
    /// `src`: of the packages it depends on, itself if it's a library, and
    /// the libraries built in.
    pub fn of_program(path: &Path, src: &str, read: Read) -> (Sources, Result<Docs, Error>) {
        let (sources, read) = load::as_written(Some((path, src)), read);
        let docs = read.and_then(|(prog, froms)| {
            let mut docs = Docs::new(prog, froms, sources.clone())?;
            docs.written.retain(|&root| root == ROOT);
            Ok(docs)
        });
        (sources, docs)
    }

    /// `prog` as written, whose packages' items start at `froms`, each
    /// with its root module.
    fn new(prog: Program, froms: Vec<(usize, Counts)>, sources: Sources) -> Result<Docs, Error> {
        // Resolved a package at a time, as the checker does it.
        let mut resolved = prog.clone();
        let mut rests: Vec<Rest> = (froms.iter().skip(1).rev())
            .map(|&(_, from)| resolved.split_off(from))
            .collect();
        let mut modules = Modules::default();
        let libraries = std::mem::take(&mut resolved.libraries);
        for (i, &(root, from)) in froms.iter().enumerate() {
            if i > 0 {
                resolved.append(rests.pop().expect("one for each package but the first"));
            }
            if libraries.contains(&root) {
                resolved.libraries.push(root);
            }
            modules::resolve(&mut resolved, &mut modules, from)?;
        }
        let at: HashMap<usize, usize> = (prog.fns.iter().enumerate())
            .map(|(i, f)| (f.name.span.start, i))
            .collect();
        let fns = (prog.all_fns().iter().enumerate())
            .filter(|(_, (_, within, method))| within.is_none() && method.is_none())
            .filter_map(|(id, (f, ..))| Some((id, *at.get(&f.name.span.start)?)))
            .collect();
        let mut docs = Docs {
            entries: Vec::new(),
            impls: Vec::new(),
            of_item: HashMap::new(),
            names: Names { prog, modules, fns },
            sources,
            written: Vec::new(),
        };
        for (root, _) in froms {
            // A program has nothing for other packages to use.
            if root != ROOT || docs.names.prog.is_library() {
                docs.written.push(root);
                docs.module(root, vec![docs.root_name(root)]);
            }
        }
        docs.methods();
        docs.trait_impls();
        docs.derived();
        docs.places();
        Ok(docs)
    }

    /// The name package `root` is shown by: what its dependents call it,
    /// and, for the program's own, the directory it's in.
    fn root_name(&self, root: usize) -> String {
        match root {
            ROOT => self.library_name(),
            _ => self.names.prog.mods[root].name.name.clone(),
        }
    }

    /// What the program's own library is called here, as its dependents
    /// choose what each calls it: the name of the directory it's in, as far
    /// as that can be a name in T, `my_lib` of `my-lib`.
    pub(crate) fn library_name(&self) -> String {
        let path = &self.sources.first().path;
        let path = path.canonicalize().unwrap_or(path.clone());
        let dir = path.parent().and_then(Path::file_name);
        let name = dir.map_or(String::new(), |d| d.to_string_lossy().replace('-', "_"));
        match load::is_package_name(&name) {
            true => name,
            false => "library".to_string(),
        }
    }

    /// The doc comments on the pages written, each with what it's of:
    /// `alloc::list::List::push`, and for an impl's, its type or its trait.
    pub(crate) fn comments(&self) -> Vec<(String, &DocComment)> {
        let mut found = Vec::new();
        for (i, e) in self
            .entries
            .iter()
            .enumerate()
            .filter(|&(i, _)| self.has_page(i))
        {
            let path = e.path.join("::");
            let impls = (e.impls.iter().map(|&n| &self.impls[n]))
                .filter(|d| self.said_at(d) == i)
                .flat_map(|d| d.doc.iter().chain(d.methods.iter().map(|(_, doc)| doc)));
            // What the first method of an `impl` has before it is of the type.
            if let (Some(before), Some(of)) = (&e.before, e.of) {
                found.push((self.entries[of].path.join("::"), before));
            }
            found.extend(e.doc.iter().chain(impls).map(|doc| (path.clone(), doc)));
        }
        found
    }

    fn add(&mut self, entry: Entry) -> usize {
        self.entries.push(entry);
        self.entries.len() - 1
    }

    /// An entry for what's declared as `code` in module `m`, at `at`, where
    /// `crate` is the package it's in, which a reader of another calls by
    /// its name.
    fn entry(&self, kind: Kind, path: Vec<String>, code: String, m: usize, at: usize) -> Entry {
        let package = format!("{}::", path[0]);
        Entry {
            kind,
            path,
            code: code.replace("crate::", &package),
            doc: None,
            before: None,
            module: m,
            params: Vec::new(),
            of: None,
            page: 0,
            id: String::new(),
            at,
            order: at,
            has: Vec::new(),
            impls: Vec::new(),
            derived: Vec::new(),
            elsewhere: Vec::new(),
        }
    }

    /// Adds module `m`, at `path`, what it exports, and the modules in it
    /// it exports.
    fn module(&mut self, m: usize, path: Vec<String>) -> usize {
        let decl = &self.names.prog.mods[m];
        let entry = Entry {
            doc: decl.doc.clone(),
            ..self.entry(
                Kind::Module,
                path.clone(),
                String::new(),
                m,
                decl.span.start,
            )
        };
        let page = self.add(entry);
        self.of_item.insert(Item::Mod(m), page);

        // What it exports, in the order it's written.
        let mut found: Vec<(usize, String, Item)> = Vec::new();
        let bindings = &self.names.modules.mods[m];
        for ns in [Ns::Types, Ns::Values] {
            for (name, b) in bindings.names(ns) {
                if b.level == Level::Export {
                    let at = match b.import {
                        Some(i) => self.names.modules.imports[i].name.span.start,
                        None => self.item_at(b.item),
                    };
                    found.push((at, name.clone(), b.item));
                }
            }
        }
        found.sort_by_key(|(at, ..)| *at);
        for (at, name, item) in found {
            if let Item::Mod(child) = item
                && self.names.prog.mods[child].parent == Some(m)
            {
                let child = self.module(child, [&path[..], &[name]].concat());
                self.entries[page].has.push(child);
            } else if self.in_exported_module(item, m) {
                self.entries[page].elsewhere.push((name, item));
            } else {
                self.item(item, page, [&path[..], &[name]].concat(), at);
            }
        }
        // A type built in, where its methods are first.
        let impls = self.names.prog.impls.iter().enumerate();
        let built_in: Vec<(usize, &'static str)> = impls
            .filter(|(_, d)| d.module == m && d.trait_name.is_none())
            .filter(|(_, d)| d.methods.iter().any(|f| f.vis.is_export()))
            .filter_map(|(i, d)| Some((i, self.names.head(m, &d.generics, &d.self_ty)?.err()?)))
            .collect();
        for (i, name) in built_in {
            if self.built_in(name).is_none() {
                let d = &self.names.prog.impls[i];
                let code = pretty::type_text(&d.self_ty);
                let entry = Entry {
                    doc: d.doc.clone(),
                    page,
                    ..self.entry(
                        Kind::BuiltIn,
                        [&path[..], &[name.to_string()]].concat(),
                        code,
                        m,
                        d.span.start,
                    )
                };
                let new = self.add(entry);
                self.entries[page].has.push(new);
            }
        }
        let mut has = std::mem::take(&mut self.entries[page].has);
        has.sort_by_key(|&i| (self.entries[i].kind != Kind::Module, self.entries[i].order));
        self.entries[page].has = has;
        page
    }

    /// The entry of a type built in, if it has one yet.
    fn built_in(&self, name: &str) -> Option<usize> {
        (self.entries.iter())
            .position(|e| e.kind == Kind::BuiltIn && e.path.last().is_some_and(|n| n == name))
    }

    /// Where `item` is written.
    fn item_at(&self, item: Item) -> usize {
        let prog = &self.names.prog;
        match item {
            Item::Mod(m) => prog.mods[m].name.span.start,
            Item::Type(t) | Item::Variant(t, _) => prog.types[t].name().span.start,
            Item::Trait(t) => prog.traits[t].name.span.start,
            Item::Fn(f) => prog.fns[self.names.fns[&f]].name.span.start,
        }
    }

    /// Is `item`, which module `m` exports, declared in another, which its
    /// package exports too? Then it's shown there.
    fn in_exported_module(&self, item: Item, m: usize) -> bool {
        let prog = &self.names.prog;
        let mut at = match item {
            Item::Mod(c) => c,
            Item::Type(t) | Item::Variant(t, _) => prog.types[t].module(),
            Item::Trait(t) => prog.traits[t].module,
            Item::Fn(f) => prog.fns[self.names.fns[&f]].module,
        };
        if at == m && !matches!(item, Item::Variant(..)) {
            return false;
        }
        let root = prog.package_of(at);
        while at != root {
            if !prog.mods[at].vis.is_export() {
                return false;
            }
            match prog.mods[at].parent {
                Some(p) => at = p,
                None => break,
            }
        }
        true
    }

    /// Adds `item`, at `path`, to module entry `page`, where `order` says it
    /// comes: a type, a trait with what's in it, a function or a const.
    fn item(&mut self, item: Item, page: usize, path: Vec<String>, order: usize) {
        let name = path[path.len() - 1].clone();
        if self.of_item.contains_key(&item) {
            return self.entries[page].elsewhere.push((name, item));
        }
        let prog = &self.names.prog;
        let entry = match item {
            Item::Type(t) => {
                let mut d = prog.types[t].clone();
                // By its name here, `b` of `export use self::m::a as b`.
                match &mut d {
                    TypeDecl::Struct(StructDecl { name: n, .. })
                    | TypeDecl::Enum(EnumDecl { name: n, .. })
                    | TypeDecl::Alias(AliasDecl { name: n, .. }) => n.name = name,
                }
                let at = d.name().span.start;
                Entry {
                    doc: d.doc().cloned(),
                    ..self.entry(Kind::Type, path, pretty::type_shown(&d), d.module(), at)
                }
            }
            Item::Trait(t) => {
                let mut t = prog.traits[t].clone();
                t.name.name = name;
                let (code, at) = (pretty::trait_head(&t), t.name.span.start);
                Entry {
                    doc: t.doc.clone(),
                    ..self.entry(Kind::Trait, path, code, t.module, at)
                }
            }
            Item::Fn(f) => {
                let mut f = prog.fns[self.names.fns[&f]].clone();
                f.name.name = name;
                let kind = match f.konst {
                    Some(_) => Kind::Const,
                    None => Kind::Fn,
                };
                self.function(kind, path, &f, f.module)
            }
            Item::Mod(_) | Item::Variant(..) => return,
        };
        let entry = self.add(Entry {
            page,
            order,
            ..entry
        });
        self.entries[page].has.push(entry);
        self.of_item.insert(item, entry);
        if let Item::Trait(t) = item {
            self.trait_items(t, entry);
        }
    }

    fn function(&self, kind: Kind, path: Vec<String>, f: &FnDecl, m: usize) -> Entry {
        Entry {
            doc: f.doc.clone(),
            params: f.params.iter().map(|p| p.name.name.clone()).collect(),
            ..self.entry(kind, path, pretty::fn_shown(f), m, f.name.span.start)
        }
    }

    /// What's in trait `t`, whose entry is `of`, in the order it's written.
    fn trait_items(&mut self, t: usize, of: usize) {
        let t = &self.names.prog.traits[t];
        let path =
            |name: &Ident| [&self.entries[of].path[..], std::slice::from_ref(&name.name)].concat();
        let mut new = Vec::new();
        for a in &t.assoc {
            let code = pretty::assoc_head(a);
            new.push(Entry {
                doc: a.doc.clone(),
                ..self.entry(Kind::Asked, path(&a.name), code, t.module, a.span.start)
            });
        }
        for e in &t.effects {
            let code = format!("effect {}", e.name.name);
            new.push(Entry {
                doc: e.doc.clone(),
                ..self.entry(Kind::Asked, path(&e.name), code, t.module, e.span.start)
            });
        }
        for m in &t.methods {
            let kind = if m.provided { Kind::Given } else { Kind::Asked };
            new.push(self.function(kind, path(&m.decl.name), &m.decl, t.module));
        }
        for l in &t.laws {
            let law = self.function(Kind::Law, path(&l.decl.name), &l.decl, t.module);
            let code = format!("law {}", law.code);
            new.push(Entry { code, ..law });
        }
        new.sort_by_key(|e| (e.kind == Kind::Law, e.at));
        self.members(of, new);
    }

    /// Puts `new` in type or trait `of`.
    fn members(&mut self, of: usize, new: Vec<Entry>) {
        let page = self.entries[of].page;
        for e in new {
            let entry = self.add(Entry {
                of: Some(of),
                page,
                ..e
            });
            self.entries[of].has.push(entry);
        }
    }

    /// The methods types have, of every `impl` with no trait.
    fn methods(&mut self) {
        for i in 0..self.names.prog.impls.len() {
            let d = &self.names.prog.impls[i];
            let exported: Vec<&FnDecl> = d.methods.iter().filter(|f| f.vis.is_export()).collect();
            if d.trait_name.is_some() || exported.is_empty() {
                continue;
            }
            let of = match self.names.head(d.module, &d.generics, &d.self_ty) {
                Some(Ok(item)) => self.of_item.get(&item).copied(),
                Some(Err(name)) => self.built_in(name),
                None => None,
            };
            let Some(of) = of else { continue };
            // What a method needs of its type is in its `impl`.
            let head = match plain(d) {
                true => String::new(),
                false => pretty::impl_head(d, false) + "\n",
            };
            let mut new: Vec<Entry> = (exported.iter())
                .map(|f| {
                    let path = [
                        &self.entries[of].path[..],
                        std::slice::from_ref(&f.name.name),
                    ]
                    .concat();
                    let f = self.function(Kind::Method, path, f, d.module);
                    let code = head.clone() + &f.code;
                    Entry { code, ..f }
                })
                .collect();
            if self.entries[of].at != d.span.start {
                new[0].before = d.doc.clone();
            }
            self.members(of, new);
        }
    }

    /// The impls of the traits shown, each with its trait and its type.
    fn trait_impls(&mut self) {
        for d in &self.names.prog.impls {
            let Some(name) = &d.trait_name else { continue };
            let path: Vec<&str> = name.name.split("::").collect();
            let Some(Meant::Item(item @ Item::Trait(_))) = self.names.meant(d.module, &path) else {
                continue;
            };
            let Some(&trait_) = self.of_item.get(&item) else {
                continue;
            };
            let of = match self.names.head(d.module, &d.generics, &d.self_ty) {
                // One of the library's own, which nobody else sees.
                Some(Ok(item)) if !self.of_item.contains_key(&item) => continue,
                Some(Ok(item)) => self.of_item.get(&item).copied(),
                Some(Err(name)) => self.built_in(name),
                None => None,
            };
            let types = (d.assoc.iter())
                .map(|a| format!("`{}` is `{}`", a.name.name, pretty::type_text(&a.ty)));
            let effects = (d.effects.iter())
                .map(|e| format!("`{}` is `{}`", e.name.name, e.effects.braced()));
            let methods = (d.methods.iter())
                .filter_map(|f| Some((f.name.name.clone(), f.doc.clone()?)))
                .collect();
            self.impls.push(ImplOf {
                code: pretty::impl_head(d, true),
                doc: d.doc.clone(),
                methods,
                picks: types.chain(effects).collect(),
                module: d.module,
                trait_,
                of,
            });
            let new = self.impls.len() - 1;
            self.entries[trait_].impls.push(new);
            if let Some(of) = of {
                self.entries[of].impls.push(new);
            }
        }
    }

    /// Says of each trait which types derive it.
    fn derived(&mut self) {
        for i in 0..self.entries.len() {
            let e = &self.entries[i];
            let Some(t) = self.type_of(i) else { continue };
            let derives = self.names.prog.types[t].derives();
            let traits: Vec<usize> = (derives.iter().flat_map(|d| &d.names))
                .filter_map(|name| {
                    let path: Vec<&str> = name.name.split("::").collect();
                    self.meant_entry(&self.names.meant(e.module, &path)?)
                })
                .collect();
            for t in traits {
                self.entries[t].derived.push(i);
            }
        }
    }

    /// The type whose entry is `i`, if it's a type's that's declared.
    fn type_of(&self, i: usize) -> Option<usize> {
        self.of_item.iter().find_map(|(&item, &e)| match item {
            Item::Type(t) if e == i => Some(t),
            _ => None,
        })
    }

    /// Gives each entry its place on its page: `List`, `List.push`.
    fn places(&mut self) {
        let mut taken: HashSet<(usize, String)> = HashSet::new();
        for i in 0..self.entries.len() {
            let e = &self.entries[i];
            let name = match e.path.last().map(String::as_str) {
                Some(SLICE) => "slice",
                Some(ARRAY) => "array",
                name => name.unwrap_or_default(),
            };
            let mut id = match (e.kind, e.of) {
                (Kind::Module, _) => {
                    self.entries[i].page = i;
                    continue;
                }
                (Kind::Law, Some(of)) => format!("{}.law.{name}", self.entries[of].id),
                (_, Some(of)) => format!("{}.{name}", self.entries[of].id),
                (_, None) => name.to_string(),
            };
            // A function `f` beside a type `f`, or a method of `impl X<u8>`
            // and another of `impl X<u16>`.
            while !taken.insert((e.page, id.clone())) {
                id.push_str("-1");
            }
            self.entries[i].id = id;
        }
    }
}

/// What `t doc` prints.
impl Docs {
    /// What `name` is, or, with none, the library asked of and its modules,
    /// or every one there is where none was: a program exports nothing. An
    /// error, for a name that nothing has, says what's near it.
    pub fn show(&self, name: Option<&str>) -> Result<String, String> {
        let mut out = String::new();
        let Some(name) = name else {
            if let Some(&own) = self.of_item.get(&Item::Mod(ROOT)) {
                self.show_one(own, &mut out);
                return Ok(out);
            }
            for (i, e) in self.entries.iter().enumerate() {
                if e.kind == Kind::Module && e.path.len() == 1 {
                    self.show_one(i, &mut out);
                }
            }
            return Ok(out);
        };
        let found = self.find(name);
        match found[..] {
            [] => return Err(self.nothing(name)),
            [i] => self.show_one(i, &mut out),
            _ => {
                for i in found {
                    let _ = writeln!(out, "{}", self.entries[i].path.join("::"));
                    let mut listed = String::new();
                    self.list(i, &mut listed);
                    push_indented(&mut out, &listed);
                }
            }
        }
        Ok(out)
    }

    /// The entries `name` means: the one at that path, if there is one, or
    /// else those whose names end so, with any of what's between left out:
    /// `List::push`, or `slice::sort` for `core::slice::[T]::sort`.
    fn find(&self, name: &str) -> Vec<usize> {
        let asked: Vec<&str> = name.split("::").collect();
        let is = |i: &usize| self.entries[*i].path == asked;
        if let Some(i) = (0..self.entries.len()).find(is) {
            return vec![i];
        }
        // `std::io::Error`, which is core's.
        let own = self.of_item.get(&Item::Mod(ROOT));
        let mut path = asked.clone();
        if own.is_some_and(|&i| self.entries[i].path[0] == path[0]) {
            path[0] = "crate";
        }
        if path.len() > 1
            && let Some(meant) = self.names.meant(ROOT, &path)
            && let Some(i) = self.meant_entry(&meant)
        {
            return vec![i];
        }
        let (last, before) = asked.split_last().expect("a split gives one or more");
        let ends = |e: &Entry| {
            let (name, within) = e.path.split_last().expect("a path has a name");
            let mut within = within.iter();
            name == last && before.iter().all(|b| within.any(|w| w == b))
        };
        (0..self.entries.len())
            .filter(|&i| ends(&self.entries[i]))
            .collect()
    }

    /// Why there's nothing called `name`, and what's near it.
    fn nothing(&self, name: &str) -> String {
        let packages: Vec<String> = (self.entries.iter())
            .filter(|e| e.kind == Kind::Module && e.path.len() == 1)
            .map(|e| format!("`{}`", e.path[0]))
            .collect();
        let (last, others) = packages.split_last().expect("the libraries, at least");
        let mut out = format!(
            "nothing is called `{name}` in {} or {last}",
            others.join(", ")
        );
        let paths: Vec<String> = self.entries.iter().map(|e| e.path.join("::")).collect();
        let last = name.rsplit("::").next().unwrap_or(name);
        // `list::Map` isn't there, and `map::Map` is.
        let near: Vec<&str> = match &self.find(last)[..] {
            [] => meant::nearest_paths(last, &paths),
            found => found.iter().take(4).map(|&i| paths[i].as_str()).collect(),
        };
        if !near.is_empty() {
            let near: Vec<String> = near.iter().map(|p| format!("`{p}`")).collect();
            let _ = write!(out, "; there's {}", near.join(", "));
        }
        out
    }

    /// Entry `i`: its declaration and its doc comment, and what's in it, a
    /// sentence each.
    fn show_one(&self, i: usize, out: &mut String) {
        let e = &self.entries[i];
        if !out.is_empty() {
            out.push('\n');
        }
        let needs = match self.in_prelude(i) {
            true => ", in scope without a `use`",
            false => "",
        };
        let _ = writeln!(out, "{}{needs}\n", e.path.join("::"));
        if !e.code.is_empty() {
            let _ = writeln!(out, "{}\n", e.code);
        }
        push_indented(out, &markdown(&e.doc));
        if let Some(asks) = self.asks(i) {
            push_indented(out, &format!("\n{asks}"));
        }
        for (n, &h) in e.has.iter().enumerate() {
            if n == 0 {
                out.push('\n');
            }
            self.list(h, out);
        }
        for (name, item) in &e.elsewhere {
            if let Some(&there) = self.of_item.get(&owner(*item)) {
                let there = &self.entries[there].path;
                let _ = match *item {
                    Item::Variant(..) => writeln!(out, "use {}::{name}", there.join("::")),
                    _ if there[there.len() - 1] == *name => {
                        writeln!(out, "use {}", there.join("::"))
                    }
                    _ => writeln!(out, "use {} as {name}", there.join("::")),
                };
            }
        }
        for (n, &impl_) in e.impls.iter().enumerate() {
            if n == 0 {
                out.push('\n');
            }
            let _ = writeln!(out, "{}", self.impls[impl_].code);
        }
        if !e.derived.is_empty() {
            let by: Vec<String> = (e.derived.iter())
                .map(|&d| self.entries[d].path.join("::"))
                .collect();
            out.push('\n');
            push_wrapped(out, "", &format!("derived by {}", by.join(", ")));
        }
    }

    /// Adds entry `i` as in a list: its doc comment's first sentence, and
    /// what it is.
    fn list(&self, i: usize, out: &mut String) {
        push_wrapped(
            out,
            "/// ",
            &first_sentence(&markdown(&self.entries[i].doc)),
        );
        let _ = writeln!(out, "{}", self.brief(i));
    }

    /// What an entry is, for a list: a function's signature, and of a type
    /// or a trait what it's called.
    fn brief(&self, i: usize) -> String {
        let e = &self.entries[i];
        match e.kind {
            Kind::Module => format!("mod {}", e.path.join("::")),
            Kind::Type => {
                let mut lines = e
                    .code
                    .lines()
                    .skip_while(|l| l.starts_with("#[") || *l == ")]");
                // A `derive` of several lines.
                let line = lines.find(|l| !l.starts_with(' ') && *l != ")]");
                let line = line.unwrap_or_default();
                line.split(" {").next().unwrap_or(line).to_string()
            }
            _ => e.code.clone(),
        }
    }

    /// Is entry `i` something every module has, by the prelude?
    fn in_prelude(&self, i: usize) -> bool {
        let modules = &self.names.modules;
        modules.prelude.is_some_and(|p| {
            let types = modules.mods[p].names(Ns::Types).values();
            let mut all = types.chain(modules.mods[p].names(Ns::Values).values());
            all.any(|b| self.of_item.get(&b.item) == Some(&i))
        })
    }

    /// What an impl of trait `i` writes, if it's one with anything to, and
    /// not all there is.
    fn asks(&self, i: usize) -> Option<String> {
        let e = &self.entries[i];
        // Nobody else writes one of a sealed trait's.
        if e.code.starts_with("sealed ") {
            return None;
        }
        let of = |kind: Kind| {
            let has = e.has.iter().map(|&h| &self.entries[h]);
            let names = has
                .filter(move |h| h.kind == kind)
                .filter_map(|h| h.path.last());
            names.map(|n| format!("`{n}`")).collect::<Vec<_>>()
        };
        let (asked, given) = (of(Kind::Asked), of(Kind::Given));
        let (last, others) = asked.split_last()?;
        if given.is_empty() {
            return None;
        }
        Some(match others.is_empty() {
            true => format!("An impl writes {last}, and has the rest from it."),
            false => format!(
                "An impl writes {} and {last}, and has the rest from them.",
                others.join(", ")
            ),
        })
    }

    /// The entry that says what `meant` is.
    fn meant_entry(&self, meant: &Meant) -> Option<usize> {
        let (item, name) = match meant {
            Meant::Item(item) => (item, None),
            Meant::Of(item, name) => (item, Some(name)),
        };
        let &i = self.of_item.get(&owner(*item))?;
        match name {
            None => Some(i),
            Some(name) => self
                .member(i, name)
                .or_else(|| self.declares(i, name).then_some(i)),
        }
    }

    /// The method, or the like, of type or trait `i` called `name`.
    fn member(&self, i: usize, name: &str) -> Option<usize> {
        let has = self.entries[i].has.iter().copied();
        let named = |h: &usize| self.entries[*h].path.last().is_some_and(|n| n == name);
        has.filter(named)
            .min_by_key(|&h| self.entries[h].kind == Kind::Law)
    }

    /// Is `name` a variant or a field in type `i`'s declaration?
    fn declares(&self, i: usize, name: &str) -> bool {
        match self.type_of(i).map(|t| &self.names.prog.types[t]) {
            Some(TypeDecl::Enum(e)) => e.variants.iter().any(|v| v.name.name == name),
            Some(TypeDecl::Struct(s)) => {
                (s.fields.iter()).any(|f| f.vis.is_export() && f.name.name == name)
            }
            _ => false,
        }
    }
}

/// The item whose entry shows `item`: a variant's enum.
fn owner(item: Item) -> Item {
    match item {
        Item::Variant(t, _) => Item::Type(t),
        item => item,
    }
}

/// Adds `text` on lines about as long as doc comments' are, each after
/// `start`, with what's in code whole on one. Nothing for no text.
fn push_wrapped(out: &mut String, start: &str, text: &str) {
    let mut code = false;
    let words = text.split(|c: char| {
        code ^= c == '`';
        c == ' ' && !code
    });
    let mut line = String::new();
    for word in words.filter(|w| !w.is_empty()) {
        let long = start.len() + line.chars().count() + 1 + word.chars().count() > 80;
        if long && !line.is_empty() {
            let _ = writeln!(out, "{start}{line}");
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        let _ = writeln!(out, "{start}{line}");
    }
}

/// Adds `text`, four spaces in, and nothing for no text.
fn push_indented(out: &mut String, text: &str) {
    for line in text.lines() {
        let _ = match line.is_empty() {
            true => writeln!(out),
            false => writeln!(out, "    {line}"),
        };
    }
}

/// The pages.
impl Docs {
    /// Each module's page, in Markdown as mdBook reads it, and where it
    /// goes: `core/iter.md`. Of the libraries built in, or of the program's
    /// own library if there's a program.
    ///
    /// Each entry says where it's written if there's a `source`, what a path
    /// from the packages' directory goes after: `<source>/core/iter.t#L7`.
    pub fn pages(&self, source: Option<&str>) -> Vec<(PathBuf, String)> {
        let on_page = |i: &usize| self.entries[*i].kind == Kind::Module && self.has_page(*i);
        (0..self.entries.len())
            .filter(on_page)
            .map(|i| (self.file(i).into(), self.page(i, source)))
            .collect()
    }

    /// The file of module entry `i`'s page.
    fn file(&self, i: usize) -> String {
        self.entries[i].path.join("/") + ".md"
    }

    fn page(&self, page: usize, source: Option<&str>) -> String {
        let e = &self.entries[page];
        let mut out = format!("# {}\n\n", e.path.join("::"));
        self.push_doc(&mut out, page, &markdown(&e.doc));
        let mut kinds: Vec<(&str, &[Kind])> = vec![
            ("Modules", &[Kind::Module]),
            ("Types", &[Kind::Type, Kind::BuiltIn]),
            ("Traits", &[Kind::Trait]),
            ("Constants", &[Kind::Const]),
            ("Functions", &[Kind::Fn]),
        ];
        // What the module starts with comes first.
        kinds.sort_by_key(|(_, kinds)| {
            (e.has.iter()).position(|&h| kinds.contains(&self.entries[h].kind))
        });
        for (title, kinds) in kinds {
            let has = e
                .has
                .iter()
                .filter(|&&h| kinds.contains(&self.entries[h].kind));
            let lines: Vec<String> = has
                .map(|&h| {
                    let it = &self.entries[h];
                    let name = match it.kind {
                        Kind::Module => it.path.join("::"),
                        _ => it.path[it.path.len() - 1].clone(),
                    };
                    let says = first_sentence(&markdown(&it.doc));
                    let says = if says.is_empty() {
                        says
                    } else {
                        format!(": {says}")
                    };
                    format!("- [`{name}`]({}){says}\n", self.link(page, h))
                })
                .collect();
            if !lines.is_empty() {
                let _ = writeln!(out, "**{title}**\n\n{}", lines.concat());
            }
        }
        let elsewhere: Vec<String> = (e.elsewhere.iter())
            .filter_map(|(name, item)| {
                let there = *self.of_item.get(&owner(*item))?;
                let of = &self.entries[self.entries[there].page].path;
                let link = self.linked(page, there, name);
                Some(format!("- {link}, of `{}`\n", of.join("::")))
            })
            .collect();
        if !elsewhere.is_empty() {
            let _ = writeln!(out, "**From elsewhere**\n\n{}", elsewhere.concat());
        }
        for &h in &e.has {
            if self.entries[h].kind != Kind::Module {
                self.push_entry(&mut out, h, source);
                for &m in &self.entries[h].has {
                    self.push_entry(&mut out, m, source);
                }
            }
        }
        out.truncate(out.trim_end().len());
        out + "\n"
    }

    fn push_entry(&self, out: &mut String, i: usize, source: Option<&str>) {
        let e = &self.entries[i];
        let name = &e.path[e.path.len() - 1];
        self.push_doc(out, i, &markdown(&e.before));
        // By its name alone, which is what's searched for, and the site's
        // search takes `List::push` as one word; and whose it is, below.
        let _ = match (e.of, e.kind) {
            (Some(_), Kind::Law) => writeln!(out, "### law `{name}` {{#{}}}\n", e.id),
            (Some(_), _) => writeln!(out, "### `{name}` {{#{}}}\n", e.id),
            (None, _) => writeln!(out, "## `{name}` {{#{}}}\n", e.id),
        };
        let _ = writeln!(out, "```rust\n{}\n```\n", e.code);
        self.push_doc(out, i, &markdown(&e.doc));
        if let Some(asks) = self.asks(i) {
            let _ = writeln!(out, "{asks}\n");
        }
        let last = |i: usize| self.entries[i].path[self.entries[i].path.len() - 1].as_str();
        let names: Vec<String> = (self.named_in(i).into_iter())
            .map(|to| self.linked(e.page, to, last(to)))
            .collect();
        let small: Vec<String> = [
            e.of.map(|of| format!("`{}::{name}`", last(of))),
            (!names.is_empty()).then(|| format!("See {}", names.join(", "))),
            source.map(|s| format!("[source]({s}/{})", self.written_at(e.at))),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !small.is_empty() {
            let _ = writeln!(out, "<small>{}</small>\n", small.join(" · "));
        }
        self.push_impls(out, i);
    }

    /// The types and traits entry `i`'s declaration names, which can't be
    /// links there, as it's code: but for the prelude's, which every other
    /// has, and its own type.
    fn named_in(&self, i: usize) -> Vec<usize> {
        let e = &self.entries[i];
        let mut found = Vec::new();
        for line in e
            .code
            .lines()
            .filter(|l| !l.trim_start().starts_with("///"))
        {
            for path in line.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')) {
                let path: Vec<&str> = path.trim_matches(':').split("::").collect();
                if !path
                    .last()
                    .is_some_and(|n| n.starts_with(char::is_uppercase))
                {
                    continue;
                }
                let Some(meant @ Meant::Item(Item::Type(_) | Item::Trait(_))) =
                    self.names.meant(e.module, &path)
                else {
                    continue;
                };
                if let Some(to) = self.meant_entry(&meant)
                    && to != i
                    && Some(to) != e.of
                    && !found.contains(&to)
                    && !self.in_prelude(to)
                    && self.has_page(to)
                {
                    found.push(to);
                }
            }
        }
        found
    }

    /// The traits a type has, or, folded up, the types that have a trait,
    /// with what's said of each: on the type's page, if it has one.
    fn push_impls(&self, out: &mut String, i: usize) {
        let e = &self.entries[i];
        let of_trait = e.kind == Kind::Trait;
        let mut lines = String::new();
        for &n in &e.impls {
            let d = &self.impls[n];
            let of = if of_trait { d.of } else { Some(d.trait_) };
            let _ = match of {
                Some(of) => {
                    let other = &self.entries[of];
                    // Which `Iter`, of a trait that five of them have.
                    let name = match of_trait && other.page != e.page {
                        true => other.path.join("::"),
                        false => other.path[other.path.len() - 1].clone(),
                    };
                    let link = self.linked(e.page, of, &name);
                    write!(lines, "- {link}: `{}`", d.code)
                }
                None => write!(lines, "- `{}`", d.code),
            };
            if !d.picks.is_empty() {
                let _ = write!(lines, ", where {}", d.picks.join(" and "));
            }
            lines.push('\n');
            let methods =
                (d.methods.iter()).map(|(name, doc)| format!("\n\n`{name}`: {}", doc.markdown()));
            let said = markdown(&d.doc) + &methods.collect::<String>();
            if !said.is_empty() && self.said_at(d) == i {
                let mut doc = String::new();
                self.push_text(&mut doc, e.page, d.module, None, &[], &said);
                lines.push('\n');
                for line in doc.trim_end().lines() {
                    let line = format!("  {line}");
                    let _ = writeln!(lines, "{}", line.trim_end());
                }
                lines.push('\n');
            }
        }
        if !e.derived.is_empty() {
            let last = |d: usize| self.entries[d].path[self.entries[d].path.len() - 1].as_str();
            let by: Vec<String> = (e.derived.iter())
                .map(|&d| self.linked(e.page, d, last(d)))
                .collect();
            let _ = write!(lines, "\nDerived by {}.", by.join(", "));
        }
        if lines.is_empty() {
            return;
        }
        let lines = lines.trim();
        let _ = match of_trait {
            true => writeln!(
                out,
                "<details><summary>Impls, {}</summary>\n\n{lines}\n\n</details>\n",
                e.impls.len() + e.derived.len()
            ),
            false => writeln!(out, "**Impls**\n\n{lines}\n"),
        };
    }

    /// `core/iter.t#L7`: the file and line of an offset in the sources.
    fn written_at(&self, at: usize) -> String {
        let (file, span) = self.sources.local(crate::error::Span::new(at, at));
        let line = self.sources.src(file)[..span.start].matches('\n').count() + 1;
        let path = file.path.to_string_lossy().replace('\\', "/");
        let path = match file.is_library() {
            true => path.replace(['<', '>'], ""),
            false => {
                let first = self.sources.first().path.parent().unwrap_or(Path::new(""));
                let path = file.path.strip_prefix(first).unwrap_or(&file.path);
                path.to_string_lossy().replace('\\', "/")
            }
        };
        format!("{path}#L{line}")
    }

    /// The address of entry `to` on a page of module entry `from`.
    fn link(&self, from: usize, to: usize) -> String {
        let e = &self.entries[to];
        let anchor = match e.kind {
            Kind::Module => String::new(),
            _ => format!("#{}", e.id),
        };
        if e.page == from && e.kind != Kind::Module {
            return anchor;
        }
        // From the directory `from`'s page is in: up to where they part.
        let here = &self.entries[from].path;
        let here = &here[..here.len() - 1];
        let there = &self.entries[e.page].path;
        let same = (here.iter().zip(&there[..there.len() - 1]))
            .take_while(|(a, b)| a == b)
            .count();
        let up = "../".repeat(here.len() - same);
        format!("{up}{}.md{anchor}", there[same..].join("/"))
    }

    /// `name`, as code, a link to entry `to` if that's on one of the pages
    /// written.
    fn linked(&self, from: usize, to: usize, name: &str) -> String {
        match self.has_page(to) {
            true => format!("[`{name}`]({})", self.link(from, to)),
            false => format!("`{name}`"),
        }
    }

    /// Is entry `i` on one of the pages written?
    fn has_page(&self, i: usize) -> bool {
        let page = &self.entries[self.entries[i].page];
        (self.written).contains(&self.names.prog.package_of(page.module))
    }

    /// The entry that what's said of impl `d` is with: its type's, or its
    /// trait's if the type is on no page.
    fn said_at(&self, d: &ImplOf) -> usize {
        d.of.filter(|&of| self.has_page(of)).unwrap_or(d.trait_)
    }

    /// Adds `doc`, entry `i`'s, and a blank line.
    fn push_doc(&self, out: &mut String, i: usize, doc: &str) {
        let e = &self.entries[i];
        self.push_text(out, e.page, e.module, Some(i), &e.params, doc);
    }

    /// Adds `doc`, a doc comment written in module `m`, of entry `of`, if
    /// it has one, to `page`: with its headings in bold, as the page's are
    /// what it's of, and each name in it that says something else a link,
    /// the first time.
    fn push_text(
        &self,
        out: &mut String,
        page: usize,
        m: usize,
        of: Option<usize>,
        params: &[String],
        doc: &str,
    ) {
        if doc.trim().is_empty() {
            return;
        }
        let mut linked: HashSet<usize> = of.into_iter().collect();
        let mut text = String::new();
        // The site colors T as Rust.
        let doc = examples::fences_as(doc, "rust");
        let lines: Vec<&str> = doc.lines().collect();
        let code = examples::blocks(&lines);
        for (n, line) in lines.iter().enumerate() {
            if code.iter().any(|b| b.lines.contains(&n)) {
                self.push_linked(out, page, m, of, params, &mut linked, &text);
                text.clear();
                let _ = writeln!(out, "{line}");
                continue;
            }
            match line.trim_start_matches('#').strip_prefix(' ') {
                Some(title) if line.starts_with('#') => {
                    let _ = writeln!(text, "**{title}**");
                }
                _ => {
                    let _ = writeln!(text, "{line}");
                }
            }
        }
        self.push_linked(out, page, m, of, params, &mut linked, &text);
        out.push('\n');
    }

    #[allow(clippy::too_many_arguments)]
    fn push_linked(
        &self,
        out: &mut String,
        page: usize,
        m: usize,
        of: Option<usize>,
        params: &[String],
        linked: &mut HashSet<usize>,
        text: &str,
    ) {
        // What's in code is every other piece.
        for (n, piece) in text.split('`').enumerate() {
            if n % 2 == 0 {
                out.push_str(piece);
                continue;
            }
            match self.said(m, of, params, piece) {
                Some(to) if linked.insert(to) => out.push_str(&self.linked(page, to, piece)),
                _ => {
                    let _ = write!(out, "`{piece}`");
                }
            }
        }
    }

    /// The entry a piece of code in entry `of`'s doc comment names, if it's
    /// a name, with or without what it's called with: `push`, `push(v)`,
    /// `List<T>`, `Ordering::Less`.
    fn said(&self, m: usize, of: Option<usize>, params: &[String], code: &str) -> Option<usize> {
        let name = code.split(['(', '<']).next().unwrap_or(code);
        let rest = &code[name.len()..];
        let word = |s: &str| {
            s.starts_with(|c: char| c.is_alphabetic() || c == '_')
                && s.chars().all(|c| c.is_alphanumeric() || c == '_')
        };
        let closed = |open: char, close: char| {
            rest.starts_with(open)
                && rest.ends_with(close)
                && rest[1..rest.len() - 1].find([open, close]).is_none()
        };
        let path: Vec<&str> = name.split("::").collect();
        if !path.iter().all(|s| word(s))
            || !(rest.is_empty() || closed('(', ')') || closed('<', '>'))
        {
            return None;
        }
        let of_type = of.map(|i| self.entries[i].of.unwrap_or(i));
        if let [name] = path[..] {
            if params.iter().any(|p| p == name) {
                return None;
            }
            let member = of_type.and_then(|t| self.member(t, name));
            if member.is_some() {
                return member;
            }
        }
        if let (["Self", name], Some(t)) = (&path[..], of_type) {
            return self.member(t, name);
        }
        self.meant_entry(&self.names.meant(m, &path)?)
    }
}

/// Does `d`'s type have only parameters, that nothing is asked of, so that
/// its methods are those of every such type?
fn plain(d: &ImplDecl) -> bool {
    let g = &d.generics;
    let param = |t: &TypeExpr| match &t.kind {
        TypeExprKind::Named(n, args) => args.is_empty() && g.types.iter().any(|p| p.name == *n),
        TypeExprKind::Lifetime(_) => true,
        _ => false,
    };
    let args = match &d.self_ty.kind {
        TypeExprKind::Named(_, args) => args.iter().all(param),
        TypeExprKind::Slice(t) | TypeExprKind::Array(t, _) => param(t),
        _ => false,
    };
    args && g.bounds.is_empty() && g.wheres.is_empty()
}

/// A doc comment in Markdown, or nothing.
fn markdown(doc: &Option<DocComment>) -> String {
    doc.as_ref().map_or(String::new(), DocComment::markdown)
}

/// The first sentence of `doc`, on one line: what a list says of it.
fn first_sentence(doc: &str) -> String {
    let doc = doc.trim_start();
    let paragraph = doc.split("\n\n").next().unwrap_or(doc);
    let text = paragraph.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut code = false;
    for (i, c) in text.char_indices() {
        match c {
            '`' => code = !code,
            '.' | '?' | '!' if !code => {
                let after = &text[i + 1..];
                let next = after.trim_start().chars().next();
                let ends = after.starts_with(' ') && next.is_some_and(|n| !n.is_lowercase());
                // `a`, `b`, .. `z`: not an end.
                let dots = text[..i].ends_with('.') && next.is_some_and(|n| !n.is_uppercase());
                if ends && !dots {
                    return text[..=i].to_string();
                }
            }
            _ => {}
        }
    }
    text
}
