//! Runs every `tests/t/*.t` program and compares it against the expectations
//! written in its comments: `// expect:`, `// error:` and `// warning:` (see
//! `shared/expect.rs`). Every test must have at least one. A program of
//! several files is a directory, `tests/t/<name>/main.t` and its modules'
//! files.
//!
//! The tests here that check only what a program's text means, not how
//! it runs, are run on Linux alone: they'd find the same on any platform,
//! and CI's other platforms are the slowest.
//!
//! A `tests/t/<name>.mono` file next to a test holds what `t mono` prints
//! for it: the program after monomorphisation. Run with `BLESS=1` to rewrite
//! those files from what it prints now.

#[path = "shared/expect.rs"]
mod expect;

use expect::Expectations;
use std::fs;
use std::path::{Path, PathBuf};
use t_lang::check::NoteKind;

/// The first file of every program in `tests/t`, in order: `tests/t/*.t`
/// and `tests/t/*/main.t`, or `tests/t/*/lib.t` for a library alone.
fn programs() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/t");
    let mut paths: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter_map(|p| match p.is_dir() {
            true if !p.join("main.t").exists() => Some(p.join("lib.t")),
            true => Some(p.join("main.t")),
            false => p.extension().is_some_and(|ext| ext == "t").then_some(p),
        })
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no tests found in {}", dir.display());
    paths
}

