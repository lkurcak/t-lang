//! The T compiler. Pipeline: source → `lexer` → `parser` (for each file of
//! the program, as `load` reads them) → `check` (and `borrowck`, once each
//! function's types are known, before its refinements and effects: see
//! docs/64-phase-order.md) → `lift` → `mono` → `interp`.
//!
//! The libraries built into the compiler, core, alloc and std, are read and
//! checked once, before any program (`check::libraries`), and each
//! program's reading and checking goes on from there (see
//! docs/14-packages.md).

mod allow;
pub mod api;
pub mod ast;
mod borrowck;
pub mod cgen;
pub mod check;
mod consts;
mod doc;
pub mod error;
pub mod examples;
pub mod exhaust;
pub mod fmt;
mod fx;
mod gpu;
pub mod interp;
pub mod intrinsic;
pub mod lexer;
pub mod lift;
pub mod load;
pub mod lsp;
pub(crate) mod mir;
pub mod mono;
mod naming;
pub mod parser;
mod pretty;
pub mod rename;
pub mod runs;
mod safety;
mod size;
pub mod source;
mod target;
pub use target::Target;
pub mod traits;
mod trivia;
pub mod types;

use error::{Error, Warning};
use interp::Value;
use source::Sources;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Semantic analysis, including type, effect, refinement and borrow checking.
/// A successful analysis has not been lifted or monomorphised.
pub struct Checked {
    /// The program's files, as far as they were read.
    pub sources: Sources,
    /// Warnings found, including those before an error.
    pub warnings: Vec<Warning>,
    /// What the checker learned about the program, as far as it got.
    pub info: Arc<check::Info>,
    /// The checked program before executable lowering, or the first error.
    pub result: Result<CheckedProgram, Error>,
}

/// A program that passed semantic checking, paired with its semantic
/// information. Only analysis can construct one; later passes borrow it.
pub struct CheckedProgram {
    program: ast::Program,
    info: Arc<check::Info>,
    /// It lifted and monomorphised, if checking it did that too, as
    /// `check_files` does (`check::check_lowered`): taken by `lower`.
    lowered: std::sync::Mutex<Option<mono::Executable>>,
    /// Whether checking it lowered it: then only the libraries' bodies it
    /// reaches were checked in full, and it can't be lowered again.
    reached: bool,
}

impl std::fmt::Debug for CheckedProgram {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (f.debug_struct("CheckedProgram"))
            .field("program", &self.program)
            .field("info", &self.info)
            .finish_non_exhaustive()
    }
}

impl CheckedProgram {
    /// The checked AST, with nested functions and generics still present.
    pub fn program(&self) -> &ast::Program {
        &self.program
    }

    pub fn info(&self) -> &check::Info {
        &self.info
    }

    /// Lifts and monomorphises this program for execution or `t mono`: or
    /// takes what checking it made of that, which checked in full only the
    /// libraries' bodies it reaches (`check::check_lowered`), and so is
    /// taken once.
    pub fn lower(&self) -> mono::Executable {
        match self.lowered.lock().expect("never poisoned").take() {
            Some(exe) => exe,
            None if self.reached => panic!("a program `check_files` checked is lowered once"),
            None => mono::monomorphise(lift::lift(self)),
        }
    }
}

/// Analyses a program of one file, `main.t`, which has no `mod m;` files
/// to read. Lower a successful result explicitly to execute it.
pub fn check_source(src: &str) -> Checked {
    check_files(Path::new("main.t"), src, &no_files)
}

/// Reads no files, for a program of one.
pub fn no_files(path: &Path) -> std::io::Result<String> {
    let message = format!("only `main.t` is here, not `{}`", path.display());
    Err(std::io::Error::new(std::io::ErrorKind::NotFound, message))
}

/// Analyses the program that starts at `path`, whose text is `src`, reading
/// the files of its modules with `read` (see `load.rs`), and lowers it if
/// it checks, ready to run (`check::check_lowered`).
pub fn check_files(path: &Path, src: &str, read: load::Read) -> Checked {
    check_files_for(path, src, read, Target::Hosted)
}

/// `check_files`, for `target`, which says which libraries the program has
/// (see docs/39-freestanding.md).
pub fn check_files_for(path: &Path, src: &str, read: load::Read, target: Target) -> Checked {
    check_files_with(path, src, read, target, check::LibraryBodies::Reached)
}

/// `check_files`, for checking alone, as `t check` does: the same errors and
/// warnings, sooner, but what it gives can't be lowered, as the libraries'
/// bodies a program's checking sees nothing of were only typed (see
/// `check::check_typed`).
pub fn check_only_files(path: &Path, src: &str, read: load::Read) -> Checked {
    check_files_with(path, src, read, Target::Hosted, check::LibraryBodies::Typed)
}

/// `check_source`, with the libraries' bodies all checked in full: what an
/// editor knows of them, of every body, comes of that.
pub(crate) fn check_source_in_full(src: &str) -> Checked {
    let (path, read) = (Path::new("main.t"), &no_files);
    check_files_with(path, src, read, Target::Hosted, check::LibraryBodies::All)
}

/// `check_files_for`, with as much of the libraries' bodies checked in full
/// as `bodies` says, lowering the program for `LibraryBodies::Reached`.
fn check_files_with(
    path: &Path,
    src: &str,
    read: load::Read,
    target: Target,
    bodies: check::LibraryBodies,
) -> Checked {
    let (sources, program) = load::load_for(path, src, read, target);
    check_loaded(sources, program, bodies)
}

/// Analyses a program that was read, or gives why it wasn't, as
/// `check_files_with`.
fn check_loaded(
    sources: Sources,
    program: Result<ast::Program, Error>,
    bodies: check::LibraryBodies,
) -> Checked {
    let mut warnings = Vec::new();
    let mut program = match program {
        Ok(program) => program,
        Err(e) => {
            return Checked {
                sources,
                warnings,
                info: Arc::default(),
                result: Err(e),
            };
        }
    };
    let (info, result) = match bodies {
        check::LibraryBodies::All => {
            let (info, result) = check::check(&mut program, &mut warnings);
            (info, result.map(|()| None))
        }
        check::LibraryBodies::Typed => {
            let (info, result) = check::check_typed(&mut program, &mut warnings);
            (info, result.map(|()| None))
        }
        check::LibraryBodies::Reached => {
            let (info, result) = check::check_lowered(&mut program, &mut warnings);
            (info, result.map(Some))
        }
    };
    // Here rather than in `check`, since the fixes check renamed programs.
    let checked = result.is_ok().then_some(&info);
    warnings.extend(naming::warnings(&sources, &program, checked));
    warnings.extend(safety::warnings(&sources, &program));
    allow::apply(&program, &sources, &mut warnings);
    // The libraries' are their own business: what a program doesn't use
    // of one isn't dead, for one. So are the dependencies', which checking
    // each on its own shows. The program's `t.toml` is its own.
    warnings.retain(|w| sources.in_program(w.span.start));
    let mut result = result;
    // Messages name the prelude's traits as programs do.
    let shorten = |t: &str| info.traits.shorten(t);
    for w in &mut warnings {
        w.map_text(&shorten);
    }
    if let Err(e) = &mut result {
        e.map_text(&shorten);
    }
    let info = Arc::new(info);
    let result = result.map(|lowered| CheckedProgram {
        program,
        info: info.clone(),
        reached: lowered.is_some(),
        lowered: std::sync::Mutex::new(lowered),
    });
    Checked {
        sources,
        warnings,
        info,
        result,
    }
}

