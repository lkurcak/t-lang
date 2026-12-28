//! What a name that isn't there may have meant.
//!
//! The error for a name that nothing here has goes on with what was most
//! likely meant, where the checker can tell:
//!
//! - what is there and spelled nearly so, or with the same words: `len`
//!   for `lenght`, `Atomic` for `AtomicUsize` (`closest`);
//! - what gives a value that has it: `text.as_str().trim()`, of a `String`;
//! - the library's item that does it: `core::num::wrapping_add(a, b)` for
//!   `a.wrapping_add(b)`, `core::mem::swap` for `std::mem::swap`;
//! - what T has for the few names of Rust's that nothing here is near:
//!   `alloc::list::List` for `Vec`.
//!
//! It adds words, and a fix for editors, to an error that's certain
//! already: nothing here decides whether a program checks. What it names is
//! always there, and can be named from where the error is, so it's said as
//! what there is ("it has `len`"), not as a question; whether it's what was
//! wanted is the reader's to say.

use super::Checker;
use super::modules::{Asked, Item, Modules, Ns};
use super::scope::FnDef;
use super::traits::{Missing, bind_params, could_match};
use super::unify::has_vars;
use crate::ast::*;
use crate::error::{Edit, Error, Fix, Span};
use crate::traits::ImplDef;
use crate::types::{AdtKind, Subst, Type, struct_fields};
use std::collections::HashMap;

/// The most names an error lists.
const MOST: usize = 4;

/// The longest text of the program's that an error writes again, in what
/// to write instead.
const LONGEST: usize = 40;

/// The types of Rust's whose names don't say which of T's they are. The
/// rest, as `AtomicUsize` or `VecDeque`, have T's name in them (`of_rust`);
/// so do the maps', but that's an iterator's too.
const RUST: &[(&str, &str)] = &[
    ("Vec", "alloc::list::List"),
    ("HashMap", "alloc::map::Map"),
    ("BTreeMap", "alloc::map::Map"),
];

/// The methods of Rust's whose names say nothing like T's.
const RUST_METHODS: &[(&str, &str)] = &[("notify_one", "wake_one"), ("notify_all", "wake_all")];

/// What was most likely meant.
pub(super) struct Meant {
    /// What the message says after a `; `.
    says: String,
    fix: Option<Fix>,
}

impl Meant {
    fn new(says: impl Into<String>, fix: Option<Fix>) -> Meant {
        Meant {
            says: says.into(),
            fix,
        }
    }

    /// `e`, which also says it.
    pub(super) fn said(self, mut e: Error) -> Error {
        e.message.push_str("; ");
        e.message.push_str(&self.says);
        e.fixes.extend(self.fix);
        e
    }

    /// `e`, which also says what `meant` is, if anything.
    pub(super) fn or_not(meant: Option<Meant>, e: Error) -> Error {
        match meant {
            Some(meant) => meant.said(e),
            None => e,
        }
    }

    /// The one of `names`, those of something's parts, that was most
    /// likely meant by `asked`, written at `at`.
    pub(super) fn nearest<'a>(
        asked: &str,
        names: impl IntoIterator<Item = &'a str>,
        at: Span,
    ) -> Option<Meant> {
        Meant::one_of("it has", &spelled(asked, names), at)
    }

    /// That there are items at `paths`, if there are any.
    fn paths(paths: &[String]) -> Option<Meant> {
        let paths: Vec<&str> = paths.iter().take(MOST).map(String::as_str).collect();
        let mut meant = Meant::one_of("there's", &paths, Span::new(0, 0))?;
        meant.fix = None;
        Some(meant)
    }

    /// That `name`, which isn't in scope in module `m`, is the item at
    /// `path`, for a `use` to bring in.
    fn import(modules: &Modules, m: usize, name: &str, path: &str) -> Meant {
        let edit = Edit::insert(modules.ends[m], format!("\nuse {path};\n"));
        Meant::new(
            format!("import it with `use {path};`"),
            Some(Fix::new(format!("import `{name}`"), vec![edit])),
        )
    }

    /// That `whose` has `names`, one of which was meant by what's written
    /// at `at`, if there are any.
    fn one_of(whose: &str, names: &[&str], at: Span) -> Option<Meant> {
        let quoted: Vec<String> = names.iter().map(|n| format!("`{n}`")).collect();
        let (last, rest) = quoted.split_last()?;
        let fix = rest.is_empty().then(|| {
            Fix::new(
                format!("write {last}"),
                vec![Edit::replace(at, names[0].to_string())],
            )
        });
        let list = match rest {
            [] => last.clone(),
            _ => format!("{} and {last}", rest.join(", ")),
        };
        Some(Meant::new(format!("{whose} {list}"), fix))
    }
}

/// How near a name is to one that was asked for, nearest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Near {
    /// Spelled nearly so, with this many letters to change.
    Spelled(usize),
    /// The words of one are among the other's, which has this many more;
    /// and this many of them only start alike, as `len` and `length`.
    Within(usize, usize),
    /// They have a word in common.
    Shares,
}

/// How near `have` is to `asked`, if it is at all.
fn near(asked: &str, have: &str) -> Option<Near> {
    let plain = |s: &str| -> Vec<char> {
        (s.chars().filter(|c| *c != '_'))
            .flat_map(char::to_lowercase)
            .collect()
    };
    let (a, b) = (plain(asked), plain(have));
    let letters = edits(&a, &b);
    if letters == 0 {
        return Some(Near::Spelled(0));
    }
    // A type is never what was meant by a function's or a module's name.
    let capital = |s: &str| s.starts_with(char::is_uppercase);
    if capital(asked) != capital(have) {
        return None;
    }
    // A letter in three, so a name of two has none to spare.
    if letters <= a.len() / 3 {
        return Some(Near::Spelled(letters));
    }
    let (a, b) = (words(asked), words(have));
    let (few, many) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    // `len` and `length`, `cap` and `capacity`, are one word.
    let alike = |x: &String, y: &String| {
        x.len().min(y.len()) >= 3 && (x.starts_with(y.as_str()) || y.starts_with(x))
    };
    let (shared, rest): (Vec<&String>, Vec<&String>) = few.iter().partition(|w| many.contains(w));
    let start: Vec<&String> = (rest.iter().copied())
        .filter(|w| many.iter().any(|m| alike(w, m)))
        .collect();
    if start.len() == rest.len() && 2 * few.len() >= many.len() {
        return Some(Near::Within(many.len() - few.len(), start.len()));
    }
    // `get`, `set`, `mut` and the like are in too many names to say much.
    (shared.iter().chain(&start).any(|w| w.len() >= 4)).then_some(Near::Shares)
}

