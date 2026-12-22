//! The T code in `README.md`, `docs/*.md` and the book, `book/*.md`: every
//! ```` ```rust ```` block must parse and be formatted as `t fmt` would, and
//! a whole program (one with a `fn main`) must check and run, doing what its
//! comments say, as in `tests/t` (`// expect:`, `// error:`, `// warning:`;
//! see `shared/expect.rs`). A block of items with no `fn main` must check,
//! with an empty one added: it's part of a program, so that its items aren't
//! used is no warning, but any other must be in a `// warning:` comment.
//! It isn't run, as there's nothing to run.
//!
//! Words after `rust`, separated by commas, say what else a block is.
//! GitHub only reads the first word, so they don't change how it shows.
//!
//! - `fragment`: statements, maybe ending in an expression, as in a
//!   function body. Checked as the body of a `fn main`, but not run: it may
//!   use names from elsewhere.
//! - `error`: a program shown for the error it gets. It must fail with the
//!   error in its `// error:` comment. An empty `fn main() {}` is added if
//!   it has none, so a lone function can show its error.
//! - `unformatted`: laid out other than as `t fmt` would, on purpose, such
//!   as the input in docs/fmt.md.
//! - `module`: the items of a module's file, which name what's in the
//!   modules around it (`super::Point`): not checked, as those aren't
//!   there.
//!
//! Blocks in other languages, such as ```` ```text ````, aren't checked,
//! but for the book's, where what `t` is shown to say is what it says:
//!
//! - `file=powers.t`, on a block of any language: the block is that file, as
//!   the reader has it from there on. A later block of the same name is its
//!   next version. A `rust` one is parsed and formatted as any, and what it
//!   does is for the sessions to show.
//! - `file=words.t,part=main`: the block is a part of that file, some of
//!   its items, which a later block of the same part replaces. The file is
//!   then its parts as last shown, in the order each first was, with `main`
//!   last and an empty line between them: so a chapter builds a program a
//!   function at a time, and a first try of one is all that's shown again.
//!   A whole listing after the parts must have each in it as last shown.
//! - A `text` block that starts with `$ ` is a session: each line that
//!   starts so is a command, which `sh` runs in a new directory holding the
//!   chapter's files, each as last shown before the session: what a reader
//!   who types along has by then. The lines under a command are what it
//!   prints, to its output and to where errors go, but for empty lines at
//!   its end, and a line of `...` stands for any lines. `t` is the one built
//!   with the test.
//! - `text,finished`: a session with the chapter's files as they are at its
//!   end, for what the program does, shown before it's built.
//! - Every file is in a session's directory, so no listing goes unchecked,
//!   and a message of `t`'s shown outside a session is refused, as nothing
//!   would say when it changed.

#[path = "shared/cores.rs"]
mod cores;
#[path = "shared/expect.rs"]
mod expect;

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use t_lang::error::{Lint, Warning};
use t_lang::fmt::format;

const MARKERS: [&str; 4] = ["fragment", "error", "unformatted", "module"];

struct Block {
    /// `docs/fmt.md:7`: where its opening fence is.
    name: String,
    path: String,
    /// The line its opening fence is on, counting from 1.
    line: usize,
    /// The first word after its fence: `rust`, `text`, `toml`.
    lang: String,
    markers: Vec<String>,
    /// Without the indentation of the fence, if it's inside a list item.
    code: String,
}

impl Block {
    fn is(&self, marker: &str) -> bool {
        self.markers.iter().any(|m| m == marker)
    }

    /// The file of its chapter's directory it's a version of, `powers.t` of
    /// `file=powers.t`.
    fn file(&self) -> Option<&str> {
        self.markers.iter().find_map(|m| m.strip_prefix("file="))
    }

    /// The part of its file it's a version of, `main` of `part=main`.
    fn part(&self) -> Option<&str> {
        self.markers.iter().find_map(|m| m.strip_prefix("part="))
    }

    /// A session: commands, each with what it prints.
    fn is_session(&self) -> bool {
        in_book(&self.path) && self.lang == "text" && self.code.starts_with("$ ")
    }

    /// A session of the finished program, with every file as last shown.
    fn is_finished(&self) -> bool {
        self.is_session() && self.is("finished")
    }
}

/// Is `path` a chapter of the book, whose blocks can be files and sessions?
fn in_book(path: &str) -> bool {
    path.starts_with("book/")
}

