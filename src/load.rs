//! Reading a program's files: its first, then the file of each `mod m;`.
//!
//! The file of module `a::b` is `a/b.t`, from the first file's directory,
//! whether `b` is `mod b;` in `a.t` or in `mod a { .. }` (see
//! docs/06d.1-files.md). Only a program that starts in `main.t`, or in a
//! file the `t.toml` beside it lists in `programs`, has such files, and no
//! module's file is called `main.t`, nor is one a `t.toml` beside it lists,
//! so every `main.t` and every file listed is where a program starts, and a
//! file's program is the nearest of them above it that has it
//! (docs/133-several-programs.md).
//!
//! `mod m;` means just what `mod m { .. }` would with the file's items in
//! the braces: modules are hermetic, so where a module's items are written
//! can't change what they mean. Loading ends, since each file is for a
//! module path of its own, and no file is read twice: not even through a
//! link, which could otherwise make `a/a/a/..` go on forever.
//!
//! Every program has the core library too (see docs/06e-core.md): a module
//! tree of its own beside the crate root's, read before it, from the files
//! of `core/` that are built into the compiler. Its root is `lib.t`, and
//! the file of its module `a::b` is `a/b.t` there. Its paths are shown as
//! `<core>/a/b.t`. The alloc library is the same, read next, from `alloc/`
//! (see docs/09-unsafe.md).

use crate::Target;
use crate::ast::{Counts, FnDecl, Ident, Manifest, ModDecl, Package, Program, ROOT, Vis};
use crate::error::{Error, Span};
use crate::lexer;
use crate::parser;
use crate::source::{Kind, Sources};
use std::path::{Path, PathBuf};

mod git;
pub use git::cache_dir;

/// Reads a file, for `load`. Tools can give the text of files open in an
/// editor rather than what's on disk.
pub type Read<'r> = &'r dyn Fn(&Path) -> std::io::Result<String>;

/// The files of the core library, by their paths in `core/`.
pub const CORE_FILES: &[(&str, &str)] = &[
    ("lib.t", include_str!("../core/lib.t")),
    ("array.t", include_str!("../core/array.t")),
    ("cell.t", include_str!("../core/cell.t")),
    ("char.t", include_str!("../core/char.t")),
    ("cmp.t", include_str!("../core/cmp.t")),
    ("ffi.t", include_str!("../core/ffi.t")),
    ("gpu.t", include_str!("../core/gpu.t")),
    ("fmt.t", include_str!("../core/fmt.t")),
    ("io.t", include_str!("../core/io.t")),
    ("iter.t", include_str!("../core/iter.t")),
    ("mem.t", include_str!("../core/mem.t")),
    ("float.t", include_str!("../core/float.t")),
    ("float/dec.t", include_str!("../core/float/dec.t")),
    ("float/fix.t", include_str!("../core/float/fix.t")),
    ("float/math.t", include_str!("../core/float/math.t")),
    ("float/sum.t", include_str!("../core/float/sum.t")),
    ("num.t", include_str!("../core/num.t")),
    ("ops.t", include_str!("../core/ops.t")),
    ("option.t", include_str!("../core/option.t")),
    ("panic.t", include_str!("../core/panic.t")),
    ("prelude.t", include_str!("../core/prelude.t")),
    ("result.t", include_str!("../core/result.t")),
    ("slice.t", include_str!("../core/slice.t")),
    ("slice/sort.t", include_str!("../core/slice/sort.t")),
    ("str.t", include_str!("../core/str.t")),
    ("sync.t", include_str!("../core/sync.t")),
    ("time.t", include_str!("../core/time.t")),
    ("volatile.t", include_str!("../core/volatile.t")),
];

/// Where the core library's files seem to be, in messages and to editors.
pub const CORE_DIR: &str = "<core>";

/// The files of the alloc library, by their paths in `alloc/`.
pub const ALLOC_FILES: &[(&str, &str)] = &[
    ("lib.t", include_str!("../alloc/lib.t")),
    ("arena.t", include_str!("../alloc/arena.t")),
    ("boxed.t", include_str!("../alloc/boxed.t")),
    ("deque.t", include_str!("../alloc/deque.t")),
    ("ffi.t", include_str!("../alloc/ffi.t")),
    ("heap.t", include_str!("../alloc/heap.t")),
    ("io.t", include_str!("../alloc/io.t")),
    ("list.t", include_str!("../alloc/list.t")),
    ("map.t", include_str!("../alloc/map.t")),
    ("set.t", include_str!("../alloc/set.t")),
    ("raw.t", include_str!("../alloc/raw.t")),
    ("string.t", include_str!("../alloc/string.t")),
];

/// Where the alloc library's files seem to be.
pub const ALLOC_DIR: &str = "<alloc>";

/// A library built into the compiler: its name, its files and where they
/// seem to be.
pub(crate) type Library = (
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static str,
);

/// The files of the std library, by their paths in `std/`.
pub const STD_FILES: &[(&str, &str)] = &[
    ("lib.t", include_str!("../std/lib.t")),
    ("entropy.t", include_str!("../std/entropy.t")),
    ("env.t", include_str!("../std/env.t")),
    ("fs.t", include_str!("../std/fs.t")),
    ("io.t", include_str!("../std/io.t")),
    ("thread.t", include_str!("../std/thread.t")),
    ("time.t", include_str!("../std/time.t")),
    ("rt.t", include_str!("../std/rt.t")),
];

/// Where the std library's files seem to be.
pub const STD_DIR: &str = "<std>";

/// The libraries built into the compiler, in the order they're read.
pub(crate) const LIBRARIES: [Library; 3] = [
    ("core", CORE_FILES, CORE_DIR),
    ("alloc", ALLOC_FILES, ALLOC_DIR),
    ("std", STD_FILES, STD_DIR),
];

/// The libraries built in, beside core, that library `name`'s paths can
/// start with: what its `t.toml` would list, if it had one.
pub(crate) fn library_uses(name: &str) -> &'static [&'static str] {
    match name {
        "std" => &["alloc"],
        _ => &[],
    }
}

/// Reads the file system.
pub fn read_file(path: &Path) -> std::io::Result<String> {
    std::fs::read_to_string(path)
}

/// Parses the program that starts at `path`, whose text is `src`, the
/// files of its modules, and the packages it depends on, read with `read`.
/// The sources are what was read, as far as it got: the libraries' first,
/// then the program's `t.toml`, its dependencies', and the program's own.
///
/// The libraries are as checking them left them (see `check::libraries`),
/// with their paths resolved: they're read and checked only once.
pub fn load(path: &Path, src: &str, read: Read) -> (Sources, Result<Program, Error>) {
    load_for(path, src, read, Target::Hosted)
}