/// The words of a name, in lowercase: `read`, `to` and `end` of
/// `read_to_end`, `btree` and `map` of `BTreeMap`.
fn words(name: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut lower = false;
    for c in name.chars() {
        if c == '_' || c.is_uppercase() && lower {
            out.push(String::new());
        }
        lower = c.is_lowercase() || c.is_numeric();
        if c != '_' {
            out.last_mut().expect("one").extend(c.to_lowercase());
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

/// How many letters to add, take out, change, or swap with the next one
/// make `a` into `b`, each changed once at most.
fn edits(a: &[char], b: &[char]) -> usize {
    // `rows[i][j]` is that of the first `i` of `a` and the first `j` of `b`.
    let mut rows = vec![(0..=b.len()).collect::<Vec<usize>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let changed = rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut least = changed.min(rows[i - 1][j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(rows[i - 2][j - 2] + 1);
            }
            row.push(least);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

/// Those of `have` nearest to `asked`, nearest first, and then by name: the
/// ones spelled most nearly so, or with just the same words, if any are, or
/// else those with words in common.
fn closest<'a>(asked: &str, have: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut found: Vec<(Near, &str)> = (have.into_iter())
        .filter(|name| *name != asked)
        .filter_map(|name| Some((near(asked, name)?, name)))
        .collect();
    found.sort();
    found.dedup();
    match found.first() {
        Some(&(best @ (Near::Spelled(_) | Near::Within(0, _)), _)) => {
            found.retain(|(near, _)| *near == best);
        }
        // `Atomic` and not `Atom`, for `AtomicUsize`.
        Some((Near::Within(_, 0), _)) => {
            found.retain(|(near, _)| !matches!(near, Near::Within(_, 1..)));
        }
        _ => {}
    }
    found.truncate(MOST);
    found.into_iter().map(|(_, name)| name).collect()
}

/// Those of `have` spelled most nearly as `asked`: for what's in scope, or
/// a type's fields, where a word in common says little.
fn spelled<'a>(asked: &str, have: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut found = closest(asked, have);
    found.retain(|name| matches!(near(asked, name), Some(Near::Spelled(_))));
    found
}

/// The one type or trait of the libraries, by its path, that Rust's `asked`
/// is here: `alloc::map::Map` for `HashMap`.
fn of_rust(asked: &str, paths: &[String]) -> Option<String> {
    if let Some((_, path)) = RUST.iter().find(|(name, _)| *name == asked) {
        return paths.iter().find(|p| p == path).cloned();
    }
    let last = |p: &String| p.rsplit("::").next().unwrap_or(p).to_string();
    let mut found: Vec<(Near, &String)> = (paths.iter())
        .filter_map(|p| Some((near(asked, &last(p))?, p)))
        .filter(|(near, _)| matches!(near, Near::Spelled(_) | Near::Within(_, 0)))
        .collect();
    found.sort();
    match found[..] {
        [(_, path)] => Some(path.clone()),
        [(best, path), (next, _), ..] if best < next => Some(path.clone()),
        _ => None,
    }
}

/// Those of `paths` that `asked`, a name that none of them ends in, most
/// likely meant: what's there for a name of Rust's, or what ends in a name
/// near it. For `t doc`, whose names are of all kinds at once.
pub(crate) fn nearest_paths<'a>(asked: &str, paths: &'a [String]) -> Vec<&'a str> {
    if let Some(path) = (RUST.iter().find(|(name, _)| *name == asked))
        .and_then(|(_, here)| paths.iter().find(|p| p == here))
    {
        return vec![path];
    }
    let last = |p: &'a String| p.rsplit("::").next().unwrap_or(p);
    let names = match RUST_METHODS.iter().find(|(name, _)| *name == asked) {
        Some((_, here)) => vec![*here],
        None => closest(asked, paths.iter().map(last)),
    };
    let of = |name: &'a str| paths.iter().filter(move |p| last(p) == name);
    let mut found: Vec<&str> = names
        .iter()
        .flat_map(|n| of(n))
        .map(String::as_str)
        .collect();
    found.truncate(MOST);
    found
}

impl Modules {
    /// The paths of the items in namespace `ns` that can be named from
    /// module `from`, declared by the libraries built in if they're to be
    /// `libraries`', or else by the program, and that `is` one looked for.
    fn paths(
        &self,
        from: usize,
        libraries: bool,
        ns: Ns,
        is: impl Fn(&str, Item) -> bool,
    ) -> Vec<String> {
        let mut out: Vec<String> = (self.mods.iter().enumerate())
            .filter(|&(m, _)| self.in_library(m) == libraries && self.nameable(m, from))
            .flat_map(|(m, module)| {
                (module.names(ns).iter())
                    .filter(|(name, b)| {
                        let seen = self.visible(b.module, b.level, from);
                        seen && b.import.is_none() && is(name, b.item)
                    })
                    .map(move |(name, _)| format!("{}::{name}", self.full_path(m)))
            })
            .collect();
        out.sort();
        out
    }

    /// The names in module `m`'s namespace `ns` that `from` can see, of
    /// items that `is` one looked for.
    fn seen(&self, m: usize, from: usize, ns: Ns, is: impl Fn(Item) -> bool) -> Vec<&str> {
        (self.mods[m].names(ns).iter())
            .filter(|(_, b)| self.visible(b.module, b.level, from) && is(b.item))
            .map(|(name, _)| name.as_str())
            .collect()
    }

    /// The names in scope at the level of module `m` in namespace `ns`, of
    /// items that `is` one looked for.
    fn in_scope(&self, m: usize, ns: Ns, is: impl Fn(Item) -> bool) -> Vec<&str> {
        let mut out = self.seen(m, m, ns, &is);
        if let Some(prelude) = self.prelude {
            out.extend(self.seen(prelude, m, ns, &is));
        }
        out
    }

    /// What path `asked` may have meant, where module `m`, which its first
    /// `i` segments name, has no item by the name of the next.
    pub(super) fn meant_item(&self, asked: Asked, m: usize, i: usize) -> Option<Meant> {
        let Asked {
            from,
            path,
            ns,
            alone,
        } = asked;
        let (asked, last) = (&path[i], &path.last()?.name);
        let ends = i + 1 == path.len();
        // Rust's `std::u32::MAX`; a type of the language's own is in none.
        if let Some(call) = (i + 2 == path.len())
            .then(|| extreme(&asked.name, last))
            .flatten()
        {
            return Some(Meant::new(format!("it's `{call}`"), None));
        }
        if crate::types::IntTy::named(&asked.name).is_some()
            || crate::types::FloatTy::named(&asked.name).is_some()
        {
            let says = format!("`{}` is built in, and has no module", asked.name);
            return Some(Meant::new(says, None));
        }
        // The same path in another library: Rust's `std` has all of core's.
        let elsewhere = || {
            let others = (self.libraries.iter())
                .filter(|&&l| i > 0 && l != m && self.libraries.contains(&m))
                .filter(|&&l| self.nameable(l, from));
            let found = others.filter_map(|&l| Some((l, self.goes_on(l, &path[i..])?)));
            found.max_by_key(|&(_, n)| n)
        };
        let elsewhere = elsewhere().map(|(library, n)| {
            let name = &self.mods[library].path;
            let rest: Vec<&str> = (path[i..i + n].iter()).map(|s| s.name.as_str()).collect();
            let fix = (alone && i == 1).then(|| {
                Fix::new(
                    format!("write `{name}`"),
                    vec![Edit::replace(path[0].span, name.clone())],
                )
            });
            let says = format!("it's `{name}::{}`", rest.join("::"));
            (i + n == path.len(), Meant::new(says, fix))
        });
        let part = match elsewhere {
            Some((true, whole)) => return Some(whole),
            Some((false, part)) => Some(part),
            None => None,
        };
        // Another item of the module.
        let mut names = Vec::new();
        if !ends || ns != Some(Ns::Values) {
            names.extend(self.seen(m, from, Ns::Types, |_| true));
        }
        if ends && ns != Some(Ns::Types) {
            names.extend(self.seen(m, from, Ns::Values, |_| true));
        }
        let names = closest(&asked.name, names);
        if !names.is_empty() {
            return Meant::one_of("it has", &names, asked.span);
        }
        // What the path ends with, wherever it is; or else how much of it
        // is in another library.
        let named = |name: &str, _: Item| name == last.as_str();
        let mut found = self.paths(from, true, Ns::Types, named);
        found.extend(self.paths(from, true, Ns::Values, named));
        if found.is_empty() {
            let a_type = |_: &str, item| matches!(item, Item::Type(_) | Item::Trait(_));
            found.extend(of_rust(last, &self.paths(from, true, Ns::Types, a_type)));
        }
        Meant::paths(&found).or(part)
    }

    /// How many of `path`'s segments go on from library `library`: all of
    /// them, or those that name modules of it, if any do.
    fn goes_on(&self, library: usize, path: &[Ident]) -> Option<usize> {
        let mut m = library;
        for (n, seg) in path.iter().enumerate() {
            let get = |ns| {
                (self.mods[m].names(ns).get(&seg.name))
                    .filter(|b| b.level == Level::Export)
                    .map(|b| b.item)
            };
            match (get(Ns::Types), get(Ns::Values)) {
                (Some(Item::Mod(inner)), _) => m = inner,
                (Some(_), _) | (_, Some(_)) => return Some(path.len()),
                (None, None) => return (n > 0).then_some(n),
            }
        }
        Some(path.len())
    }
}

/// The call that gives Rust's `ty::MAX` or `ty::MIN`, of a type of numbers.
fn extreme(ty: &str, name: &str) -> Option<String> {
    let float = crate::types::FloatTy::named(ty).is_some();
    if !float && crate::types::IntTy::named(ty).is_none() {
        return None;
    }
    Some(match (name, float) {
        ("MAX", false) => format!("core::num::greatest::<{ty}>()"),
        ("MIN", false) => format!("core::num::least::<{ty}>()"),
        ("MAX", true) => format!("{ty}::greatest()"),
        ("MIN", true) => format!("-{ty}::greatest()"),
        _ => return None,
    })
}

/// The error, less its place, for the name `start`, which nothing has, where
/// a path goes on from it: `start::f`. A type's name is no module's.
pub(super) fn unknown_start(start: &str) -> String {
    match start.starts_with(char::is_uppercase) {
        true => format!("unknown type `{start}`"),
        false => format!("unknown type or module `{start}`"),
    }
}

/// Adds to `e`, if it's that a type, trait or module is unknown, what was
/// meant, where that's known: one that's elsewhere, for the innermost
/// module of the program around it to import, `use alloc::boxed::Box;` for
/// `Box`, or if it's a module for the path to begin with, `core::mem` for
/// `mem`; or one that's named nearly so.
pub(super) fn unknown(prog: &Program, modules: &Modules, e: &mut Error) {
    let kinds = [
        ("unknown type `", [true, false, false]),
        ("unknown trait `", [false, true, false]),
        ("unknown module `", [false, false, true]),
        ("unknown type or module `", [true, false, true]),
    ];
    let found = kinds.iter().find_map(|(start, kinds)| {
        let name = e.message.strip_prefix(start)?.strip_suffix('`')?;
        Some((name.to_string(), *kinds))
    });
    let Some((name, [types, traits, mods])) = found else {
        return;
    };
    let around = |s: Span| s.start <= e.span.start && e.span.end <= s.end;
    let Some(m) = (0..prog.mods.len())
        .filter(|&m| !modules.in_library(m) && around(prog.mods[m].span))
        .min_by_key(|&m| prog.mods[m].span.end - prog.mods[m].span.start)
    else {
        return;
    };
    let is = |item| match item {
        Item::Type(_) => types,
        Item::Trait(_) => traits,
        Item::Mod(_) => mods,
        _ => false,
    };
    let at = Span::new(e.span.start, e.span.start + name.len());
    let named = |n: &str, item| n == name && is(item);
    let own = modules.paths(m, false, Ns::Types, named);
    let module = || {
        let theirs = modules.paths(m, true, Ns::Types, named);
        let path = match (&own[..], &theirs[..]) {
            ([path], _) | ([], [path]) => path,
            _ => return None,
        };
        let fix = Fix::new(
            format!("write `{path}`"),
            vec![Edit::replace(at, path.clone())],
        );
        Some(Meant::new(format!("it's `{path}`"), Some(fix)))
    };
    let import = || {
        let path = match &own[..] {
            [] => modules.library_type_or_trait(&name, traits)?,
            [path] => path.clone(),
            _ => return Meant::paths(&own),
        };
        Some(Meant::import(modules, m, &name, &path))
    };
    let near = || {
        let mut names = modules.in_scope(m, Ns::Types, is);
        if mods {
            names.extend(modules.packages_named(m));
        }
        Meant::one_of("there's", &spelled(&name, names), at)
    };
    let of_rust = || {
        let of_kind = |_: &str, item| is(item) && !matches!(item, Item::Mod(_));
        let path = of_rust(&name, &modules.paths(m, true, Ns::Types, of_kind));
        Meant::paths(path.as_slice())
    };
    let meant = match mods {
        true => module().or_else(near),
        false => import().or_else(near).or_else(of_rust),
    };
    if let Some(meant) = meant {
        *e = meant.said(e.clone());
    }
}

/// How a function takes the value it's first given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Takes {
    Value,
    Ref,
    Mut,
}

/// How a function of type `f` takes its first argument, and the type of
/// that, behind the reference if it takes one.
fn takes(f: &Type) -> Option<(Takes, &Type)> {
    let Type::Fn(sig) = f else {
        return None;
    };
    Some(match sig.params.first()? {
        Type::Ref(_, false, t) => (Takes::Ref, t),
        Type::Ref(_, true, t) => (Takes::Mut, t),
        t => (Takes::Value, t),
    })
}

/// `e` as text to put more after, if it's short: in parentheses if it wants
/// them.
fn text(e: &Expr) -> Option<String> {
    let text = crate::pretty::expr_text(e);
    let whole = !matches!(
        e.kind,
        ExprKind::Unary(..)
            | ExprKind::Binary(..)
            | ExprKind::As(..)
            | ExprKind::Lambda(..)
            | ExprKind::Range(..)
            | ExprKind::Assign(..)
            | ExprKind::Return(..)
            | ExprKind::Break(..)
            | ExprKind::Continue(..)
    );
    let short = text.len() <= LONGEST && !text.contains('\n');
    short.then(|| if whole { text } else { format!("({text})") })
}

/// `: `, and what `write` makes of the text of `e`, if that's short enough
/// to put more after.
fn shown(e: &Expr, write: impl Fn(&str) -> String) -> String {
    text(e).map_or_else(String::new, |x| format!(": `{}`", write(&x)))
}

/// `e` as an argument, with `before`, a `&` or `*`s, before it and `after`,
/// a call of a method, after it.
fn argument(before: &str, e: &Expr, after: &str) -> String {
    let alone = before.is_empty() && after.is_empty();
    let short = |text: &String| text.len() <= LONGEST && !text.contains('\n');
    let text = match alone {
        true => Some(crate::pretty::expr_text(e)).filter(short),
        false => text(e).map(|text| format!("{before}{text}{after}")),
    };
    text.unwrap_or_else(|| "..".to_string())
}

/// A call `x.m(args)`, of a method that what `x` is, or points to, hasn't.
pub(super) struct Called<'a> {
    pub(super) call: &'a Expr,
    pub(super) x: &'a Expr,
    /// How many references and boxes there are to look through in `x`.
    pub(super) derefs: usize,
    pub(super) targs: &'a [TypeExpr],
    pub(super) args: &'a [Expr],
}