/// Every fenced block in `path`, of any language.
fn fenced(path: &str) -> Vec<Block> {
    let src = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
    fenced_in(path, &src)
}

/// Every fenced block in `src`, the text of `path`.
fn fenced_in(path: &str, src: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut lines = src.lines().enumerate();
    while let Some((i, line)) = lines.next() {
        let indent = line.len() - line.trim_start().len();
        let Some(info) = line.trim_start().strip_prefix("```") else {
            continue;
        };
        let mut words = info.split(',').map(str::trim);
        let lang = words.next().unwrap_or("").to_string();
        let markers: Vec<String> = words.map(String::from).collect();
        let mut code = String::new();
        for (_, line) in lines.by_ref() {
            if line.trim_start().starts_with("```") {
                break;
            }
            code.push_str(line.get(indent..).unwrap_or(""));
            code.push('\n');
        }
        out.push(Block {
            name: format!("{path}:{}", i + 1),
            path: path.to_string(),
            line: i + 1,
            lang,
            markers,
            code,
        });
    }
    out
}

/// Every ```` ```rust ```` block in `path`.
fn blocks(path: &str) -> Vec<Block> {
    let mut blocks = fenced(path);
    blocks.retain(|b| b.lang == "rust");
    blocks
}

/// `README.md`, every `docs/*.md`, and the book's pages, every `book/*.md`.
fn documents() -> Vec<String> {
    let mut docs = vec!["README.md".to_string()];
    for dir in ["docs", "book"] {
        let mut pages: Vec<String> = fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(dir))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".md"))
            .map(|name| format!("{dir}/{name}"))
            .collect();
        pages.sort();
        docs.extend(pages);
    }
    docs
}

/// A fragment as the body of `fn main`, indented as it would be there.
fn wrap(fragment: &str) -> String {
    let body: Vec<String> = fragment
        .lines()
        .map(|l| match l.is_empty() {
            true => String::new(),
            false => format!("    {l}"),
        })
        .collect();
    format!("fn main() {{\n{}\n}}\n", body.join("\n"))
}

/// The body of the `fn main` that `wrap` made, as it was before `wrap`.
fn unwrap(program: &str) -> Option<String> {
    // A lone expression goes on one line.
    if let Some(e) = program.strip_prefix("fn main() { ") {
        return Some(e.strip_suffix(" }\n")?.to_string() + "\n");
    }
    let body = program
        .strip_prefix("fn main() {\n")?
        .strip_suffix("\n}\n")?;
    let lines: Vec<&str> = body
        .lines()
        .map(|l| l.strip_prefix("    ").unwrap_or(l))
        .collect();
    Some(lines.join("\n") + "\n")
}

fn check(block: &Block) -> Result<(), String> {
    if block.lang != "rust" {
        return message_outside_a_session(block);
    }
    let of_file =
        |m: &str| in_book(&block.path) && (m.starts_with("file=") || m.starts_with("part="));
    if let Some(m) = (block.markers.iter()).find(|m| !MARKERS.contains(&m.as_str()) && !of_file(m))
    {
        return Err(format!("unknown marker `{m}`; known: {MARKERS:?}"));
    }
    if block.part().is_some() && block.file().is_none() {
        return Err("a `part=` is of a file: say which, with `file=`".to_string());
    }
    if block.file().is_some() && block.markers.iter().any(|m| !of_file(m)) {
        return Err("a file is what it is: only `part=` goes with `file=`".to_string());
    }
    let fragment = block.is("fragment");
    let src = match fragment {
        true => wrap(&block.code),
        false => block.code.clone(),
    };

    // Formatting parses it first.
    let formatted = match format(&src) {
        Ok(out) if fragment => unwrap(&out).ok_or_else(|| format!("formatted as\n{out}"))?,
        Ok(out) => out,
        Err(e) => return Err(e.render(&block.name, &src)),
    };
    let is_formatted = formatted == block.code;
    if is_formatted == block.is("unformatted") {
        return Err(match is_formatted {
            true => "is formatted, but marked `unformatted`".to_string(),
            false => format!(
                "isn't formatted:\n{}",
                t_lang::fmt::diff(&block.name, &block.code, &formatted)
            ),
        });
    }

    // A file of the book's: what it does, its sessions show.
    if block.file().is_some() {
        return Ok(());
    }

    // Run with blank lines before it, so errors point at the line in the
    // document.
    let lines_before = block.line - usize::from(fragment);
    let src = "\n".repeat(lines_before) + &src;
    let has_main = src.contains("fn main(");
    if block.is("error") {
        if expect::Expectations::of(&src).error.is_empty() {
            return Err("marked `error`, but has no `// error:` comment".to_string());
        }
        // After the code, so the error stays where it is.
        let src = match has_main {
            true => src,
            false => format!("{src}\nfn main() {{}}\n"),
        };
        expect::check(&block.path, &src)
    } else if has_main && !fragment {
        expect::check(&block.path, &src)
    } else if fragment || block.is("module") {
        Ok(())
    } else {
        items(&block.path, &src)
    }
}

