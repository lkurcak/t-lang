//! The examples in a library's doc comments, which `t test` checks and runs.
//!
//! A code block in the doc comment of anything a library exports is an
//! example, unless its fence says that it's something else, as ```` ```text ````
//! does. Each is a program of its own that depends on the library: so it's
//! checked as a user's would be, and what works in it works for them. See
//! docs/144-examples.md.

use crate::api::Docs;
use crate::ast::DocComment;
use crate::error::{Error, Lint, Span};
use crate::load::{self, Read};
use crate::source::Sources;
use crate::{Checked, Failure, Target, cgen, check, interp};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// An example, as it's written.
#[derive(Debug, Clone)]
pub struct Example {
    /// Where it is, and what it's an example of:
    /// `shapes/lib.t:14: shapes::Side::new`.
    pub name: String,
    /// The code, without what makes each line of it a comment's.
    pub code: String,
    /// Where each line of the code is in the file's text.
    lines: Vec<usize>,
    /// The file it's in, and its text.
    file: (PathBuf, String),
    /// The library it's in, by its first file, and what the example calls
    /// it: none for one built in.
    library: Option<(PathBuf, String)>,
    /// The error of a word after its fence that means nothing here,
    /// `no_run`, with where it is in the file's text.
    foreign: Option<Error>,
}

/// How to run them: compiled, as a `release` build or not, or in the
/// interpreter, which checks everything the checker proved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Compiled { release: bool },
    Interpreted,
}

/// How one went.
#[derive(Debug, Clone)]
pub struct Went {
    /// Why it failed, as it's shown, or nothing if it didn't.
    pub failure: Option<String>,
    /// Its warnings, as they're shown.
    pub warnings: Vec<String>,
    /// Was it run? One whose `main` takes something, the `Os`, is only
    /// checked, and so is one of items alone.
    pub ran: bool,
}

/// How many are checked and run at once, at most: each has a checker of its
/// own, whose memory adds up.
const AT_ONCE: usize = 8;

/// The words rustdoc has after a fence, which mean nothing here.
const RUSTDOC: [&str; 5] = [
    "ignore",
    "no_run",
    "should_panic",
    "compile_fail",
    "standalone_crate",
];

/// The examples of what the libraries built in export.
pub fn of_libraries() -> Vec<Example> {
    of(&Docs::of_libraries(), None)
}

/// The examples of what the library that starts at `path`, whose text is
/// `src`, exports.
pub fn of_library(path: &Path, src: &str, read: Read) -> (Sources, Result<Vec<Example>, Error>) {
    let (sources, docs) = Docs::of_program(path, src, read);
    (sources, docs.map(|docs| of(&docs, Some(path))))
}

fn of(docs: &Docs, library: Option<&Path>) -> Vec<Example> {
    let library = library.map(|path| (path.to_owned(), docs.library_name()));
    let mut found: Vec<(usize, Example)> = (docs.comments().into_iter())
        .flat_map(|(of, doc)| in_comment(&docs.sources, &library, &of, doc))
        .collect();
    found.sort_by_key(|&(at, _)| at);
    found.into_iter().map(|(_, example)| example).collect()
}

/// The examples in `doc`, the doc comment of `of`, each with where it is in
/// `sources`.
fn in_comment(
    sources: &Sources,
    library: &Option<(PathBuf, String)>,
    of: &str,
    doc: &DocComment,
) -> Vec<(usize, Example)> {
    let markdown = doc.markdown();
    let lines: Vec<&str> = markdown.split('\n').collect();
    let mut found = Vec::new();
    for block in blocks(&lines) {
        let words = &block.words;
        let rustdoc = |w: &str| RUSTDOC.contains(&w) || w.starts_with("edition");
        if !is_t(words) && !words.first().is_some_and(|w| rustdoc(w)) {
            continue;
        }
        let at = block.lines.start;
        let (file, fence) = sources.local(doc.lines[at].span);
        let (mut code, mut starts, mut end) = (String::new(), Vec::new(), fence.end);
        for (line, written) in lines[block.code()].iter().zip(&doc.lines[block.code()]) {
            // As far in as the fence is, as in a list.
            let spaces = line.len() - line.trim_start().len();
            let line = &line[spaces.min(block.indent)..];
            end = sources.local(written.span).1.end;
            starts.push(end - line.len());
            code += line;
            code.push('\n');
        }
        // Where the code ends, after its last line break.
        starts.push(end);
        let text = sources.src(file);
        let number = text[..fence.start].matches('\n').count() + 1;
        // What isn't T says so first, so any other word is of nothing.
        let foreign = words.iter().find(|w| !is_t(&[w])).map(|w| {
            let within = w.as_ptr() as usize - lines[at].as_ptr() as usize;
            let start = fence.end - lines[at].len() + within;
            Error::syntax(
                Span::new(start, start + w.len()),
                format!(
                    "`{w}` means nothing here: an example whose `main` takes the `Os` is \
                     checked and not run, and what isn't one starts with ```` ```text ````"
                ),
            )
        });
        let example = Example {
            name: format!("{}:{number}: {of}", sources.shown(file)),
            code,
            lines: starts,
            file: (file.path.clone(), text.to_string()),
            library: library.clone(),
            foreign,
        };
        found.push((doc.lines[at].span.start, example));
    }
    found
}

