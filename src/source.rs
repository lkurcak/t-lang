//! The files of a program: its first, and one for each `mod m;` (see
//! `load.rs`), after those of the libraries and of the packages it depends
//! on, and the `t.toml`s that say which those are. They're laid end to end in one text, a newline between each
//! two, so a `Span` is still a range in one text: every phase works on it as
//! on a single file, and only messages and editors ask which file an offset
//! is in. No span crosses from one file into another, since no token does.

use crate::error::{Edit, Span};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct Sources {
    text: String,
    files: Vec<File>,
    /// Directories whose files are shown by another name: a package's
    /// checkout from git by `<name@rev>`, not where the cache is (see
    /// docs/27-git-dependencies.md).
    labels: Vec<(PathBuf, String)>,
}

#[derive(Debug, Clone)]
pub struct File {
    /// The first file's as given, and each other's from its directory:
    /// `dir/a/b.t` for module `a::b` of `dir/main.t`.
    pub path: PathBuf,
    /// Where it starts in the text.
    pub start: usize,
    /// Its length.
    pub len: usize,
    /// The module it holds, by its index in `Program::mods`.
    pub module: usize,
    /// The name in the `mod m;` it's the file of: none for the first.
    pub declared: Option<Span>,
    pub kind: Kind,
}

/// Whose a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A library's built into the compiler, such as the core library's.
    Library,
    /// A package's the program depends on (see docs/26-packages.md).
    Dependency,
    /// A `t.toml`, the program's or a dependency's: not T, and it holds no
    /// module, so its `module` is the crate root's.
    Manifest,
    /// The program's own.
    Program,
}

impl File {
    pub fn span(&self) -> Span {
        Span::new(self.start, self.start + self.len)
    }

    /// Is it one of a library's built into the compiler, such as the core
    /// library's, rather than the program's own?
    pub fn is_library(&self) -> bool {
        self.kind == Kind::Library
    }

    /// Is it a `t.toml`?
    pub fn is_manifest(&self) -> bool {
        self.kind == Kind::Manifest
    }
}

impl Sources {
    /// A program of one file.
    pub fn single(path: impl Into<PathBuf>, src: &str) -> Sources {
        let mut sources = Sources::default();
        sources.add(path.into(), src, crate::ast::ROOT, None, Kind::Program);
        sources
    }

    /// Adds a file, holding `module`, named at `declared`, and returns
    /// where it starts.
    pub(crate) fn add(
        &mut self,
        path: PathBuf,
        src: &str,
        module: usize,
        declared: Option<Span>,
        kind: Kind,
    ) -> usize {
        if !self.files.is_empty() {
            self.text.push('\n');
        }
        let start = self.text.len();
        self.text.push_str(src);
        self.files.push(File {
            path,
            start,
            len: src.len(),
            module,
            declared,
            kind,
        });
        start
    }

    /// Every file, laid end to end.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Every file, in the order they're in the text: the libraries' first
    /// (see `load.rs`), then the program's `t.toml`, those of the packages
    /// it depends on, and then its own.
    pub fn files(&self) -> &[File] {
        &self.files
    }

    /// The program's own files, its first first: not the libraries' or
    /// its dependencies', which are all before them, nor its `t.toml`.
    pub fn program_files(&self) -> &[File] {
        let others = self.files.iter().rposition(|f| f.kind != Kind::Program);
        &self.files[others.map_or(0, |i| i + 1)..]
    }

    /// The program's first file, where it starts.
    pub fn first(&self) -> &File {
        &self.program_files()[0]
    }

    /// The file `offset` is in, or at the end of.
    pub fn file_at(&self, offset: usize) -> &File {
        let i = self.files.partition_point(|f| f.start <= offset);
        &self.files[i.saturating_sub(1)]
    }

    /// Is `offset` in one of the files of a library built into the
    /// compiler?
    pub fn in_library(&self, offset: usize) -> bool {
        self.file_at(offset).is_library()
    }

    /// Is `offset` in a file that isn't the program's own: a library's, a
    /// dependency's or a `t.toml`?
    pub fn in_others(&self, offset: usize) -> bool {
        self.file_at(offset).kind != Kind::Program
    }

    /// Is `offset` in one of the program's own files, or its `t.toml`:
    /// not in a library's, nor a dependency's file or `t.toml`?
    pub fn in_program(&self, offset: usize) -> bool {
        let file = self.file_at(offset);
        match file.kind {
            Kind::Program => true,
            Kind::Manifest => {
                let first = self.first().path.parent().map(|d| d.join("t.toml"));
                first.is_some_and(|f| f == file.path)
            }
            _ => false,
        }
    }