/// Checks `src`, a block of items with no `fn main`, at `path`, as a
/// program with an empty one after them.
fn items(path: &str, src: &str) -> Result<(), String> {
    let src = format!("{src}\nfn main() {{}}\n");
    let checked = t_lang::check_files(Path::new(path), &src, &t_lang::no_files);
    if let Err(e) = &checked.result {
        return Err(format!("doesn't check\n{}", e.render_in(&checked.sources)));
    }
    let warnings: Vec<Warning> = (checked.warnings.into_iter())
        .filter(|w| w.lint != Lint::DeadCode)
        .collect();
    let said = Warning::render_all_in(&warnings, &checked.sources);
    let want = expect::Expectations::of(&src).warnings;
    let matches = said.len() == want.len()
        && (said.iter().zip(&want)).all(|(w, want)| expect::without_source(w).contains(want));
    match matches {
        true => Ok(()),
        false => Err(format!(
            "expected warnings {want:?}, got\n{}",
            said.join("\n\n")
        )),
    }
}

/// A message of `t`'s in a block of the book that no session prints: it's
/// refused, as nothing would say when `t` came to say something else.
fn message_outside_a_session(block: &Block) -> Result<(), String> {
    const STARTS: [&str; 5] = [
        "type error:",
        "syntax error:",
        "runtime error:",
        "error:",
        "warning:",
    ];
    if block.is("finished") && !block.is_session() {
        return Err(
            "`finished` is said of a session, a `text` block of the book's that starts \
                    with `$ `"
                .to_string(),
        );
    }
    let shown = in_book(&block.path) && block.lang == "text" && block.file().is_none();
    match STARTS.iter().find(|s| shown && block.code.starts_with(**s)) {
        Some(start) => Err(format!(
            "starts with `{start}`, a message no session prints: show it under the `$ t ..` \
             that says it"
        )),
        None => Ok(()),
    }
}

/// A session of the book's, and the files of its directory.
struct Session<'a> {
    block: &'a Block,
    /// Each file of the chapter shown before the session, by name, as last
    /// shown before it; or each file as last shown, if it's `finished`.
    files: Vec<(&'a str, String)>,
}

/// The blocks a file is made of, by where they are in `blocks`, once those
/// of `shown` have been read in order: a whole listing alone, or each part
/// as last shown, in the order each first was, but for `main`, which is
/// last, where a reader keeps it.
fn made_of(blocks: &[Block], shown: &[usize]) -> Vec<usize> {
    let mut parts: Vec<usize> = Vec::new();
    for &i in shown {
        match blocks[i].part() {
            None => parts = vec![i],
            Some(part) => match parts.iter_mut().find(|p| blocks[**p].part() == Some(part)) {
                Some(p) => *p = i,
                None => parts.push(i),
            },
        }
    }
    parts.sort_by_key(|i| blocks[*i].part() == Some("main"));
    parts
}