/// `f` of each of `paths`, in order, worked out on as many threads as there
/// are cores. Each thread takes the next program as it finishes one, so a
/// slow program holds up only itself.
fn on_all_cores<R: Send>(paths: &[PathBuf], f: impl Fn(&Path) -> R + Sync) -> Vec<R> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut results: Vec<(usize, R)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads.min(paths.len()))
            .map(|_| {
                s.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(path) = paths.get(i) else {
                            return done;
                        };
                        done.push((i, f(path)));
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    results.sort_by_key(|&(i, _)| i);
    results.into_iter().map(|(_, r)| r).collect()
}

/// What a test is called: its file's name, or its directory's.
fn name(path: &Path) -> String {
    let path = match path
        .file_name()
        .is_some_and(|n| n == "main.t" || n == "lib.t")
    {
        true => path.parent().unwrap(),
        false => path,
    };
    path.file_name().unwrap().to_string_lossy().into_owned()
}

#[test]
fn golden() {
    let paths = programs();
    let failures: Vec<String> = on_all_cores(&paths, |path| {
        let name = name(path);
        let files = expect::files_of(path);
        let all: String = files.iter().map(|(_, src)| src.as_str()).collect();
        let want = Expectations::of(&all);
        if want.output.is_empty()
            && want.errors.is_empty()
            && want.error.is_empty()
            && want.warnings.is_empty()
            && want.tests.is_empty()
        {
            return Some(format!(
                "{name}: has no `// expect:`, `// error:`, `// warning:` or `// test:` lines"
            ));
        }
        // A program the interpreter finds breaks a type (a panic of
        // "type soundness violated") is a failure of its own, named, not
        // the end of the run.
        let checked = std::panic::catch_unwind(|| expect::check_files(&files));
        match checked {
            Ok(result) => {
                let failure = result.err()?;
                Some(format!("{name}: {failure}"))
            }
            Err(panic) => {
                let why = (panic.downcast_ref::<String>().cloned())
                    .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                Some(format!("{name}: panicked: {why}"))
            }
        }
    })
    .into_iter()
    .flatten()
    .collect();

    if !failures.is_empty() {
        panic!(
            "{} of {} golden tests failed:\n\n{}\n",
            failures.len(),
            paths.len(),
            failures.join("\n\n")
        );
    }
}

/// Every program in `examples/` runs, and prints what its `// expect:`
/// lines say.
#[test]
fn examples() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let mut failures = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "t") {
            continue;
        }
        let files = expect::files_of(&path);
        if let Err(failure) = expect::check_files(&files) {
            failures.push(format!("{}: {failure}", name(&path)));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// What monomorphisation makes of each program with a `.mono` file.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn mono() {
    let bless = std::env::var_os("BLESS").is_some();
    let mut failures = Vec::new();
    let mut checked = 0;
    for path in programs() {
        let mono = path.with_extension("mono");
        if !mono.exists() {
            continue;
        }
        checked += 1;
        let name = name(&path);
        let src = fs::read_to_string(&path).unwrap();
        let checked = t_lang::check_files(&path, &src, &t_lang::load::read_file);
        let actual = match checked.result {
            Ok(program) => closures_in_order(&without_std(&program.lower())),
            Err(e) => {
                failures.push(format!("{name}: {}", e.render_in(&checked.sources)));
                continue;
            }
        };
        if bless {
            fs::write(&mono, &actual).unwrap();
        } else if fs::read_to_string(&mono).unwrap() != actual {
            failures.push(format!(
                "{name}: `t mono` printed something else (run with BLESS=1 to update \
                 {}):\n{actual}",
                mono.display()
            ));
        }
    }
    assert!(checked > 0, "no `.mono` files");
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// `text` with each closure numbered by where it's first named, `closure#1`
/// on, rather than by its node: a node's number is where it is among every
/// node of the program and the libraries, so each change to the libraries
/// changed every `.mono` file with a closure in it (retrospective 21).
fn closures_in_order(text: &str) -> String {
    const MARK: &str = "closure#";
    let mut seen: Vec<&str> = Vec::new();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(MARK) {
        let after = &rest[at + MARK.len()..];
        let digits = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        out.push_str(&rest[..at + MARK.len()]);
        let id = &after[..digits];
        let k = match seen.iter().position(|s| *s == id) {
            Some(k) => k,
            None => {
                seen.push(id);
                seen.len() - 1
            }
        };
        out.push_str(&(k + 1).to_string());
        rest = &after[digits..];
    }
    out.push_str(rest);
    out
}

/// What `t mono` prints of `exe` without the std library's functions,
/// structs and enums, the copies of others made for them, as
/// `<i64 as core::fmt::Display>::fmt::<std::io::Stdout>`, and what only they
/// use of the other libraries: what printing adds, the same in every
/// program, and not what a `.mono` file is there to show.
fn without_std(exe: &t_lang::mono::Executable) -> String {
    use std::collections::HashSet;
    let program = exe.program();
    let library = |name: &str| {
        let name = name.strip_prefix('<').unwrap_or(name);
        [
            "core::", "alloc::", "std::", "[", "str", "char", "bool", "i", "u",
        ]
        .iter()
        .any(|p| name.starts_with(p))
            && !name.starts_with("impl")
    };
    let names = (program.types.iter().map(|d| d.name().name.clone()))
        .chain(program.fns.iter().map(|f| f.name.name.clone()));
    let mut kept: HashSet<String> = HashSet::new();
    let mut left: Vec<String> = Vec::new();
    for name in names {
        match library(&name) {
            true if !name.contains("std::") => left.push(name),
            true => {}
            false => {
                kept.insert(name);
            }
        }
    }
    // What the program refers to, and what that does, and so on.
    loop {
        let text = exe.render_only(&|n| kept.contains(n));
        // A name that's part of a longer one keeps more than it needs to,
        // which only makes the file longer.
        let (now, later): (Vec<_>, Vec<_>) = left.into_iter().partition(|n| text.contains(n));
        left = later;
        if now.is_empty() {
            return text;
        }
        kept.extend(now);
    }
}

/// Every node of a program has an id of its own (`ast::NodeId`), by which
/// the checker files what it learns about it, so two nodes with the same id
/// must be one node, copied: of the same kind, at the same place. So must
/// every id be one the program's counter has handed out. Checked once the
/// checker has rewritten the program (paths resolved, `for` loops and
/// ranges written out), in programs that check and programs that don't.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn node_ids_are_unique() {
    let results = on_all_cores(&programs(), |path| {
        let files = expect::files_of(path);
        let read = |p: &Path| match files.iter().find(|(f, _)| f == p) {
            Some((_, src)) => Ok(src.clone()),
            None => t_lang::no_files(p),
        };
        let (_, prog) = t_lang::load::load(path, &files[0].1, &read);
        let Ok(mut prog) = prog else {
            return Ok(0);
        };
        let _ = t_lang::check::check(&mut prog, &mut Vec::new());
        let why = |why| format!("{}: {why}", name(path));
        node_ids(&format!("{prog:?}"), prog.next_id).map_err(why)
    });
    let nodes: usize = results.iter().flatten().sum();
    let failures: Vec<&str> = results
        .iter()
        .filter_map(|r| r.as_ref().err().map(String::as_str))
        .collect();
    assert!(nodes > 100_000, "only {nodes} nodes");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Reads the nodes off `debug`, a program's derived `Debug`, which shows
/// every field: each `id: NodeId(n)`,
/// with the struct it's in and that struct's span, if it has one before
/// its id. How many there are, or two different ones with one id.
fn node_ids(debug: &str, next_id: u32) -> Result<usize, String> {
    use std::collections::HashMap;
    const SPAN: &str = "span: Span { start: ";
    const ID: &str = "id: NodeId(";
    let number = |s: &str| -> (u32, usize) {
        let end = s.find(|c: char| !c.is_ascii_digit()).unwrap();
        (s[..end].parse().unwrap(), end)
    };
    // A struct, by name, with its span.
    type Node<'a> = (&'a str, Option<(u32, u32)>);
    // The structs the scan is in, innermost last.
    let mut stack: Vec<Node> = Vec::new();
    let mut seen: HashMap<u32, Node> = HashMap::new();
    let mut count = 0;
    let mut i = 0;
    while i < debug.len() {
        let rest = &debug[i..];
        // A character, which may be a quote or brace: `'"'`, `'}'`, `'\''`.
        if let Some(c) = rest.strip_prefix('\'') {
            let len = match c.strip_prefix('\\') {
                Some(e) if e.starts_with('u') => e.find('}').map_or(1, |k| k + 2),
                Some(_) => 2,
                None => c.chars().next().map_or(0, char::len_utf8),
            };
            if c.get(len..).is_some_and(|r| r.starts_with('\'')) {
                i += 1 + len + 1;
                continue;
            }
        }
        if rest.starts_with('"') {
            // A name or a doc comment's text, which may hold anything.
            let mut chars = rest.char_indices().skip(1);
            while let Some((k, c)) = chars.next() {
                match c {
                    '\\' => {
                        chars.next();
                    }
                    '"' => {
                        i += k;
                        break;
                    }
                    _ => {}
                }
            }
        } else if let Some(span) = rest.strip_prefix(SPAN) {
            let (start, n) = number(span);
            let (end, m) = number(&span[n + ", end: ".len()..]);
            stack.last_mut().expect("in a struct").1 = Some((start, end));
            // Past the span's `}`.
            i += SPAN.len() + n + ", end: ".len() + m + " ".len();
        } else if let Some(id) = rest.strip_prefix(ID) {
            let (id, n) = number(id);
            let node = *stack.last().expect("in a struct");
            if id >= next_id {
                return Err(format!(
                    "`{}` has id {id}, but only {next_id} were made",
                    node.0
                ));
            }
            if let Some(&other) = seen.get(&id)
                && other != node
            {
                return Err(format!("{node:?} and {other:?} have the same id, {id}"));
            }
            seen.insert(id, node);
            count += 1;
            i += ID.len() + n;
        } else if rest.starts_with('{') {
            let before = debug[..i].trim_end();
            let start = before
                .rfind(|c: char| !c.is_alphanumeric() && c != '_')
                .map_or(0, |k| k + 1);
            stack.push((&before[start..], None));
        } else if rest.starts_with('}') {
            stack.pop();
        }
        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    Ok(count)
}

/// Renaming anything declared in a program to a name nothing else has is
/// accepted, and leaves a program that does the same. So every name for
/// it is found, and nothing else is touched.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn renaming_keeps_meaning() {
    // Every batch of renames checks a program again, the core library and
    // all.
    let results = on_all_cores(&programs(), renames_in);
    let failures: Vec<String> = results.iter().flat_map(|(f, _)| f.clone()).collect();
    let renamed: usize = results.iter().map(|(_, n)| n).sum();
    assert!(renamed > 100, "only {renamed} renames");
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// One rename of a program's: what's declared where, what it was, the
/// name it gets, and every place it's named.
struct Rename {
    def: t_lang::error::Span,
    old: String,
    new: String,
    spans: Vec<t_lang::error::Span>,
}

/// Renames each thing declared in the program at `path`, each to a name of
/// its own, as many at once as don't edit the same text (a trait's method
/// and an impl's of it rename together, so they're in different batches),
/// with `rename_all`, which checks once what `rename` would check of each:
/// what went wrong, and how many renames there were. A batch that can't be
/// made, or changes what the program does, is tried again one rename at a
/// time, to say which.
fn renames_in(path: &Path) -> (Vec<String>, usize) {
    let mut failures = Vec::new();
    let name = name(path);
    let files = expect::files_of(path);
    let read = |p: &Path| match files.iter().find(|(f, _)| f == p) {
        Some((_, src)) => Ok(src.clone()),
        None => t_lang::no_files(p),
    };
    let Ok((sources, prog, info)) = t_lang::rename::checked(path, &files[0].1, &read) else {
        return (failures, 0);
    };
    let src = sources.text();
    let before = expect::run(&files);
    let mut defs: Vec<_> = info
        .notes()
        .filter(|n| n.def == Some(n.span) && !sources.in_others(n.span.start))
        .collect();
    defs.sort_by_key(|n| n.span.start);
    defs.dedup_by_key(|n| n.span);
    let mut renames = Vec::new();
    for n in defs {
        if t_lang::rename::target(&sources, &prog, &info, n.span.start).is_err() {
            continue;
        }
        let upper = match n.kind {
            // An effect parameter too: its kind is declared, so the case of
            // its name doesn't matter.
            NoteKind::Struct(_) | NoteKind::Enum(_) | NoteKind::TypeParam(_) => true,
            NoteKind::EffectParam(_) | NoteKind::Variant(..) => true,
            // In a pattern, a name that starts with an uppercase letter is
            // a path, so a const's or a const parameter's must, to stay one
            // (docs/100-patterns.md).
            NoteKind::Const(_) | NoteKind::ConstParam(_) => true,
            _ => false,
        };
        renames.push(Rename {
            def: n.span,
            old: src[n.span.start..n.span.end].to_string(),
            new: fresh(renames.len(), upper),
            spans: info.occurrences(n.span),
        });
    }
    // Printed values and messages show the names of functions, types,
    // fields and variants.
    let shown = |run: t_lang::RunResult, renamed: &[&Rename]| {
        let mut out = run.output;
        out.push(match run.result {
            Ok(v) => v.to_string(),
            Err(e) => e.message,
        });
        for r in renamed {
            out.iter_mut().for_each(|l| *l = l.replace(&r.new, &r.old));
        }
        out
    };
    let want = shown(before, &[]);
    // The program with `edits` made, `batch`'s, and whether it does the same.
    let run = |edits: &[t_lang::error::Edit], batch: &[&Rename]| {
        let paths = sources.program_files().iter().map(|f| f.path.clone());
        let mut after: expect::Files = paths.zip(sources.edited(edits)).collect();
        // Its `t.toml` and dependencies, which a rename leaves as they are.
        let others = (sources.files().iter())
            .filter(|f| !f.is_library() && f.kind != t_lang::source::Kind::Program);
        after.extend(others.map(|f| (f.path.clone(), sources.src(f).to_string())));
        let same = shown(expect::run(&after), batch) == want;
        (same, after)
    };
    for batch in batches(&renames) {
        let all: Vec<_> = batch.iter().map(|r| (r.def, r.new.as_str())).collect();
        if let Ok(edits) = t_lang::rename::rename_all(&sources, &prog, &info, &all)
            && run(&edits, &batch).0
        {
            continue;
        }
        let mut alone = false;
        for r in &batch {
            let edits = match t_lang::rename::rename(&sources, &prog, &info, r.def, &r.new) {
                Ok(edits) => edits,
                Err(why) => {
                    alone = true;
                    failures.push(format!("{name}: renaming `{}` failed: {why}", r.old));
                    continue;
                }
            };
            let (same, after) = run(&edits, &[*r]);
            if !same {
                alone = true;
                let after: String = after.iter().map(|(_, src)| src.as_str()).collect();
                failures.push(format!(
                    "{name}: renaming `{}` changed what it does:\n{after}",
                    r.old
                ));
            }
        }
        if !alone {
            let names: Vec<&str> = batch.iter().map(|r| r.old.as_str()).collect();
            failures.push(format!(
                "{name}: renaming `{}` at once fails, though each alone doesn't",
                names.join("`, `")
            ));
        }
    }
    (failures, renames.len())
}

/// The `k`th new name: each its own, and all as long as each other, so none
/// is a part of another, and as long as `renamed`, which some programs that
/// print a value's text count on.
fn fresh(k: usize, upper: bool) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let base = DIGITS.len();
    assert!(k < base * base, "too many renames for two digits");
    let head = if upper { "Renam" } else { "renam" };
    format!(
        "{head}{}{}",
        DIGITS[k / base] as char,
        DIGITS[k % base] as char
    )
}

