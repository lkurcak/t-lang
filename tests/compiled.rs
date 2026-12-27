//! Differential tests of the C backend (docs/33-c-backend.md): every
//! program of `tests/t`, `examples/` and the docs (a ```` ```rust ````
//! block with a `fn main`, as `docs.rs` runs) that runs is also compiled, through
//! C, and run, with the same input, and must do exactly what the
//! interpreter does: write the same to its output and to where errors go,
//! a panic's message and where it's shown included, and end the same way.
//!
//! Left out are runs that end where only the interpreter can say: an
//! `unsafe` block breaking its obligations, which is undefined behaviour
//! in a compiled program, as `unsafe` means; the interpreter's own
//! limits, on how much memory and how deep a stack it gives a program; a
//! deadlock, which it finds and a compiled program is stuck in; and where
//! it stops for want of a machine, at a C function or an address
//! (docs/40-extern.md), which `extern.rs` runs compiled.
//!
//! A program that needs no std is also built for the freestanding target
//! (docs/39-freestanding.md), linked with a platform for this machine
//! (`shared/platform.c`), and must run the same way again. The hosted
//! build is a release one, which trusts what the checker proved, and the
//! freestanding one a debug one, which checks it again: so each kind of
//! build runs, and the sanitizers' run sees the one where a wrong proof
//! would be undefined behaviour (docs/105-float-speed.md).
//!
//! It needs a C compiler, `$CC`, `clang` or `cc`. `$T_LANG_CFLAGS` adds flags, as
//! for `t build`: CI runs this again with
//! `-fsanitize=address,undefined -fno-sanitize-recover=all`.
//!
//! Where `$FORGE_TEST_CACHE` names a directory, which CI keeps from one of
//! its runs to the next, what the C compiler made of a program is kept in
//! it, and taken from it when the compiler, its flags and the C are the
//! same again (`t_lang::cgen::keep_in`): the C compiler was half of this
//! test's time, and most programs' C is the same from one run to the next.
//!
//! The C backend is for Linux and macOS, for now: on Windows this is empty.

#![cfg(not(windows))]

#[path = "shared/cores.rs"]
mod cores;
#[path = "shared/expect.rs"]
mod expect;
#[path = "shared/platform.rs"]
mod platform;

use cores::on_all_cores;
use expect::Expectations;
use std::fs;
use std::path::{Path, PathBuf};

/// A program to run both ways: what it's called, and its files.
struct Program {
    name: String,
    files: expect::Files,
}

/// Every program of `tests/t`, `examples/` and the docs.
fn programs() -> Vec<Program> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out: Vec<Program> = (files())
        .into_iter()
        .map(|p| Program {
            name: p.strip_prefix(root).unwrap_or(&p).display().to_string(),
            files: expect::files_of(&p),
        })
        .collect();
    let mut docs: Vec<PathBuf> = fs::read_dir(root.join("docs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    docs.sort();
    docs.insert(0, root.join("README.md"));
    for doc in docs {
        let src = fs::read_to_string(&doc).unwrap();
        let mut lines = src.lines().enumerate();
        while let Some((i, line)) = lines.next() {
            let indent = line.len() - line.trim_start().len();
            let Some(info) = line.trim_start().strip_prefix("```") else {
                continue;
            };
            let mut code = String::new();
            for (_, line) in lines.by_ref() {
                if line.trim_start().starts_with("```") {
                    break;
                }
                code.push_str(line.get(indent..).unwrap_or(""));
                code.push('\n');
            }
            // Only whole programs, which `docs.rs` runs.
            if info.trim() == "rust" && code.contains("fn main") {
                let name = doc.strip_prefix(root).unwrap_or(&doc).display();
                out.push(Program {
                    name: format!("{name}:{}", i + 1),
                    files: vec![(PathBuf::from("main.t"), code)],
                });
            }
        }
    }
    out
}

/// The first file of every program in `tests/t` and `examples/`.
fn files() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = Vec::new();
    for dir in ["tests/t", "examples"] {
        for entry in fs::read_dir(root.join(dir)).unwrap() {
            let p = entry.unwrap().path();
            if p.is_dir() {
                if p.join("main.t").exists() {
                    paths.push(p.join("main.t"));
                }
            } else if p.extension().is_some_and(|e| e == "t") {
                paths.push(p);
            }
        }
    }
    paths.sort();
    paths
}