impl Called<'_> {
    /// The fix that makes it a call of `path` with `x` first, `before` it
    /// and `after` it what's given.
    fn as_function(&self, path: &str, before: &str, after: &str) -> Fix {
        let (start, end) = (self.x.span.start, self.x.span.end);
        let rest = match self.args.first() {
            Some(arg) => Edit::replace(Span::new(end, arg.span.start), format!("{after}, ")),
            None => Edit::replace(Span::new(end, self.call.span.end), format!("{after})")),
        };
        Fix::new(
            format!("call `{path}`"),
            vec![Edit::insert(start, format!("{path}({before}")), rest],
        )
    }

    /// The arguments as text, if they're short.
    fn args(&self) -> String {
        let args: Vec<String> = (self.args.iter()).map(crate::pretty::expr_text).collect();
        let args = args.join(", ");
        match args.len() <= LONGEST && !args.contains('\n') {
            true => args,
            false => "..".to_string(),
        }
    }
}

impl Checker {
    /// The error `missing`, that what `called` calls method `name` of, of
    /// type `ty`, has none, with what was meant.
    pub(super) fn meant_method(
        &self,
        missing: Missing,
        ty: &Type,
        name: &Ident,
        called: &Called,
    ) -> Error {
        let ty = &self.solved(ty);
        let meant = (self.meant_field(ty, name, called))
            .or_else(|| self.meant_of_given(ty, name, called))
            .or_else(|| self.meant_function(ty, name, called))
            .or_else(|| self.meant_made(ty, name, called));
        self.or_near(missing, meant, || {
            let names = self.methods_named(ty, true);
            let of_rust = RUST_METHODS.iter().find(|(rusts, _)| *rusts == name.name);
            let near = match of_rust.filter(|(_, ours)| names.contains(ours)) {
                Some((_, ours)) => vec![*ours],
                None => closest(&name.name, names),
            };
            Meant::one_of("it has", &near, name.span)
        })
    }