/// A block of code in Markdown, between fences.
pub(crate) struct Block<'a> {
    /// Its lines, the fences' too.
    pub lines: Range<usize>,
    /// Does a fence end it, and not the text?
    closed: bool,
    /// How far in its first fence is.
    indent: usize,
    /// What's after its first fence: `text`.
    words: Vec<&'a str>,
}

impl Block<'_> {
    /// The lines of its code.
    fn code(&self) -> Range<usize> {
        self.lines.start + 1..self.lines.end - usize::from(self.closed)
    }
}

/// The blocks of code in Markdown of `lines`. As CommonMark has it, a fence
/// is three backticks or more, and what ends a block is one with as many as
/// what started it, or more, and nothing after them.
pub(crate) fn blocks<'a>(lines: &[&'a str]) -> Vec<Block<'a>> {
    let fence = |line: &'a str| {
        let at = line.trim_start();
        let words = at.trim_start_matches('`');
        let ticks = at.len() - words.len();
        (ticks >= 3 && !words.contains('`')).then_some((line.len() - at.len(), ticks, words))
    };
    let mut found = Vec::new();
    let mut next = 0;
    while next < lines.len() {
        let start = next;
        next += 1;
        let Some((indent, ticks, words)) = fence(lines[start]) else {
            continue;
        };
        let ends = |line: &&'a str| {
            fence(line).is_some_and(|(_, n, words)| n >= ticks && words.trim().is_empty())
        };
        let end = lines[next..].iter().position(ends);
        next = end.map_or(lines.len(), |n| next + n + 1);
        found.push(Block {
            lines: start..next,
            closed: end.is_some(),
            indent,
            words: (words.split(|c: char| c == ',' || c.is_whitespace()))
                .filter(|w| !w.is_empty())
                .collect(),
        });
    }
    found
}

/// `doc`, in Markdown, with `lang` after the first fence of each block of
/// T's, whatever is there: what shows it colors its code by that.
pub(crate) fn fences_as(doc: &str, lang: &str) -> String {
    let lines: Vec<&str> = doc.split('\n').collect();
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    for block in blocks(&lines).iter().filter(|b| is_t(&b.words)) {
        let fence = &mut out[block.lines.start];
        fence.truncate(fence.trim_end_matches(|c| c != '`').len());
        fence.push_str(lang);
    }
    out.join("\n")
}

/// Is a code block with `words` after its fence T: with none, or with the word
/// that T's own docs have there, as what shows them colors it as Rust?
fn is_t(words: &[&str]) -> bool {
    words.first().is_none_or(|w| ["t", "rust"].contains(w))
}

/// Checks each of `examples`, reading files with `read`, and runs it as
/// `how` says, some at once: how each went, in order.
pub fn run(
    examples: &[&Example],
    read: &(dyn Fn(&Path) -> std::io::Result<String> + Sync),
    how: How,
) -> Vec<Went> {
    let went: Vec<Mutex<Option<Went>>> = examples.iter().map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let work = || {
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(example) = examples.get(i) else {
                return;
            };
            *went[i].lock().expect("never poisoned") = Some(example.run(read, how));
        }
    };
    std::thread::scope(|s| {
        for _ in 0..cores.min(AT_ONCE).min(examples.len()) {
            (std::thread::Builder::new().stack_size(crate::INTERP_STACK_SIZE))
                .spawn_scoped(s, work)
                .expect("failed to start a thread");
        }
    });
    (went.into_iter())
        .map(|w| {
            w.into_inner()
                .expect("never poisoned")
                .expect("each was run")
        })
        .collect()
}