    /// The file at `path`, if it's one of these.
    pub fn file(&self, path: &Path) -> Option<&File> {
        self.files.iter().find(|f| f.path == path)
    }

    /// A file's text.
    pub fn src(&self, file: &File) -> &str {
        &self.text[file.start..file.start + file.len]
    }

    /// `span`'s file, and where in it `span` is.
    pub fn local(&self, span: Span) -> (&File, Span) {
        let file = self.file_at(span.start);
        let end = span.end.min(file.start + file.len).max(span.start);
        (file, Span::new(span.start - file.start, end - file.start))
    }

    /// Shows the files in `dir` as in `label` instead, in messages.
    pub(crate) fn label(&mut self, dir: PathBuf, label: String) {
        self.labels.push((dir, label));
    }

    /// Where `file` is, for messages: its path, or the label of the
    /// directory it's in, or its path from it for an empty label.
    pub fn shown(&self, file: &File) -> String {
        for (dir, label) in &self.labels {
            if let Ok(rest) = file.path.strip_prefix(dir) {
                let rest = rest.to_string_lossy().replace('\\', "/");
                return match label.is_empty() {
                    true => rest,
                    false => format!("{label}/{rest}"),
                };
            }
        }
        file.path.display().to_string()
    }

    /// These files, as a program run in `dir` shows them: those in it by
    /// their paths from it, as `t run` there would
    /// (docs/132-transcripts.md).
    pub fn seen_from(&self, dir: &Path) -> Sources {
        let mut seen = self.clone();
        seen.label(dir.to_owned(), String::new());
        seen
    }

    /// The line `offset` is on, for messages: `3`, or `3 of a/b.t` if it
    /// isn't in the program's first file.
    pub fn line(&self, offset: usize) -> String {
        let (file, at) = self.local(Span::new(offset, offset));
        let line = self.src(file)[..at.start].matches('\n').count() + 1;
        match file.start == self.first().start {
            true => line.to_string(),
            false => format!("{line} of {}", self.shown(file)),
        }
    }

    /// Each of the program's files' text with `edits` made, in the order
    /// of `program_files`. An edit is in the file its span starts in.
    pub fn edited(&self, edits: &[Edit]) -> Vec<String> {
        self.program_files()
            .iter()
            .map(|f| crate::error::Fix::new("", self.edits_in(f, edits)).apply(self.src(f)))
            .collect()
    }

    /// Each file that isn't a library's, with `edits` made, by its path:
    /// the program's, its dependencies' and their `t.toml`s. A fix can be
    /// in any of them: one that lists a library edits a `t.toml`.
    pub fn edited_files(&self, edits: &[Edit]) -> Vec<(PathBuf, String)> {
        (self.files.iter())
            .filter(|f| !f.is_library())
            .map(|f| {
                let fix = crate::error::Fix::new("", self.edits_in(f, edits));
                (f.path.clone(), fix.apply(self.src(f)))
            })
            .collect()
    }

    /// The edits in `file`, with spans in it.
    pub fn edits_in(&self, file: &File, edits: &[Edit]) -> Vec<Edit> {
        edits
            .iter()
            .filter(|e| self.file_at(e.span.start).start == file.start)
            .map(|e| Edit::replace(self.local(e.span).1, e.text.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The end of a file is in it, not in the next: an edit inserting
    /// there, like a missing `}`, belongs to it.
    #[test]
    fn a_file_ends_before_the_next_starts() {
        let mut sources = Sources::single("main.t", "mod a;");
        let start = sources.add("a.t".into(), "fn f() {}", 1, None, Kind::Program);
        let end = Span::new(6, 6);
        assert_eq!(sources.file_at(6).path, Path::new("main.t"));
        assert_eq!(sources.local(end).1, end);
        assert_eq!(sources.file_at(start).path, Path::new("a.t"));
        assert_eq!(
            sources.local(Span::new(start, start + 2)).1,
            Span::new(0, 2)
        );
        let edits = [Edit::insert(6, "x"), Edit::insert(start, "y")];
        assert_eq!(sources.edited(&edits), ["mod a;x", "yfn f() {}"]);
        assert_eq!(sources.line(start + 3), "1 of a.t");
    }
}
