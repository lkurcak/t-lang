use std::process::ExitCode;
use t_lang::error::Warning;

const USAGE: &str = "usage: t [run] [--release] <file.t> [args...]\n       t [check|mono] <file.t>\n       t build [--release] [-o <out>] [--emit-c] [--target hosted|freestanding] <file.t>\n       t test [--release] [--bless] <file.t> [filter]\n       t fmt [--check] <file.t>...\n       t lsp\n       t tree-sitter [--helix] <dir>";

const HELP: &str = "\
T: like C, but a different letter.

usage: t [run] [--release] <file.t> [args...]
       t [check|mono] <file.t>
       t build [--release] [-o <out>] [--emit-c] [--target hosted|freestanding] <file.t>
       t test [--release] [--bless] <file.t> [filter]
       t fmt [--check] <file.t>...
       t lsp
       t tree-sitter [--helix] <dir>

  t <file.t> [args]   type-check, compile through C, as `t build` does,
                      and run (as `t run <file.t>`), with the arguments
                      after the file (after `--`, flags too)
  t check <file.t>    type-check only
  t test <file.t>     type-check, compile, and run each `#[test]` of the
                      program or library, each as a program of its own,
                      and each run of the program's transcript, `main.run`
                      beside `main.t`, if it has one, comparing what it
                      prints with what the transcript says (with a filter:
                      only those whose name has it in it)
  --bless             with `test`: write what each run printed into the
                      transcript, where it printed something else
  --interp            with `run` or `test`: run in the interpreter rather
                      than compiled, checking as it goes what the checker
                      proved (slow; needs no C compiler)
  --release           with `run`, `build` or `test`: leave out the checks
                      of what the checker proved, as an index in range,
                      which a debug build, the default, makes again; it
                      does the same unless the checker is wrong, faster
                      where they kept a loop from being vectorised
  t mono <file.t>     print the program after monomorphisation
  t build <file.t>    type-check and compile, through C, to a program named
                      after the file (-o: to <out>; --emit-c: print the C
                      instead); the C compiler is $CC, or clang, or cc
                      (--target freestanding: an object with `t_main`,
                      for a machine with no C library, named after the
                      file with `.o`; see docs/39-freestanding.md)
  --deny-warnings     with `check` or `test`: fail if there are warnings
  t fmt <file.t>...   format the files in place (--check: just print a diff)
  t lsp               language server, over stdio
  t tree-sitter <dir> install T's tree-sitter parser and highlight queries
                      into <dir>/parser and <dir>/queries/t, as Neovim
                      looks for them in its `site` directory (--helix:
                      the parser into <dir>/grammars, as Helix looks for
                      it in its `runtime` directory)
  t --help, -h        print this
  t --version, -V     print the version";

/// The commands, which a file to run isn't.
const COMMANDS: &[&str] = &[
    "run",
    "check",
    "mono",
    "test",
    "fmt",
    "build",
    "lsp",
    "tree-sitter",
];

/// `t`'s own arguments, `args`, apart from those after the file of `t run
/// <file.t>` or `t <file.t>`, which are the program's: all of them after
/// a `--`, and before it, all but `--interp` and `--release`.
fn split_args(args: Vec<std::ffi::OsString>) -> (Vec<String>, Vec<std::ffi::OsString>) {
    let words: Vec<String> = (args.iter())
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let first = (words.iter()).position(|w| !w.starts_with('-'));
    let file = match first.map(|i| (i, words[i].as_str())) {
        Some((i, "run")) => {
            (words.iter().enumerate().skip(i + 1)).find(|(_, w)| !w.starts_with('-'))
        }
        Some((i, w)) if !COMMANDS.contains(&w) => Some((i, &words[i])),
        _ => None,
    };
    let Some((file, _)) = file else {
        return (words, Vec::new());
    };
    let mut own = words[..=file].to_vec();
    let mut program = Vec::new();
    let mut dashes = false;
    for (a, w) in args.into_iter().zip(words).skip(file + 1) {
        match (dashes, w.as_str()) {
            (false, "--") => dashes = true,
            (false, "--interp" | "--release") => own.push(w),
            _ => program.push(a),
        }
    }
    (own, program)
}