#[derive(Clone)]
pub struct RunResult {
    /// The program's files, as far as they were read.
    pub sources: Sources,
    /// Warnings from checking the program.
    pub warnings: Vec<Warning>,
    /// The lines the program wrote to its output, including those before
    /// an error, when its streams were in memory: nothing for the
    /// process's own.
    pub output: Vec<String>,
    /// The lines it wrote to where errors go, the same way.
    pub errors: Vec<String>,
    /// The value `main` returned, or the error that stopped the program.
    pub result: Result<Value, Error>,
    /// Did it stop by panicking: not by running out of memory or of
    /// stack, nor by giving back an `Err`? `t` then fails with 101.
    pub panicked: bool,
}

impl RunResult {
    /// Did the program fail: stop with an error, or give back an `Err` from
    /// `main`, which it reported?
    pub fn failed(&self) -> bool {
        match &self.result {
            Ok(Value::Variant(_, variant, _)) => variant == "Err",
            Ok(_) => false,
            Err(_) => true,
        }
    }

    /// The status it ends with, as a compiled program's would: 101 if it
    /// panicked, 1 if it failed another way, or else what `main` gave back
    /// says (`status_of`).
    pub fn status(&self) -> u8 {
        match &self.result {
            Ok(v) => status_of(v),
            Err(_) if self.panicked => PANICKED as u8,
            Err(_) => 1,
        }
    }
}

/// The status a program ends with whose `main` gave back `v`: 1 for an
/// `Err`, which it reported, an `ExitCode`'s own (docs/136-directories.md),
/// or else 0.
pub fn status_of(v: &Value) -> u8 {
    match v {
        Value::Variant(_, variant, _) if variant == "Err" => 1,
        Value::Struct(name, fields) if name == check::EXIT_CODE => match fields.as_slice() {
            [(_, Value::Int(code, _))] => *code as u8,
            _ => panic!("an `ExitCode` of one field, its status: `{v}`"),
        },
        _ => 0,
    }
}

/// Checks and then interprets a program of one file, as `check_source`,
/// with no input.
pub fn run_source(src: &str) -> RunResult {
    run_files(
        Path::new("main.t"),
        src,
        Some(Vec::new()),
        Some(interp::Captured::default()),
    )
}

/// Checks and then interprets the program that starts at `path`, whose
/// text is `src`, reading the files of its modules from the file system,
/// or from `files`, by their paths, if it's given. Its streams are the
/// process's, or if `term` is given, in memory: it reads `term`'s input,
/// is given its arguments and environment, and what it writes is in the
/// result.
pub fn run_files(
    path: &Path,
    src: &str,
    files: Option<Vec<(PathBuf, String)>>,
    term: Option<interp::Captured>,
) -> RunResult {
    let term = term.map(Ok).unwrap_or(Err(Vec::new()));
    run(path, src, files, term, |_, _| {}, None).0
}

/// `run_files`, in memory, and the C `build_c` writes of the program with
/// `options`, for the hosted target, of the same check and the same
/// lowering, made once: for the tests that run a program both ways
/// (`tests/compiled.rs`), which spent a fifth of their time checking and
/// lowering it again. No C if it didn't check, so nothing ran.
pub fn run_files_and_build_c(
    path: &Path,
    src: &str,
    files: Vec<(PathBuf, String)>,
    term: interp::Captured,
    options: cgen::Options,
) -> (RunResult, Option<Result<String, Error>>) {
    assert!(options.target == Target::Hosted, "a run is hosted");
    run(path, src, Some(files), Ok(term), |_, _| {}, Some(options))
}

/// Checks the program that starts at `path`, whose text is `src`, reading
/// the files of its modules from the file system, and then, if it checked,
/// interprets it with the process's own streams and environment, and the
/// arguments `args` after its path, as `t` does. Before it runs, `checked`
/// is given its files and warnings, to show them.
pub fn run_process(
    path: &Path,
    src: &str,
    args: Vec<std::ffi::OsString>,
    checked: fn(&Sources, &[Warning]),
) -> RunResult {
    run(path, src, None, Err(args), checked, None).0
}

/// `run_files`, telling `checked` what checking found before it runs: in
/// memory, `Ok`, or with the process's streams and these arguments, `Err`.
/// With `c`, the C of what it runs too, as `build_c` writes it with those
/// options, if it checked.
fn run(
    path: &Path,
    src: &str,
    files: Option<Vec<(PathBuf, String)>>,
    term: Result<interp::Captured, Vec<std::ffi::OsString>>,
    checked: fn(&Sources, &[Warning]),
    c: Option<cgen::Options>,
) -> (RunResult, Option<Result<String, Error>>) {
    let (path, src) = (path.to_owned(), src.to_owned());
    on_big_stack(move || {
        let read = |p: &Path| match &files {
            None => load::read_file(p),
            Some(files) => match files.iter().find(|(f, _)| f == p) {
                Some((_, text)) => Ok(text.clone()),
                None => no_files(p),
            },
        };
        let Checked {
            sources,
            warnings,
            result,
            ..
        } = check_files(&path, &src, &read);
        checked(&sources, &warnings);
        let result = result.and_then(|program| match program.program().is_library() {
            true => {
                let start = sources.first().start;
                Err(Error::ty(
                    error::Span::new(start, start),
                    "this is a library, which starts in `lib.t` and has no `main` to run; \
                         `t check` checks it",
                ))
            }
            false => hosted(&program).map(|()| program),
        });
        let lowered = result.map(|program| {
            let exe = program.lower();
            let c = c.map(|options| c_of(&program, &exe, &sources, options));
            (exe, c)
        });
        let (program, c) = match lowered {
            Err(e) => {
                let run = RunResult {
                    sources,
                    warnings,
                    output: Vec::new(),
                    errors: Vec::new(),
                    result: Err(e),
                    panicked: false,
                };
                return (run, None);
            }
            Ok(lowered) => lowered,
        };
        let run = match term {
            Err(args) => {
                let mut term = Process::new(path.as_os_str().to_owned(), args);
                let interp::Ended { result, panicked } =
                    interp::run_entry(&program, "main", &mut term);
                // A write may have reached only the buffer. Flush
                // even after an error, keeping that error if there
                // was one, and otherwise report a failed flush.
                let flushed = std::io::Write::flush(&mut term.out);
                let result = result.and_then(|value| {
                    flushed.map(|()| value).map_err(|e| {
                        let main = program
                            .program()
                            .fns
                            .iter()
                            .find(|f| f.name.name == "main")
                            .expect("a checked program has a main function");
                        Error::runtime(main.name.span, format!("cannot flush stdout: {e}"))
                    })
                });
                RunResult {
                    sources,
                    warnings,
                    output: Vec::new(),
                    errors: Vec::new(),
                    result,
                    panicked,
                }
            }
            Ok(mut term) => {
                let interp::Ended { result, panicked } =
                    interp::run_entry(&program, "main", &mut term);
                RunResult {
                    sources,
                    warnings,
                    output: lines(&term.out),
                    errors: lines(&term.err),
                    result,
                    panicked,
                }
            }
        };
        (run, c)
    })
}