/// The lines of `bytes`, as `RunResult` has them.
fn lines(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::to_string)
        .collect()
}

/// What happened to a program.
enum Outcome {
    /// It ran both ways, the same; for the freestanding target too, if it
    /// says so.
    Same(bool),
    /// Only the interpreter can say what it does, or it doesn't run: why.
    Skipped(&'static str),
    Differs(String),
}

/// Runs program `p` both ways, compiled into `dir`.
fn differential(p: &Program, dir: &Path) -> Outcome {
    let files = &p.files;
    let all: String = files
        .iter()
        .map(|(_, s)| s.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let want = Expectations::of(&all);
    let (root, src) = &files[0];
    // Run, and its C made of the same check and lowering: a release build,
    // which trusts what the checker proved, so where it was wrong the
    // sanitizers' run of these says so (docs/105-float-speed.md).
    let options = t_lang::cgen::Options {
        lines: true,
        target: t_lang::Target::Hosted,
        release: true,
    };
    let (run, c) =
        t_lang::run_files_and_build_c(root, src, files.clone(), want.terminal(), options);
    let mut want_err = run.errors.clone();
    match &run.result {
        Err(e) if e.phase != t_lang::error::Phase::Runtime => {
            return Outcome::Skipped("doesn't check");
        }
        Err(e) => {
            let only = [
                ("broke its obligation", "breaks an obligation"),
                ("out of memory for", "runs out of the interpreter's memory"),
                ("stack overflow", "runs out of the interpreter's stack"),
                ("deadlock: ", "waits for ever"),
                (
                    "with `t build`, to run it",
                    "needs the machine (tests/extern.rs)",
                ),
            ];
            if let Some((_, why)) = only.iter().find(|(m, _)| e.message.contains(m)) {
                return Outcome::Skipped(why);
            }
            want_err.extend(e.render_in(&run.sources).lines().map(str::to_string));
        }
        Ok(_) => {}
    }
    let read = |p: &Path| match files.iter().find(|(f, _)| f == p) {
        Some((_, text)) => Ok(text.clone()),
        None => t_lang::no_files(p),
    };
    let c = match c.expect("a program that ran checked") {
        Ok(c) => c,
        Err(e) => return Outcome::Differs(format!("didn't build: {}", e.message)),
    };
    let name = p.name.replace(['/', '.', ':'], "_");
    let exe = dir.join(&name);
    let built = t_lang::cgen::compile(&c, &exe, t_lang::Target::Hosted).map_err(String::from);
    if let Some(why) = same(
        &c,
        built,
        &exe,
        &want,
        &run,
        &want_err,
        &dir.join(&name),
        false,
    ) {
        return Outcome::Differs(why);
    }
    // Again for the freestanding target, if it needs no std.
    // A debug build, which checks it again.
    let options = t_lang::cgen::Options {
        lines: true,
        target: t_lang::Target::Freestanding,
        release: false,
    };
    let Ok(c) = t_lang::build_c(root, src, &read, options).result else {
        return Outcome::Same(false);
    };
    let name = format!("{name}_freestanding");
    let exe = dir.join(&name);
    let built = platform::link(&c, &exe);
    match same(
        &c,
        built,
        &exe,
        &want,
        &run,
        &want_err,
        &dir.join(&name),
        true,
    ) {
        Some(why) => Outcome::Differs(format!("freestanding: {why}")),
        None => Outcome::Same(true),
    }
}

/// Runs `exe`, which was built (or not, `built` says) from C program `c`,
/// as `want` says to: what's different from what the interpreter did, `run`,
/// its errors being `want_err`, if anything is. The C is kept beside
/// `name` if so. A panic ends a hosted program with 101, as the
/// interpreter; on the `freestanding` target, the platform says how it
/// halts, and this one's ends with 1.
#[allow(clippy::too_many_arguments)]
fn same(
    c: &str,
    built: Result<(), String>,
    exe: &Path,
    want: &Expectations,
    run: &t_lang::RunResult,
    want_err: &[String],
    name: &Path,
    freestanding: bool,
) -> Option<String> {
    let c_file = name.with_extension("c");
    if let Err(e) = built {
        let _ = fs::write(&c_file, c);
        return Some(format!("{e}(the C is in {})", c_file.display()));
    }
    // Few files open at once, so a program that never closes the ones it
    // opens runs out, as the interpreter's oracle would say it leaks them:
    // set by a shell, which then becomes the program, named as the
    // interpreter names it. Not by a `pre_exec` here, which makes each start
    // a fork of this whole process, its checkers' gigabytes, as its other
    // threads wait: this test took 7% longer for it on four cores, and 70%
    // on 64.
    let mut command = std::process::Command::new("bash");
    command
        .args(["-c", r#"ulimit -S -n 256 2>/dev/null; exec -a "$0" "$@""#])
        .arg(expect::PROGRAM)
        .arg(exe);
    // On top of what it inherits, such as a sanitizer's options: so a
    // program reads only the variables its test gives.
    // A directory of its own, holding the files it starts with.
    let cwd = t_lang::scratch_dir("files").unwrap();
    for (path, bytes) in &want.files {
        fs::write(cwd.join(path), bytes).unwrap();
    }
    let mut child = command
        .current_dir(&cwd)
        .args(&want.args)
        .envs(want.env.iter().map(|(n, v)| (n, v)))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        let mut stdin = child.stdin.take().unwrap();
        let _ = stdin.write_all(&want.input);
    }
    let out = child.wait_with_output().unwrap();
    let _ = fs::remove_dir_all(&cwd);
    let mut diffs = Vec::new();
    let (got_out, got_err) = (lines(&out.stdout), lines(&out.stderr));
    if got_out != run.output {
        diffs.push(format!(
            "output\n  interpreted: {:?}\n  compiled:    {got_out:?}",
            run.output
        ));
    }
    if got_err != want_err {
        diffs.push(format!(
            "errors\n  interpreted: {want_err:?}\n  compiled:    {got_err:?}"
        ));
    }
    // A freestanding program that panics halts as any failure does: it
    // can't give back an `ExitCode`, so 101 is only a panic's.
    let want_code = match run.status() {
        101 if freestanding => 1,
        status => i32::from(status),
    };
    if out.status.code() != Some(want_code) {
        diffs.push(format!(
            "ended with {} where the interpreter's {want_code}",
            out.status
        ));
    }
    let _ = fs::remove_file(exe);
    match diffs.is_empty() {
        true => None,
        false => {
            let _ = fs::write(&c_file, c);
            diffs.push(format!("(the C is in {})", c_file.display()));
            Some(diffs.join("\n"))
        }
    }
}

/// Keeps what the C compiler makes where CI says, if it says.
fn keep_what_the_compiler_makes() {
    if let Some(dir) = std::env::var_os("FORGE_TEST_CACHE") {
        t_lang::cgen::keep_in(PathBuf::from(dir).join("compiled"));
    }
}

#[test]
fn compiled_runs_as_interpreted() {
    keep_what_the_compiler_makes();
    let dir = std::env::temp_dir().join(format!("t-lang-compiled-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let paths = programs();
    let outcomes = on_all_cores(&paths, |p| {
        std::panic::catch_unwind(|| differential(p, &dir)).unwrap_or_else(|e| {
            let why = (e.downcast_ref::<String>().cloned())
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            Outcome::Differs(format!("the backend panicked: {why}"))
        })
    });
    let mut failures = Vec::new();
    let (mut same, mut freestanding) = (0, 0);
    let mut skipped = std::collections::BTreeMap::new();
    for (p, o) in paths.iter().zip(outcomes) {
        match o {
            Outcome::Same(f) => {
                same += 1;
                freestanding += usize::from(f);
            }
            Outcome::Skipped(why) => *skipped.entry(why).or_insert(0) += 1,
            Outcome::Differs(why) => failures.push(format!("{}: {why}", p.name)),
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} programs ran differently compiled ({same} the same, skipped: {skipped:?}):\n\n{}\n",
        failures.len(),
        paths.len(),
        failures.join("\n\n")
    );
    let _ = fs::remove_dir_all(&dir);
    eprintln!(
        "{same} programs ran the same both ways, {freestanding} of them freestanding too; \
         skipped: {skipped:?}"
    );
    assert!(same > 500, "only {same} programs ran both ways");
    assert!(
        freestanding > 30,
        "only {freestanding} programs ran freestanding"
    );
}

/// The tests of each program of `tests/t` and `examples/` that has any,
/// run compiled, each as a program of its own, as `t test` runs them, go
/// as they do in the interpreter: each passes or fails the same, saying
/// the same (docs/44-runs-and-holes.md). Left out are those that fail where only
/// the interpreter can say, as for `compiled_runs_as_interpreted`.
#[test]
fn compiled_tests_run_as_interpreted() {
    keep_what_the_compiler_makes();
    let paths: Vec<PathBuf> = (files().into_iter())
        .filter(|p| {
            let files = expect::files_of(p);
            files.iter().any(|(_, src)| src.contains("#[test"))
        })
        .collect();
    let outcomes = on_all_cores(&paths, |p| {
        let files = expect::files_of(p);
        let (root, src) = &files[0];
        let read = |p: &Path| match files.iter().find(|(f, _)| f == p) {
            Some((_, text)) => Ok(text.clone()),
            None => t_lang::no_files(p),
        };
        let interpreted = t_lang::test_files(root, src, &read, None);
        let Ok(tests) = &interpreted.result else {
            return Outcome::Skipped("doesn't check");
        };
        let only = [
            "broke its obligation",
            "out of memory for",
            "stack overflow",
            "deadlock: ",
        ];
        let said = |run: &t_lang::TestRun, t: &t_lang::TestOutcome| {
            (
                t.name.clone(),
                t.failure.as_ref().map(|f| f.render_in(&run.sources)),
            )
        };
        let want: Vec<_> = tests.iter().map(|t| said(&interpreted, t)).collect();
        if (want.iter()).any(|(_, f)| {
            f.as_ref()
                .is_some_and(|f| only.iter().any(|m| f.contains(m)))
        }) {
            return Outcome::Skipped("a test fails where only the interpreter can say");
        }
        let compiled = match t_lang::test_native(root, src, &read, None, false) {
            Ok(run) => run,
            Err(e) => return Outcome::Differs(format!("didn't compile: {e}")),
        };
        let got: Vec<_> = match &compiled.result {
            Ok(tests) => tests.iter().map(|t| said(&compiled, t)).collect(),
            Err(e) => return Outcome::Differs(format!("didn't build: {}", e.message)),
        };
        match got == want {
            true => Outcome::Same(false),
            false => Outcome::Differs(format!("interpreted: {want:#?}\ncompiled: {got:#?}")),
        }
    });
    let mut failures = Vec::new();
    let mut same = 0;
    for (p, o) in paths.iter().zip(outcomes) {
        match o {
            Outcome::Same(_) => same += 1,
            Outcome::Skipped(_) => {}
            Outcome::Differs(why) => failures.push(format!("{}: {why}", p.display())),
        }
    }
    assert!(
        failures.is_empty(),
        "{} programs' tests went differently compiled:\n\n{}\n",
        failures.len(),
        failures.join("\n\n")
    );
    assert!(same >= 8, "only {same} programs' tests ran both ways");
}

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