    /// The error `missing`, that `ty` has no method or function `name`, for
    /// path `path`, `ty::name`, with what was meant.
    pub(super) fn meant_in_path(&self, missing: Missing, ty: &Type, name: &Ident) -> Error {
        let ty = &self.solved(ty);
        let meant = (extreme(&ty.to_string(), &name.name))
            .map(|call| format!("it's `{call}`"))
            .or_else(|| {
                let (path, _) = self.library_function(ty, &name.name)?;
                Some(format!("it's a function, `{path}`"))
            })
            .map(|says| Meant::new(says, None));
        self.or_near(missing, meant, || {
            let mut names = self.methods_named(ty, false);
            if let Type::Adt(symbol, ..) = ty
                && let AdtKind::Enum(variants) = &self.adts[symbol].kind
            {
                names.extend(variants.iter().map(|(v, _)| v.as_str()));
            }
            Meant::one_of("it has", &closest(&name.name, names), name.span)
        })
    }

    /// The error `missing`, that trait `tr` has no method `name`, with what
    /// was meant.
    pub(super) fn meant_of_trait(&self, missing: Missing, tr: &str, name: &Ident) -> Error {
        let methods = self.traits.traits[tr].methods.iter();
        let names = closest(&name.name, methods.map(|m| m.name.as_str()));
        Meant::or_not(Meant::one_of("it has", &names, name.span), missing.error())
    }

    /// The error `missing` with `meant`, or else with what trait has such a
    /// method, or else with what's `near`.
    fn or_near(
        &self,
        mut missing: Missing,
        meant: Option<Meant>,
        near: impl FnOnce() -> Option<Meant>,
    ) -> Error {
        let meant = match (&missing.or, meant) {
            (Some(_), None) => None,
            (_, Some(meant)) => Some(meant),
            (None, None) => near(),
        };
        if meant.is_some() {
            missing.or = None;
        }
        Meant::or_not(meant, missing.error())
    }