/// `load`, for `target`: a package with no `t.toml` has its libraries, and
/// one can't list a library it doesn't provide (see
/// docs/39-freestanding.md).
pub fn load_for(
    path: &Path,
    src: &str,
    read: Read,
    target: Target,
) -> (Sources, Result<Program, Error>) {
    let libraries = crate::check::libraries();
    let (mut sources, mut prog) = (libraries.sources.clone(), libraries.prog.clone());
    prog.target = target;
    let mut loader = Loader::new(path, &mut prog, &mut sources, read, target);
    let result = loader.program(path, src);
    (sources, result.map(|()| prog))
}

/// An example in a library's doc comment, a program that depends on the
/// library (docs/144-examples.md).
pub struct Example<'a> {
    /// The library's first file, its `lib.t`, and what a program that
    /// depends on it calls it here: nothing for one that's built in.
    pub library: Option<(&'a Path, &'a str)>,
    /// The file the example is in, and its text.
    pub file: (&'a Path, &'a str),
    pub code: &'a str,
    /// Where each line of `code` is in the file's text.
    pub lines: &'a [usize],
}

/// Parses the program that `example` is, and the packages it depends on,
/// read with `read`: the library, by its name, and what that depends on, as
/// an example may need those too. Its own file in the sources is the one
/// it's written in, whole, so what's said of it is said there. And whether
/// there's anything to run: a `main` that takes nothing.
pub fn load_example(example: &Example, read: Read) -> (Sources, Result<(Program, bool), Error>) {
    let libraries = crate::check::libraries();
    let (mut sources, mut prog) = (libraries.sources.clone(), libraries.prog.clone());
    let path = example.library.map_or(Path::new(""), |(path, _)| path);
    let mut loader = Loader::new(path, &mut prog, &mut sources, read, Target::Hosted);
    let result = loader.example(example);
    (sources, result.map(|runs| (prog, runs)))
}

/// The libraries, and the program that starts at `path`, whose text is
/// `src`, if there's one, with its packages, all parsed and nothing more:
/// with their names as they're written, where `load`'s libraries have
/// theirs resolved. With each package's root module, and how many items
/// there were before its own, in the order they're checked.
#[allow(clippy::type_complexity)]
pub(crate) fn as_written(
    first: Option<(&Path, &str)>,
    read: Read,
) -> (Sources, Result<(Program, Vec<(usize, Counts)>), Error>) {
    let (mut sources, mut prog) = empty();
    let mut packages = Vec::new();
    for l in LIBRARIES {
        let from = prog.counts();
        match library(&mut prog, &mut sources, l) {
            Ok(root) => packages.push((root, from)),
            Err(e) => return (sources, Err(e)),
        }
    }
    if let Some((path, src)) = first {
        let mut loader = Loader::new(path, &mut prog, &mut sources, read, Target::Hosted);
        if let Err(e) = loader.program(path, src) {
            return (sources, Err(e));
        }
        packages.extend(prog.packages.iter().map(|p| (p.root, p.from)));
    }
    (sources, Ok((prog, packages)))
}

/// No files, and a program of nothing but an empty crate root, which a
/// program's first file fills: what reading the libraries starts with.
pub(crate) fn empty() -> (Sources, Program) {
    let prog = lexer::lex("")
        .and_then(parser::parse)
        .expect("an empty program parses");
    (Sources::default(), prog)
}

/// Reads `library` into `prog`, after what's there, and returns its root
/// module.
pub(crate) fn library(
    prog: &mut Program,
    sources: &mut Sources,
    library: Library,
) -> Result<usize, Error> {
    let m = prog.mods.len();
    add_library(prog, sources, library)?;
    library_files(prog, sources, m)?;
    Ok(m)
}

/// Reads the files of the modules of the library whose root is module
/// `m`, and of those after it, which are its.
fn library_files(prog: &mut Program, sources: &mut Sources, mut m: usize) -> Result<(), Error> {
    while m < prog.mods.len() {
        if prog.mods[m].in_file {
            let segments = module_path(prog, m);
            let (name, files, dir) = LIBRARIES
                .into_iter()
                .find(|(name, ..)| *name == segments[0])
                .expect("a library's module is in its tree");
            let file = segments[1..].join("/") + ".t";
            let Some(&(_, text)) = files.iter().find(|(f, _)| *f == file) else {
                unreachable!("the {name} library has no file `{file}`");
            };
            let path = Path::new(dir).join(&file);
            let start = sources.add(path, text, m, Some(prog.mods[m].name.span), Kind::Library);
            parse_file(prog, m, text, start)?;
        }
        m += 1;
    }
    Ok(())
}

/// Parses a package's first file, at `path`, whose text is `src`, which
/// starts at `start` in the sources, into its root module `root`, and then
/// the files of its modules, whose are `kind`. Those are read only for a
/// package that starts in `main.t` or `lib.t`, or in a program its
/// directory's `t.toml` lists, which `starts` then are; and no module's
/// file can be one of those, or one the `t.toml` beside it lists.
#[allow(clippy::too_many_arguments)]
fn files(
    path: &Path,
    src: &str,
    start: usize,
    root: usize,
    kind: Kind,
    prog: &mut Program,
    sources: &mut Sources,
    read: Read,
    starts: Option<&[String]>,
) -> Result<(), Error> {
    let first = prog.mods.len();
    parse_file(prog, root, src, start)?;
    let dir = path.parent().unwrap_or(Path::new(""));
    let mut seen = vec![canonical(path)];
    // Modules are added as files are parsed, so this sees those too.
    let mut m = first;
    while m < prog.mods.len() {
        if !prog.mods[m].in_file {
            m += 1;
            continue;
        }
        let decl = &prog.mods[m];
        let name = &decl.name.name;
        let Some(starts) = starts else {
            let first = path
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            return Err(Error::syntax(
                decl.span,
                format!(
                    "`mod {name};` is a module in a file of its own, which only a program that \
                     starts in `main.t`, or in a file the `t.toml` beside it lists in \
                     `programs`, or a library in `lib.t`, can have, and this one starts in \
                     `{first}`; write its items here, in `mod {name} {{ .. }}`, or list it in \
                     `programs` in a `t.toml` beside it, as in `programs = [\"{first}\"]`"
                ),
            ));
        };
        if name == "main" || name == "lib" {
            let what = match name.as_str() {
                "main" => "program",
                _ => "library",
            };
            return Err(Error::syntax(
                decl.name.span,
                format!(
                    "a module in a file of its own can't be called `{name}`: a file `{name}.t` \
                     is where a {what} starts"
                ),
            ));
        }
        let mut segments = module_path(prog, m);
        // A dependency's modules' paths start with its name, which isn't a
        // directory of its.
        if root != ROOT {
            segments.remove(0);
        }
        // A directory for each module it's in, joined as paths are where
        // it runs: `a\b.t` on Windows, not `a/b.t`.
        let (last, outer) = segments.split_last().expect("a module has a name");
        let mut file = dir.to_path_buf();
        file.extend(outer);
        file.push(format!("{last}.t"));
        // The file of a program a `t.toml` lists, `part2.t`, is where that
        // program starts, so it's no module's, as `main.t` isn't: this
        // package's own, or one in a directory of its modules.
        let listed = match outer.is_empty() {
            true => starts.to_vec(),
            false => {
                (file.parent()).map_or(Vec::new(), |d| listed_programs(d, read).unwrap_or_default())
            }
        };
        if listed.contains(&format!("{last}.t")) {
            return Err(Error::syntax(
                decl.name.span,
                format!(
                    "a module in a file of its own can't be called `{last}`: its file, \
                     `{last}.t`, is where a program starts, as the `t.toml` beside it lists it \
                     in `programs`"
                ),
            ));
        }
        let shown = segments.join("::");
        let text = read(&file).map_err(|e| {
            Error::syntax(
                decl.span,
                format!(
                    "can't read `{}`, the file of module `{shown}`: {e}",
                    file.display()
                ),
            )
        })?;
        let id = canonical(&file);
        if seen.contains(&id) {
            return Err(Error::syntax(
                decl.span,
                format!(
                    "`{}`, the file of module `{shown}`, is a file already read, through a link",
                    file.display()
                ),
            ));
        }
        seen.push(id);
        let start = sources.add(file, &text, m, Some(prog.mods[m].name.span), kind);
        parse_file(prog, m, &text, start)?;
        m += 1;
    }
    Ok(())
}