/// What `t build` made of a program: its files and warnings, as for a
/// run, and its C, or the error that stopped it.
pub struct Built {
    pub sources: Sources,
    pub warnings: Vec<Warning>,
    pub result: Result<String, Error>,
    /// The C libraries its packages say it links (`links`), each once, in
    /// the order they're read: what `cgen::compile_linked` is given.
    pub links: Vec<String>,
}

/// The C libraries the packages of `program` say it links, each once, in
/// the order they're read (docs/112-ffi.md).
fn links(program: &CheckedProgram) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in program.program().packages.iter().flat_map(|p| &p.links) {
        if !out.contains(l) {
            out.push(l.clone());
        }
    }
    out
}

/// Checks the program that starts at `path`, whose text is `src`, reading
/// the files of its modules with `read`, and writes it as C (see
/// `cgen.rs`).
pub fn build_c(path: &Path, src: &str, read: load::Read, options: cgen::Options) -> Built {
    {
        let Checked {
            sources,
            warnings,
            result,
            ..
        } = check_files_for(path, src, read, options.target);
        let mut linked = Vec::new();
        let result = result.and_then(|program| match program.program().is_library() {
            true => {
                let start = sources.first().start;
                Err(Error::ty(
                    error::Span::new(start, start),
                    "this is a library, which starts in `lib.t` and has no `main` to run or \
                     build; `t check` checks it",
                ))
            }
            false => {
                linked = links(&program);
                if options.target == Target::Hosted {
                    hosted(&program)?;
                }
                c_of(&program, &program.lower(), &sources, options)
            }
        });
        Built {
            sources,
            warnings,
            result,
            links: linked,
        }
    }
}

/// The C of `program`, lowered to `exe`, as `build_c` writes it with
/// `options`: with the PTX of its GPU's kernels, if it has any.
fn c_of(
    program: &CheckedProgram,
    exe: &mono::Executable,
    sources: &Sources,
    options: cgen::Options,
) -> Result<String, Error> {
    let ptx = gpu::ptx(program, exe, sources, options)?;
    Ok(cgen::emit(exe, sources, options, &ptx))
}

/// What's wrong with running `program` on the hosted target, or building
/// it for it, if anything: writing the platform's functions, which are the
/// C library's there. Checking is the same for either target, and its
/// tests run hosted, each a program of its own, whose exports aren't C's
/// (docs/71-t-metal-findings.md).
fn hosted(program: &CheckedProgram) -> Result<(), Error> {
    let writes = |f: &&ast::FnDecl| {
        f.ext.is_some_and(|e| !e.import) && check::PLATFORM_HOOKS.contains(&f.name.name.as_str())
    };
    match program.program().fns.iter().find(writes) {
        None => Ok(()),
        Some(f) => Err(Error::ty(
            f.name.span,
            format!(
                "this program writes the platform's `{}`, which on the hosted target is the C \
                 library's: it's for the freestanding target, `t build --target freestanding`",
                f.name.name
            ),
        )),
    }
}

/// What `t test` found: the program's files and warnings, as for a run,
/// and how each of its tests and each run of its transcript went, in
/// order, or the error that kept them from running.
pub struct TestRun {
    pub sources: Sources,
    pub warnings: Vec<Warning>,
    /// The warnings of a library's examples, as they're shown.
    pub example_warnings: Vec<String>,
    pub result: Result<Vec<TestOutcome>, Error>,
    /// The program's transcript, if a run of it printed other than it
    /// says: its path, and its text with what each run printed, which
    /// `--bless` writes (docs/132-transcripts.md).
    pub blessed: Option<(PathBuf, String)>,
}

/// How one test, one example or one run of the transcript went.
pub struct TestOutcome {
    /// Its name: its module's path, then the function's; for an example,
    /// where it is and what it's of; or for a run, where it is in the
    /// transcript and what it runs.
    pub name: String,
    /// Why it failed, or nothing if it passed.
    pub failure: Option<Failure>,
    /// Was it run, not only checked, as an example may be?
    pub ran: bool,
}

/// Why a test failed: the interpreter's error, or what a compiled test
/// said where errors go, which is what the interpreter's error says
/// (docs/33-c-backend.md), or how it ended if it said nothing. Or for a
/// run, the diff of its transcript as it ran.
#[derive(Debug, Clone)]
pub enum Failure {
    Error(Error),
    Said(String),
    /// A run printed other than its transcript says: from the transcript to
    /// it as the run went, which `--bless` writes.
    Differs(String),
}

impl Failure {
    /// It as it's shown, with the program's files `sources`.
    pub fn render_in(&self, sources: &Sources) -> String {
        match self {
            Failure::Error(e) => e.render_in(sources),
            Failure::Said(text) => text.clone(),
            Failure::Differs(diff) => diff.trim_end().to_string(),
        }
    }
}

impl TestRun {
    /// Did a test fail, or did the tests not run?
    pub fn failed(&self) -> bool {
        match &self.result {
            Ok(tests) => tests.iter().any(|t| t.failure.is_some()),
            Err(_) => true,
        }
    }
}

/// The transcript of the program that starts at `path`, `main.run` beside
/// `main.t`, if it has one: its path, and it read, or why it can't be.
fn transcript_of(path: &Path) -> Option<(PathBuf, Result<runs::Transcript, String>)> {
    let at = path.with_extension("run");
    match std::fs::read_to_string(&at) {
        Ok(text) => Some((at, Ok(runs::Transcript::parse(&text)))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            let why = format!("cannot read `{}`: {e}", at.display());
            Some((at, Err(why)))
        }
    }
}