/// The sessions of a chapter, whose blocks are `blocks`, and what's wrong
/// with its files: a part that the whole listing after it doesn't have,
/// and a listing that no session has, and no whole listing that one has.
fn sessions(blocks: &[Block]) -> (Vec<Session<'_>>, Vec<String>) {
    let mut names: Vec<&str> = blocks.iter().filter_map(|b| b.file()).collect();
    names.sort();
    names.dedup();
    // The blocks of each file, in order.
    let of = |name: &str| -> Vec<usize> {
        let is = |i: &usize| blocks[*i].file() == Some(name);
        (0..blocks.len()).filter(is).collect()
    };
    let mut seen = vec![false; blocks.len()];
    let mut sessions = Vec::new();
    for (at, block) in blocks.iter().enumerate() {
        if !block.is_session() {
            continue;
        }
        let mut files = Vec::new();
        for name in &names {
            let mut shown = of(name);
            shown.retain(|i| *i < at || block.is_finished());
            if shown.is_empty() {
                continue;
            }
            let parts = made_of(blocks, &shown);
            parts.iter().for_each(|i| seen[*i] = true);
            let text: Vec<&str> = parts.iter().map(|i| blocks[*i].code.as_str()).collect();
            files.push((*name, text.join("\n")));
        }
        sessions.push(Session { block, files });
    }
    let mut wrong = Vec::new();
    for name in &names {
        let all = of(name);
        let Some((whole, parts)) = all.split_last() else {
            continue;
        };
        if blocks[*whole].part().is_some() {
            continue;
        }
        for part in made_of(blocks, parts) {
            if blocks[part].part().is_none() {
                continue;
            }
            match blocks[*whole].code.contains(blocks[part].code.trim_end()) {
                // The whole listing's sessions are the part's too.
                true => seen[part] |= seen[*whole],
                false => wrong.push(format!(
                    "{}: this part of `{name}` isn't in its whole listing, {}, as it's shown here",
                    blocks[part].name, blocks[*whole].name
                )),
            }
        }
    }
    let unseen = |(i, b): (usize, &Block)| {
        let name = b.file().filter(|_| !seen[i])?;
        Some(format!(
            "{}: a listing of `{name}` that no session has, so nothing checks it",
            b.name
        ))
    };
    wrong.extend(blocks.iter().enumerate().filter_map(unseen));
    (sessions, wrong)
}

/// Do the lines `got` read as `want` says, a line of `...` in it standing
/// for any lines? Spaces at a line's end aren't compared: an editor takes
/// them off.
fn reads_as(want: &[&str], got: &[&str]) -> bool {
    match want.split_first() {
        None => got.is_empty(),
        Some((&"...", rest)) => (0..=got.len()).any(|skip| reads_as(rest, &got[skip..])),
        Some((line, rest)) => got
            .split_first()
            .is_some_and(|(g, got)| g.trim_end() == line.trim_end() && reads_as(rest, got)),
    }
}

/// Runs each command of a session, in a new directory of its files, and
/// checks that it prints what the session says.
fn run_session(session: &Session) -> Result<(), String> {
    let block = session.block;
    let stem = Path::new(&block.path).file_stem().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "t-book-{}-{}-{}",
        std::process::id(),
        stem.to_string_lossy(),
        block.line
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for (name, text) in &session.files {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    // The `t` built with this test, before any other.
    let t = Path::new(env!("CARGO_BIN_EXE_t")).parent().unwrap();
    let path = std::env::join_paths(
        std::iter::once(t.to_path_buf()).chain(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        )),
    )
    .unwrap();

    let mut commands: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in block.code.lines() {
        match (line.strip_prefix("$ "), commands.last_mut()) {
            (Some(command), _) => commands.push((command, Vec::new())),
            (None, Some((_, printed))) => printed.push(line),
            (None, None) => unreachable!("a session starts with `$ `"),
        }
    }
    let mut result = Ok(());
    for (command, want) in commands {
        // What it writes to where errors go, among what it prints, as a
        // terminal shows it.
        let out = Command::new("sh")
            .arg("-c")
            .arg(format!("exec 2>&1\n{command}"))
            .current_dir(&dir)
            .env("PATH", &path)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        // The empty line a warning ends with, as its last, isn't shown.
        let printed = String::from_utf8_lossy(&out.stdout).into_owned();
        let got: Vec<&str> = printed.trim_end().lines().collect();
        if !reads_as(&want, &got) {
            result = Err(format!(
                "`$ {command}` printed\n{printed}\nand not\n{}",
                want.join("\n")
            ));
            break;
        }
    }
    let _ = fs::remove_dir_all(&dir);
    result
}