impl Example {
    /// It checked, as the program it is, and lowered; and whether there's
    /// anything to run.
    fn check(&self, read: Read) -> (Checked, bool) {
        let (sources, loaded) = load::load_example(
            &load::Example {
                library: (self.library.as_ref()).map(|(path, name)| (&**path, name.as_str())),
                file: (&self.file.0, &self.file.1),
                code: &self.code,
                lines: &self.lines,
            },
            read,
        );
        let runs = loaded.as_ref().is_ok_and(|&(_, runs)| runs);
        let program = loaded.map(|(program, _)| program);
        let mut checked = crate::check_loaded(sources, program, check::LibraryBodies::Reached);
        // Its library's `t.toml`, beside it, has warnings of its own, and an
        // example may well show what nothing in it uses.
        let here = checked.sources.first().span();
        (checked.warnings)
            .retain(|w| here.contains(w.span.start) && !matches!(w.lint, Lint::DeadCode));
        (checked, runs)
    }

    /// Would rustdoc hide the line that's at `at` in the file's text, `# use
    /// a::b;`? An error there is of that, and not of a line of a string.
    fn is_hidden(&self, at: usize) -> bool {
        let line = self.lines.partition_point(|&start| start <= at);
        let line = line.checked_sub(1).and_then(|n| self.code.lines().nth(n));
        line.is_some_and(|l| l.trim_start().starts_with("# "))
    }

    fn run(&self, read: Read, how: How) -> Went {
        let mut went = Went {
            failure: None,
            warnings: Vec::new(),
            ran: false,
        };
        if let Some(e) = &self.foreign {
            let sources = Sources::single(&self.file.0, &self.file.1);
            went.failure = Some(e.render_in(&sources));
            return went;
        }
        let (checked, runs) = self.check(read);
        let sources = checked.sources;
        went.warnings = crate::error::Warning::render_all_in(&checked.warnings, &sources);
        let failure = match checked.result {
            Err(mut e) => {
                if self.is_hidden(sources.local(e.span).1.start) {
                    e.message = "no line of an example is hidden, as whoever reads it needs them \
                                 all: without its `#`, this one is shown"
                        .to_string();
                }
                Some(e.render_in(&sources))
            }
            Ok(_) if !runs => None,
            Ok(program) => {
                went.ran = true;
                let start = program.program().mods[crate::ast::ROOT].span.start;
                let failed = match how {
                    How::Interpreted => interpreted(&program.lower(), Span::new(start, start)),
                    How::Compiled { release } => compiled(&program, &sources, release, start),
                };
                failed.map(|f| f.render_in(&sources))
            }
        };
        went.failure = failure;
        went
    }
}

/// Runs an example's `main` in the interpreter: why it failed, if it did,
/// said as of a compiled one.
fn interpreted(exe: &crate::mono::Executable, at: Span) -> Option<Failure> {
    let mut term = interp::Captured::default();
    let status = match interp::run_entry(exe, "main", &mut term).result {
        Err(e) => return Some(Failure::Error(e)),
        Ok(v) => crate::status_of(&v),
    };
    let said = crate::lines(&term.err).join("\n");
    match (status, said.strip_prefix("error: ")) {
        (0, _) => None,
        (_, Some(why)) => {
            let why = format!("gave back an error: {why}");
            Some(Failure::Error(Error::runtime(at, why)))
        }
        (status, None) => Some(Failure::Said(format!("ended with exit status: {status}"))),
    }
}

/// Compiles an example and runs it: why it failed, if it did.
fn compiled(
    program: &crate::CheckedProgram,
    sources: &Sources,
    release: bool,
    start: usize,
) -> Option<Failure> {
    let options = cgen::Options {
        lines: true,
        target: Target::Hosted,
        release,
    };
    let c = match crate::c_of(program, &program.lower(), sources, options) {
        Ok(c) => c,
        Err(e) => return Some(Failure::Error(e)),
    };
    let dir = match crate::scratch_dir("example") {
        Ok(dir) => dir,
        Err(e) => return Some(Failure::Said(format!("error: {e}"))),
    };
    let exe = dir.join("example");
    let linked = crate::links(program);
    let failure = match cgen::compile_linked(&c, &exe, Target::Hosted, &linked, &[]) {
        Ok(()) => crate::run_test(&exe, 0, Span::new(start, start), false),
        Err(e) => Some(Failure::Said(format!("error: {e}"))),
    };
    let _ = std::fs::remove_dir_all(&dir);
    failure
}