/// The directory the program that starts at `path` is in, where its runs
/// run: `.` for a path with none.
fn program_dir(path: &Path) -> PathBuf {
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_owned(),
        _ => PathBuf::from("."),
    }
}

/// Why the runs of `program`'s transcript can't run, if they can't: it's
/// a library, or it's for the freestanding target.
fn cant_run(program: &CheckedProgram, sources: &Sources) -> Option<String> {
    match program.program().is_library() {
        true => Some("this is a library, which has no `main` to run".to_string()),
        false => hosted(program).err().map(|e| e.render_in(sources)),
    }
}

/// Checks and runs the examples of the library that starts at `path`, whose
/// files are `sources`, those whose names have `filter` in them, as `how`
/// says: how each went, and their warnings (docs/144-examples.md). A program
/// exports nothing, so it has none.
fn run_examples(
    path: &Path,
    src: &str,
    read: SyncRead,
    sources: &Sources,
    filter: Option<&str>,
    how: examples::How,
) -> (Vec<TestOutcome>, Vec<String>) {
    // Most have none, and to find them it's all resolved again.
    let fenced = |f: &source::File| sources.src(f).contains("```");
    if !sources.program_files().iter().any(fenced) {
        return (Vec::new(), Vec::new());
    }
    let found = match examples::of_library(path, src, read) {
        (_, Ok(found)) => found,
        // It was checked, so a file of it changed since.
        (sources, Err(e)) => {
            let failed = TestOutcome {
                name: path.display().to_string(),
                failure: Some(Failure::Said(e.render_in(&sources))),
                ran: true,
            };
            return (vec![failed], Vec::new());
        }
    };
    let found: Vec<&examples::Example> = (found.iter())
        .filter(|e| filter.is_none_or(|f| e.name.contains(f)))
        .collect();
    let went = examples::run(&found, read, how);
    let warnings = went.iter().flat_map(|w| w.warnings.clone()).collect();
    let outcomes = (found.iter().zip(went))
        .map(|(e, went)| TestOutcome {
            name: e.name.clone(),
            failure: went.failure.map(Failure::Said),
            ran: went.ran,
        })
        .collect();
    (outcomes, warnings)
}

/// Reads a file, as `load::Read`, for examples, which are read on several
/// threads.
pub type SyncRead<'r> = &'r (dyn Fn(&Path) -> std::io::Result<String> + Sync);

/// Runs a program as a run of its transcript says: with `command`'s name
/// and arguments, reading `input` or nothing, in the program's directory.
type Runner<'r> = dyn FnMut(&runs::Command, Option<&Path>) -> Result<runs::Ended, String> + 'r;

/// Runs the runs of `transcript`, at `at`, whose names have `filter` in
/// them, in order, each with `run`, from directory `dir`: how each went,
/// and the transcript's text as they went, if any printed other than it
/// says. Or, if they can't be run (`not_runnable`, from `cant_run`), that.
fn run_transcript(
    at: &Path,
    transcript: Result<runs::Transcript, String>,
    dir: &Path,
    filter: Option<&str>,
    not_runnable: Option<String>,
    run: &mut Runner,
) -> (Vec<TestOutcome>, Option<(PathBuf, String)>) {
    let shown = at.display().to_string();
    let transcript = match (transcript, not_runnable) {
        (Ok(transcript), None) => transcript,
        (Err(why), _) | (_, Some(why)) => {
            let failure = Some(Failure::Said(format!("{shown}: {why}")));
            return (
                vec![TestOutcome {
                    name: shown,
                    failure,
                    ran: true,
                }],
                None,
            );
        }
    };
    let mut outcomes = Vec::new();
    let mut rewritten = Vec::new();
    for (i, r) in transcript.runs.iter().enumerate() {
        let name = format!("{shown}:{}: {}", r.line + 1, r.written.trim());
        if filter.is_some_and(|f| !name.contains(f)) {
            continue;
        }
        let ended = match &r.command {
            Err(why) => Err(format!("{shown}:{}: {why}", r.line + 1)),
            Ok(command) => {
                let input = command.input.as_ref().map(|f| (f, dir.join(f)));
                match &input {
                    Some((f, at)) if let Err(e) = std::fs::File::open(at) => {
                        Err(format!("{shown}:{}: cannot read `{f}`: {e}", r.line + 1))
                    }
                    _ => run(command, input.as_ref().map(|(_, at)| at.as_path())),
                }
            }
        };
        let failure = match ended {
            Err(why) => Some(Failure::Said(why)),
            Ok(ended) => {
                let printed = ended.render();
                match printed == transcript.expected(r) {
                    true => None,
                    false => {
                        let old = transcript.with(&[]);
                        let new = transcript.with(&[(i, printed.clone())]);
                        rewritten.push((i, printed));
                        let diff =
                            fmt::diff_as(&shown, &format!("{shown} (as it ran)"), &old, &new);
                        Some(Failure::Differs(diff))
                    }
                }
            }
        };
        outcomes.push(TestOutcome {
            name,
            failure,
            ran: true,
        });
    }
    let blessed = (!rewritten.is_empty()).then(|| (at.to_owned(), transcript.with(&rewritten)));
    (outcomes, blessed)
}

/// The input of a run: the file at `input`, or nothing.
fn run_input(input: Option<&Path>) -> Result<Vec<u8>, String> {
    match input {
        None => Ok(Vec::new()),
        Some(f) => std::fs::read(f).map_err(|e| format!("cannot read `{}`: {e}", f.display())),
    }
}