/// Is `path` a file a package can start in, `main.t` or `lib.t`, which
/// can have modules in files and a `t.toml`? A file the `t.toml` beside it
/// lists in `programs` can too (`listed_programs`).
fn is_root_file(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n == "main.t" || n == "lib.t")
}

/// Why `name` can't be in a `t.toml`'s `programs`, if it can't: it must be
/// a file beside the `t.toml` whose name ends in `.t`, and not `main.t`,
/// which is a program without being listed, nor `lib.t`.
fn unlistable(name: &str) -> Option<String> {
    match name {
        "main.t" => Some(
            "`main.t` is a program's first file without being listed; `programs` lists the \
             others"
                .to_string(),
        ),
        "lib.t" => Some(
            "`lib.t` is where a library starts, not a program; `programs` lists the files \
             programs start in"
                .to_string(),
        ),
        _ if name.len() <= 2
            || !name.ends_with(".t")
            || name.starts_with('.')
            || name.contains(['/', '\\', '\0']) =>
        {
            Some(format!(
                "`{name}` isn't the name of a file of T beside the `t.toml`: `programs` lists \
                 files of its directory, as in `programs = [\"part1.t\", \"part2.t\"]`"
            ))
        }
        _ => None,
    }
}

/// The files the `t.toml` in `dir` lists in `programs`, each a program that
/// starts there, as `main.t` does: none if there's no `t.toml`. Or, if the
/// `t.toml` can't be read for them, why. Only its `programs` is read: the
/// rest is checked as a program of its package is read (`Loader::manifest`).
pub fn listed_programs(dir: &Path, read: Read) -> Result<Vec<String>, String> {
    let Ok(text) = read(&dir.join("t.toml")) else {
        return Ok(Vec::new());
    };
    let table = toml::de::DeTable::parse(&text).map_err(|e| {
        let why = e.message().trim_end_matches('\n').to_string();
        format!("it isn't TOML: {why}")
    })?;
    let Some(value) =
        (table.get_ref().iter()).find_map(|(k, v)| (k.get_ref() == "programs").then_some(v))
    else {
        return Ok(Vec::new());
    };
    let toml::de::DeValue::Array(items) = value.get_ref() else {
        return Err(PROGRAMS_SHAPE.to_string());
    };
    let mut programs = Vec::new();
    for item in items {
        let toml::de::DeValue::String(name) = item.get_ref() else {
            return Err(PROGRAMS_SHAPE.to_string());
        };
        if let Some(why) = unlistable(name) {
            return Err(why);
        }
        programs.push(name.to_string());
    }
    Ok(programs)
}

/// Why a library's `t.toml` can't list programs.
const LIBRARY_PROGRAMS: &str = "a library's directory has no programs of its own: `programs` is \
                                for a directory whose programs share its modules, and a program \
                                that uses this library depends on it from a directory of its own";

/// Where each program and library under `dir` starts, found by walking it:
/// a directory's `main.t`, `lib.t` and the files its `t.toml` lists in
/// `programs`, in that order, then those of each directory in it, by name
/// (docs/133-several-programs.md). A directory whose name starts with `.`
/// is passed over, as `.git`, and so is a link to one, so the walk ends.
/// Where a `t.toml` can't be read for its programs, or lists a file that
/// isn't there, or a directory can't be read, why, in its place. The paths
/// are from `dir`, which a `.` for it leaves out: `day-01/main.t`.
pub fn programs_under(dir: &Path) -> Vec<Result<PathBuf, String>> {
    let mut found = Vec::new();
    let shown = match dir == Path::new(".") {
        true => Path::new(""),
        false => dir,
    };
    walk(dir, shown, &mut found);
    found
}

/// `programs_under`'s walk of `dir`, which is shown as `shown`, adding
/// what it finds to `found`.
fn walk(dir: &Path, shown: &Path, found: &mut Vec<Result<PathBuf, String>>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            found.push(Err(format!("cannot read `{}`: {e}", dir.display())));
            return;
        }
    };
    let mut names: Vec<(String, bool)> = entries
        .filter_map(|e| {
            let e = e.ok()?;
            // A link isn't a directory here, so no walk goes round one.
            let is_dir = e.file_type().ok()?.is_dir();
            Some((e.file_name().to_string_lossy().into_owned(), is_dir))
        })
        .collect();
    names.sort();
    let has = |name: &str| names.iter().any(|(n, d)| n == name && !d);
    for first in ["main.t", "lib.t"] {
        if has(first) {
            found.push(Ok(shown.join(first)));
        }
    }
    if has("t.toml") {
        let toml = shown.join("t.toml");
        match listed_programs(dir, &read_file) {
            Ok(programs) => {
                for p in programs {
                    found.push(match has(&p) {
                        true => Ok(shown.join(&p)),
                        false => Err(format!(
                            "`{}` lists `{p}` in `programs`, and there's no such file beside it",
                            toml.display()
                        )),
                    });
                }
            }
            Err(why) => found.push(Err(format!("`{}`: {why}", toml.display()))),
        }
    }
    for (name, is_dir) in &names {
        if *is_dir && !name.starts_with('.') {
            walk(&dir.join(name), &shown.join(name), found);
        }
    }
}