    /// What `field`, which struct `ty` hasn't, may have meant, in `x.field`,
    /// or where `x` isn't given, as in a pattern.
    pub(super) fn meant_name_of(
        &self,
        ty: &Type,
        field: &Ident,
        x: Option<&Expr>,
    ) -> Option<Meant> {
        if let Some(x) = x
            && let Some(meant) = self.meant_call_of(ty, field, x)
        {
            return Some(meant);
        }
        let fields = struct_fields(&self.adts, ty).unwrap_or_default();
        let symbol = match ty {
            Type::Adt(symbol, ..) => symbol.as_str(),
            _ => return None,
        };
        let names = (fields.iter())
            .map(|(f, _)| f.as_str())
            .filter(|f| self.field_hidden(symbol, f).is_none());
        Meant::nearest(&field.name, names, field.span)
    }

    /// `x.field`, of a field that `x`, a `ty`, hasn't or that can't be seen
    /// here, as a call of the method of that name, if there's one.
    pub(super) fn meant_call_of(&self, ty: &Type, field: &Ident, x: &Expr) -> Option<Meant> {
        let (_, params) = self.method_takes(ty, &field.name)?;
        let args = if params > 1 { ".." } else { "" };
        let written = shown(x, |x| format!("{x}.{}({args})", field.name));
        let fix =
            (params == 1).then(|| Fix::new("call it", vec![Edit::insert(field.span.end, "()")]));
        Some(Meant::new(format!("it has a method{written}"), fix))
    }

    /// What variable `name`, which there isn't, at `at`, may have meant: one
    /// that's in scope, a method of `self`, or an item of the program's.
    pub(super) fn meant_variable(&self, name: &str, at: Span) -> Option<Meant> {
        let locals = self.locals.iter().map(|l| l.name.as_str());
        let nested = (self.scopes.iter()).flat_map(|s| &s.fns);
        let nested = nested.map(|id| self.fns[id.0].name.name.as_str());
        let mut names: Vec<&str> = locals.chain(nested).collect();
        names.extend(self.modules.in_scope(self.module, Ns::Values, |_| true));
        let at = Span::new(at.start, at.start + name.len());
        if let Some(ty) = &self.self_ty
            && names.contains(&"self")
            && self.method_takes(ty, name).is_some()
        {
            let fix = Fix::new("write `self.`", vec![Edit::insert(at.start, "self.")]);
            let says = format!("it's a method: `self.{name}(..)`");
            return Some(Meant::new(says, Some(fix)));
        }
        let own = |n: &str, _: Item| n == name;
        match &self.modules.paths(self.module, false, Ns::Values, own)[..] {
            [] => Meant::one_of("there's", &spelled(name, names), at),
            [path] => Some(Meant::import(&self.modules, self.module, name, path)),
            paths => Meant::paths(paths),
        }
    }

    /// What a value of type `got`, `e`, may have been meant to be, where a
    /// `want` is wanted: what a method of it lends, `text.as_str()` for a
    /// `&str`, or what the library makes of it, `String::from("a")` for a
    /// `String`.
    pub(super) fn meant_value(&self, e: &Expr, got: &Type, want: &Type) -> Option<Meant> {
        let (got, want) = (self.solved(got), self.solved(want));
        // A `String`, a list or an array, given and not lent: `&x` is one.
        let mut held = &got;
        while let Type::Box(inner) = held {
            held = inner;
        }
        if let Type::Ref(_, mutable, to) = &want
            && super::expr::lends_as(held, to, *mutable).is_some()
        {
            let amp = if *mutable { "&mut " } else { "&" };
            let written = shown(e, |x| format!("{amp}{x}"));
            let amp_alone = amp.trim_end();
            return Some(Meant::new(
                format!("a `{amp_alone}` lends one{written}"),
                Some(Fix::new(
                    format!("write `{amp_alone}`"),
                    vec![Edit::insert(e.span.start, amp)],
                )),
            ));
        }
        self.meant_lender(e, &got, &want)
    }

    /// As `meant_value`, where nothing is used as another, as what a `match`
    /// is of isn't: so what lends it is a method alone.
    fn meant_lender(&self, e: &Expr, got: &Type, want: &Type) -> Option<Meant> {
        let (got, want) = (self.solved(got), self.solved(want));
        if let Some(name) = self.lends(&got, &want) {
            // Of `&x`, it's `x` that lends it.
            let x = match &e.kind {
                ExprKind::Unary(UnOp::Ref | UnOp::RefMut, x) => x,
                _ => e,
            };
            let fix = text(x).filter(|t| !t.starts_with('(')).map(|_| {
                Fix::new(
                    format!("call `{name}`"),
                    vec![
                        Edit::delete(Span::new(e.span.start, x.span.start)),
                        Edit::insert(x.span.end, format!(".{name}()")),
                    ],
                )
            });
            let written = shown(x, |x| format!("{x}.{name}()"));
            return Some(Meant::new(format!("`{name}()` lends one{written}"), fix));
        }
        let (path, before) = self.makes(&got, &want)?;
        let text = argument(before, e, "");
        let fix = Fix::new(
            format!("call `{path}`"),
            vec![
                Edit::insert(e.span.start, format!("{path}({before}")),
                Edit::insert(e.span.end, ")"),
            ],
        );
        Some(Meant::new(
            format!("`{path}` makes one: `{path}({text})`"),
            Some(fix),
        ))
    }

    /// `e`, the error of pattern `p` of a `t`, the value of `x`; and, if `p`
    /// is one of an array or a slice, where `t` is neither, or is an array of
    /// any length, what gives a slice of it: `x.as_slice()`.
    pub(super) fn slice_meant(&self, e: Error, p: &Pattern, x: Option<&Expr>, t: &Type) -> Error {
        let array = |p: &Pattern| matches!(p.kind, PatternKind::Array(_)) && p.span == e.span;
        let fits = match &p.kind {
            PatternKind::Or(alts) => alts.iter().any(array),
            _ => array(p),
        };
        let mut of = self.solved(t);
        while let Type::Ref(_, _, inner) = of {
            of = *inner;
        }
        let known = matches!(&of, Type::Array(_, n) if matches!(**n, Type::Nat(_)));
        let Some(x) = x.filter(|_| fits && !known) else {
            return e;
        };
        let slice = (self.gives(&of).into_iter()).find(|(name, given)| {
            name.starts_with("as_")
                && matches!(given, Type::Ref(_, false, t) if matches!(**t, Type::Slice(_)))
        });
        let meant = slice.and_then(|(_, slice)| self.meant_lender(x, &of, &slice));
        Meant::or_not(meant, e)
    }