/// Writes `s` to standard output. If what reads it has stopped, as `head`
/// does once it has its lines, the rest isn't written, quietly: `print!`
/// would panic.
fn print_out(s: &str) {
    use std::io::Write;
    if let Err(e) = std::io::stdout().lock().write_all(s.as_bytes())
        && e.kind() != std::io::ErrorKind::BrokenPipe
    {
        eprintln!("error: cannot write to standard output: {e}");
    }
}

fn main() -> ExitCode {
    run()
}

fn run() -> ExitCode {
    let (args, program_args) = split_args(std::env::args_os().skip(1).collect());
    if let [flag] = args.as_slice() {
        match flag.as_str() {
            "--help" | "-h" => {
                print_out(&format!("{HELP}\n"));
                return ExitCode::SUCCESS;
            }
            "--version" | "-V" => {
                print_out(&format!("t {}\n", env!("CARGO_PKG_VERSION")));
                return ExitCode::SUCCESS;
            }
            _ => {}
        }
    }
    if let [cmd] = args.as_slice()
        && cmd == "lsp"
    {
        return match t_lang::lsp::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("t lsp: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "tree-sitter"
    {
        return match rest {
            [dir] if !dir.starts_with('-') => {
                tree_sitter(std::path::Path::new(dir), Editor::Neovim)
            }
            [flag, dir] if flag == "--helix" && !dir.starts_with('-') => {
                tree_sitter(std::path::Path::new(dir), Editor::Helix)
            }
            _ => {
                eprintln!("{USAGE}");
                ExitCode::from(2)
            }
        };
    }
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "fmt"
    {
        return fmt(rest);
    }
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "build"
    {
        return build(rest);
    }
    // `--deny-warnings`, wherever it is after `check` or `test`, `--bless`
    // after `test`, and `--interp` and `--release` after `run` or `test`,
    // or before the file.
    let deny = matches!(args.first().map(String::as_str), Some("check" | "test"))
        && args.iter().any(|a| a == "--deny-warnings");
    let bless = args.first().is_some_and(|a| a == "test") && args.iter().any(|a| a == "--bless");
    let runs = !matches!(args.first().map(String::as_str), Some("check" | "mono"));
    let interp = runs && args.iter().any(|a| a == "--interp");
    let release = runs && args.iter().any(|a| a == "--release");
    if interp && release {
        eprintln!(
            "error: `--release` is for a compiled program, and `--interp` runs it in the \
             interpreter, which checks everything the checker proved"
        );
        return ExitCode::from(2);
    }
    let args: Vec<String> = args
        .into_iter()
        .filter(|a| !deny || a != "--deny-warnings")
        .filter(|a| !bless || a != "--bless")
        .filter(|a| !interp || a != "--interp")
        .filter(|a| !release || a != "--release")
        .collect();
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "test"
    {
        return match rest {
            [path] if !path.starts_with('-') => test(path, None, deny, bless, interp, release),
            [path, filter] if !path.starts_with('-') && !filter.starts_with('-') => {
                test(path, Some(filter), deny, bless, interp, release)
            }
            _ => {
                eprintln!("{USAGE}");
                ExitCode::from(2)
            }
        };
    }
    let (cmd, path) = match args.as_slice() {
        [cmd, path] if matches!(cmd.as_str(), "run" | "check" | "mono") => (cmd.as_str(), path),
        // A command alone is one with no file, not a file of its name to
        // run, which `t run check` or `t ./check` still does.
        [path] if !path.starts_with('-') && !COMMANDS.contains(&path.as_str()) => ("run", path),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let src = match std::fs::read_to_string(path) {
        Ok(src) => src,
        Err(e) => {
            eprintln!("error: cannot read `{path}`: {e}");
            return ExitCode::from(2);
        }
    };

    let path = std::path::Path::new(path);
    if cmd == "check" || cmd == "mono" {
        // `t check` lowers nothing, so it needs the libraries checked only
        // as far as checking a program sees them.
        let checked = match cmd {
            "check" => t_lang::check_only_files(path, &src, &t_lang::load::read_file),
            _ => t_lang::check_files(path, &src, &t_lang::load::read_file),
        };
        for w in Warning::render_all_in(&checked.warnings, &checked.sources) {
            eprintln!("{w}\n");
        }
        return match checked.result {
            Ok(_) if deny && !checked.warnings.is_empty() => {
                eprintln!("{}", denied(checked.warnings.len()));
                ExitCode::FAILURE
            }
            Ok(program) => {
                // The program with every generic function and type replaced
                // by its copies, as the interpreter runs it.
                if cmd == "mono" {
                    print_out(&program.lower().to_string());
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{}", e.render_in(&checked.sources));
                ExitCode::FAILURE
            }
        };
    }

    if !interp {
        return run_compiled(path, &src, program_args, release);
    }
    let run = t_lang::run_process(path, &src, program_args, |sources, warnings| {
        for w in Warning::render_all_in(warnings, sources) {
            eprintln!("{w}\n");
        }
    });
    match &run.result {
        // `main` gave back an error, and reported it.
        Ok(_) if run.failed() => ExitCode::FAILURE,
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", e.render_in(&run.sources));
            match run.panicked {
                true => ExitCode::from(PANICKED),
                false => ExitCode::FAILURE,
            }
        }
    }
}

/// What a program that panicked ends with, compiled or interpreted, as in
/// Rust: anything else that fails ends with 1 (docs/44-runs-and-holes.md).
const PANICKED: u8 = 101;

/// `t run <file.t>`, compiled: builds the program as `t build` does, into
/// a directory of its own that's removed after, and runs it with this
/// process's streams and environment, as `path`, with arguments `args`,
/// ending as it ends. A `release` build, if it's one.
fn run_compiled(
    path: &std::path::Path,
    src: &str,
    args: Vec<std::ffi::OsString>,
    release: bool,
) -> ExitCode {
    let options = t_lang::cgen::Options {
        lines: true,
        target: t_lang::Target::Hosted,
        release,
    };
    let built = t_lang::build_c(path, src, &t_lang::load::read_file, options);
    for w in Warning::render_all_in(&built.warnings, &built.sources) {
        eprintln!("{w}\n");
    }
    let c = match built.result {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e.render_in(&built.sources));
            return ExitCode::FAILURE;
        }
    };
    let dir = t_lang::scratch_dir("run");
    let stem = path.file_stem().map_or("main".into(), |s| s.to_owned());
    let exe = dir.join(stem);
    let linked = t_lang::cgen::compile_linked(&c, &exe, t_lang::Target::Hosted, &built.links, &[]);
    if let Err(e) = linked {
        let _ = std::fs::remove_dir_all(&dir);
        return compile_failed(&e);
    }
    let mut command = std::process::Command::new(&exe);
    command.args(args);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::arg0(&mut command, path);
    let status = command.status();
    let _ = std::fs::remove_dir_all(&dir);
    match status {
        Ok(status) => ended(status),
        Err(e) => {
            eprintln!("error: cannot run the compiled program: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Says why compiling failed: with no C compiler, that `--interp` runs
/// without one.
fn compile_failed(e: &t_lang::cgen::CompileError) -> ExitCode {
    eprintln!("error: {e}");
    if let t_lang::cgen::CompileError::NoCompiler(_) | t_lang::cgen::CompileError::Unsupported = e {
        eprintln!("note: `--interp` runs it in the interpreter, which needs no C compiler");
    }
    ExitCode::FAILURE
}

/// This process's end, for a program that ended with `status`: its status,
/// or, if a signal stopped it, saying so, and 128 and the signal's number,
/// as a shell does.
fn ended(status: std::process::ExitStatus) -> ExitCode {
    if let Some(code) = status.code() {
        return ExitCode::from(u8::try_from(code).unwrap_or(1));
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            let why = match signal {
                11 => " (a segmentation fault: most likely, it ran out of stack)",
                _ => "",
            };
            eprintln!("error: the program was stopped by signal {signal}{why}");
            return ExitCode::from(u8::try_from(128 + signal).unwrap_or(1));
        }
    }
    ExitCode::FAILURE
}

/// `t build [--release] [-o <out>] [--emit-c] [--target hosted|freestanding]
/// <file.t>`.
fn build(args: &[String]) -> ExitCode {
    let (mut out, mut emit, mut release, mut path) = (None, false, false, None);
    let mut target = t_lang::Target::Hosted;
    let mut args = args.iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "-o" => match args.next() {
                Some(o) => out = Some(std::path::PathBuf::from(o)),
                None => {
                    eprintln!("{USAGE}");
                    return ExitCode::from(2);
                }
            },
            "--emit-c" => emit = true,
            "--release" => release = true,
            "--target" => match args.next().and_then(|t| t_lang::Target::named(t)) {
                Some(t) => target = t,
                None => {
                    eprintln!("{USAGE}");
                    return ExitCode::from(2);
                }
            },
            p if !p.starts_with('-') && path.is_none() => path = Some(p.to_string()),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(path) = path else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(src) => src,
        Err(e) => {
            eprintln!("error: cannot read `{path}`: {e}");
            return ExitCode::from(2);
        }
    };
    let path = std::path::Path::new(&path);
    let options = t_lang::cgen::Options {
        lines: !emit,
        target,
        release,
    };
    let built = t_lang::build_c(path, &src, &t_lang::load::read_file, options);
    for w in Warning::render_all_in(&built.warnings, &built.sources) {
        eprintln!("{w}\n");
    }
    let c = match built.result {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e.render_in(&built.sources));
            return ExitCode::FAILURE;
        }
    };
    if emit {
        print_out(&c);
        return ExitCode::SUCCESS;
    }
    // Named after the file, or its directory for a `main.t`, here; an
    // object with `.o`.
    let out = out.unwrap_or_else(|| {
        let stem = match path.file_name().is_some_and(|n| n == "main.t") {
            true => path
                .canonicalize()
                .ok()
                .and_then(|p| p.parent()?.file_name().map(|n| n.to_owned())),
            false => path.file_stem().map(|n| n.to_owned()),
        };
        let out = std::path::PathBuf::from(stem.unwrap_or_else(|| "a.out".into()));
        match target {
            t_lang::Target::Hosted => out,
            t_lang::Target::Freestanding => out.with_extension("o"),
        }
    });
    match t_lang::cgen::compile_linked(&c, &out, target, &built.links, &[]) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// What `--deny-warnings` says when there were `n` warnings.
fn denied(n: usize) -> String {
    match n {
        1 => "error: there was a warning, and `--deny-warnings` says that fails".to_string(),
        n => format!("error: there were {n} warnings, and `--deny-warnings` says that fails"),
    }
}

/// `t test <file> [filter]` checks the program or library at `path`, then
/// runs its tests, and the runs of its transcript, if it has one, those
/// whose name has `filter` in it if it's given, and says how each went: a
/// line each as it goes, then why each that failed did, then how many
/// passed and failed. It fails if any failed, if the program doesn't
/// check, or, if `deny`, if there were warnings. Compiled unless `interp`,
/// as a `release` build if it's one. If `bless`, a run that printed other
/// than its transcript says is written into it, and doesn't fail.
fn test(
    path: &str,
    filter: Option<&str>,
    deny: bool,
    bless: bool,
    interp: bool,
    release: bool,
) -> ExitCode {
    let src = match std::fs::read_to_string(path) {
        Ok(src) => src,
        Err(e) => {
            eprintln!("error: cannot read `{path}`: {e}");
            return ExitCode::from(2);
        }
    };
    let (path, read) = (std::path::Path::new(path), &t_lang::load::read_file);
    let run = match interp {
        true => t_lang::test_files(path, &src, read, filter),
        false => match t_lang::test_native(path, &src, read, filter, release) {
            Ok(run) => run,
            Err(e) => return compile_failed(&e),
        },
    };
    for w in Warning::render_all_in(&run.warnings, &run.sources) {
        eprintln!("{w}\n");
    }
    let tests = match &run.result {
        Ok(tests) => tests,
        Err(e) => {
            eprintln!("{}", e.render_in(&run.sources));
            return ExitCode::FAILURE;
        }
    };
    // What `--bless` writes into the transcript isn't a failure.
    let blessed =
        |t: &&t_lang::TestOutcome| bless && matches!(t.failure, Some(t_lang::Failure::Differs(_)));
    for t in tests {
        let how = match &t.failure {
            None => "ok",
            Some(_) if blessed(&t) => "written",
            Some(_) => "FAILED",
        };
        print_out(&format!("test {} ... {how}\n", t.name));
    }
    let failed: Vec<_> = (tests.iter())
        .filter(|t| t.failure.is_some() && !blessed(t))
        .collect();
    for t in &failed {
        let e = t.failure.as_ref().expect("a failure");
        print_out(&format!(
            "\n--- {}\n{}\n",
            t.name,
            e.render_in(&run.sources)
        ));
    }
    let written = tests.iter().filter(blessed).count();
    let passed = tests.len() - failed.len() - written;
    let written = match written {
        0 => String::new(),
        n => format!("; {n} written"),
    };
    print_out(&format!(
        "\n{passed} passed; {} failed{written}\n",
        failed.len()
    ));
    if bless
        && let Some((at, text)) = &run.blessed
        && let Err(e) = std::fs::write(at, text)
    {
        eprintln!("error: cannot write `{}`: {e}", at.display());
        return ExitCode::FAILURE;
    }
    if deny && !run.warnings.is_empty() {
        eprintln!("{}", denied(run.warnings.len()));
        return ExitCode::FAILURE;
    }
    match failed.is_empty() {
        true => ExitCode::SUCCESS,
        false => ExitCode::FAILURE,
    }
}

/// `t fmt <file>...` rewrites each file formatted. With `--check` it
/// rewrites nothing, and prints a diff for each file that isn't formatted.
fn fmt(args: &[String]) -> ExitCode {
    let check = args.iter().any(|a| a == "--check");
    let paths: Vec<&String> = args.iter().filter(|a| *a != "--check").collect();
    if paths.is_empty() || paths.iter().any(|p| p.starts_with('-')) {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let mut ok = true;
    for path in paths {
        let src = match std::fs::read_to_string(path) {
            Ok(src) => src,
            Err(e) => {
                eprintln!("error: cannot read `{path}`: {e}");
                return ExitCode::from(2);
            }
        };
        let formatted = match t_lang::fmt::format(&src) {
            Ok(formatted) => formatted,
            Err(e) => {
                eprintln!("{}", e.render(path, &src));
                ok = false;
                continue;
            }
        };
        if formatted == src {
            continue;
        }
        if check {
            print_out(&t_lang::fmt::diff(path, &src, &formatted));
            ok = false;
        } else if let Err(e) = std::fs::write(path, &formatted) {
            eprintln!("error: cannot write `{path}`: {e}");
            return ExitCode::from(2);
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The tree-sitter parser for `editors/tree-sitter-t`, built by `build.rs`,
/// and its highlight queries: those of this `t`, so what's highlighted is
/// what it accepts.
const TREE_SITTER_PARSER: &[u8] = include_bytes!(env!("T_TREE_SITTER_PARSER"));
const TREE_SITTER_HIGHLIGHTS: &str =
    include_str!("../editors/tree-sitter-t/queries/highlights.scm");

/// Where `t tree-sitter` puts the parser: editors agree on where the
/// queries go, but not on the parser's directory or file name.
enum Editor {
    Neovim,
    Helix,
}

/// `t tree-sitter <dir>` writes the parser to `<dir>/parser/t.so` and the
/// highlight queries to `<dir>/queries/t/highlights.scm`; with `--helix`,
/// the parser to `<dir>/grammars/t.so` (`t.dll` on Windows). Files that are
/// already as they'd be written are left alone, so running it on every
/// start is cheap and an editor can tell whether anything changed.
fn tree_sitter(dir: &std::path::Path, editor: Editor) -> ExitCode {
    let parser = match editor {
        // Neovim loads `parser/t.*`, whatever the extension.
        Editor::Neovim => "parser/t.so",
        Editor::Helix if cfg!(windows) => "grammars/t.dll",
        Editor::Helix => "grammars/t.so",
    };
    let files: [(&str, &[u8]); 2] = [
        (parser, TREE_SITTER_PARSER),
        (
            "queries/t/highlights.scm",
            TREE_SITTER_HIGHLIGHTS.as_bytes(),
        ),
    ];
    for (name, contents) in files {
        let path = dir.join(name);
        if std::fs::read(&path).is_ok_and(|old| old == contents) {
            continue;
        }
        if let Err(e) = write_replacing(&path, contents) {
            eprintln!("error: cannot write `{}`: {e}", path.display());
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// Writes `path` by renaming a new file over it, rather than rewriting it in
/// place: an editor may have the old parser loaded, and changing the file
/// under it can crash it.
fn write_replacing(path: &std::path::Path, contents: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    std::fs::write(&tmp, contents)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}
