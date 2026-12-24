//! A program's transcript: runs of it, each with what it should print, in
//! the shape of cram's tests (docs/132-transcripts.md). `t test main.t`
//! runs those of `main.run`, beside it, and compares what each printed with
//! what the transcript says.
//!
//! ```text
//! The first part of the example.
//!
//!   $ aoc 1 < example.txt
//!   186276
//!   $ aoc 3
//!   error: the part is 1 or 2
//!   [1]
//! ```
//!
//! A line that starts with two spaces and `$ ` is a run: the program's
//! name, its arguments, and `<` with a file to read as its input. The lines
//! after it that start with two spaces are what it printed, and the last of
//! them, in brackets, how it ended, if not as it should (`Ended::marker`).
//! Every other line is prose, which nothing reads.

use std::ops::Range;

/// What a transcript says: its lines, and the runs in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Transcript {
    /// Each line, without its line break.
    pub lines: Vec<String>,
    pub runs: Vec<Run>,
}

/// One run of a transcript.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The line it's on, from 0.
    pub line: usize,
    /// What's after its `$ `, as written.
    pub written: String,
    /// What it runs, or why it can't be read.
    pub command: Result<Command, String>,
    /// The lines of what it printed, from the one after the run's to the
    /// last that starts with two spaces, or with an empty line between
    /// them: the lines `--bless` replaces.
    pub block: Range<usize>,
}

/// What a run runs: the program, by a name, with arguments, reading a
/// file, or nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    /// What the program is started as: `os.args.program()`.
    pub name: String,
    pub args: Vec<String>,
    /// The file its input is, from the transcript's directory: none is an
    /// input that has ended.
    pub input: Option<String>,
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// With this status: 0 is success, 1 an error, 101 a panic.
    Exit(i32),
    /// Stopped by this signal, as a segmentation fault stops a compiled
    /// program whose `unsafe` code reads where nothing is.
    Signal(i32),
}

/// What a run printed, where errors go too, as they were written, and how
/// it ended.
#[derive(Debug, Clone, PartialEq)]
pub struct Ended {
    pub printed: Vec<u8>,
    pub status: Status,
}

/// The indent that a run, and what it printed, are written with.
const INDENT: &str = "  ";

impl Transcript {
    /// Reads `text`. Never fails: a run that can't be read is one, whose
    /// `command` says why.
    pub fn parse(text: &str) -> Transcript {
        let lines: Vec<String> = split_lines(text);
        let mut runs = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            let Some(written) = lines[i].strip_prefix("  $ ") else {
                i += 1;
                continue;
            };
            let start = i + 1;
            // What it printed: lines of the indent, and empty lines between
            // them, which an editor may have made of an empty line printed.
            let mut end = start;
            let mut j = start;
            while j < lines.len() && !lines[j].starts_with("  $ ") {
                if lines[j].starts_with(INDENT) {
                    end = j + 1;
                } else if !lines[j].is_empty() {
                    break;
                }
                j += 1;
            }
            runs.push(Run {
                line: i,
                written: written.to_string(),
                command: Command::parse(written),
                block: start..end,
            });
            i = end.max(start);
        }
        Transcript { lines, runs }
    }

    /// The lines `run` says it should print, each as `render` writes them.
    pub fn expected(&self, run: &Run) -> Vec<String> {
        let lines = &self.lines[run.block.clone()];
        lines
            .iter()
            .map(|l| match l.is_empty() {
                true => INDENT.to_string(),
                false => l.clone(),
            })
            .collect()
    }

    /// The transcript's text with the block of each run `rewritten` gives
    /// one for, by its index in `runs`, replaced: what `--bless` writes.
    pub fn with(&self, rewritten: &[(usize, Vec<String>)]) -> String {
        let mut out = String::new();
        let mut i = 0;
        let mut blocks: Vec<(Range<usize>, &[String])> = (rewritten.iter())
            .map(|(r, lines)| (self.runs[*r].block.clone(), lines.as_slice()))
            .collect();
        blocks.sort_by_key(|(block, _)| block.start);
        for (block, lines) in blocks {
            for line in &self.lines[i..block.start] {
                out.push_str(line);
                out.push('\n');
            }
            for line in lines {
                out.push_str(line);
                out.push('\n');
            }
            i = block.end;
        }
        for line in &self.lines[i..] {
            out.push_str(line);
            out.push('\n');
        }
        out
    }
}

/// The lines of `text`, each without its line break, `\n` or `\r\n`: a
/// transcript checked out on Windows has the second. The last needn't end
/// in one; `\n` alone is one empty line.
fn split_lines(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let text = text.strip_suffix('\n').unwrap_or(text);
    (text.split('\n'))
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect()
}