/// On every core: one after another, they took a minute and a half on
/// macOS's runners. On Linux alone, as `golden` is (see `golden.rs`): what
/// a program does in the interpreter is the same on every platform.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn code_in_the_docs_parses_is_formatted_and_runs() {
    let blocks: Vec<Block> = documents().iter().flat_map(|doc| fenced(doc)).collect();
    let rust = blocks.iter().filter(|b| b.lang == "rust").count();
    assert!(rust >= 24, "only {rust} blocks found");
    let failures: Vec<String> = cores::on_all_cores(&blocks, |block| {
        check(block).err().map(|e| format!("{}: {e}", block.name))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// The book's sessions: each command prints what its chapter shows, of the
/// files as the chapter has them there. On Linux alone, as they're run by
/// `sh`, and compiled.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "run by `sh`: on Linux")]
fn the_book_shows_what_t_says() {
    let chapters: Vec<Vec<Block>> = (documents().iter())
        .filter(|doc| in_book(doc))
        .map(|doc| fenced(doc))
        .collect();
    let mut all = Vec::new();
    let mut failures = Vec::new();
    for chapter in &chapters {
        let (sessions, wrong) = sessions(chapter);
        all.extend(sessions);
        failures.extend(wrong);
    }
    assert!(!all.is_empty(), "no sessions found");
    failures.extend(
        cores::on_all_cores(&all, |session| {
            (run_session(session).err()).map(|e| format!("{}: {e}", session.block.name))
        })
        .into_iter()
        .flatten(),
    );
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn fragments_unwrap_to_themselves() {
    let code = "let x = 1;\n\nif x > 0 {\n    print(x)\n}\n";
    assert_eq!(unwrap(&wrap(code)).as_deref(), Some(code));
    let one_line = format(&wrap("f(a, b)\n")).unwrap();
    assert_eq!(unwrap(&one_line).as_deref(), Some("f(a, b)\n"));
}

#[test]
fn finds_blocks_and_their_markers() {
    let blocks = blocks("docs/fmt.md");
    assert!(
        blocks
            .iter()
            .any(|b| b.is("unformatted") && !b.is("fragment"))
    );
    // Inside a list item, indented.
    let hug = blocks
        .iter()
        .find(|b| b.code.starts_with("apply("))
        .unwrap();
    assert!(
        hug.code
            .lines()
            .all(|l| !l.starts_with("  ") || l.starts_with("    "))
    );
}

#[test]
fn a_session_reads_with_lines_left_out() {
    let got = ["0 1", "1 2", "2 4", "3 8"];
    assert!(reads_as(&got, &got));
    assert!(reads_as(&["0 1", "...", "3 8"], &got));
    assert!(reads_as(&["...", "3 8  "], &got));
    assert!(reads_as(&["0 1", "1 2", "...", "2 4", "3 8", "..."], &got));
    assert!(!reads_as(&["0 1", "...", "2 4"], &got));
    assert!(!reads_as(&["0 1", "1 2", "2 4"], &got));
    assert!(!reads_as(&[], &got));
    assert!(reads_as(&[], &[]));
}

/// A chapter of two files: `a.t`, a part of it tried twice, and `b.txt`,
/// shown after the first session.
const CHAPTER: &str = "\
```text,finished
$ t a.t < b.txt
two
```

```rust,file=a.t,part=use
use x;
```

```rust,file=a.t,part=main
fn main() { one() }
```

```text
$ t a.t
one
```

```text,file=b.txt
b
```

```rust,file=a.t,part=main
fn main() { two() }
```

```text
$ t a.t < b.txt
two
```
";

#[test]
fn a_session_has_what_was_shown_before_it() {
    let blocks = fenced_in("book/00-a.md", CHAPTER);
    let (sessions, wrong) = sessions(&blocks);
    assert_eq!(wrong, Vec::<String>::new());
    let files: Vec<Vec<(&str, &str)>> = (sessions.iter())
        .map(|s| s.files.iter().map(|(n, t)| (*n, t.as_str())).collect())
        .collect();
    let first = "use x;\n\nfn main() { one() }\n";
    let last = "use x;\n\nfn main() { two() }\n";
    assert_eq!(
        files,
        [
            // `finished`: as the chapter ends.
            vec![("a.t", last), ("b.txt", "b\n")],
            // Before `b.txt` was shown, and the second try.
            vec![("a.t", first)],
            vec![("a.t", last), ("b.txt", "b\n")],
        ]
    );
}

/// The messages of a table of the book's appendix "What `t` said": the
/// first cell of each row but the heading's, which is one code span, without
/// its backticks.
fn listed(page: &str) -> Vec<String> {
    let mut out = Vec::new();
    for row in page.lines().filter(|l| l.starts_with("| ")) {
        let cell = row[2..].split(" | ").next().unwrap().trim();
        let ticks = cell.len() - cell.trim_start_matches('`').len();
        if ticks == 0 || cell.starts_with("`t`") {
            continue;
        }
        // A span that starts or ends with a backtick has a space there.
        out.push(cell[ticks..cell.len() - ticks].trim().to_string());
    }
    out
}

/// Appendix B lists each message with what it means. Each is one that a
/// session shows, so a message that `t` words another way fails here until
/// the appendix says it too.
#[test]
fn the_messages_listed_are_ones_a_session_shows() {
    let page = "book/b-what-t-said.md";
    let src = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(page)).unwrap();
    let listed = listed(&src);
    assert!(listed.len() >= 20, "only {} messages found", listed.len());
    let shown: Vec<String> = (documents().iter())
        .filter(|doc| in_book(doc))
        .flat_map(|doc| fenced(doc))
        .filter(|b| b.is_session())
        .map(|b| b.code)
        .collect();
    let missing: Vec<&String> = (listed.iter())
        .filter(|said| !shown.iter().any(|s| s.contains(said.as_str())))
        .collect();
    assert!(
        missing.is_empty(),
        "{page} lists what no session shows: {missing:#?}"
    );
}