/// Checks the program that starts at `path`, whose text is `src`, reading
/// its files with `read`, and runs each of its own tests whose name has
/// `filter` in it, in order, each as a program of its own: from nothing,
/// with no input, and with nothing shared (see docs/31-tests.md). Then the
/// examples in its doc comments, if it's a library (docs/144-examples.md);
/// and each run of its transcript, if it has one, those whose names have
/// `filter` in them, in order, each from nothing, as `t run` would run it
/// in the program's directory (docs/132-transcripts.md).
pub fn test_files(path: &Path, src: &str, read: SyncRead, filter: Option<&str>) -> TestRun {
    let Checked {
        sources,
        warnings,
        info,
        result,
    } = check_files(path, src, read);
    let (program, not_runnable) = match result {
        Ok(program) => {
            let not_runnable = cant_run(&program, &sources);
            (program.lower(), not_runnable)
        }
        Err(e) => {
            return TestRun {
                sources,
                warnings,
                example_warnings: Vec::new(),
                result: Err(e),
                blessed: None,
            };
        }
    };
    let program = Arc::new(program);
    let tests = (info.tests.iter()).filter(|t| filter.is_none_or(|f| t.symbol.contains(f)));
    let mut outcomes: Vec<TestOutcome> = tests
        .map(|test| {
            let (program, symbol) = (program.clone(), test.symbol.clone());
            let ended = on_big_stack(move || {
                let mut term = interp::Captured::default();
                let ended = interp::run_entry(&program, &symbol, &mut term);
                (ended, lines(&term.err))
            });
            let (ended, errors) = ended;
            let failure = match (ended.result, test.panics) {
                (Err(_), true) if ended.panicked => None,
                (Err(e), _) => Some(Failure::Error(e)),
                (Ok(Value::Variant(_, variant, _)), _) if variant == "Err" => {
                    let why = errors.join("\n");
                    let why = why.strip_prefix("error: ").unwrap_or(&why);
                    Some(Failure::Error(Error::runtime(
                        test.span,
                        format!("gave back an error: {why}"),
                    )))
                }
                (Ok(_), true) => Some(Failure::Error(Error::runtime(
                    test.span,
                    "didn't panic, which this test passes only by doing",
                ))),
                (Ok(_), false) => None,
            };
            TestOutcome {
                name: test.symbol.clone(),
                failure,
                ran: true,
            }
        })
        .collect();
    let how = examples::How::Interpreted;
    let (examples, example_warnings) = run_examples(path, src, read, &sources, filter, how);
    outcomes.extend(examples);
    let mut blessed = None;
    if let Some((at, transcript)) = transcript_of(path) {
        let dir = program_dir(path);
        let shown = sources.seen_from(&dir);
        let mut run = |command: &runs::Command, input: Option<&Path>| {
            let input = run_input(input)?;
            let mut term = Fixture::new(command, input, &dir);
            let program = program.clone();
            let (ended, mut term) = on_big_stack(move || {
                let ended = interp::run_entry(&program, "main", &mut term);
                (ended, term)
            });
            let status = match ended.result {
                Ok(v) => i32::from(status_of(&v)),
                // As `t run` says it, where errors go.
                Err(e) => {
                    term.printed.extend(e.render_in(&shown).as_bytes());
                    term.printed.push(b'\n');
                    if ended.panicked { PANICKED } else { 1 }
                }
            };
            Ok(runs::Ended {
                printed: term.printed,
                status: runs::Status::Exit(status),
            })
        };
        let (more, written) = run_transcript(&at, transcript, &dir, filter, not_runnable, &mut run);
        outcomes.extend(more);
        blessed = written;
    }
    TestRun {
        sources,
        warnings,
        example_warnings,
        result: Ok(outcomes),
        blessed,
    }
}

/// What a program that panicked ends with, compiled or interpreted, as in
/// Rust: anything else that fails ends with 1 (docs/44-runs-and-holes.md).
const PANICKED: i32 = 101;

/// `test_files`, compiled: checks the program, writes one C program that
/// runs any of its tests (`cgen::emit_tests`), compiles it with the C
/// compiler, and runs it once for each test whose name has `filter` in
/// it, in order, as a process of its own: from nothing, with no input,
/// its output thrown away, and with nothing shared (docs/44-runs-and-holes.md).
/// Its status says how it went: 0 passed, 101 panicked, and anything
/// else failed some other way. What it wrote where errors go is why it
/// failed, as the interpreter would say it. Then a library's examples, each
/// compiled on its own (docs/144-examples.md). Then, if the program has a
/// transcript, it builds the program as `t build` does, and runs it as
/// each run whose name has `filter` in it says (docs/132-transcripts.md).
/// A `release` build leaves out the checks of what the checker proved
/// (`cgen::Options::release`).
pub fn test_native(
    path: &Path,
    src: &str,
    read: SyncRead,
    filter: Option<&str>,
    release: bool,
) -> Result<TestRun, cgen::CompileError> {
    let Checked {
        sources,
        warnings,
        info,
        result,
    } = check_files(path, src, read);
    let options = cgen::Options {
        lines: true,
        target: Target::Hosted,
        release,
    };
    let (program, linked, ptx, not_runnable) = match result {
        Ok(program) => {
            let not_runnable = cant_run(&program, &sources);
            let exe = program.lower();
            match gpu::ptx(&program, &exe, &sources, options) {
                Ok(ptx) => (exe, links(&program), ptx, not_runnable),
                Err(e) => {
                    return Ok(TestRun {
                        sources,
                        warnings,
                        example_warnings: Vec::new(),
                        result: Err(e),
                        blessed: None,
                    });
                }
            }
        }
        Err(e) => {
            return Ok(TestRun {
                sources,
                warnings,
                example_warnings: Vec::new(),
                result: Err(e),
                blessed: None,
            });
        }
    };
    let tests: Vec<_> = (info.tests.iter())
        .filter(|t| filter.is_none_or(|f| t.symbol.contains(f)))
        .collect();
    let mut outcomes = Vec::new();
    if !tests.is_empty() {
        let symbols: Vec<String> = tests.iter().map(|t| t.symbol.clone()).collect();
        let c = cgen::emit_tests(&program, &sources, options, &symbols, &ptx);
        let c = cgen::ends_with_t(&c);
        let dir = scratch_dir("test").map_err(cgen::CompileError::Failed)?;
        let exe = dir.join("tests");
        let result = cgen::compile_linked(&c, &exe, Target::Hosted, &linked, &[]).map(|()| {
            (tests.iter().enumerate())
                .map(|(i, test)| TestOutcome {
                    name: test.symbol.clone(),
                    failure: run_test(&exe, i, test.span, test.panics),
                    ran: true,
                })
                .collect::<Vec<_>>()
        });
        let _ = std::fs::remove_dir_all(&dir);
        outcomes = result?;
    }
    let how = examples::How::Compiled { release };
    let (examples, example_warnings) = run_examples(path, src, read, &sources, filter, how);
    outcomes.extend(examples);
    let mut blessed = None;
    if let Some((at, transcript)) = transcript_of(path) {
        let dir = program_dir(path);
        let scratch = scratch_dir("runs").map_err(cgen::CompileError::Failed)?;
        // Built, and so run, only if there's something to run.
        let mut built: Option<Result<PathBuf, cgen::CompileError>> = None;
        let mut run = |command: &runs::Command, input: Option<&Path>| {
            let exe = built.get_or_insert_with(|| {
                let shown = sources.seen_from(&dir);
                let c = cgen::ends_with_t(&cgen::emit(&program, &shown, options, &ptx));
                let stem = path.file_stem().map_or("main".into(), |s| s.to_owned());
                let exe = scratch.join(stem);
                cgen::compile_linked(&c, &exe, Target::Hosted, &linked, &[]).map(|()| exe)
            });
            match exe {
                Ok(exe) => run_built(exe, command, input, &dir, &scratch),
                Err(e) => Err(format!("error: {e}")),
            }
        };
        let (more, written) = run_transcript(&at, transcript, &dir, filter, not_runnable, &mut run);
        let _ = std::fs::remove_dir_all(&scratch);
        if let Some(Err(e)) = built {
            return Err(e);
        }
        outcomes.extend(more);
        blessed = written;
    }
    Ok(TestRun {
        sources,
        warnings,
        example_warnings,
        result: Ok(outcomes),
        blessed,
    })
}