impl Command {
    /// Reads what's after a run's `$ `: words apart by spaces, each of
    /// them unquoted, or in `'` or `"` quotes, which keep what's in them as
    /// it is, spaces too, or in parts of each (`--name='a b'`); and `<` with
    /// a file, in the word or the next. There's no shell: no variables,
    /// globs, pipes or other redirections, and an unquoted `|`, `>`, `&` or
    /// `;` is refused rather than taken as an argument.
    pub fn parse(written: &str) -> Result<Command, String> {
        // Each word, and whether it began with an unquoted `<`.
        let mut words: Vec<(String, bool)> = Vec::new();
        let mut chars = written.chars().peekable();
        loop {
            while chars.next_if(|c| *c == ' ' || *c == '\t').is_some() {}
            if chars.peek().is_none() {
                break;
            }
            let redirect = chars.next_if_eq(&'<').is_some();
            if redirect {
                while chars.next_if(|c| *c == ' ' || *c == '\t').is_some() {}
            }
            let mut word = String::new();
            let mut any = false;
            while let Some(&c) = chars.peek() {
                match c {
                    ' ' | '\t' => break,
                    '\'' | '"' => {
                        chars.next();
                        any = true;
                        loop {
                            match chars.next() {
                                Some(q) if q == c => break,
                                Some(other) => word.push(other),
                                None => return Err(format!("a `{c}` is never closed")),
                            }
                        }
                    }
                    '|' | '>' | '&' | ';' => {
                        return Err(format!(
                            "a run is of the program alone, with no shell: quote `{c}` to \
                             pass it as an argument"
                        ));
                    }
                    '<' => {
                        return Err("`<` begins a word: `< file` or `<file`".to_string());
                    }
                    _ => {
                        chars.next();
                        any = true;
                        word.push(c);
                    }
                }
            }
            if redirect && !any {
                return Err("`<` with no file after it".to_string());
            }
            words.push((word, redirect));
        }
        let mut input = None;
        let mut plain = Vec::new();
        for (word, redirect) in words {
            match (redirect, &input) {
                (true, None) => input = Some(word),
                (true, Some(_)) => return Err("a run reads one file: two `<`".to_string()),
                (false, _) => plain.push(word),
            }
        }
        let mut plain = plain.into_iter();
        let Some(name) = plain.next() else {
            return Err("a run starts with the program's name".to_string());
        };
        Ok(Command {
            name,
            args: plain.collect(),
            input,
        })
    }
}

impl Ended {
    /// What it printed and how it ended, as a transcript says it: each
    /// line of what it printed with the indent, and then, if it ended in
    /// another way than with status 0 after a line break, a line that says
    /// how: `[1]`, `[signal 11]`, `[no newline]` or `[1, no newline]`. Or
    /// `[0]`, if the last line it printed would be read as one of those.
    /// So no two ways to end give the same lines (lemma R1).
    pub fn render(&self) -> Vec<String> {
        let text = String::from_utf8_lossy(&self.printed);
        let newline = text.is_empty() || text.ends_with('\n');
        let mut lines: Vec<String> = split_lines(&text)
            .into_iter()
            .map(|l| format!("{INDENT}{l}"))
            .collect();
        let mut parts = Vec::new();
        match self.status {
            Status::Exit(0) => {}
            Status::Exit(n) => parts.push(n.to_string()),
            Status::Signal(s) => parts.push(format!("signal {s}")),
        }
        if !newline {
            parts.push("no newline".to_string());
        }
        let ambiguous = (lines.last()).is_some_and(|l| marker(&l[INDENT.len()..]).is_some());
        if parts.is_empty() && ambiguous {
            parts.push("0".to_string());
        }
        if !parts.is_empty() {
            lines.push(format!("{INDENT}[{}]", parts.join(", ")));
        }
        lines
    }
}