/// What `programs` in a `t.toml` is.
const PROGRAMS_SHAPE: &str = "`programs` is a list of the files beside the `t.toml` that \
                              programs start in, other than `main.t`, as in `programs = \
                              [\"part1.t\", \"part2.t\"]`";

/// Is `name` a name in T, and not a keyword?
fn is_name(name: &str) -> bool {
    matches!(
        &lexer::lex(name).as_deref(),
        Ok([t, end]) if matches!(&t.tok, lexer::Tok::Ident(n) if n == name)
            && end.tok == lexer::Tok::Eof
    )
}

/// Can a package be called `name`: a name that isn't a built-in library's?
pub(crate) fn is_package_name(name: &str) -> bool {
    is_name(name) && !LIBRARIES.iter().any(|(l, ..)| *l == name)
}

/// Parses `text`, which starts at `start` in the sources, into module `m`.
fn parse_file(prog: &mut Program, m: usize, text: &str, start: usize) -> Result<(), Error> {
    parser::parse_into(lexed(text, &|at| start + at)?, prog, m)
}

/// The tokens of `text`, whose offsets are where `at` says in the sources.
fn lexed(text: &str, at: &impl Fn(usize) -> usize) -> Result<Vec<lexer::Token>, Error> {
    let mut toks = lexer::lex(text).map_err(|e| moved(e, at))?;
    toks.iter_mut().for_each(|t| t.moved(at));
    Ok(toks)
}

/// Adds a library's root module, from its `lib.t`, which is parsed here;
/// its modules' files are read after.
fn add_library(
    prog: &mut Program,
    sources: &mut Sources,
    (name, files, dir): Library,
) -> Result<(), Error> {
    let root = prog.mods.len();
    let text = files[0].1;
    let start = sources.add(
        Path::new(dir).join("lib.t"),
        text,
        root,
        None,
        Kind::Library,
    );
    let span = Span::new(start, start + text.len());
    let id = prog.fresh_id();
    prog.mods.push(ModDecl {
        doc: None,
        allows: Vec::new(),
        inner_allows: Vec::new(),
        span,
        name: Ident {
            name: name.into(),
            span: Span::new(start, start),
            id,
        },
        parent: Some(ROOT),
        vis: Vis::Export(Span::new(start, start)),
        in_file: false,
    });
    if name == "core" {
        prog.core = Some(root);
    }
    prog.libraries.push(root);
    parse_file(prog, root, text, start)
}

/// Reads a program's packages: the one it starts in, and those its
/// `t.toml` says it depends on, and theirs, each once (see
/// docs/26-packages.md).
///
/// A package is a directory, and which one is what makes two the same: it
/// is read once, whoever depends on it, so a type of its is one type
/// wherever it's named. Each is read after those it depends on, as each is
/// checked after them; one that would need itself first is an error, so
/// reading ends. They're named by their dependents, each package with one
/// name, which its items' symbols start with, so no two symbols are the
/// same.
struct Loader<'l> {
    /// What the program is built for.
    target: Target,
    prog: &'l mut Program,
    sources: &'l mut Sources,
    read: Read<'l>,
    /// The directory of the program's first file, which paths in messages
    /// are shown from.
    top: PathBuf,
    loaded: Vec<Loaded>,
    /// The directories of the packages being read, each depending on the
    /// next, and their names: none for the program's own.
    loading: Vec<(PathBuf, Option<String>)>,
    /// Where packages from git are fetched to, if there's anywhere.
    cache: Option<PathBuf>,
    checkouts: Vec<Checkout>,
}

/// A package's checkout from git (see docs/27-git-dependencies.md).
struct Checkout {
    root: PathBuf,
    url: String,
    rev: String,
    /// How its files are shown: `<name@rev>`.
    label: String,
    /// The `t.toml` that first named it.
    by: PathBuf,
}

/// A package read, a dependency.
struct Loaded {
    dir: PathBuf,
    name: String,
    root: usize,
    /// The `t.toml` that first named it.
    by: PathBuf,
}

/// What a package's `t.toml` lists.
struct Listed {
    entries: Vec<Entry>,
    /// The libraries built in that it uses, beside core.
    libraries: Vec<String>,
    /// The C libraries a program built with it links.
    links: Vec<String>,
    /// The files it lists that programs start in, beside `main.t`, and
    /// where the list is.
    programs: Vec<String>,
    programs_at: Option<Span>,
    manifest: Option<Manifest>,
}

impl Listed {
    /// What a package with no `t.toml` has: no dependencies, and every
    /// library `target` provides, as a program in a single file does.
    fn none(target: Target) -> Self {
        Listed {
            entries: Vec::new(),
            libraries: target.libraries().iter().map(|l| l.to_string()).collect(),
            links: Vec::new(),
            programs: Vec::new(),
            programs_at: None,
            manifest: None,
        }
    }
}

/// A dependency, as a `t.toml` says it.
struct Entry {
    name: String,
    at: Span,
    source: Source,
}

/// Where a dependency is.
enum Source {
    /// A directory, from the `t.toml`'s.
    Path(String),
    /// A commit of a repository, and the directory in it of the package,
    /// if not the top.
    Git {
        url: String,
        rev: String,
        subdirectory: Option<String>,
    },
}