/// Runs the built program `exe` as `command` says, reading `input` or
/// nothing, in directory `dir`, with what it writes, where errors go too,
/// in a file in `scratch`: how it ended.
fn run_built(
    exe: &Path,
    command: &runs::Command,
    input: Option<&Path>,
    dir: &Path,
    scratch: &Path,
) -> Result<runs::Ended, String> {
    let stdin = match input {
        None => std::process::Stdio::null(),
        Some(f) => match std::fs::File::open(f) {
            Ok(file) => file.into(),
            Err(e) => return Err(format!("cannot read `{}`: {e}", f.display())),
        },
    };
    let printed = scratch.join("printed");
    let couldnt = |e: std::io::Error| format!("couldn't be run: {e}");
    let out = std::fs::File::create(&printed).map_err(couldnt)?;
    let err = out.try_clone().map_err(couldnt)?;
    let mut run = std::process::Command::new(exe);
    run.args(&command.args)
        .current_dir(dir)
        .stdin(stdin)
        .stdout(out)
        .stderr(err);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::arg0(&mut run, &command.name);
    let status = run.status().map_err(couldnt)?;
    let printed = std::fs::read(&printed).map_err(couldnt)?;
    let status = match status.code() {
        Some(code) => runs::Status::Exit(code),
        None => {
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                runs::Status::Signal(status.signal().unwrap_or(0))
            }
            #[cfg(not(unix))]
            runs::Status::Exit(1)
        }
    };
    Ok(runs::Ended { printed, status })
}

/// Runs the `i`th test of the compiled tests `exe`, whose name is at
/// `span`, and which passes only by panicking if `panics`, and says why it
/// failed, if it did.
fn run_test(exe: &Path, i: usize, span: error::Span, panics: bool) -> Option<Failure> {
    let output = std::process::Command::new(exe)
        .arg(i.to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .output();
    let output = match output {
        Ok(output) => output,
        Err(e) => return Some(Failure::Said(format!("couldn't be run: {e}"))),
    };
    let said = String::from_utf8_lossy(&output.stderr)
        .trim_end()
        .to_string();
    let code = output.status.code();
    match (code, panics) {
        (Some(101), true) => None,
        (Some(0), false) => None,
        (Some(0), true) => Some(Failure::Error(Error::runtime(
            span,
            "didn't panic, which this test passes only by doing",
        ))),
        // `main`'s error, reported as `t run` reports it.
        (Some(1), _) if said.starts_with("error: ") => {
            let why = said.strip_prefix("error: ").unwrap_or(&said);
            Some(Failure::Error(Error::runtime(
                span,
                format!("gave back an error: {why}"),
            )))
        }
        _ if !said.is_empty() => Some(Failure::Said(said)),
        _ => Some(Failure::Said(format!("ended with {}", output.status))),
    }
}

/// A new directory of its own in the system's for temporary files, named
/// for `what` it's for: whoever makes it removes it, if it's to go. The
/// system's can be shared by other users, who can tell what a process
/// would name its own: so it's one that wasn't there, and only its user
/// can write in it, as `t` runs what it writes there.
pub fn scratch_dir(what: &str) -> Result<PathBuf, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    loop {
        let dir = std::env::temp_dir().join(format!(
            "t-lang-{what}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut new = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
        match new.create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("cannot make `{}`: {e}", dir.display())),
        }
    }
}

/// The stack a thread that reads and checks programs runs on, `t`'s own
/// and each that checks bodies (`check::parallel`): both go into a program
/// as deep as it nests, `(((1)))`, or as a sum has terms, `1 + 2 + 3`. A
/// main thread's is 8 MiB on Linux, and 1 on Windows, where 222 terms were
/// too many. It's only reserved, as the interpreter's is.
pub const CHECK_STACK_SIZE: usize = 64 << 20;

/// The stack each thread of the interpreter's runs on (see `on_big_stack`).
pub(crate) const INTERP_STACK_SIZE: usize = 1024 * 1024 * 1024;