/// How a run ended, if `line` says it: the status, if it gives one, and
/// whether there's `no newline`.
fn marker(line: &str) -> Option<(Option<Status>, bool)> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    let (mut status, mut no_newline) = (None, false);
    for part in inner.split(", ") {
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if part == "no newline" && !no_newline {
            no_newline = true;
        } else if status.is_none() && digits(part) {
            status = Some(Status::Exit(part.parse().ok()?));
        } else if let Some(s) = part.strip_prefix("signal ")
            && status.is_none()
            && digits(s)
        {
            status = Some(Status::Signal(s.parse().ok()?));
        } else {
            return None;
        }
    }
    Some((status, no_newline))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ended(printed: &str, status: Status) -> Ended {
        Ended {
            printed: printed.as_bytes().to_vec(),
            status,
        }
    }

    /// Reads back what `render` wrote: what was printed and how it ended.
    fn read(lines: &[String]) -> Ended {
        let mut lines: Vec<&str> = lines.iter().map(|l| &l[INDENT.len()..]).collect();
        let (mut status, mut newline) = (Status::Exit(0), true);
        if let Some((s, no)) = lines.last().and_then(|l| marker(l)) {
            lines.pop();
            status = s.unwrap_or(Status::Exit(0));
            newline = !no;
        }
        let mut printed = lines.join("\n");
        if newline && !lines.is_empty() {
            printed.push('\n');
        }
        ended(&printed, status)
    }

    #[test]
    fn runs_and_what_they_print() {
        let t = Transcript::parse(
            "Prose.\n\n  $ aoc 1 < example.txt\n  186276\n\n  $ aoc 'two words' \"x\"y\n  \
             error: no\n  [1]\nMore prose.\n  $ aoc\n",
        );
        assert_eq!(t.runs.len(), 3);
        let first = &t.runs[0];
        assert_eq!(first.line, 2);
        assert_eq!(
            first.command,
            Ok(Command {
                name: "aoc".into(),
                args: vec!["1".into()],
                input: Some("example.txt".into()),
            })
        );
        assert_eq!(t.expected(first), ["  186276"]);
        let second = &t.runs[1];
        assert_eq!(
            second.command.as_ref().map(|c| c.args.clone()),
            Ok(vec!["two words".to_string(), "xy".to_string()])
        );
        assert_eq!(t.expected(second), ["  error: no", "  [1]"]);
        assert_eq!(t.runs[2].block, 10..10);
        assert_eq!(t.expected(&t.runs[2]), Vec::<String>::new());
    }

    /// An empty line between lines printed is one printed, as an editor
    /// may leave `  ` of it; one after them is prose.
    #[test]
    fn empty_lines_between_are_printed() {
        let t = Transcript::parse("  $ p\n  a\n\n  b\n\n\nProse\n");
        assert_eq!(t.expected(&t.runs[0]), ["  a", "  ", "  b"]);
        assert_eq!(t.runs[0].block, 1..4);
    }

    #[test]
    fn line_breaks_of_windows() {
        let t = Transcript::parse("  $ p\r\n  a\r\n");
        assert_eq!(t.expected(&t.runs[0]), ["  a"]);
        let printed = ended("a\r\nb\r\n", Status::Exit(0));
        assert_eq!(printed.render(), ["  a", "  b"]);
    }

    #[test]
    fn commands_that_cant_be_read() {
        for (written, why) in [
            ("p 'a", "never closed"),
            ("p < ", "no file"),
            ("p <a <b", "two `<`"),
            ("p | head", "no shell"),
            ("p 2>&1", "no shell"),
            ("p a<b", "begins a word"),
            ("< a", "program's name"),
            ("", "program's name"),
        ] {
            let e = Command::parse(written).expect_err(written);
            assert!(e.contains(why), "{written}: {e}");
        }
        let c = Command::parse("p '|' \"<\" ''").unwrap();
        assert_eq!(c.args, ["|", "<", ""]);
        let c = Command::parse("p <in.txt x").unwrap();
        assert_eq!((c.input.as_deref(), c.args.len()), (Some("in.txt"), 1));
    }

    /// R1: no two ways to end give the same lines, so lines that match
    /// say how it ended.
    #[test]
    fn render_is_read_back() {
        let cases = [
            ended("", Status::Exit(0)),
            ended("", Status::Exit(1)),
            ended("\n", Status::Exit(0)),
            ended("a\n", Status::Exit(0)),
            ended("a", Status::Exit(0)),
            ended("a", Status::Exit(101)),
            ended("a\n\n", Status::Exit(0)),
            ended("> ", Status::Exit(0)),
            ended("[1]\n", Status::Exit(0)),
            ended("[1]\n", Status::Exit(1)),
            ended("[1]", Status::Exit(0)),
            ended("x\n[0]\n", Status::Exit(0)),
            ended("[no newline]\n", Status::Exit(0)),
            ended("[signal 11]\n", Status::Exit(0)),
            ended("", Status::Signal(11)),
            ended("[1, 2]\n", Status::Exit(0)),
        ];
        for (i, a) in cases.iter().enumerate() {
            assert_eq!(&read(&a.render()), a, "{:?}", a.render());
            for b in &cases[i + 1..] {
                assert_ne!(a.render(), b.render(), "{a:?} and {b:?}");
            }
        }
        assert_eq!(ended("[1]\n", Status::Exit(0)).render(), ["  [1]", "  [0]"]);
        assert_eq!(
            ended("> ", Status::Exit(1)).render(),
            ["  > ", "  [1, no newline]"]
        );
        assert_eq!(ended("[1, 2]\n", Status::Exit(0)).render(), ["  [1, 2]"]);
    }

    #[test]
    fn blessed() {
        let t = Transcript::parse("Prose\n  $ a\n  old\n\n  $ b\n  [1]\n");
        let text = t.with(&[(0, vec!["  new".into(), "  lines".into()]), (1, vec![])]);
        assert_eq!(text, "Prose\n  $ a\n  new\n  lines\n\n  $ b\n");
        assert_eq!(Transcript::parse(&text).runs.len(), 2);
    }
}