    /// What `l == r` may have meant, where `l` is a `t` and `r` isn't one:
    /// comparing what a method of `l` lends with `r`.
    pub(super) fn meant_compared(&self, l: &Expr, op: BinOp, r: &Expr, t: &Type) -> Option<Meant> {
        let rt = self.solved(self.typed.exprs.get(&r.id)?);
        let name = self.lends(&self.solved(t), &rt)?;
        let fix = text(l).filter(|t| !t.starts_with('(')).map(|_| {
            Fix::new(
                format!("call `{name}`"),
                vec![Edit::insert(l.span.end, format!(".{name}()"))],
            )
        });
        let op = if op == BinOp::Eq { "==" } else { "!=" };
        let y = argument("", r, "");
        let written = shown(l, |x| format!("{x}.{name}() {op} {y}"));
        Some(Meant::new(
            format!("compare what `{name}()` lends{written}"),
            fix,
        ))
    }

    /// The impls of `ty`'s own that could be for it, and that the package
    /// being checked sees, each with a method, its name, and whether it
    /// takes `self`.
    fn inherent(&self, ty: &Type) -> Vec<(&ImplDef, &str, &FnDef, bool)> {
        let seen = |d: &&ImplDef| {
            let listed = |l| self.modules.nameable(l, self.module);
            d.trait_name.is_none()
                && could_match(&d.self_ty, ty, &d.params)
                && d.library.is_none_or(listed)
        };
        (self.traits.impls.iter().filter(seen))
            .flat_map(|d| d.methods.iter().map(move |m| (d, m)))
            .filter_map(|(d, (name, symbol))| {
                let id = *self.fn_index.get(symbol)?;
                let f = &self.fns[id];
                (self.modules.visible(f.module, f.level, self.module)).then_some((
                    d,
                    name.as_str(),
                    &**f,
                    self.receivers[id],
                ))
            })
            .collect()
    }

    /// The traits in scope that `ty` implements, by impls, built-in rules
    /// or bounds.
    fn implemented(&self, ty: &Type) -> Vec<String> {
        // What could be for it may not be: a blanket impl's bounds decide.
        let written = |tr: &String| {
            (self.traits.impls.iter())
                .filter(|d| d.trait_name.as_ref() == Some(tr))
                .filter(|d| !matches!(d.self_ty, Type::Param(..)))
                .any(|d| could_match(&d.self_ty, ty, &d.params))
        };
        let holds = |tr: &String| match settled(ty) {
            true => self.has_impl(ty, tr),
            false => written(tr),
        };
        let (seen, _) = self.traits_of(ty);
        seen.into_iter().filter(holds).collect()
    }

    /// Is `ty` known to implement `tr`?
    fn has_impl(&self, ty: &Type, tr: &str) -> bool {
        let (env, eqs) = (&self.adts.proj.env, &self.adts.proj.local);
        settled(ty) && self.traits.implements(ty, tr, env, eqs).is_ok()
    }

    /// The names of the methods `ty` has here, with those of its functions
    /// that take no `self` unless `receivers` alone are asked for.
    fn methods_named(&self, ty: &Type, receivers: bool) -> Vec<&str> {
        let own = self.inherent(ty).into_iter();
        let own = own.filter(|(.., receiver)| *receiver || !receivers);
        let mut names: Vec<&str> = own.map(|(_, name, ..)| name).collect();
        for tr in self.implemented(ty) {
            let methods = self.traits.traits[&tr].methods.iter();
            let methods = methods.filter(|m| m.receiver || !receivers);
            names.extend(methods.map(|m| m.name.as_str()));
        }
        names
    }

    /// How `ty`'s method `name` takes it, if it has one here, and how many
    /// parameters it has with that.
    fn method_takes(&self, ty: &Type, name: &str) -> Option<(Takes, usize)> {
        let own = self.inherent(ty).into_iter();
        let mut own = own.filter(|&(_, n, _, receiver)| n == name && receiver);
        let traits = self.implemented(ty);
        let of_trait = || {
            let mut found = traits.iter().filter_map(|tr| self.traits.method(tr, name));
            Some(&found.find(|m| m.receiver)?.scheme.ty)
        };
        let ty = (own.next().map(|(_, _, f, _)| &f.scheme.ty)).or_else(of_trait)?;
        let Type::Fn(sig) = ty else {
            return None;
        };
        Some((takes(ty)?.0, sig.params.len()))
    }

    /// The methods of `ty` that take only a reference to it and say that
    /// they have no effects, each with what it gives:
    /// `as_str` of a `String`, and a `&str`.
    fn gives(&self, ty: &Type) -> Vec<(&str, Type)> {
        (self.inherent(ty).into_iter())
            .filter_map(|(d, name, f, receiver)| {
                let Type::Fn(sig) = &f.scheme.ty else {
                    return None;
                };
                let by_ref = matches!(sig.params[..], [Type::Ref(..)]);
                if !receiver || !by_ref || *sig.effects != Type::no_effects() {
                    return None;
                }
                Some((name, instance(d, ty, &sig.ret)))
            })
            .collect()
    }

    /// `called` as a call without its `()`, if it's of a field's name.
    fn meant_field(&self, ty: &Type, name: &Ident, called: &Called) -> Option<Meant> {
        let Type::Adt(symbol, ..) = ty else {
            return None;
        };
        let fields = struct_fields(&self.adts, ty)?;
        let (_, t) = fields.iter().find(|(f, _)| *f == name.name)?;
        let holds_fn = matches!(self.solved(t), Type::Fn(_));
        if holds_fn || self.field_hidden(symbol, &name.name).is_some() {
            return None;
        }
        let after = Span::new(name.span.end, called.call.span.end);
        let fix = (called.args.is_empty())
            .then(|| Fix::new("take the `()` out", vec![Edit::delete(after)]));
        let written = shown(called.x, |x| format!("{x}.{}", name.name));
        Some(Meant::new(format!("it's a field{written}"), fix))
    }

    /// `called` as a call of `name` of what a method of `ty` gives, if that
    /// has it: `text.as_str().trim()` for `text.trim()`. What it gives is a
    /// reference, or an iterator, from `iter`.
    fn meant_of_given(&self, ty: &Type, name: &Ident, called: &Called) -> Option<Meant> {
        let m = &name.name;
        let mut found: Option<&str> = None;
        for (via, given) in self.gives(ty) {
            let has = match &given {
                // What takes a value would move it out of the reference.
                Type::Ref(_, mutable, t) => match self.method_takes(t, m) {
                    Some((Takes::Ref, _)) => true,
                    Some((Takes::Mut, _)) => *mutable,
                    Some((Takes::Value, _)) | None => false,
                },
                t => via == "iter" && self.method_takes(t, m).is_some(),
            };
            // One that takes `&self` before one that takes `&mut self`.
            let shared = !matches!(given, Type::Ref(_, true, _));
            if has && (found.is_none() || shared && found.is_some_and(|f| f.contains("mut"))) {
                found = Some(via);
            }
        }
        let via = found?;
        let args = called.args();
        let written = shown(called.x, |x| format!("{x}.{via}().{m}({args})"));
        Some(Meant::new(
            format!("what `{via}()` gives has one{written}"),
            Some(Fix::new(
                format!("call `{via}` first"),
                vec![Edit::insert(name.span.start, format!("{via}()."))],
            )),
        ))
    }

