//! The `t` command line: what it prints and how it exits, outside of what
//! a program does (`golden.rs`) and `t fmt` (`fmt.rs`).

use std::path::Path;
use std::process::{Command, Output};

fn t(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_t"))
        .args(args)
        .output()
        .unwrap()
}

/// `t` with `args`, for a command that runs a program: on Windows, which
/// the C backend isn't for yet, in the interpreter (docs/44-runs-and-holes.md).
fn t_runs(args: &[&str]) -> Output {
    let mut args = args.to_vec();
    if cfg!(windows) {
        args.push("--interp");
    }
    t(&args)
}

#[test]
fn help_goes_to_stdout_and_succeeds() {
    for flag in ["--help", "-h"] {
        let out = t(&[flag]);
        assert_eq!(out.status.code(), Some(0));
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert!(
            stdout.contains("usage: t [run] [--release] <file.t> [args...]"),
            "{stdout}"
        );
        assert!(stdout.contains("t --version"), "{stdout}");
        assert!(out.stderr.is_empty());
    }
}

#[test]
fn version_is_the_crate_version() {
    for flag in ["--version", "-V"] {
        let out = t(&[flag]);
        assert_eq!(out.status.code(), Some(0));
        let want = format!("t {}\n", env!("CARGO_PKG_VERSION"));
        assert_eq!(String::from_utf8(out.stdout).unwrap(), want);
    }
}

/// A mistake still gets the short usage, on stderr, and exit code 2.
#[test]
fn bad_arguments_print_usage() {
    for args in [
        &[][..],
        &["--nope"],
        &["check", "a.t", "b.t"],
        &["check", "--bless", "a.t"],
        &["run"],
        &["mono"],
        &["tree-sitter"],
        &["tree-sitter", "--out"],
        &["tree-sitter", "--helix"],
        &["tree-sitter", "--nope", "dir"],
        &["test", "--nope"],
        &["test", "a.t", "f", "g"],
        &["run", "--deny-warnings", "a.t"],
        &["build"],
        &["build", "-o"],
        &["build", "a.t", "b.t"],
        &["build", "--nope", "a.t"],
        &["build", "--target"],
        &["build", "--target", "mars", "a.t"],
        &["build", "--release"],
        &["--release"],
        &["check", "--release", "a.t"],
        &["doc", "--nope"],
        &["doc", "--out"],
        &["doc", "--source", "https://example.com"],
        &["doc", "--out", "dir", "a.t", "List"],
        &["doc", "a.t", "List", "push"],
    ] {
        let out = t(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(stderr.starts_with("usage: t "), "{args:?}: {stderr}");
    }
}

/// A program of several files reads them from beside its `main.t`, and
/// says which file an error is in.
#[test]
fn reads_the_files_of_modules() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/t");
    let out = t_runs(&[&format!("{dir}/module_files/main.t")]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "0\n12\n25\n42\n7\n0\n"
    );

    let out = t(&["check", &format!("{dir}/err_module_file_type_error/main.t")]);
    assert_eq!(out.status.code(), Some(1));
    // With `\` between a path's parts on Windows.
    let stderr = String::from_utf8(out.stderr).unwrap().replace('\\', "/");
    assert!(
        stderr.contains("err_module_file_type_error/a/b.t:2:5"),
        "{stderr}"
    );
}

/// A program reads the packages its `t.toml` names; a library, which
/// starts in `lib.t`, checks on its own, but has no `main` to run.
#[test]
fn reads_packages_and_checks_libraries() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/t");
    let out = t_runs(&[&format!("{dir}/pkg_basic/main.t")]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "2\n2\n2\n");

    let lib = format!("{dir}/pkg_basic/counter/lib.t");
    let out = t(&["check", &lib]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let out = t_runs(&[&lib]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("has no `main` to run"), "{stderr}");
}

/// `t test` says how each test went, as it goes, then why each failure
/// failed, then how many passed and failed; it fails if any did.
#[test]
fn test_runs_the_tests_and_says_how_they_went() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/t");
    let out = t_runs(&["test", &format!("{dir}/test_basic.t")]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    let head = "test doubles ... ok\n\
                test parsing::inner ... ok\n\
                test parsing::deeper::deepest ... ok\n\
                test fails ... FAILED\n\
                \n\
                --- fails\n\
                runtime error: panicked: assertion failed\n";
    assert!(stdout.starts_with(head), "{stdout}");
    assert!(stdout.ends_with("\n3 passed; 1 failed\n"), "{stdout}");
    // Not `main`'s output: it isn't run.
    assert!(!stdout.contains("\n4\n"), "{stdout}");

    // With a filter, only the tests whose names have it in them.
    let out = t_runs(&["test", &format!("{dir}/test_basic.t"), "parsing"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        stdout,
        "test parsing::inner ... ok\ntest parsing::deeper::deepest ... ok\n\n2 passed; 0 failed\n"
    );

    // A library's, with no `main`.
    let out = t_runs(&["test", &format!("{dir}/test_library/lib.t")]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");

    // A program that doesn't check runs no tests.
    let out = t(&["test", &format!("{dir}/err_test_params.t")]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
}

/// `t test` of a library checks and runs the examples in the doc comments of
/// what it exports, each a program that depends on it, and says how each went
/// and where it's wrong (docs/144-examples.md): the same compiled as
/// interpreted, as `tests/examples/said.txt` has it. `BLESS=1` rewrites that.
#[test]
fn test_runs_the_examples() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/examples");
    let said = |args: &[&str]| {
        let mut args = args.to_vec();
        if cfg!(windows) && !args.contains(&"--interp") {
            args.push("--interp");
        }
        let out = Command::new(env!("CARGO_BIN_EXE_t"))
            .arg("test")
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap().replace('\\', "/");
        let status = out.status.code().unwrap();
        format!("{}{}exit {status}\n", text(out.stdout), text(out.stderr))
    };
    let all: [&[&str]; 7] = [
        &["counter/lib.t"],
        &["not-right/lib.t"],
        &["program/main.t"],
        // It has a name that no package can have.
        &["core/lib.t"],
        // Those whose names have it in them, where they are too.
        &["counter/lib.t", "Counter::get"],
        &["counter/lib.t", "deep.t:"],
        // A warning of an example's is one.
        &["--deny-warnings", "not-right/lib.t", "five"],
    ];
    let mut now = String::new();
    for args in all {
        let compiled = said(args);
        let interpreted = said(&[args, &["--interp"]].concat());
        assert_eq!(compiled, interpreted);
        now += &format!("$ t test {}\n{compiled}\n", args.join(" "));
    }
    let path = dir.join("said.txt");
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, &now).unwrap();
    }
    let then = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        then == now,
        "{} isn't what `t test` says now (BLESS=1 rewrites it):\n{now}",
        path.display()
    );
}