/// `renames` in batches that name nothing in the same place: each goes in
/// the first batch it doesn't overlap.
fn batches(renames: &[Rename]) -> Vec<Vec<&Rename>> {
    let overlap = |a: &t_lang::error::Span, b: &t_lang::error::Span| {
        a.start == b.start || (a.start < b.end && b.start < a.end)
    };
    let mut out: Vec<Vec<&Rename>> = Vec::new();
    for r in renames {
        let fits = |batch: &Vec<&Rename>| {
            !(batch.iter()).any(|o| {
                o.spans
                    .iter()
                    .any(|a| r.spans.iter().any(|b| overlap(a, b)))
            })
        };
        match out.iter_mut().find(|b| fits(b)) {
            Some(b) => b.push(r),
            None => out.push(vec![r]),
        }
    }
    out
}

/// A package checks the same on its own as it does in any program that
/// depends on it (lemma P2 of docs/26-packages.md): each dependency of
/// each program in `tests/t` checks alone, unless the program's error is
/// in it, and then alone it has the same one.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn dependencies_check_as_they_do_alone() {
    use t_lang::source::Kind;
    let mut failures = Vec::new();
    let mut checked = 0;
    for path in programs() {
        let files = expect::files_of(&path);
        if !files.iter().any(|(p, _)| p.ends_with("t.toml")) {
            continue;
        }
        let read = |p: &Path| match files.iter().find(|(f, _)| f == p) {
            Some((_, src)) => Ok(src.clone()),
            None => t_lang::no_files(p),
        };
        let program = t_lang::check_files(&path, &files[0].1, &read);
        let sources = &program.sources;
        let firsts = (sources.files().iter())
            .filter(|f| f.kind == Kind::Dependency && f.path.ends_with("lib.t"))
            .filter(|f| f.declared.is_none());
        for first in firsts {
            checked += 1;
            let alone = t_lang::check_files(&first.path, sources.src(first), &read);
            let at = |c: &t_lang::Checked| {
                (c.result.as_ref().err()).map(|e| {
                    (
                        c.sources.file_at(e.span.start).path.clone(),
                        e.message.clone(),
                    )
                })
            };
            let (theirs, mine) = (at(&program), at(&alone));
            let dir = first.path.parent().unwrap();
            let in_it = theirs.as_ref().filter(|(p, _)| p.starts_with(dir));
            if in_it.cloned() != mine {
                failures.push(format!(
                    "{}: {} gives {mine:?} alone, but {theirs:?} in the program",
                    name(&path),
                    first.path.display()
                ));
            }
        }
    }
    assert!(checked >= 10, "only {checked} dependencies");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What never runs changes nothing: each program in `tests/t` does what