    /// The function of a library's by the name `name` that takes a `ty`
    /// first, if there's one, by its path, and how it takes it.
    fn library_function(&self, ty: &Type, name: &str) -> Option<(String, &FnDef)> {
        let named = |n: &str, item| n == name && matches!(item, Item::Fn(_));
        let mut found = Vec::new();
        for path in self.modules.paths(self.module, true, Ns::Values, named) {
            let f = &**self.fns.get(*self.fn_index.get(&path)?)?;
            let Some((_, t)) = takes(&f.scheme.ty) else {
                continue;
            };
            if f.konst || !could_match(t, ty, &f.scheme.params) {
                continue;
            }
            let mut is = HashMap::new();
            bind_params(t, ty, &f.scheme.params, &mut is);
            let holds = f.scheme.preds.iter().all(|p| match &p.ty {
                Type::Param(param, _) => {
                    (is.get(param.as_str())).is_none_or(|t| self.has_impl(t, &p.trait_name))
                }
                _ => true,
            });
            if holds {
                found.push((path, f));
            }
        }
        match found.len() {
            1 => found.pop(),
            _ => None,
        }
    }

    /// `called` as a call of a function of a library's:
    /// `core::num::wrapping_add(a, b)` for `a.wrapping_add(b)`.
    fn meant_function(&self, ty: &Type, name: &Ident, called: &Called) -> Option<Meant> {
        let (path, f) = self.library_function(ty, &name.name)?;
        let (how, _) = takes(&f.scheme.ty)?;
        let Type::Fn(sig) = &f.scheme.ty else {
            return None;
        };
        if sig.params.len() != called.args.len() + 1 || !called.targs.is_empty() {
            return Some(Meant::new(format!("it's a function, `{path}`"), None));
        }
        let stars = "*".repeat(called.derefs);
        let given = self.typed.exprs.get(&called.x.id).map(|t| self.solved(t));
        let before = match how {
            // A reference is passed as it is.
            Takes::Ref | Takes::Mut
                if called.derefs == 1
                    && matches!(given, Some(Type::Ref(_, m, _)) if m == (how == Takes::Mut)) =>
            {
                String::new()
            }
            Takes::Value => stars,
            Takes::Ref => format!("&{stars}"),
            Takes::Mut => format!("&mut {stars}"),
        };
        let x = argument(&before, called.x, "");
        let args = called.args();
        let comma = if args.is_empty() { "" } else { ", " };
        Some(Meant::new(
            format!("it's a function: `{path}({x}{comma}{args})`"),
            Some(called.as_function(&path, &before, "")),
        ))
    }

    /// `called` as a call of what makes a `String`, or a list, of `ty`, if
    /// it's one of Rust's methods that do: T has functions for it. Of a
    /// type that's `Copy`, Rust's `clone` is nothing to call.
    fn meant_made(&self, ty: &Type, name: &Ident, called: &Called) -> Option<Meant> {
        if !called.args.is_empty() {
            return None;
        }
        let (string, list) = (super::STRING, super::LIST);
        let is = |t: &str| matches!(ty, Type::Adt(symbol, ..) if symbol == t);
        let copies = |t: &Type| self.has_impl(t, crate::traits::COPY);
        // What makes it, of what `x` lends by this method.
        let (of, f, lent) = match (name.name.as_str(), ty) {
            ("clone", t) if copies(t) => {
                let (stars, x) = ("*".repeat(called.derefs), text(called.x)?);
                let (x_at, end) = (called.x.span, called.call.span.end);
                let mut edits = vec![Edit::delete(Span::new(x_at.end, end))];
                if called.derefs > 0 {
                    edits.push(Edit::insert(x_at.start, stars.clone()));
                }
                return Some(Meant::new(
                    format!("it's `Copy`, so `{stars}{x}` is a copy"),
                    Some(Fix::new(format!("write `{stars}{x}`"), edits)),
                ));
            }
            ("to_string" | "to_owned" | "clone", Type::Str) => (string, "from", ""),
            ("to_owned" | "clone", _) if is(string) => (string, "from", ".as_str()"),
            ("to_string", t) if self.has_impl(t, super::DISPLAY) => (string, "of", ""),
            ("to_vec" | "to_owned" | "clone", Type::Slice(t)) if copies(t) => {
                (list, "from_slice", "")
            }
            ("to_vec" | "to_owned" | "clone", Type::Adt(_, _, args))
                if is(list) && args.iter().all(copies) =>
            {
                (list, "from_slice", ".as_slice()")
            }
            _ => return None,
        };
        let there = |_: &str, item| matches!(item, Item::Type(_));
        let paths = self.modules.paths(self.module, true, Ns::Types, there);
        paths.iter().find(|p| *p == of)?;
        let path = format!("{}::{f}", self.shortest(of));
        // What's behind references is passed as the last of them.
        let before = match called.derefs {
            _ if !lent.is_empty() => String::new(),
            0 => "&".to_string(),
            n => "*".repeat(n - 1),
        };
        let x = argument(&before, called.x, lent);
        Some(Meant::new(
            format!("`{path}({x})` makes one"),
            Some(called.as_function(&path, &before, lent)),
        ))
    }

    /// The method of `got`, or of what it points to, that lends it as a
    /// `want`: `as_str` of a `String`, where a `&str` is wanted.
    fn lends(&self, got: &Type, want: &Type) -> Option<&str> {
        let mut from = got;
        while let Type::Ref(_, _, inner) | Type::Box(inner) = from {
            from = inner;
        }
        let Type::Ref(_, mutable, want) = want else {
            return None;
        };
        // One not known yet could be any of them.
        if matches!((from, &**want), (Type::Var(_), _) | (_, Type::Var(_))) {
            return None;
        }
        let gives = self.gives(from);
        // Those named so are what it is; another's `name()` is a part of it.
        let mut found = gives.iter().filter(|(name, given)| match given {
            Type::Ref(_, m, t) if name.starts_with("as_") => {
                m == mutable && could_match(t, want, &[])
            }
            _ => false,
        });
        Some(found.next()?.0)
    }