#[test]
fn a_table_of_messages_is_read() {
    let page = "\
| `t` said | It means | Where |
| --- | --- | --- |
| `` `*` may panic, but `double` doesn't say `with panic` `` | It could. | [1](a.md) |
| ``warning: `+=` may panic`` | The same. | [2](a.md) |
| `runtime error: integer overflow` | It did. | [1](a.md) |
";
    assert_eq!(
        listed(page),
        [
            "`*` may panic, but `double` doesn't say `with panic`",
            "warning: `+=` may panic",
            "runtime error: integer overflow",
        ]
    );
}

/// On Linux alone, as `sh` runs it.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "run by `sh`: on Linux")]
fn a_session_that_prints_otherwise_fails() {
    let run = |session: &str| {
        let page = format!("```text,file=a.txt\none\n```\n\n```text\n{session}```\n");
        let blocks = fenced_in("book/00-a.md", &page);
        let (sessions, wrong) = sessions(&blocks);
        assert_eq!(wrong, Vec::<String>::new());
        run_session(&sessions[0])
    };
    assert_eq!(
        run("$ cat a.txt\none\n$ cat a.txt nothere 2>&1 | head -1\none\n"),
        Ok(())
    );
    let said = run("$ cat a.txt\none\n$ cat a.txt\ntwo\n").unwrap_err();
    assert!(
        said.starts_with("`$ cat a.txt` printed\none\n\nand not\ntwo"),
        "{said}"
    );
    // What it writes to where errors go is printed too, and a line more
    // than the session has isn't passed over.
    assert!(run("$ cat a.txt; echo lost >&2\none\n").is_err());
    assert!(run("$ cat a.txt\n").is_err());
}

#[test]
fn a_listing_no_session_has_is_refused() {
    // With no session after the second try, nothing checks it.
    let cut = CHAPTER.rfind("```text\n").unwrap();
    let chapter = CHAPTER[..cut].replacen("text,finished", "text", 1);
    let blocks = fenced_in("book/00-a.md", &chapter);
    let (_, wrong) = sessions(&blocks);
    assert_eq!(wrong.len(), 2, "{wrong:?}");
    assert!(wrong[0].starts_with("book/00-a.md:19: a listing of `b.txt` that no session has"));
    assert!(wrong[1].starts_with("book/00-a.md:23: a listing of `a.t` that no session has"));
    // And a part that the whole listing after it doesn't have.
    let chapter = format!("{CHAPTER}\n```rust,file=a.t\nfn main() {{ two() }}\n```\n");
    let blocks = fenced_in("book/00-a.md", &chapter);
    let (_, wrong) = sessions(&blocks);
    assert_eq!(wrong.len(), 1, "{wrong:?}");
    assert!(wrong[0].starts_with("book/00-a.md:6: this part of `a.t` isn't in its whole listing"));
}

#[test]
fn a_message_is_shown_in_a_session() {
    let page = "\
```text
type error: expected `u8`, found `u16`
```

```text
$ t check a.t
type error: expected `u8`, found `u16`
```

```text,finished
A board, as it ends.
```

```text,file=notes.txt
error: a file that starts so
```
";
    let said = |path: &str| -> Vec<bool> {
        let blocks = fenced_in(path, page);
        blocks.iter().map(|b| check(b).is_ok()).collect()
    };
    assert_eq!(said("book/00-a.md"), [false, true, false, true]);
    // Outside the book a `text` block is nobody's session.
    assert_eq!(said("docs/00-a.md"), [true, true, false, true]);
}

/// Each thread here checks blocks one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