impl<'l> Loader<'l> {
    /// One for the program that starts at `path`.
    fn new(
        path: &Path,
        prog: &'l mut Program,
        sources: &'l mut Sources,
        read: Read<'l>,
        target: Target,
    ) -> Loader<'l> {
        Loader {
            target,
            prog,
            sources,
            read,
            top: path.parent().unwrap_or(Path::new("")).to_path_buf(),
            loaded: Vec::new(),
            loading: Vec::new(),
            cache: git::cache_dir(),
            checkouts: Vec::new(),
        }
    }

    /// Reads the program's packages, its own last.
    fn program(&mut self, path: &Path, src: &str) -> Result<(), Error> {
        let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
        let library = path.file_name().is_some_and(|n| n == "lib.t");
        let mut deps = Vec::new();
        let mut listed = Listed::none(self.target);
        let mut starts = None;
        // A file the `t.toml` beside it lists is where a program of its
        // package starts, as `main.t` is.
        let file = path.file_name().map(|n| n.to_string_lossy().into_owned());
        let in_programs = !is_root_file(path)
            && file
                .as_ref()
                .is_some_and(|f| listed_programs(&dir, self.read).is_ok_and(|l| l.contains(f)));
        if is_root_file(path) || in_programs {
            let other = dir.join(if library { "main.t" } else { "lib.t" });
            if is_root_file(path) && (self.read)(&other).is_ok() {
                let start = self.add_root(path, src);
                let (this, that) = match library {
                    true => ("lib.t", "main.t"),
                    false => ("main.t", "lib.t"),
                };
                return Err(Error::syntax(
                    Span::new(start, start),
                    format!(
                        "this directory has a `{that}` as well as `{this}`; a package starts in \
                         one of them"
                    ),
                ));
            }
            self.loading.push((normal(&dir), None));
            listed = self.manifest(&dir)?;
            if let Some(at) = listed.programs_at
                && !listed.programs.is_empty()
                && (library || (self.read)(&dir.join("lib.t")).is_ok())
            {
                return Err(Error::syntax(at, LIBRARY_PROGRAMS));
            }
            for entry in &listed.entries {
                deps.push((entry.name.clone(), self.dependency(&dir, entry)?));
            }
            self.loading.pop();
            starts = Some(listed.programs.clone());
        }
        let from = self.prog.counts();
        let start = self.add_root(path, src);
        files(
            path,
            src,
            start,
            ROOT,
            Kind::Program,
            self.prog,
            self.sources,
            self.read,
            starts.as_deref(),
        )?;
        self.prog.packages.push(Package {
            root: ROOT,
            from,
            deps,
            library,
            libraries: listed.libraries,
            links: listed.links,
            manifest: listed.manifest,
        });
        Ok(())
    }

    /// Reads `example`, and the packages it depends on first, and says
    /// whether there's anything to run.
    fn example(&mut self, example: &Example) -> Result<bool, Error> {
        let mut deps = Vec::new();
        // What's wrong with the library's name is said of the example.
        let mut unnamed = None;
        if let Some((path, name)) = example.library {
            let at = Span::new(usize::MAX, usize::MAX);
            let entry = Entry {
                name: name.to_string(),
                at,
                source: Source::Path(".".to_string()),
            };
            let dir = path.parent().unwrap_or(Path::new(""));
            match self.dependency(dir, &entry) {
                Ok(root) => {
                    let package = self.prog.packages.iter().find(|p| p.root == root);
                    let theirs = package.expect("it was just read").deps.clone();
                    deps = [vec![(name.to_string(), root)], theirs].concat();
                }
                Err(e) if e.span == at => unnamed = Some(e),
                Err(e) => return Err(e),
            }
        }
        let from = self.prog.counts();
        let (path, text) = example.file;
        let start = self.add_root(path, text);
        // Each line is where it is in the file, and its line break with it.
        let mut starts = vec![0];
        starts.extend(example.code.match_indices('\n').map(|(i, _)| i + 1));
        let at = |offset: usize| {
            let line = starts.partition_point(|&s| s <= offset) - 1;
            start + example.lines[line] + (offset - starts[line])
        };
        if let Some(mut e) = unnamed {
            e.span = Span::new(at(0), at(0));
            return Err(e);
        }
        self.prog.mods[ROOT].span = Span::new(at(0), at(example.code.len()));
        let does = parser::parse_example(lexed(example.code, &at)?, self.prog)?;
        let main = |f: &&FnDecl| f.module == ROOT && f.name.name == "main";
        let runs = does && (self.prog.fns.iter().find(main)).is_some_and(|f| f.params.is_empty());
        if let Some(m) = self.prog.mods[from.mods..].iter().find(|m| m.in_file) {
            return Err(Error::syntax(
                m.span,
                "an example is a program of one file: a module's items go here, in \
                 `mod .. { .. }`",
            ));
        }
        self.prog.packages.push(Package {
            root: ROOT,
            from,
            deps,
            library: false,
            libraries: Listed::none(self.target).libraries,
            links: Vec::new(),
            manifest: None,
        });
        Ok(runs)
    }

    /// Adds the program's first file to the sources, as the crate root's.
    fn add_root(&mut self, path: &Path, src: &str) -> usize {
        let start = (self.sources).add(path.to_path_buf(), src, ROOT, None, Kind::Program);
        self.prog.mods[ROOT].span = Span::new(start, start + src.len());
        self.prog.mods[ROOT].name.span = Span::new(start, start);
        start
    }

    /// What the `t.toml` in `dir` lists: its dependencies, in the order of
    /// their names, and the libraries built in that it uses. With no
    /// `t.toml`, that's no dependencies and every library.
    fn manifest(&mut self, dir: &Path) -> Result<Listed, Error> {
        let path = dir.join("t.toml");
        let text = match (self.read)(&path) {
            Ok(text) => text,
            Err(_) => return Ok(Listed::none(self.target)),
        };
        let start = (self.sources).add(path.clone(), &text, ROOT, None, Kind::Manifest);
        let at = |r: std::ops::Range<usize>| Span::new(start + r.start, start + r.end);
        let shown = self.shown(&path);
        let table = toml::de::DeTable::parse(&text).map_err(|e| {
            let span = e.span().map_or(Span::new(start, start), at);
            let why = e.message().trim_end_matches('\n').to_string();
            Error::syntax(span, format!("`{shown}` isn't TOML: {why}"))
        })?;
        let mut entries = Vec::new();
        let mut libraries: Vec<(String, Span)> = Vec::new();
        let mut links: Vec<String> = Vec::new();
        let mut programs: Vec<String> = Vec::new();
        let mut programs_at = None;
        let mut list = None;
        for (key, value) in table.get_ref() {
            // The other files programs of the package start in, each with
            // modules in files from here, as `main.t` (docs/133-several-programs.md).
            if key.get_ref() == "programs" {
                let shape = || Error::syntax(at(value.span()), PROGRAMS_SHAPE);
                let toml::de::DeValue::Array(items) = value.get_ref() else {
                    return Err(shape());
                };
                for item in items {
                    let toml::de::DeValue::String(name) = item.get_ref() else {
                        return Err(shape());
                    };
                    let span = at(item.span());
                    let why = match unlistable(name) {
                        Some(why) => Some(why),
                        None if programs.iter().any(|p| p == name.as_ref()) => {
                            Some(format!("`{name}` is already in `programs`"))
                        }
                        None => None,
                    };
                    if let Some(why) = why {
                        return Err(Error::syntax(span, why));
                    }
                    programs.push(name.to_string());
                }
                programs_at = Some(at(value.span()));
                continue;
            }
            // The C libraries it needs, each by the name the linker's `-l`
            // takes: where they are is the machine's, not the package's
            // (docs/112-ffi.md).
            if key.get_ref() == "links" {
                let shape = || {
                    Error::syntax(
                        at(value.span()),
                        "`links` is a list of the C libraries a program built with the package \
                         links, by name, as in `links = [\"sqlite3\"]` for `libsqlite3`",
                    )
                };
                let toml::de::DeValue::Array(items) = value.get_ref() else {
                    return Err(shape());
                };
                for item in items {
                    let toml::de::DeValue::String(name) = item.get_ref() else {
                        return Err(shape());
                    };
                    let span = at(item.span());
                    let named = !name.is_empty()
                        && !name.starts_with(['-', '.'])
                        && (name.bytes())
                            .all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b));
                    if !named {
                        return Err(Error::syntax(
                            span,
                            format!(
                                "`{name}` isn't a C library's name, as the linker's `-l` takes \
                                 one: letters, digits and `_.+-`, as in `sqlite3` for \
                                 `libsqlite3`; where it is is said by `LIBRARY_PATH`, not here"
                            ),
                        ));
                    }
                    if links.contains(&name.to_string()) {
                        return Err(Error::syntax(
                            span,
                            format!("`{name}` is already in `links`"),
                        ));
                    }
                    // A freestanding build is an object, which the
                    // platform links with what it needs.
                    if self.target == crate::Target::Freestanding {
                        return Err(Error::ty(
                            span,
                            format!(
                                "`links` is for the hosted target, and this is built for the \
                                 freestanding one, an object, which the platform links with \
                                 what it needs, `{name}` too"
                            ),
                        ));
                    }
                    links.push(name.to_string());
                }
                continue;
            }
            if key.get_ref() == "libraries" {
                let shape = || {
                    Error::syntax(
                        at(value.span()),
                        "`libraries` is a list of the libraries built in that the package \
                         uses, as in `libraries = [\"alloc\", \"std\"]`",
                    )
                };
                let toml::de::DeValue::Array(items) = value.get_ref() else {
                    return Err(shape());
                };
                for item in items {
                    let toml::de::DeValue::String(name) = item.get_ref() else {
                        return Err(shape());
                    };
                    let span = at(item.span());
                    let why = match name.as_ref() {
                        "core" => Some(
                            "every package has the core library; `libraries` lists only \
                             `alloc` and `std`"
                                .to_string(),
                        ),
                        name if !LIBRARIES.iter().any(|(l, ..)| *l == name) => Some(format!(
                            "no library called `{name}` is built into T; `libraries` lists \
                             only `alloc` and `std`"
                        )),
                        name if libraries.iter().any(|(l, _)| l == name) => {
                            Some(format!("`{name}` is already in `libraries`"))
                        }
                        _ => None,
                    };
                    if let Some(why) = why {
                        return Err(Error::syntax(span, why));
                    }
                    if !self.target.has(name) {
                        return Err(Error::ty(span, self.target.lacks(name)));
                    }
                    libraries.push((name.to_string(), span));
                }
                list = Some(at(value.span()));
                continue;
            }
            if key.get_ref() != "dependencies" {
                return Err(Error::syntax(
                    at(key.span()),
                    format!(
                        "a `t.toml` has only `libraries`, `links`, `programs` and \
                         `[dependencies]`, not `{}`",
                        key.get_ref()
                    ),
                ));
            }
            let toml::de::DeValue::Table(deps) = value.get_ref() else {
                return Err(Error::syntax(
                    at(value.span()),
                    "`dependencies` is a table, of a name for each package",
                ));
            };
            for (name, dep) in deps {
                let shape = || {
                    Error::syntax(
                        at(dep.span()),
                        format!(
                            "a dependency is a table with a `path`, or a `git` and a `rev`, as \
                             in `{} = {{ path = \"../{0}\" }}`",
                            name.get_ref()
                        ),
                    )
                };
                let toml::de::DeValue::Table(fields) = dep.get_ref() else {
                    return Err(shape());
                };
                let (mut path, mut git, mut rev, mut sub) = (None, None, None, None);
                for (field, value) in fields {
                    let slot = match field.get_ref().as_ref() {
                        "path" => &mut path,
                        "git" => &mut git,
                        "rev" => &mut rev,
                        "subdirectory" => &mut sub,
                        other => {
                            let why = match other {
                                "branch" | "tag" => {
                                    ": a branch or tag can move, so a `git` dependency is \
                                     pinned by its `rev`, for now"
                                }
                                _ => "",
                            };
                            return Err(Error::syntax(
                                at(field.span()),
                                format!(
                                    "a dependency has only a `path`, or a `git`, a `rev` and \
                                     maybe a `subdirectory`, not a `{other}`{why}"
                                ),
                            ));
                        }
                    };
                    let toml::de::DeValue::String(v) = value.get_ref() else {
                        return Err(shape());
                    };
                    *slot = Some((v.to_string(), at(value.span())));
                }
                if let (Some((_, at)), None) = (&sub, &git) {
                    return Err(Error::syntax(
                        *at,
                        "a `subdirectory` is a directory of a `git` dependency's repository, and \
                         this has no `git`; a `path` says the whole way to its package",
                    ));
                }
                let source = match (path, git, rev) {
                    (Some(_), Some(_), _) => {
                        return Err(Error::syntax(
                            at(dep.span()),
                            "a dependency is a `path` or a `git` repository, not both",
                        ));
                    }
                    (Some((path, _)), None, None) => Source::Path(path),
                    (_, None, Some((_, at))) => {
                        return Err(Error::syntax(
                            at,
                            "a `rev` is a commit of a `git` dependency, and this has no `git`",
                        ));
                    }
                    (None, Some(_), None) => {
                        return Err(Error::syntax(
                            at(dep.span()),
                            format!(
                                "a `git` dependency needs the `rev` it is pinned to: a \
                                 commit's full hash, as in `{} = {{ git = \"..\", rev = \
                                 \"..\" }}`",
                                name.get_ref()
                            ),
                        ));
                    }
                    (None, Some((url, url_at)), Some((rev, rev_at))) => {
                        if !git::fetchable(&url) {
                            return Err(Error::syntax(
                                url_at,
                                format!(
                                    "`{url}` isn't a URL T fetches from: it takes {}",
                                    git::URLS
                                ),
                            ));
                        }
                        if !git::is_rev(&rev) {
                            return Err(Error::syntax(
                                rev_at,
                                format!(
                                    "a `rev` is a commit's full hash, 40 lowercase hex digits \
                                     (or 64), not `{rev}`"
                                ),
                            ));
                        }
                        if let Some((sub, at)) = &sub
                            && !git::is_subdirectory(sub)
                        {
                            return Err(Error::syntax(
                                *at,
                                format!(
                                    "a `subdirectory` is a directory in the repository, as names \
                                     separated by `/`, as in `\"hashmap\"` or `\"libs/grid\"`; \
                                     not `{sub}`"
                                ),
                            ));
                        }
                        let url = url.trim_end_matches('/').to_string();
                        let subdirectory = sub.map(|(sub, _)| sub);
                        Source::Git {
                            url,
                            rev,
                            subdirectory,
                        }
                    }
                    (None, None, None) => return Err(shape()),
                };
                entries.push(Entry {
                    name: name.get_ref().to_string(),
                    at: at(name.span()),
                    source,
                });
            }
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        let names = (libraries.iter().cloned())
            .chain(entries.iter().map(|e| (e.name.clone(), e.at)))
            .collect();
        Ok(Listed {
            manifest: Some(Manifest {
                start,
                names,
                libraries: libraries.len(),
                list,
                shared: !programs.is_empty(),
            }),
            libraries: libraries.into_iter().map(|(l, _)| l).collect(),
            links,
            programs,
            programs_at,
            entries,
        })
    }

    /// Reads the package `entry` names, from the `t.toml` in `dir`, unless
    /// it's been read, and those it depends on first; and returns its root
    /// module.
    fn dependency(&mut self, dir: &Path, entry: &Entry) -> Result<usize, Error> {
        let name = &entry.name;
        if !is_name(name) {
            return Err(Error::syntax(
                entry.at,
                format!("a package's name must be a name in T, as a module's is, not `{name}`"),
            ));
        }
        if !is_package_name(name) {
            return Err(Error::syntax(
                entry.at,
                format!(
                    "a package can't be called `{name}`: that's the name of the {name} library"
                ),
            ));
        }
        let target = match &entry.source {
            Source::Path(path) => self.path(dir, entry, path)?,
            Source::Git {
                url,
                rev,
                subdirectory,
            } => {
                let root = self.fetch(dir, entry, url, rev)?;
                match subdirectory {
                    Some(sub) => self.inside(&root, entry, sub)?,
                    None => root,
                }
            }
        };
        let id = canonical(&target);
        if let Some(i) = self.loading.iter().position(|(d, _)| canonical(d) == id) {
            let names: Vec<String> = (self.loading[i..].iter())
                .map(|(d, n)| match n {
                    Some(n) => format!("`{n}`"),
                    None => format!("the package in `{}`", self.shown(d)),
                })
                .collect();
            let mut how = names[0].clone();
            for n in names[1..].iter().chain(std::iter::once(&names[0])) {
                how.push_str(&format!(" depends on {n}, which"));
            }
            let how = how.trim_end_matches(", which");
            return Err(Error::syntax(
                entry.at,
                format!("packages can't depend on each other: {how}"),
            ));
        }
        let manifest = dir.join("t.toml");
        if let Some(l) = self.loaded.iter().find(|l| canonical(&l.dir) == id) {
            if l.name != *name {
                return Err(Error::syntax(
                    entry.at,
                    format!(
                        "the package in `{}` is called `{name}` here but `{}` in `{}`; call it \
                         the same everywhere",
                        self.shown(&l.dir),
                        l.name,
                        self.shown(&l.by)
                    ),
                ));
            }
            return Ok(l.root);
        }
        let lib = target.join("lib.t");
        let text = match (self.read)(&lib) {
            Ok(text) => text,
            Err(_) if (self.read)(&target.join("main.t")).is_ok() => {
                return Err(Error::syntax(
                    entry.at,
                    format!(
                        "`{}` is a program, with a `main.t`, not a library; a package to depend \
                         on starts in `lib.t`",
                        self.shown(&target)
                    ),
                ));
            }
            Err(e) => {
                return Err(Error::syntax(
                    entry.at,
                    format!(
                        "can't read `{}`, the first file of package `{name}`: {e}",
                        self.shown(&lib)
                    ),
                ));
            }
        };
        self.loading.push((target.clone(), Some(name.clone())));
        let mut deps = Vec::new();
        let listed = self.manifest(&target)?;
        if let Some(at) = listed.programs_at
            && !listed.programs.is_empty()
        {
            return Err(Error::syntax(at, LIBRARY_PROGRAMS));
        }
        for inner in &listed.entries {
            deps.push((inner.name.clone(), self.dependency(&target, inner)?));
        }
        self.loading.pop();
        if let Some(l) = self.loaded.iter().find(|l| l.name == *name) {
            return Err(Error::syntax(
                entry.at,
                format!(
                    "two packages are called `{name}`: the one in `{}` and the one in `{}`",
                    self.shown(&l.dir),
                    self.shown(&target)
                ),
            ));
        }
        let from = self.prog.counts();
        let root = self.prog.mods.len();
        let start = (self.sources).add(lib.clone(), &text, root, None, Kind::Dependency);
        let id = self.prog.fresh_id();
        self.prog.mods.push(ModDecl {
            doc: None,
            allows: Vec::new(),
            inner_allows: Vec::new(),
            span: Span::new(start, start + text.len()),
            name: Ident {
                name: name.clone(),
                span: Span::new(start, start),
                id,
            },
            parent: Some(ROOT),
            vis: Vis::Export(Span::new(start, start)),
            in_file: false,
        });
        files(
            &lib,
            &text,
            start,
            root,
            Kind::Dependency,
            self.prog,
            self.sources,
            self.read,
            Some(&[]),
        )?;
        self.prog.packages.push(Package {
            root,
            from,
            deps,
            library: true,
            libraries: listed.libraries,
            links: listed.links,
            manifest: listed.manifest,
        });
        self.loaded.push(Loaded {
            dir: target,
            name: name.clone(),
            root,
            by: manifest,
        });
        Ok(root)
    }

    /// The directory of the package at `path` from `dir`, as `entry` says.
    /// From a checkout, only one in the checkout: anything else is where
    /// the cache happens to be, which no package's author chose.
    fn path(&self, dir: &Path, entry: &Entry, path: &str) -> Result<PathBuf, Error> {
        let target = normal(&dir.join(path));
        let dir = normal(dir);
        let Some(c) = self.checkouts.iter().find(|c| dir.starts_with(&c.root)) else {
            return Ok(target);
        };
        if !within(&target, &c.root) {
            return Err(Error::syntax(
                entry.at,
                format!(
                    "`{path}` is outside the repository of `{}`: a package from git depends by \
                     `path` only on packages in its own repository",
                    c.label
                ),
            ));
        }
        Ok(target)
    }

    /// The directory `sub` of the checkout at `root`, which `entry` names;
    /// `sub` is a relative path without `..`, so only a link could lead
    /// out of the checkout.
    fn inside(&self, root: &Path, entry: &Entry, sub: &str) -> Result<PathBuf, Error> {
        let target = normal(&root.join(sub));
        if !within(&target, root) {
            let label = self.shown(root);
            return Err(Error::syntax(
                entry.at,
                format!("`{sub}` is outside the repository of `{label}`"),
            ));
        }
        Ok(target)
    }

    /// The checkout of `url` at `rev`, which `entry` in `dir`'s `t.toml`
    /// names: fetched, unless it was before.
    fn fetch(&mut self, dir: &Path, entry: &Entry, url: &str, rev: &str) -> Result<PathBuf, Error> {
        let short = &rev[..7];
        if let Some(c) = self.checkouts.iter().find(|c| c.url == url && c.rev != rev) {
            return Err(Error::syntax(
                entry.at,
                format!(
                    "two versions of `{url}`: `{}` in `{}`, and `{short}` here; a program has one \
                     version of each package, for now",
                    &c.rev[..7],
                    self.shown(&c.by)
                ),
            ));
        }
        let Some(cache) = &self.cache else {
            return Err(Error::syntax(
                entry.at,
                "there's no directory to fetch packages from git into: set `T_LANG_CACHE` to one",
            ));
        };
        let root = git::fetch(cache, url, rev).map_err(|why| {
            Error::syntax(entry.at, format!("can't fetch `{url}` at `{short}`: {why}"))
        })?;
        let root = normal(&root);
        if !self.checkouts.iter().any(|c| c.root == root) {
            let label = format!(
                "<{}@{short}>",
                git::name(url).unwrap_or_else(|| entry.name.clone())
            );
            self.sources.label(root.clone(), label.clone());
            self.checkouts.push(Checkout {
                root: root.clone(),
                url: url.to_string(),
                rev: rev.to_string(),
                label,
                by: dir.join("t.toml"),
            });
        }
        Ok(root)
    }

    /// `path` for messages: from the program's directory, if it's in it,
    /// or from a checkout's label.
    fn shown(&self, path: &Path) -> String {
        let path = normal(path);
        if let Some(c) = self.checkouts.iter().find(|c| path.starts_with(&c.root)) {
            let rest = path.strip_prefix(&c.root).expect("in it");
            return match rest.as_os_str().is_empty() {
                true => c.label.clone(),
                false => format!("{}/{}", c.label, rest.to_string_lossy().replace('\\', "/")),
            };
        }
        let top = normal(&self.top);
        let shown = path.strip_prefix(&top).unwrap_or(&path);
        match shown.as_os_str().is_empty() {
            true => ".".to_string(),
            false => shown.to_string_lossy().replace('\\', "/"),
        }
    }
}