/// its comments say with, in every function, a nested function that's
/// never called at the start of its body, and then a copy of the body
/// under an `if` of a variable that's `false`.
///
/// A path that's never taken says nothing of the paths that are. What's
/// proved on one is proved from what can't be, so anything is, and it
/// stays there: a walk that kept any of it for the paths after would take
/// a program with the copy that it refuses without. One did, how an
/// iterator type's measures move, since 0.99.0: 51 of the programs refused
/// here were taken so on 0.132.0. And a nested function is checked with
/// the checker's state for the function around it put aside, all of it:
/// what's missed is the nested one's from there on, as the bounds'
/// equations were since 0.8.0 (both retrospective 27).
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn what_never_runs_changes_nothing() {
    let results = on_all_cores(&programs(), never_run);
    let count = |k: NeverRun| results.iter().filter(|(_, r)| *r == k).count();
    let (refused, ran) = (count(NeverRun::Refused), count(NeverRun::Ran));
    let failures: Vec<&str> = (results.iter()).filter_map(|(f, _)| f.as_deref()).collect();
    assert!(
        failures.is_empty(),
        "{} programs change with what never runs:\n\n{}\n",
        failures.len(),
        failures.join("\n\n")
    );
    assert!(refused > 2000, "only {refused} programs still refused");
    assert!(ran > 700, "only {ran} programs still running");
}