/// `f`'s result, worked out on a thread of its own with a big stack: the
/// interpreter recurses several times per nested call, so give it enough
/// to reach `MAX_CALL_DEPTH` even in debug builds, where frames are huge.
/// It's only reserved address space; untouched pages cost nothing.
fn on_big_stack<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> R {
    std::thread::Builder::new()
        .stack_size(INTERP_STACK_SIZE)
        .spawn(f)
        .expect("failed to spawn interpreter thread")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// The lines of `bytes`, without their line breaks: the last needn't end in
/// one. Bytes that aren't UTF-8 are shown as `\u{FFFD}`.
fn lines(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_suffix('\n').unwrap_or(&text);
    match text.is_empty() && bytes.is_empty() {
        true => Vec::new(),
        false => text.split('\n').map(str::to_string).collect(),
    }
}

/// The process's own streams, for a program `t` runs, and the arguments
/// and environment it's given. Output is buffered, and written out before
/// each read of input, so that a prompt is seen before it's answered, and
/// before anything is written where errors go.
struct Process {
    input: std::io::BufReader<std::io::Stdin>,
    out: std::io::BufWriter<std::io::Stdout>,
    err: std::io::Stderr,
    args: Vec<String>,
    env: Vec<(String, String)>,
    /// What's wrong with the arguments or the environment, if one isn't
    /// UTF-8.
    not_unicode: Option<String>,
    files: Files,
}

/// The files a program `t` runs has open to be read, by number, each
/// through a buffer, as a compiled program's are, `None` once closed; and
/// the directory a path that isn't absolute is from, if not the process's.
#[derive(Default)]
struct Files {
    dir: Option<PathBuf>,
    open: Vec<Option<std::io::BufReader<std::fs::File>>>,
}

impl Files {
    /// Where `path` is: from `dir`, if it's given.
    fn at(&self, path: &str) -> PathBuf {
        match &self.dir {
            Some(dir) => dir.join(path),
            None => PathBuf::from(path),
        }
    }

    fn open(&mut self, path: &str) -> std::io::Result<usize> {
        let file = std::fs::File::open(self.at(path))?;
        self.open.push(Some(std::io::BufReader::new(file)));
        Ok(self.open.len() - 1)
    }

    fn read(&mut self, file: usize, buf: &mut [u8]) -> std::io::Result<usize> {
        use std::io::Read;
        match self.open.get_mut(file) {
            Some(Some(f)) => loop {
                match f.read(buf) {
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    r => break r,
                }
            },
            _ => panic!("a read of file {file}, which isn't open"),
        }
    }

    fn close(&mut self, file: usize) {
        match self.open.get_mut(file) {
            Some(f @ Some(_)) => *f = None,
            _ => panic!("file {file} closed, which isn't open"),
        }
    }

    fn write(&self, path: &str, bytes: &[u8], append: bool) -> std::io::Result<()> {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(self.at(path))?;
        file.write_all(bytes)
    }

    fn remove(&self, path: &str) -> std::io::Result<()> {
        std::fs::remove_file(self.at(path))
    }

    fn read_dir(&self, path: &str) -> std::io::Result<interp::Listing> {
        interp::os_read_dir(&self.at(path))
    }

    fn metadata(&self, path: &str, follow: bool) -> std::io::Result<(u8, u64)> {
        interp::os_metadata(&self.at(path), follow)
    }

    fn count(&self) -> usize {
        self.open.iter().filter(|f| f.is_some()).count()
    }
}

/// The interpreter's raw mode, as the compiled runtime's `t_raw_*`
/// (src/cgen/hosted.h): the terminal as it was, and whether it's in raw
/// mode now, which a signal's handler reads (lemma T4 of
/// docs/49-time-entropy-terminal.md).
#[cfg(unix)]
mod raw {
    use std::sync::atomic::{AtomicBool, Ordering};

    static ON: AtomicBool = AtomicBool::new(false);
    static mut SAVED: std::mem::MaybeUninit<libc::termios> = std::mem::MaybeUninit::uninit();

    /// Is the terminal in raw mode?
    pub fn on() -> bool {
        ON.load(Ordering::SeqCst)
    }

    /// Puts the terminal back, if it's in raw mode. Async-signal-safe.
    pub fn restore() {
        if ON.swap(false, Ordering::SeqCst) {
            // SAFETY: `SAVED` was written before `ON` was set, and isn't
            // written again until it's clear.
            unsafe { libc::tcsetattr(0, libc::TCSANOW, (&raw const SAVED).cast()) };
        }
    }

    extern "C" fn on_signal(sig: libc::c_int) {
        restore();
        // SAFETY: both are async-signal-safe.
        unsafe {
            libc::signal(sig, libc::SIG_DFL);
            libc::raise(sig);
        }
    }

    /// Puts the terminal in raw mode, as `t_raw_enter` does.
    pub fn enter() -> std::io::Result<()> {
        // SAFETY: plain calls on file descriptor 0 with valid pointers;
        // only the one holding the one `Stdin` gets here, so `SAVED` isn't
        // being read (`ON` is clear).
        unsafe {
            let mut t = std::mem::MaybeUninit::<libc::termios>::uninit();
            if libc::tcgetattr(0, t.as_mut_ptr()) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            let mut t = t.assume_init();
            (&raw mut SAVED).cast::<libc::termios>().write(t);
            t.c_iflag &= !(libc::BRKINT | libc::ICRNL | libc::INPCK | libc::ISTRIP | libc::IXON);
            t.c_lflag &= !(libc::ECHO | libc::ICANON | libc::IEXTEN | libc::ISIG);
            t.c_cflag = (t.c_cflag & !libc::CSIZE) | libc::CS8;
            t.c_cc[libc::VMIN] = 1;
            t.c_cc[libc::VTIME] = 0;
            static HANDLED: AtomicBool = AtomicBool::new(false);
            if !HANDLED.swap(true, Ordering::SeqCst) {
                for sig in [libc::SIGHUP, libc::SIGINT, libc::SIGQUIT, libc::SIGTERM] {
                    let mut old: libc::sigaction = std::mem::zeroed();
                    if libc::sigaction(sig, std::ptr::null(), &mut old) == 0
                        && old.sa_sigaction == libc::SIG_DFL
                    {
                        let mut sa: libc::sigaction = std::mem::zeroed();
                        sa.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as usize;
                        libc::sigemptyset(&mut sa.sa_mask);
                        libc::sigaction(sig, &sa, std::ptr::null_mut());
                    }
                }
            }
            ON.store(true, Ordering::SeqCst);
            if libc::tcsetattr(0, libc::TCSANOW, &t) != 0 {
                let e = std::io::Error::last_os_error();
                ON.store(false, Ordering::SeqCst);
                return Err(e);
            }
        }
        Ok(())
    }

    /// Waits until file descriptor 0 has input, or `deadline`, by
    /// `interp::monotonic_now`: whether it has. It looks once even if
    /// `deadline` was past from the start, as `t_stdin_wait` does.
    pub fn wait(deadline: u64) -> std::io::Result<bool> {
        loop {
            let left = deadline.saturating_sub(crate::interp::monotonic_now());
            let ms = left.div_ceil(1_000_000).min(i32::MAX as u64) as i32;
            let mut p = libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one valid `pollfd`.
            match unsafe { libc::poll(&mut p, 1, ms) } {
                r if r > 0 => return Ok(true),
                0 if ms == 0 => return Ok(false),
                0 => {}
                _ => {
                    let e = std::io::Error::last_os_error();
                    if e.kind() != std::io::ErrorKind::Interrupted {
                        return Err(e);
                    }
                }
            }
        }
    }

    /// The size of terminal `fd`: its columns and rows.
    pub fn size(fd: libc::c_int) -> std::io::Result<(u16, u16)> {
        // SAFETY: `TIOCGWINSZ` writes one `winsize`.
        unsafe {
            let mut w: libc::winsize = std::mem::zeroed();
            if libc::ioctl(fd, libc::TIOCGWINSZ, &mut w) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok((w.ws_col, w.ws_row))
        }
    }
}

/// However the interpreter's run ends, the terminal is put back.
impl Drop for Process {
    fn drop(&mut self) {
        #[cfg(unix)]
        raw::restore();
    }
}

impl Process {
    /// The process's streams and environment, and arguments `args` after
    /// the program's name `program`.
    fn new(program: std::ffi::OsString, args: Vec<std::ffi::OsString>) -> Process {
        let mut not_unicode = None;
        let mut text = |s: std::ffi::OsString, what: &dyn Fn() -> String| match s.into_string() {
            Ok(s) => s,
            Err(s) => {
                not_unicode.get_or_insert_with(what);
                s.to_string_lossy().into_owned()
            }
        };
        let program = text(program, &|| "the program's name isn't UTF-8".to_string());
        let args: Vec<String> = std::iter::once(program)
            .chain(
                (args.into_iter().enumerate())
                    .map(|(i, a)| text(a, &|| format!("argument {i} isn't UTF-8"))),
            )
            .collect();
        let env = environment(&mut not_unicode);
        Process {
            input: std::io::BufReader::new(std::io::stdin()),
            out: std::io::BufWriter::new(std::io::stdout()),
            err: std::io::stderr(),
            args,
            env,
            not_unicode,
            files: Files::default(),
        }
    }
}

/// The process's environment, each name with its value; and in
/// `not_unicode`, if it isn't said already, the first that isn't UTF-8.
fn environment(not_unicode: &mut Option<String>) -> Vec<(String, String)> {
    std::env::vars_os()
        .map(|(name, value)| {
            let shown = name.to_string_lossy().into_owned();
            let mut text = |s: std::ffi::OsString| match s.into_string() {
                Ok(s) => s,
                Err(s) => {
                    not_unicode.get_or_insert_with(|| {
                        format!("environment variable `{shown}` isn't UTF-8")
                    });
                    s.to_string_lossy().into_owned()
                }
            };
            (text(name), text(value))
        })
        .collect()
}

/// The streams of a run of a transcript (docs/132-transcripts.md): its
/// input read from a file, or ended; what it writes, where errors go too,
/// kept in the order it's written; none a terminal; the files of the
/// program's directory, and the process's environment.
struct Fixture {
    input: std::io::Cursor<Vec<u8>>,
    printed: Vec<u8>,
    args: Vec<String>,
    env: Vec<(String, String)>,
    not_unicode: Option<String>,
    files: Files,
}

impl Fixture {
    /// For a run of `command`, reading `input`, in directory `dir`.
    fn new(command: &runs::Command, input: Vec<u8>, dir: &Path) -> Fixture {
        let mut not_unicode = None;
        let env = environment(&mut not_unicode);
        Fixture {
            input: std::io::Cursor::new(input),
            printed: Vec::new(),
            args: std::iter::once(&command.name)
                .chain(&command.args)
                .cloned()
                .collect(),
            env,
            not_unicode,
            files: Files {
                dir: Some(dir.to_owned()),
                open: Vec::new(),
            },
        }
    }
}

impl interp::Terminal for Fixture {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        std::io::Read::read(&mut self.input, buf)
    }

    fn write(&mut self, _err: bool, buf: &[u8]) -> std::io::Result<()> {
        self.printed.extend_from_slice(buf);
        Ok(())
    }

    fn flush(&mut self, _err: bool) -> std::io::Result<()> {
        Ok(())
    }

    fn is_terminal(&self, _stream: Option<bool>) -> bool {
        false
    }

    fn args(&self) -> &[String] {
        &self.args
    }

    fn env(&self) -> &[(String, String)] {
        &self.env
    }

    fn not_unicode(&self) -> Option<&str> {
        self.not_unicode.as_deref()
    }

    fn open(&mut self, path: &str) -> std::io::Result<usize> {
        self.files.open(path)
    }

    fn read_file(&mut self, file: usize, buf: &mut [u8]) -> std::io::Result<usize> {
        self.files.read(file, buf)
    }

    fn close(&mut self, file: usize) {
        self.files.close(file)
    }

    fn write_file(&mut self, path: &str, bytes: &[u8], append: bool) -> std::io::Result<()> {
        self.files.write(path, bytes, append)
    }

    fn remove(&mut self, path: &str) -> std::io::Result<()> {
        self.files.remove(path)
    }

    fn files_open(&self) -> usize {
        self.files.count()
    }

    fn read_dir(&mut self, path: &str) -> std::io::Result<interp::Listing> {
        self.files.read_dir(path)
    }

    fn metadata(&mut self, path: &str, follow: bool) -> std::io::Result<(u8, u64)> {
        self.files.metadata(path, follow)
    }
}