    /// The function of a library's type that makes a `want` of a `got`, as
    /// it would be written here, `String::from`, if there's just one, and
    /// what to put before the `got`.
    fn makes(&self, got: &Type, want: &Type) -> Option<(String, &str)> {
        let Type::Adt(symbol, ..) = want else {
            return None;
        };
        // An array is passed as a slice of it.
        let (given, before) = match got {
            Type::Var(_) => return None,
            Type::Array(t, _) => (Type::Slice(t.clone()), "&"),
            Type::Ref(_, _, t) if let Type::Array(t, _) = &**t => (Type::Slice(t.clone()), ""),
            Type::Ref(_, _, t) => ((**t).clone(), ""),
            t => (t.clone(), ""),
        };
        let mut found = (self.inherent(want).into_iter()).filter(|(d, _, f, receiver)| {
            let Type::Fn(sig) = &f.scheme.ty else {
                return false;
            };
            let [param] = &sig.params[..] else {
                return false;
            };
            let param = match param {
                Type::Ref(_, false, t) if given.is_unsized() => &**t,
                t => t,
            };
            // Not of any type there is, which says nothing of this one.
            !receiver
                && self.modules.in_library(f.module)
                && *sig.ret == d.self_ty
                && could_match(&instance(d, want, param), &given, &[])
        });
        let (_, name, ..) = found.next()?;
        if found.next().is_some() {
            return None;
        }
        Some((format!("{}::{name}", self.shortest(symbol)), before))
    }

    /// The library's type at `path` as it would be written here: by its
    /// name, if that's in scope.
    fn shortest(&self, path: &str) -> String {
        let name = path.rsplit("::").next().unwrap_or(path);
        let named = self.modules.type_named(self.module, name);
        match named.is_some_and(|k| self.types[k].symbol == path) {
            true => name.to_string(),
            false => path.to_string(),
        }
    }
}

/// Is `ty` known whole, with nothing in it that what's left of the function
/// being checked decides: a variable, or a closure, whose captures say what
/// it implements?
fn settled(ty: &Type) -> bool {
    let mut settled = !has_vars(ty);
    super::adts::each_adt(ty, &mut |symbol, _| {
        settled &= !crate::types::is_closure(symbol);
    });
    settled
}

/// `t`, a type in impl `d`, as it is where the impl is for `ty`.
fn instance(d: &ImplDef, ty: &Type, t: &Type) -> Type {
    let mut is = HashMap::new();
    bind_params(&d.self_ty, ty, &d.params, &mut is);
    let (names, types): (Vec<String>, Vec<Type>) = is.into_iter().unzip();
    Subst::new(&names, &types).apply(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_of_names() {
        assert_eq!(words("read_to_end"), ["read", "to", "end"]);
        assert_eq!(words("AtomicUsize"), ["atomic", "usize"]);
        assert_eq!(words("BTreeMap"), ["btree", "map"]);
        assert_eq!(words("_x2_"), ["x2"]);
        assert!(words("_").is_empty());
    }

    #[test]
    fn letters_changed() {
        let edits = |a: &str, b: &str| {
            let letters = |s: &str| s.chars().collect::<Vec<char>>();
            edits(&letters(a), &letters(b))
        };
        assert_eq!(edits("", ""), 0);
        assert_eq!(edits("", "len"), 3);
        assert_eq!(edits("len", "len"), 0);
        // One left out, one more, one changed, and two the wrong way round.
        assert_eq!(edits("widh", "width"), 1);
        assert_eq!(edits("widtth", "width"), 1);
        assert_eq!(edits("wideh", "width"), 1);
        assert_eq!(edits("widht", "width"), 1);
        assert_eq!(edits("kitten", "sitting"), 3);
    }

    #[test]
    fn nearest_names() {
        let nearest = |asked: &str, have: &[&'static str]| closest(asked, have.iter().copied());
        // The fewest letters to change, though others would do.
        assert_eq!(nearest("lenghts", &["lengthy", "lengths"]), ["lengths"]);
        assert_eq!(nearest("cta", &["cat", "ota"]), ["cat", "ota"]);
        // One letter in three may be wrong: none of two may.
        assert!(nearest("ab", &["ac"]).is_empty());
        assert_eq!(nearest("abc", &["abd"]), ["abd"]);
        assert!(nearest("abc", &["ade"]).is_empty());
        // Its own name is no news.
        assert!(nearest("len", &["len"]).is_empty());
        // The same words, in another order or written otherwise.
        assert_eq!(nearest("string_from", &["from_string"]), ["from_string"]);
        assert_eq!(nearest("fromstring", &["from_string"]), ["from_string"]);
        assert_eq!(nearest("stdin", &["Stdin", "studio"]), ["Stdin"]);
        // A type is no function, whatever words they share.
        assert!(nearest("read_dir", &["ReadDirs"]).is_empty());
        assert!(nearest("ops", &["Os"]).is_empty());
        // Whole words before those that only start alike.
        assert_eq!(nearest("AtomicUsize", &["Atom", "Atomic"]), ["Atomic"]);
        assert_eq!(nearest("length", &["len"]), ["len"]);
        assert_eq!(nearest("in", &["into"]), Vec::<&str>::new());
        // A word in common, if it's one that says something.
        assert_eq!(
            nearest("read_bytes", &["read_line", "write", "get_line"]),
            ["read_line"]
        );
        assert!(nearest("get_first", &["get_last"]).is_empty());
        // One word is not what a long name says.
        assert!(nearest("get", &["get_or_insert_with"]).is_empty());
        // No more than a few.
        let many = ["read_a", "read_b", "read_c", "read_d", "read_e"];
        assert_eq!(nearest("read_bytes", &many).len(), MOST);
    }

    #[test]
    fn rusts_types() {
        let paths = |paths: &[&str]| paths.iter().map(|p| p.to_string()).collect::<Vec<_>>();
        let maps = paths(&["alloc::map::Map", "core::iter::Map"]);
        assert_eq!(
            of_rust("HashMap", &maps).as_deref(),
            Some("alloc::map::Map")
        );
        // Two as near: neither is the one.
        assert_eq!(of_rust("LinkedMap", &maps), None);
        // The nearer of two.
        let nearly = paths(&["a::String", "a::Strong"]);
        assert_eq!(of_rust("Stirng", &nearly).as_deref(), Some("a::String"));
        // What the table names, where a package hasn't got it.
        assert_eq!(of_rust("Vec", &paths(&["core::iter::Map"])), None);
        // Words that only start alike are another's.
        assert_eq!(of_rust("FromStr", &paths(&["a::String"])), None);
    }
}