/// `t test` runs each run of a program's transcript, `main.run` beside
/// `main.t`, and compares what it printed and how it ended with what the
/// transcript says, in the program's directory, wherever `t` is run from;
/// interpreted, the same (docs/132-transcripts.md).
#[test]
fn test_runs_the_transcript() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/runs");
    let main = format!("{dir}/count/main.t");
    for interp in [false, true] {
        let mut args = vec!["test", &main];
        if interp {
            args.push("--interp");
        }
        let out = t_runs(&args);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        let stdout = String::from_utf8(out.stdout).unwrap();
        let first = format!("test {dir}/count/main.run:3: count lines < input.txt ... ok\n");
        assert!(stdout.starts_with(&first), "{stdout}");
        assert!(
            stdout.contains("main.run:41: count prompt ... ok\n"),
            "{stdout}"
        );
        assert!(stdout.ends_with("\n8 passed; 0 failed\n"), "{stdout}");
    }

    // With a filter, those whose names, where and what they run, have it:
    // one of what's run, as a checkout's path may have a word in it (a
    // worktree named for a panic did).
    let out = t_runs(&["test", &main, "count panic"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.ends_with("main.run:21: count panic ... ok\n\n1 passed; 0 failed\n"),
        "{stdout}"
    );

    // A `find` that walks directories, and ends with the statuses its
    // `ExitCode`s say (docs/136-directories.md).
    let find = format!("{dir}/tree/main.t");
    for interp in [false, true] {
        let mut args = vec!["test", &find];
        if interp {
            args.push("--interp");
        }
        let out = t_runs(&args);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert!(stdout.ends_with("\n6 passed; 0 failed\n"), "{stdout}");
    }

    // A library has no `main` to run.
    let out = t_runs(&["test", &format!("{dir}/library/lib.t")]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.contains("lib.run: this is a library, which has no `main` to run"),
        "{stdout}"
    );
}