impl interp::Terminal for Process {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        use std::io::{Read, Write};
        self.out.flush()?;
        self.input.read(buf)
    }

    fn write(&mut self, err: bool, buf: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        match err {
            false => self.out.write_all(buf),
            // Whether the output can still be written or not, errors can.
            true => {
                let _ = self.out.flush();
                self.err.write_all(buf)
            }
        }
    }

    fn flush(&mut self, err: bool) -> std::io::Result<()> {
        use std::io::Write;
        match err {
            false => self.out.flush(),
            true => self.err.flush(),
        }
    }

    fn is_terminal(&self, stream: Option<bool>) -> bool {
        use std::io::IsTerminal;
        match stream {
            None => std::io::stdin().is_terminal(),
            Some(false) => std::io::stdout().is_terminal(),
            Some(true) => std::io::stderr().is_terminal(),
        }
    }

    fn args(&self) -> &[String] {
        &self.args
    }

    fn env(&self) -> &[(String, String)] {
        &self.env
    }

    fn not_unicode(&self) -> Option<&str> {
        self.not_unicode.as_deref()
    }

    fn open(&mut self, path: &str) -> std::io::Result<usize> {
        self.files.open(path)
    }

    fn read_file(&mut self, file: usize, buf: &mut [u8]) -> std::io::Result<usize> {
        self.files.read(file, buf)
    }

    fn close(&mut self, file: usize) {
        self.files.close(file)
    }

    fn write_file(&mut self, path: &str, bytes: &[u8], append: bool) -> std::io::Result<()> {
        self.files.write(path, bytes, append)
    }

    fn remove(&mut self, path: &str) -> std::io::Result<()> {
        self.files.remove(path)
    }

    fn files_open(&self) -> usize {
        self.files.count()
    }

    fn read_dir(&mut self, path: &str) -> std::io::Result<interp::Listing> {
        self.files.read_dir(path)
    }

    fn metadata(&mut self, path: &str, follow: bool) -> std::io::Result<(u8, u64)> {
        self.files.metadata(path, follow)
    }

    #[cfg(unix)]
    fn raw_enter(&mut self) -> std::io::Result<()> {
        raw::enter()
    }

    #[cfg(unix)]
    fn raw_leave(&mut self) {
        raw::restore()
    }

    #[cfg(unix)]
    fn raw_on(&self) -> bool {
        raw::on()
    }

    #[cfg(unix)]
    fn wait(&mut self, deadline: u64) -> std::io::Result<bool> {
        use std::io::Write;
        self.out.flush()?;
        if !self.input.buffer().is_empty() {
            return Ok(true);
        }
        raw::wait(deadline)
    }

    #[cfg(unix)]
    fn size(&self, err: bool) -> std::io::Result<(u16, u16)> {
        raw::size(if err { 2 } else { 1 })
    }
}
