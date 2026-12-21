//! Renaming anything declared in a program of `tests/t` keeps what it
//! does. A test binary of its own, so a job of its own in CI: it checks and
//! runs each program twice or more, and with `golden.rs`'s tests, which go
//! through every program too, CI's job for them all took 10 to 14.5
//! minutes.
//!
//! It finds the same on any platform, so it's run on Linux alone: elsewhere
//! it's empty, as the test jobs of Windows and macOS build every test binary.

#![cfg(target_os = "linux")]

#[path = "shared/cores.rs"]
mod cores;
#[path = "shared/expect.rs"]
mod expect;
#[path = "shared/programs.rs"]
mod programs;

use cores::on_all_cores;
use programs::{name, programs};
use std::path::Path;
use t_lang::check::NoteKind;

/// Renaming anything declared in a program to a name nothing else has is
/// accepted, and leaves a program that does the same. So every name for
/// it is found, and nothing else is touched.
#[test]
fn renaming_keeps_meaning() {
    // Every batch of renames checks a program again, the core library and
    // all.
    let results = on_all_cores(&programs(), |p| renames_in(p));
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

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