/// What `never_run` found of a program.
#[derive(Clone, Copy, PartialEq)]
enum NeverRun {
    /// It has no body to copy, or it doesn't do what it did.
    Nothing,
    /// It's refused, or stops, with the errors it had.
    Refused,
    /// It runs as it did.
    Ran,
}

/// The text of a file with, in each function's body, a nested function
/// that's never called, a copy of the body where it's never run, and then
/// the body: `{ fn never__() {} let never__ = false; if never__ { return {
/// body }; } body }`. The copy's comments say
/// nothing of what the program should do. Not in a const or a static,
/// which can't `return`, in a measure, which has no statements, in a
/// kernel, nor in a function that gives an `impl` type: a closure a body
/// gives is another type in the copy, and no function gives both. And
/// none in a file that doesn't parse. With how many bodies it copied.
///
/// The two have one name: a variable in every function named as a
/// function nested in every other. Until 0.132.3 that put them all in one
/// group to have their effects inferred, as `infer::body_groups` went by
/// how names are spelled, and one given as a value there forgot what it
/// gives.
fn with_what_never_runs(src: &str) -> (String, usize) {
    let parsed = t_lang::lexer::lex(src)
        .ok()
        .and_then(|tokens| t_lang::parser::parse(tokens).ok());
    let Some(prog) = parsed else {
        return (src.to_string(), 0);
    };
    let provided = (prog.traits.iter())
        .flat_map(|t| &t.methods)
        .filter(|m| m.provided)
        .map(|m| &m.decl);
    let mut bodies: Vec<_> = (prog.fns.iter())
        .chain(prog.impls.iter().flat_map(|i| &i.methods))
        .chain(provided)
        .filter(|f| !f.bodiless() && !f.is_const() && f.measure.is_none() && f.kernel.is_none())
        .filter(|f| !src[f.parens.end..f.body.span.start].contains("impl "))
        .map(|f| f.body.span)
        .filter(|b| src[b.start..b.end].starts_with('{') && src[b.start..b.end].ends_with('}'))
        .collect();
    bodies.sort_by_key(|b| b.start);
    let mut out = String::new();
    let mut at = 0;
    for b in &bodies {
        let inner = &src[b.start + 1..b.end - 1];
        out.push_str(&src[at..b.start + 1]);
        out.push_str(" fn never__() {}");
        out.push_str(" let never__ = false; if never__ { return {");
        out.push_str(&inner.replace("//", "// in the copy: "));
        out.push_str("}; }");
        at = b.start + 1;
    }
    out.push_str(&src[at..]);
    (out, bodies.len())
}