/// Is `target` in the checkout at `root`? Not if a `..` leads out, nor a
/// link: git writes none in a checkout, but the cache is anyone's to
/// change.
fn within(target: &Path, root: &Path) -> bool {
    target.starts_with(root) && (!target.exists() || canonical(target).starts_with(canonical(root)))
}

/// `path` with its `.` and `..` taken out, as far as it can be without
/// looking at the files: `a/b/../c` is `a/c`.
fn normal(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir
                if out
                    .components()
                    .next_back()
                    .is_some_and(|l| matches!(l, Component::Normal(_))) =>
            {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// The names of the modules from the crate root down to `m`.
fn module_path(prog: &Program, mut m: usize) -> Vec<&str> {
    let mut segments = Vec::new();
    while let Some(parent) = prog.mods[m].parent {
        segments.push(prog.mods[m].name.name.as_str());
        m = parent;
    }
    segments.reverse();
    segments
}

/// The file `path` really is, as far as can be told: a file not on disk,
/// open in an editor, is only what it's called.
fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// An error of lexing a text on its own, with its spans where `at` says its
/// offsets are in the sources.
fn moved(mut e: Error, at: &impl Fn(usize) -> usize) -> Error {
    let moved = |span: Span| Span::new(at(span.start), at(span.end));
    e.span = moved(e.span);
    for (span, _) in &mut e.notes {
        *span = moved(*span);
    }
    for fix in &mut e.fixes {
        for edit in &mut fix.edits {
            edit.span = moved(edit.span);
        }
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program of files means what it would with each file's items in
    /// the braces of `mod m { .. }`: it monomorphises to the same items,
    /// though in another order, as files are parsed after the first.
    #[test]
    fn files_mean_what_inline_modules_do() {
        let files = [
            ("p/a.t", "pub mod b;\npub fn f() -> i64 { b::g() }\n"),
            ("p/a/b.t", "pub fn g() -> i64 { crate::c::d::h() }\n"),
            ("p/c/d.t", "pub fn h() -> i64 { 42 }\n"),
        ];
        let read = |p: &Path| match files.iter().find(|(f, _)| Path::new(f) == p) {
            Some((_, text)) => Ok(text.to_string()),
            None => crate::no_files(p),
        };
        let main = "mod a;\nmod c { pub mod d; }\nfn main() { let _n = a::f(); }\n";
        let split = crate::check_files(Path::new("p/main.t"), main, &read);
        let inline = "mod a {\n    pub mod b { pub fn g() -> i64 { crate::c::d::h() } }\n    \
                      pub fn f() -> i64 { b::g() }\n}\n\
                      mod c { pub mod d { pub fn h() -> i64 { 42 } } }\n\
                      fn main() { let _n = a::f(); }\n";
        let inline = crate::check_source(inline);
        let shown = |c: crate::Checked| {
            let mut items: Vec<String> = c
                .result
                .unwrap()
                .lower()
                .to_string()
                .split_terminator("\n\n")
                .map(str::trim)
                .map(String::from)
                .collect();
            items.sort();
            items
        };
        assert_eq!(shown(split), shown(inline));
    }

    /// A link can't make a module's file one already read, which would
    /// otherwise go on forever: `a/a/a/..`.
    #[cfg(unix)]
    #[test]
    fn a_link_cant_read_a_file_twice() {
        let dir = std::env::temp_dir().join(format!("t-load-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.t"), "mod a;\n").unwrap();
        std::os::unix::fs::symlink(&dir, dir.join("a")).unwrap();
        let main = dir.join("main.t");
        let (_, result) = load(&main, "mod a;\nfn main() {}\n", &read_file);
        std::fs::remove_dir_all(&dir).unwrap();
        let message = result.err().map(|e| e.message).unwrap_or_default();
        assert!(message.contains("a file already read"), "{message}");
    }
}