/// A run that printed other than its transcript says fails, with the diff
/// from the transcript to it as the run went; `--bless` writes that into
/// it, keeping the rest. A run that can't be read or whose input isn't
/// there fails, written or not.
#[test]
fn test_says_how_a_run_differs_and_bless_writes_it() {
    let from = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/runs/count");
    let dir = std::env::temp_dir().join(format!("t-cli-runs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["main.t", "parts.t", "input.txt", "held.txt", "main.run"] {
        std::fs::copy(format!("{from}/{f}"), dir.join(f)).unwrap();
    }
    let run = dir.join("main.run");
    let good = std::fs::read_to_string(&run).unwrap();
    let wrong = good.replacen("  2\n", "  5\n", 1) + "\n  $ count words < input.txt\n";
    std::fs::write(&run, &wrong).unwrap();
    let main = dir.join("main.t");
    let main = main.to_str().unwrap();
    let out = t_runs(&["test", main]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.contains("main.run:3: count lines < input.txt ... FAILED\n"),
        "{stdout}"
    );
    let diff = format!(
        "--- {0}\n+++ {0} (as it ran)\n@@ -1,7 +1,7 @@\n What `count` does with each first argument.\n \n   $ count lines < input.txt\n-  5\n+  2\n",
        run.display()
    );
    assert!(stdout.contains(&diff), "{stdout}");
    assert!(stdout.contains("+  3\n"), "{stdout}");
    assert!(stdout.ends_with("\n7 passed; 2 failed\n"), "{stdout}");

    let out = t_runs(&["test", "--bless", main]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.contains("main.run:3: count lines < input.txt ... written\n"),
        "{stdout}"
    );
    assert!(
        stdout.ends_with("\n7 passed; 0 failed; 2 written\n"),
        "{stdout}"
    );
    let blessed = std::fs::read_to_string(&run).unwrap();
    assert_eq!(blessed, good + "\n  $ count words < input.txt\n  3\n");
    let out = t_runs(&["test", main]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");

    // Runs that can't run fail, and `--bless` writes none of them.
    let bad = "  $ count lines < missing.txt\n  $ count 'open\n  $ count | head\n";
    std::fs::write(&run, bad).unwrap();
    for bless in [false, true] {
        let mut args = vec!["test", main];
        if bless {
            args.insert(1, "--bless");
        }
        let out = t_runs(&args);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert!(
            stdout.contains("main.run:1: cannot read `missing.txt`: "),
            "{stdout}"
        );
        assert!(
            stdout.contains("main.run:2: a `'` is never closed"),
            "{stdout}"
        );
        assert!(
            stdout.contains("main.run:3: a run is of the program alone"),
            "{stdout}"
        );
        assert!(stdout.ends_with("\n0 passed; 3 failed\n"), "{stdout}");
        assert_eq!(std::fs::read_to_string(&run).unwrap(), bad);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `t` with `args`, run in `dir`, compiled unless on Windows (`t_runs`).
fn t_in(dir: &std::path::Path, args: &[&str]) -> Output {
    let mut args = args.to_vec();
    if cfg!(windows) && args.first() == Some(&"test") {
        args.push("--interp");
    }
    Command::new(env!("CARGO_BIN_EXE_t"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

/// `t test` of a directory, or with none of `.`, tests every program and
/// library under it, each after its path, then says how many of all
/// passed and failed: `tests/several` has two programs the `t.toml` of
/// `parts` lists, which share the module `inventory`, each with a
/// transcript, and a library in a directory of its own; what's under
/// `.skipped` would fail, and isn't tested. `t check` checks each, saying
/// nothing if all check (docs/133-several-programs.md).
#[test]
fn test_and_check_take_a_directory() {
    let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/several"));
    for interp in [false, true] {
        let mut args = vec!["test"];
        if interp {
            args.push("--interp");
        }
        let out = t_in(dir, &args);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        let stdout = String::from_utf8(out.stdout).unwrap().replace('\\', "/");
        let want = "nested/shapes/lib.t\n\
                    test small ... ok\n\
                    \n\
                    1 passed; 0 failed\n\
                    \n\
                    parts/part1.t\n\
                    test inventory::reads_each_line ... ok\n\
                    test parts/part1.run:3: part1 < example.txt ... ok\n\
                    test parts/part1.run:8: part1 < part1.run ... ok\n\
                    \n\
                    3 passed; 0 failed\n\
                    \n\
                    parts/part2.t\n\
                    test inventory::reads_each_line ... ok\n\
                    test parts/part2.run:3: part2 < example.txt ... ok\n\
                    \n\
                    2 passed; 0 failed\n\
                    \n\
                    all 2 programs and 1 library: 6 passed; 0 failed\n";
        assert_eq!(stdout, want);
    }
    // Of a directory named, with a filter, as of a program.
    let out = t_runs(&["test", dir.join("parts").to_str().unwrap(), "part2"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.ends_with("\nall 2 programs: 1 passed; 0 failed\n"),
        "{stdout}"
    );
    // One of the programs the `t.toml` lists, alone, with its module.
    let out = t_in(&dir.join("parts"), &["check", "part2.t"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    for args in [&["check"][..], &["check", "."], &["check", "parts"]] {
        let out = t_in(dir, args);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {out:?}");
        assert!(out.stdout.is_empty() && out.stderr.is_empty(), "{out:?}");
    }
}

/// Under a directory, a program that fails, a `t.toml` that lists a file
/// that isn't there, and a library's directory that lists a program: `t
/// test` tests the rest, and says which failed; `t check` says why each
/// fails. A directory with none is a mistake.
#[test]
fn a_directory_says_what_failed() {
    let dir = std::env::temp_dir().join(format!("t-cli-several-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let write = |path: &str, text: &str| {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("good/main.t", "#[test]\nfn fine() {}\nfn main() {}\n");
    write(
        "bad/main.t",
        "#[test]\nfn fails() { assert(false); }\nfn main() {}\n",
    );
    write("missing/t.toml", "programs = [\"gone.t\"]\n");
    write("library/lib.t", "export fn f() {}\n");
    write("library/t.toml", "programs = [\"demo.t\"]\n");
    write("library/demo.t", "fn main() {}\n");
    let out = t_in(&dir, &["test"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap().replace('\\', "/");
    let stderr = String::from_utf8(out.stderr).unwrap().replace('\\', "/");
    assert!(
        stdout.contains("bad/main.t\ntest fails ... FAILED\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("good/main.t\ntest fine ... ok\n"),
        "{stdout}"
    );
    assert!(
        stdout.ends_with(
            "\nall 3 programs and 1 library: 1 passed; 1 failed\n\
             failed: bad/main.t, library/lib.t, library/demo.t\n"
        ),
        "{stdout}"
    );
    assert!(
        stderr.contains("`missing/t.toml` lists `gone.t` in `programs`, and there's no such file"),
        "{stderr}"
    );
    let out = t_in(&dir, &["check"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stderr = String::from_utf8(out.stderr).unwrap().replace('\\', "/");
    assert_eq!(
        stderr
            .matches("a library's directory has no programs of its own")
            .count(),
        2,
        "{stderr}"
    );
    assert!(stderr.contains("lists `gone.t`"), "{stderr}");
    // `bad` checks: only its test fails.
    assert!(!stderr.contains("bad/main.t"), "{stderr}");

    // What can't be told about fails, though everything else passes.
    std::fs::remove_dir_all(dir.join("bad")).unwrap();
    std::fs::remove_dir_all(dir.join("library")).unwrap();
    for args in [&["test"][..], &["check"]] {
        let out = t_in(&dir, args);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {out:?}");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(stderr.contains("lists `gone.t`"), "{stderr}");
    }

    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    for args in [&["test"][..], &["check"]] {
        let out = t_in(&empty, args);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(
            stderr.contains("no program or library is under `.`"),
            "{stderr}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--deny-warnings` makes `t check` and `t test` fail when there are
/// warnings, after saying them; tests still run.
#[test]
fn deny_warnings_fails_on_warnings() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/t");
    let warned = format!("{dir}/test_dead_code.t");
    let out = t(&["check", &warned]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    for args in [
        &["check", "--deny-warnings", &warned][..],
        &["check", &warned, "--deny-warnings"],
    ] {
        let out = t(args);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {out:?}");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(
            stderr.contains("function `unused` is never used"),
            "{stderr}"
        );
        assert!(
            stderr.contains("there was a warning, and `--deny-warnings`"),
            "{stderr}"
        );
    }
    let out = t_runs(&["test", "--deny-warnings", &warned]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("test uses_helper ... ok"), "{stdout}");
    let out = t_runs(&["test", &warned]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");

    // Nothing to deny: as without it.
    let clean = format!("{dir}/test_library/lib.t");
    let out = t(&["check", "--deny-warnings", &clean]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
}

/// `t tree-sitter <dir>` installs the parser and queries as Neovim looks for
/// them, replacing what's there.
#[test]
fn tree_sitter_installs_the_parser_and_queries() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("tree_sitter_cli");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("queries/t")).unwrap();
    std::fs::write(dir.join("queries/t/highlights.scm"), "old").unwrap();

    let out = t(&["tree-sitter", dir.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stdout.is_empty() && out.stderr.is_empty(), "{out:?}");
    assert!(std::fs::metadata(dir.join("parser/t.so")).unwrap().len() > 0);
    assert_eq!(
        std::fs::read_to_string(dir.join("queries/t/highlights.scm")).unwrap(),
        tree_sitter_t::HIGHLIGHTS_QUERY
    );
    let names: Vec<_> = std::fs::read_dir(dir.join("parser"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["t.so"], "no temporary files left behind");

    // Again, with nothing to change: the files are left as they are, so an
    // editor with the parser loaded keeps a file that matches it.
    let modified = |name: &str| {
        std::fs::metadata(dir.join(name))
            .unwrap()
            .modified()
            .unwrap()
    };
    let before = [
        modified("parser/t.so"),
        modified("queries/t/highlights.scm"),
    ];
    std::thread::sleep(std::time::Duration::from_millis(10));
    let out = t(&["tree-sitter", dir.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(
        [
            modified("parser/t.so"),
            modified("queries/t/highlights.scm")
        ],
        before
    );
}

/// `t tree-sitter --helix <dir>` puts the parser where Helix looks for it.
#[test]
fn tree_sitter_installs_for_helix() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("tree_sitter_helix");
    let _ = std::fs::remove_dir_all(&dir);

    let out = t(&["tree-sitter", "--helix", dir.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let parser = if cfg!(windows) { "t.dll" } else { "t.so" };
    assert!(
        std::fs::metadata(dir.join("grammars").join(parser))
            .unwrap()
            .len()
            > 0
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("queries/t/highlights.scm")).unwrap(),
        tree_sitter_t::HIGHLIGHTS_QUERY
    );
    assert!(!dir.join("parser").exists());
}

/// `t` and `t test` compile through C, and `--interp` runs in the
/// interpreter instead, which says the same; with no C compiler, they
/// fail, saying so, and that `--interp` needs none.
#[test]
#[cfg_attr(windows, ignore = "the C backend is for Linux and macOS, for now")]
fn compiled_by_default_or_interpreted() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/t");
    let compiled = t(&["test", &format!("{dir}/test_basic.t")]);
    let interpreted = t(&["test", "--interp", &format!("{dir}/test_basic.t")]);
    assert_eq!(compiled.status.code(), Some(1), "{compiled:?}");
    assert_eq!(interpreted.status.code(), Some(1), "{interpreted:?}");
    assert_eq!(
        String::from_utf8_lossy(&compiled.stdout),
        String::from_utf8_lossy(&interpreted.stdout)
    );

    let brew = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/brew.t");
    for args in [
        vec![brew],
        vec!["--interp", brew],
        vec!["run", "--interp", brew],
    ] {
        let out = t(&args);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "3628800\n",
            "{args:?}"
        );
    }

    let tests = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/t/test_basic.t");
    for args in [vec![brew], vec!["test", tests]] {
        let out = Command::new(env!("CARGO_BIN_EXE_t"))
            .args(&args)
            .env("CC", "t-lang-no-such-cc")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(
            stderr.contains("there's no C compiler `t-lang-no-such-cc`")
                && stderr.contains("`--interp` runs it in the interpreter"),
            "{stderr}"
        );
    }
    let out = Command::new(env!("CARGO_BIN_EXE_t"))
        .args(["--interp", brew])
        .env("CC", "t-lang-no-such-cc")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
}

/// With no `$CC`, `t build` compiles with clang if there's one on the
/// `PATH`, and with `cc` if not (docs/105-float-speed.md, D1): here a
/// `clang` that only says it ran, and then none at all.
#[test]
#[cfg(unix)]
fn compiles_with_clang_if_there_is_one() {
    use std::os::unix::fs::PermissionsExt;
    let brew = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/brew.t");
    let dir = std::env::temp_dir().join(format!("t-cli-clang-{}", std::process::id()));
    let (bin, empty) = (dir.join("bin"), dir.join("empty"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&empty).unwrap();
    let clang = bin.join("clang");
    std::fs::write(&clang, "#!/bin/sh\necho this is clang >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(&clang, std::fs::Permissions::from_mode(0o755)).unwrap();
    let build = |path: &std::path::Path, cc: Option<&str>| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_t"));
        command
            .args(["build", "-o"])
            .arg(dir.join("brew"))
            .arg(brew);
        command.env("PATH", path).env_remove("CC");
        if let Some(cc) = cc {
            command.env("CC", cc);
        }
        let out = command.output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        String::from_utf8(out.stderr).unwrap()
    };
    let stderr = build(&bin, None);
    assert!(
        stderr.contains("the C compiler `clang` failed") && stderr.contains("this is clang"),
        "{stderr}"
    );
    let stderr = build(&bin, Some("t-lang-no-such-cc"));
    assert!(
        stderr.contains("there's no C compiler `t-lang-no-such-cc`"),
        "{stderr}"
    );
    let stderr = build(&empty, None);
    assert!(stderr.contains("there's no C compiler `cc`"), "{stderr}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Another user of the machine can tell what `t` would name its temporary
/// directories, and make them first, with a link in each to a file of
/// whoever runs `t`, which it would write its C over. It takes none that's
/// there (`scratch_dir`). The shell that makes them here becomes `t`, so
/// they have its process's number.
#[test]
#[cfg(unix)]
fn takes_no_temporary_directory_thats_there() {
    let brew = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/brew.t");
    let tests = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/t/test_basic.t");
    let dir = std::env::temp_dir().join(format!("t-cli-shared-{}", std::process::id()));
    let (tmp, theirs, built) = (dir.join("tmp"), dir.join("theirs"), dir.join("brew"));
    let built = built.to_str().unwrap();
    for (args, code) in [
        (vec![brew], 0),
        (vec!["build", "-o", built, brew], 0),
        (vec!["test", tests], 1),
    ] {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(&theirs, "as it was").unwrap();
        let script = r#"
            theirs=$1
            shift
            for what in run build test; do
                for n in 0 1 2 3; do
                    mkdir "$TMPDIR/t-lang-$what-$$-$n" || exit 2
                    ln -s "$theirs" "$TMPDIR/t-lang-$what-$$-$n/main.c" || exit 2
                done
            done
            exec "$@"
        "#;
        let out = Command::new("sh")
            .args(["-c", script, "sh"])
            .arg(&theirs)
            .arg(env!("CARGO_BIN_EXE_t"))
            .args(&args)
            .env("TMPDIR", &tmp)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?}: {out:?}");
        let kept = std::fs::read_to_string(&theirs).unwrap();
        assert_eq!(kept, "as it was", "{args:?}");
        // The twelve made here, as they were, and none of `t`'s own left.
        let left: Vec<_> = std::fs::read_dir(&tmp)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(left.len(), 12, "{args:?}: {left:?}");
        for planted in left {
            assert_eq!(std::fs::read_dir(planted).unwrap().count(), 1, "{args:?}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `t run` becomes the program it made: it leaves no temporary directory,
/// even while the program runs, and killed, by a signal no one can catch,
/// it's the program that's stopped. Were that another process, it would
/// have the output open still.
#[test]
#[cfg(unix)]
fn a_run_that_is_killed_leaves_nothing() {
    use std::io::Read;
    use std::os::unix::process::ExitStatusExt;
    let dir = std::env::temp_dir().join(format!("t-cli-killed-{}", std::process::id()));
    // A name that C has to have escaped, as it's told its directory's.
    let tmp = dir.join("its \"own\" é??/");
    std::fs::create_dir_all(&tmp).unwrap();
    let file = dir.join("waits.t");
    // Not for ever, if it's left.
    std::fs::write(
        &file,
        "use core::time::Duration;\n\
         fn main(os: std::Os) -> Result<(), std::io::Error> {\n    \
             let (mut out, clock) = (os.stdout, os.clock);\n    \
             out.line(\"up\")?;\n    \
             out.flush()?;\n    \
             clock.sleep_until(clock.now().add(Duration::from_secs(120)));\n    \
             Ok(())\n}\n",
    )
    .unwrap();
    for release in [false, true] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_t"));
        command.args(release.then_some("--release"));
        let mut child = command
            .arg(&file)
            .env("TMPDIR", &tmp)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut out = child.stdout.take().unwrap();
        let mut up = [0; 3];
        out.read_exact(&mut up).unwrap();
        assert_eq!(&up, b"up\n");
        let left: Vec<_> = std::fs::read_dir(&tmp).unwrap().collect();
        assert!(left.is_empty(), "{left:?}");
        child.kill().unwrap();
        let status = child.wait().unwrap();
        assert_eq!(status.signal(), Some(libc::SIGKILL), "{status:?}");
        let (send, ended) = std::sync::mpsc::channel();
        std::thread::spawn(move || send.send(out.read_to_end(&mut Vec::new())));
        let ended = ended.recv_timeout(std::time::Duration::from_secs(30));
        assert!(ended.is_ok(), "the program runs on");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A `t test` that's killed ends the test, or the transcript's run, that
/// it's waiting for, which may never end by itself. On Linux, which has a
/// way to ask for that.
#[test]
#[cfg(target_os = "linux")]
fn a_test_run_that_is_killed_leaves_nothing_running() {
    /// The process that runs a file in `dir`, if there's one.
    fn running(dir: &Path) -> Option<i32> {
        std::fs::read_dir("/proc").unwrap().find_map(|entry| {
            let entry = entry.ok()?;
            let pid = entry.file_name().to_str()?.parse().ok()?;
            let exe = std::fs::read_link(entry.path().join("exe")).ok()?;
            exe.starts_with(dir).then_some(pid)
        })
    }
    fn until(what: impl Fn() -> bool) -> bool {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while !what() && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        what()
    }
    let top = std::env::temp_dir().join(format!("t-cli-killed-test-{}", std::process::id()));
    for (name, src, run) in [
        (
            "test",
            "fn main() {}\n#[test]\nfn forever() {\n    loop {}\n}\n",
            None,
        ),
        (
            "transcript",
            "fn main() {\n    loop {}\n}\n",
            Some("  $ transcript\n"),
        ),
    ] {
        let dir = top.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.t"), src).unwrap();
        if let Some(run) = run {
            std::fs::write(dir.join("main.run"), run).unwrap();
        }
        let mut child = Command::new(env!("CARGO_BIN_EXE_t"))
            .arg("test")
            .arg(dir.join("main.t"))
            .env("TMPDIR", &dir)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let started = until(|| running(&dir).is_some());
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(started, "{name}: it never started");
        let ended = until(|| running(&dir).is_none());
        if let Some(pid) = running(&dir) {
            // SAFETY: a signal to what this test had started.
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
        assert!(ended, "{name}: the program runs on");
    }
    std::fs::remove_dir_all(&top).unwrap();
}

/// No one but its user can write in a temporary directory of `t`'s, as it
/// runs what it writes there; and where it can't make one, it says so, and
/// writes nothing.
#[test]
#[cfg(unix)]
fn a_temporary_directory_is_its_users_alone() {
    use std::os::unix::fs::PermissionsExt;
    let dir = t_lang::scratch_dir("mode").unwrap();
    let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
    assert_eq!(mode & 0o077, 0, "{mode:o}");
    std::fs::remove_dir(&dir).unwrap();

    let brew = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/brew.t");
    let out = Command::new(env!("CARGO_BIN_EXE_t"))
        .arg(brew)
        .env("TMPDIR", dir.join("not-there"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.starts_with("error: cannot make `"), "{stderr}");
    assert!(!dir.exists());
}

/// On Windows, which the C backend isn't for yet, `t` and `t test` fail,
/// saying so, and that `--interp` runs the program in the interpreter.
#[cfg(windows)]
#[test]
fn compiling_needs_linux_or_macos() {
    let brew = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/brew.t");
    let tests = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/t/test_basic.t");
    for args in [vec![brew], vec!["test", tests]] {
        let out = t(&args);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(
            stderr.contains("for Linux and macOS") && stderr.contains("`--interp`"),
            "{stderr}"
        );
    }
    let out = t(&["--interp", brew]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
}

/// Runs the program `src`, as `t --interp` does, with `input` for its
/// stdin, or if `compiled`, as the program `t build` makes of it.
fn run_with_input(name: &str, src: &str, input: &[u8], compiled: bool) -> Output {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("t-cli-{name}-{compiled}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.t");
    std::fs::write(&path, src).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_t"));
    if compiled {
        let exe = dir.join("main");
        let built = t(&["build", "-o", exe.to_str().unwrap(), path.to_str().unwrap()]);
        assert!(built.status.success(), "{built:?}");
        command = Command::new(exe);
    } else {
        command.arg("--interp").arg(&path);
    }
    let mut child = command
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    out
}

/// What echoes its input, line by line, after a prompt.
const ECHO: &str = "\
use alloc::string::String;
use std::io::Error;

fn main(os: std::Os) -> Result<(), Error> with alloc {
    let mut input = os.stdin;
    let mut out = os.stdout;
    let mut line = String::new();
    out.put(&\"> \")?;
    while input.read_line(&mut line)? {
        out.put(&line.len())?;
        out.line(&line.as_str())?;
        out.put(&\"> \")?;
    }
    out.line(&\"bye\")
}
";

/// A program reads its input a line at a time, without the line break,
/// `\n` or `\r\n`; the last line needn't have one.
#[test]
fn programs_read_lines_of_input() {
    for compiled in [false, !cfg!(windows)] {
        let out = run_with_input("lines", ECHO, "añ\r\nb\n\nlast".as_bytes(), compiled);
        assert_eq!(out.status.code(), Some(0));
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert_eq!(stdout, "> 3añ\n> 1b\n> 0\n> 4last\n> bye\n");
        assert!(out.stderr.is_empty());
    }
}

/// Input that isn't UTF-8 is an error, which `main` gives back: it's
/// written to stderr, after what was written before it, and the program
/// fails.
#[test]
fn input_that_isnt_text_fails_the_program() {
    for compiled in [false, !cfg!(windows)] {
        let out = run_with_input("bytes", ECHO, b"ok\n\xFF\n", compiled);
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(String::from_utf8(out.stdout).unwrap(), "> 2ok\n> ");
        assert_eq!(
            String::from_utf8(out.stderr).unwrap(),
            "error: stream did not contain valid UTF-8\n"
        );
    }
}

/// What prints its name and its arguments, one a line.
const ARGS: &str = "\
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&os.args.program())?;
    for a in os.args.iter() {
        out.line(&a)?;
    }
    Ok(())
}
";

/// `t run <file.t>` and `t <file.t>` give the program the words after the
/// file, all of them after `--`, and before it, all but `--interp`, which
/// is `t`'s. The program is started as the file.
#[test]
fn run_passes_the_arguments_after_the_file() {
    let dir = std::env::temp_dir().join(format!("t-cli-args-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("args.t");
    std::fs::write(&path, ARGS).unwrap();
    let file = path.to_str().unwrap();
    for interp in [false, true] {
        let mut runs = vec![
            vec!["run", file, "a", "b c", "--interp", "--", "--interp", "-x"],
            vec![file, "a", "b c", "--", "--interp", "-x"],
            vec!["--interp", file, "a", "b c", "--", "--interp", "-x"],
        ];
        if interp || cfg!(windows) {
            for r in &mut runs {
                r.insert(0, "--interp");
            }
        }
        for args in runs {
            let out = t(&args);
            assert_eq!(out.status.code(), Some(0), "{args:?}: {out:?}");
            let want = format!("{file}\na\nb c\n--interp\n-x\n");
            assert_eq!(String::from_utf8(out.stdout).unwrap(), want, "{args:?}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An argument or a variable of the environment that isn't UTF-8 stops a
/// program that's given the `Os` before `main`, saying which (lemma A1 of
/// docs/47-io.md), compiled or not; one that isn't given it runs.
#[cfg(unix)]
#[test]
fn arguments_that_arent_text_stop_the_program() {
    use std::os::unix::ffi::OsStrExt;
    let dir = std::env::temp_dir().join(format!("t-cli-bad-args-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("args.t");
    std::fs::write(&path, ARGS).unwrap();
    let plain = dir.join("plain.t");
    std::fs::write(&plain, "fn main() {}\n").unwrap();
    let bad = std::ffi::OsStr::from_bytes(b"b\xFFd");
    for interp in [false, true] {
        let run = |file: &std::path::Path,
                   arg: Option<&std::ffi::OsStr>,
                   var: Option<&std::ffi::OsStr>| {
            let mut c = Command::new(env!("CARGO_BIN_EXE_t"));
            if interp {
                c.arg("--interp");
            }
            c.arg(file).arg("ok");
            if let Some(a) = arg {
                c.arg(a);
            }
            if let Some(v) = var {
                c.env(v, "1");
            }
            c.output().unwrap()
        };
        let out = run(&path, Some(bad), None);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("argument 1 isn't UTF-8"), "{stderr}");
        let out = run(&path, None, Some(bad));
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("environment variable `b"), "{stderr}");
        assert!(stderr.contains("d` isn't UTF-8"), "{stderr}");
        let out = run(&plain, Some(bad), Some(bad));
        assert_eq!(out.status.code(), Some(0), "{out:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A small write succeeds into the interpreter's buffer, then fails when
/// the buffer is flushed. The command must still report that failure: as
/// a failure, 1, or, after a panic, as the panic, 101; interpreted, run
/// by `t` compiled, and built, the same.
#[cfg(unix)]
#[test]
fn buffered_output_errors_fail_the_command() {
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixStream;

    for (file, message, code) in [
        ("examples/brew.t", "runtime error: cannot flush stdout:", 1),
        (
            "tests/t/panic_message.t",
            "runtime error: panicked: the end",
            101,
        ),
    ] {
        let (writer, reader) = UnixStream::pair().unwrap();
        drop(reader);
        let writer: OwnedFd = writer.into();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let interpreted = Command::new(env!("CARGO_BIN_EXE_t"))
            .arg("--interp")
            .arg(&path)
            .stdout(std::process::Stdio::from(writer.try_clone().unwrap()))
            .output()
            .unwrap();
        let run = Command::new(env!("CARGO_BIN_EXE_t"))
            .arg(&path)
            .stdout(std::process::Stdio::from(writer.try_clone().unwrap()))
            .output()
            .unwrap();
        // Compiled, it fails the same way.
        let exe = std::env::temp_dir().join(format!("t-cli-pipe-{}", std::process::id()));
        let built = t(&["build", "-o", exe.to_str().unwrap(), path.to_str().unwrap()]);
        assert!(built.status.success(), "{built:?}");
        let compiled = Command::new(&exe)
            .stdout(std::process::Stdio::from(writer))
            .output()
            .unwrap();
        std::fs::remove_file(&exe).unwrap();
        for out in [&interpreted, &run, &compiled] {
            assert_eq!(out.status.code(), Some(code), "{out:?}");
            let stderr = String::from_utf8(out.stderr.clone()).unwrap();
            assert!(stderr.contains(message), "{stderr}");
        }
        assert_eq!(
            String::from_utf8_lossy(&interpreted.stderr),
            String::from_utf8_lossy(&compiled.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&run.stderr),
            String::from_utf8_lossy(&compiled.stderr)
        );
    }
}

/// A release build leaves out the checks of what the checker proved, and
/// nothing else: its C is a debug build's without them. `--release` is
/// `t`'s before the file of `t run` or `t`, and after it, before a `--`,
/// as `--interp` is; but not with `--interp`, which checks everything
/// (docs/105-float-speed.md, D3).
#[test]
#[cfg_attr(windows, ignore = "the C backend is for Linux and macOS, for now")]
fn release_builds_leave_out_what_was_proved() {
    let dir = std::env::temp_dir().join(format!("t-cli-release-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("most.t");
    std::fs::write(
        &file,
        "fn most(a: &[u8]) -> u8 with {} {\n    \
             let mut m = 0;\n    \
             for i in 0..a.len() {\n        if a[i] > m {\n            m = a[i];\n        }\n    }\n    m\n}\n\
         fn main(os: std::Os) -> Result<(), std::io::Error> {\n    \
             let mut out = os.stdout;\n    \
             out.line(&most(&[3, 1, 4, 1, 5, 9]))?;\n    \
             for a in os.args.iter() {\n        out.line(&a)?;\n    }\n    \
             Ok(())\n}\n",
    )
    .unwrap();
    let file = file.to_str().unwrap();
    let c = |args: &[&str]| {
        let out = t(args);
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let debug = c(&["build", "--emit-c", file]);
    let release = c(&["build", "--release", "--emit-c", file]);
    let proved = |line: &str| {
        let what = [
            "index out of range",
            "split out of range",
            "copy between slices of different lengths",
        ];
        line.starts_with("    if (")
            && what
                .iter()
                .any(|w| line.ends_with(&format!(") t_bug(\"{w}\");")))
    };
    assert!(debug.lines().any(proved), "{debug}");
    assert!(
        !release.contains("t_bug(\"index out of range\")"),
        "{release}"
    );
    let unchecked: Vec<&str> = debug.lines().filter(|l| !proved(l)).collect();
    assert_eq!(unchecked, release.lines().collect::<Vec<_>>());

    for args in [
        vec![file],
        vec!["--release", file],
        vec!["run", "--release", file],
        vec![file, "--release"],
    ] {
        assert_eq!(c(&args), "9\n", "{args:?}");
    }
    assert_eq!(c(&[file, "--", "--release"]), "9\n--release\n");

    let tests = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/t/test_basic.t");
    let debug = t(&["test", tests]);
    let release = t(&["test", "--release", tests]);
    assert_eq!(release.status.code(), debug.status.code(), "{release:?}");
    assert_eq!(release.stdout, debug.stdout);

    let out = t(&["--release", "--interp", file]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("`--release` is for a compiled program"),
        "{stderr}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `t build` makes a program, named after the file, or where `-o` says,
/// or with `--emit-c` prints the C it would compile; a library has no
/// `main` to build.
#[test]
#[cfg_attr(windows, ignore = "the C backend is for Linux and macOS, for now")]
fn build_compiles_programs() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let brew = root.join("examples/brew.t");
    let dir = std::env::temp_dir().join(format!("t-cli-build-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_t"))
        .args(["build", brew.to_str().unwrap()])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let ran = Command::new(dir.join("brew")).output().unwrap();
    assert_eq!(String::from_utf8(ran.stdout).unwrap(), "3628800\n");
    assert!(ran.status.success());

    let exe = dir.join("other");
    let out = t(&["build", "-o", exe.to_str().unwrap(), brew.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    assert!(exe.exists());

    let out = t(&["build", "--emit-c", brew.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    let c = String::from_utf8(out.stdout).unwrap();
    assert!(c.starts_with("/* Written by `t build`"), "{c}");
    assert!(c.contains("int main(int argc, char **argv)"), "{c}");

    // For the freestanding target, an object exporting `t_main`, named
    // after the file, with `.o`; its C includes no hosted header.
    let program = root.join("tests/freestanding/ok_core_only.t");
    let out = Command::new(env!("CARGO_BIN_EXE_t"))
        .args([
            "build",
            "--target",
            "freestanding",
            program.to_str().unwrap(),
        ])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(dir.join("ok_core_only.o").exists());
    let out = t(&[
        "build",
        "--target",
        "freestanding",
        "--emit-c",
        program.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{out:?}");
    let c = String::from_utf8(out.stdout).unwrap();
    assert!(
        c.contains("void t_main(void)") && !c.contains("int main"),
        "{c}"
    );
    assert!(!c.contains("stdio.h"), "{c}");
    let out = t(&["build", "--target", "freestanding", brew.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("`std` is for the hosted target"),
        "{stderr}"
    );

    let lib = root.join("tests/t/pkg_library_alone/lib.t");
    let out = t(&["build", lib.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("has no `main` to run or build"), "{stderr}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A program nests as deep as whoever writes it, or what does, likes: `t`
/// reads and checks it on a thread with a stack of its own, and not on the
/// main thread's, which on Windows held a sum of 221 terms.
#[test]
fn deep_programs_check() {
    let dir = std::env::temp_dir().join(format!("t-cli-deep-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // Too deep for the 8 MiB of a main thread on Linux and macOS too.
    let n = 2000;
    let deep = [
        ("parens", format!("{}1u8{}", "(".repeat(n), ")".repeat(n))),
        ("sum", format!("1u64{}", " + 1".repeat(n))),
        ("closures", format!("{}1u8", "|| ".repeat(n))),
        ("blocks", format!("{}1u8{}", "{ ".repeat(n), " }".repeat(n))),
    ];
    for (name, e) in deep {
        let file = dir.join(format!("{name}.t"));
        std::fs::write(&file, format!("fn main() {{ let _x = {e}; }}\n")).unwrap();
        let out = t(&["check", file.to_str().unwrap()]);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{name}: {:?}: {stderr}", out.status);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `t build` never writes the program over what it's made of: a source
/// with no `.t`, whose name the program would have, or one that `-o`
/// names, a module's too. Nor does it leave it to the linker to say that
/// where it would go is a directory.
#[test]
#[cfg_attr(windows, ignore = "the C backend is for Linux and macOS, for now")]
fn build_keeps_the_source() {
    let dir = std::env::temp_dir().join(format!("t-cli-build-over-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("tool")).unwrap();
    let files = [
        ("script", "fn main() {}\n"),
        ("tool/main.t", "mod part;\n\nfn main() { part::f(); }\n"),
        ("tool/part.t", "pub fn f() {}\n"),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let build = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_t"))
            .arg("build")
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap();
        (out.status.code(), String::from_utf8(out.stderr).unwrap())
    };
    for (args, says) in [
        (&["script"][..], "written over `script`"),
        (
            &["-o", "tool/part.t", "tool/main.t"],
            "written over `tool/part.t`",
        ),
        (
            &["-o", "tool/../script", "script"],
            "written over `tool/../script`",
        ),
        (&["tool/main.t"], "named `tool`, and that's a directory"),
    ] {
        let (code, stderr) = build(args);
        assert_eq!(code, Some(2), "{args:?}: {stderr}");
        assert!(stderr.contains(says), "{args:?}: {stderr}");
    }
    for (name, text) in files {
        assert_eq!(std::fs::read_to_string(dir.join(name)).unwrap(), text);
    }
    // Over a program it made before, it does.
    for _ in 0..2 {
        assert_eq!(build(&["-o", "tool/tool", "tool/main.t"]).0, Some(0));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What walks the directory its argument names, depth first, saying of
/// each entry its path, its kind, and what it leads to, and of each that
/// can't be read, why; it ends with 2 if one couldn't (docs/136-directories.md).
const WALK: &str = "\
use alloc::string::String;
use std::ExitCode;
use std::fs::{Fs, Kind};
use std::io::{Error, Stdout};

fn kind(k: Kind) -> &'static str {
    match k {
        Kind::File => \"file\",
        Kind::Dir => \"dir\",
        Kind::Symlink => \"link\",
        Kind::Other => \"other\",
    }
}

fn walk(fs: &Fs, out: &mut Stdout, dir: &str) -> Result<bool, Error> with alloc {
    let mut failed = false;
    for entry in fs.read_dir(dir)? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                out.put(&dir)?;
                out.put(&\": \")?;
                out.line(&e)?;
                failed = true;
                continue;
            },
        };
        let mut path = String::from(dir);
        path.push('/');
        path.push_str(entry.name.as_str());
        out.put(&path.as_str())?;
        out.put(&\" \")?;
        out.put(&kind(entry.kind))?;
        out.put(&\" \")?;
        match fs.metadata(path.as_str()) {
            Ok(m) if m.kind == Kind::File => {
                out.put(&\"file \")?;
                out.line(&m.len)?;
            },
            Ok(m) => out.line(&kind(m.kind))?,
            Err(e) => out.line(&e)?,
        }
        if fs.symlink_metadata(path.as_str())?.kind != entry.kind {
            out.line(&\"its kind differs\")?;
        }
        if entry.kind == Kind::Dir {
            failed = walk(fs, out, path.as_str())? || failed;
        }
    }
    Ok(failed)
}

fn main(os: std::Os) -> ExitCode with alloc {
    let mut out = os.stdout;
    match walk(&os.fs, &mut out, os.args.get(0).unwrap_or(\".\")) {
        Ok(false) => ExitCode::success(),
        Ok(true) => ExitCode::new(2),
        Err(e) => {
            let _ = out.line(&e);
            ExitCode::new(3)
        },
    }
}
";

/// A program reads a directory of the system's, compiled and interpreted
/// the same: its entries in the order of their names' bytes, each kind,
/// symbolic links not followed but by `metadata`, and a name that isn't
/// UTF-8 an error in its place, after which it goes on: one of Linux's
/// bytes, or Windows' UTF-16 with half a pair. macOS's file systems take
/// only UTF-8. It ends with the status `main` gives back.
#[test]
fn programs_read_directories_and_end_with_their_status() {
    let dir = std::env::temp_dir().join(format!("t-cli-walk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let top = dir.join("top");
    std::fs::create_dir_all(top.join("sub")).unwrap();
    std::fs::write(dir.join("walk.t"), WALK).unwrap();
    std::fs::write(top.join("a.txt"), "a").unwrap();
    std::fs::write(top.join("B.txt"), "Bee").unwrap();
    std::fs::write(top.join("é.txt"), "ok").unwrap();
    std::fs::write(top.join("sub/z.txt"), "zz").unwrap();
    #[cfg(unix)]
    let eloop = format!(
        "top/loop link too many levels of symbolic links (os error {})",
        libc::ELOOP
    );
    let mut want = vec!["top/B.txt file file 3", "top/a.txt file file 1"];
    // It couldn't read the name that isn't UTF-8.
    let status = match cfg!(any(target_os = "linux", windows)) {
        true => 2,
        false => 0,
    };
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        let bad = std::ffi::OsStr::from_bytes(b"bad\xFF.txt");
        std::fs::write(top.join(bad), "x").unwrap();
        want.push("top: invalid file name");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink("nowhere", top.join("broken")).unwrap();
        // A link to itself: its kind's own words, the same both ways
        // (docs/137-t-grep-found.md).
        symlink("loop", top.join("loop")).unwrap();
        symlink("a.txt", top.join("to-a")).unwrap();
        symlink("sub", top.join("to-sub")).unwrap();
        let pipe = std::ffi::CString::new(top.join("pipe").to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o644) }, 0);
        want.extend([
            "top/broken link not found (os error 2)",
            eloop.as_str(),
            "top/pipe other other",
        ]);
    }
    want.extend(["top/sub dir dir", "top/sub/z.txt file file 2"]);
    #[cfg(unix)]
    want.extend(["top/to-a link file 1", "top/to-sub link dir"]);
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        let bad = std::ffi::OsString::from_wide(&[u16::from(b'x'), 0xD800]);
        std::fs::write(top.join(bad), "x").unwrap();
        want.push("top: invalid file name");
    }
    want.push("top/é.txt file file 2");
    let want = want.join("\n") + "\n";
    for interp in [false, true] {
        let mut c = Command::new(env!("CARGO_BIN_EXE_t"));
        if interp || cfg!(windows) {
            c.arg("--interp");
        }
        let out = c
            .arg("walk.t")
            .arg("top")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), want, "{out:?}");
        assert_eq!(out.status.code(), Some(status), "{out:?}");
        // What isn't there, the status the program says for it.
        let mut c = Command::new(env!("CARGO_BIN_EXE_t"));
        if interp || cfg!(windows) {
            c.arg("--interp");
        }
        let out = c
            .arg("walk.t")
            .arg("missing")
            .current_dir(&dir)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(3), "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `main` ends the program with the status an `ExitCode` says, from 0 to
/// 255, compiled, run by `t` or built, and interpreted alike.
#[test]
fn main_ends_with_its_exit_code() {
    let src = "\
use std::ExitCode;

fn main(os: std::Os) -> ExitCode {
    match os.args.get(0) {
        Some(\"2\") => ExitCode::new(2),
        Some(\"255\") => ExitCode::new(255),
        Some(\"1\") => ExitCode::failure(),
        _ => ExitCode::success(),
    }
}
";
    let dir = std::env::temp_dir().join(format!("t-cli-exit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("exit.t");
    std::fs::write(&path, src).unwrap();
    let file = path.to_str().unwrap();
    let exe = dir.join("exit");
    if !cfg!(windows) {
        let built = t(&["build", "-o", exe.to_str().unwrap(), file]);
        assert!(built.status.success(), "{built:?}");
    }
    for code in ["0", "1", "2", "255"] {
        let want: i32 = code.parse().unwrap();
        for interp in [false, true] {
            let mut args = vec![file, code];
            if interp || cfg!(windows) {
                args.insert(0, "--interp");
            }
            let out = t(&args);
            assert_eq!(out.status.code(), Some(want), "{args:?}: {out:?}");
            assert!(out.stdout.is_empty() && out.stderr.is_empty(), "{out:?}");
        }
        if !cfg!(windows) {
            let out = Command::new(&exe).arg(code).output().unwrap();
            assert_eq!(out.status.code(), Some(want), "{out:?}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `t doc` finds a name in the libraries, and in the library in a directory:
/// what has a `.` or a `/` is one, and what hasn't is a name.
#[test]
fn doc_shows_a_name() {
    let out = t(&["doc", "alloc::list::List::push"]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.starts_with("alloc::list::List::push\n\nfn push(&mut self, v: T)"),
        "{stdout}"
    );

    let shapes = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/api/shapes");
    let file = format!("{shapes}/lib.t");
    for args in [
        &["doc", shapes, "shapes::Side"][..],
        &["doc", &file, "shapes::Side"],
    ] {
        let out = t(args);
        assert_eq!(out.status.code(), Some(0), "{args:?}");
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert!(stdout.starts_with("shapes::Side\n"), "{args:?}: {stdout}");
    }

    let out = t(&["doc", "HashMap"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "error: nothing is called `HashMap` in `core`, `alloc` or `std`; \
         there's `alloc::map::Map`\n"
    );

    let out = t(&["doc", "nowhere/lib.t"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.starts_with("error: cannot read `nowhere/lib.t`"),
        "{stderr}"
    );
}

/// `t doc --out` writes a library's pages, and a program has none.
#[test]
fn doc_writes_pages() {
    let tests = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("doc_writes_pages");
    let dir = dir.to_str().unwrap();
    let out = t(&["doc", "--out", dir, &format!("{tests}/api/shapes")]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    for page in ["shapes.md", "shapes/area.md"] {
        let text = std::fs::read_to_string(Path::new(dir).join(page)).unwrap();
        assert!(text.starts_with("# shapes"), "{page}: {text}");
        // With no `--source`, no links to one.
        assert!(!text.contains("[source]"), "{page}: {text}");
    }

    let program = format!("{tests}/t/module_files");
    let out = t(&["doc", "--out", dir, &program]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "error: a program exports nothing: `t doc --out` is for a library, in `lib.t`\n"
    );
}