/// What `what_never_runs_changes_nothing` finds of the program at `path`:
/// what's wrong, if anything is, and what became of it. Its warnings
/// aren't looked at, as what never runs has some of its own, nor its
/// tests; and an error it's refused with may be said of the copy too.
fn never_run(path: &Path) -> (Option<String>, NeverRun) {
    let name = name(path);
    let files = expect::files_of(path);
    let mut copies = 0;
    let copied: expect::Files = (files.iter())
        .map(|(p, src)| {
            if p.extension().is_none_or(|e| e != "t") {
                return (p.clone(), src.clone());
            }
            let (text, n) = with_what_never_runs(src);
            copies += n;
            (p.clone(), text)
        })
        .collect();
    if copies == 0 {
        return (None, NeverRun::Nothing);
    }
    let texts: Vec<&str> = (copied.iter())
        .filter(|(p, _)| p.file_name().is_none_or(|n| n != "t.toml"))
        .map(|(_, src)| src.as_str())
        .collect();
    let want = Expectations::of(&texts.join("\n"));
    let wrong = |what: String| (Some(format!("{name}: {what}")), NeverRun::Nothing);
    // Each error it had, in order, among those it has now: but one that
    // says where, as what's on the line a body starts on is further along
    // it.
    let errors = |e: &t_lang::error::Error, sources: &t_lang::source::Sources| {
        let rendered: Vec<String> = (e.render_each_in(sources).iter())
            .map(|r| expect::without_source(r))
            .collect();
        if want.error.is_empty() {
            return Some(format!("unexpected error\n{}", rendered.join("\n\n")));
        }
        let mut now = rendered.iter();
        let said = |w: &String| w.contains(".t:") || now.any(|r| r.contains(w));
        (!want.error.iter().all(said)).then(|| {
            format!(
                "expected errors containing {:?}, got\n{}",
                want.error,
                rendered.join("\n\n")
            )
        })
    };
    let check = |files: &expect::Files| {
        let read = |p: &Path| match files.iter().find(|(f, _)| f == p) {
            Some((_, src)) => Ok(src.clone()),
            None => t_lang::no_files(p),
        };
        t_lang::check_files(path, &files[0].1, &read)
    };
    let found = std::panic::catch_unwind(|| {
        // One that should stop with an error is run only if it's taken
        // both ways: one that's refused may run for as long as it likes.
        if !want.error.is_empty() {
            let checked = check(&copied);
            if let Err(e) = &checked.result {
                return match errors(e, &checked.sources) {
                    Some(what) => wrong(what),
                    None => (None, NeverRun::Refused),
                };
            }
            if check(&files).result.is_err() {
                return wrong("refused, but not with what never runs".to_string());
            }
        }
        let run = expect::run(&copied);
        let became = match &run.result {
            Ok(_) if want.error.is_empty() => NeverRun::Ran,
            Ok(_) => {
                return wrong(format!(
                    "expected an error containing {:?}, but it ran fine",
                    want.error[0]
                ));
            }
            Err(e) => match errors(e, &run.sources) {
                Some(what) => return wrong(what),
                None => NeverRun::Refused,
            },
        };
        if run.output != want.output {
            return wrong(format!(
                "expected output {:?}, got {:?}",
                want.output, run.output
            ));
        }
        if run.errors != want.errors {
            return wrong(format!(
                "expected errors {:?}, got {:?}",
                want.errors, run.errors
            ));
        }
        (None, became)
    });
    found.unwrap_or_else(|panic| {
        let why = (panic.downcast_ref::<String>().cloned())
            .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        wrong(format!("panicked: {why}"))
    })
}

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
