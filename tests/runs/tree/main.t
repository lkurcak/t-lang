//! A program `tests/cli.rs` runs as its transcript, `main.run`, says: a
//! `find` of the paths under a directory whose names have a word in them,
//! which ends as a grep does: with 0 if it found one, 1 if it found none,
//! and 2 if something failed.

use alloc::string::String;
use std::ExitCode;
use std::fs::{Fs, Kind};
use std::io::{Error, ErrorKind, Stderr, Stdout};

/// Where it's got to: what it found, and whether anything failed.
#[derive(Discard)]
struct Find<'a> { fs: &'a Fs, out: Stdout, err: Stderr, found: bool, failed: bool }

impl<'a> Find<'a> {
    /// Prints the path of each entry under `dir` whose name has `word` in
    /// it, in the order of their names, a directory's before what's in it,
    /// and says what fails, and goes on.
    fn dir(&mut self, dir: &str, word: &str) with alloc {
        let entries = match self.fs.read_dir(dir) {
            Ok(entries) => entries,
            Err(e) => return self.fail(dir, e),
        };
        for entry in entries {
            match entry {
                Ok(entry) => {
                    let mut path = String::from(dir);
                    path.push('/');
                    path.push_str(entry.name.as_str());
                    if entry.name.as_str().contains(word) {
                        let _ = self.out.line(&path.as_str());
                        self.found = true;
                    }
                    if entry.kind == Kind::Dir {
                        self.dir(path.as_str(), word);
                    }
                },
                Err(e) => self.fail(dir, e),
            }
        }
    }

    /// Says that `e` stopped it at `path`.
    fn fail(&mut self, path: &str, e: Error) with {} {
        self.failed = true;
        let _ = self.err.put(&path);
        let _ = match e.kind() {
            ErrorKind::NotFound => self.err.line(&": not found"),
            _ => self.err.line(&": failed"),
        };
    }
}

fn main(os: std::Os) -> ExitCode with alloc {
    let Some(word) = os.args.get(0) else {
        let mut err = os.stderr;
        let _ = err.line(&"say a word to find, and where: `find WORD [DIR]`");
        return ExitCode::new(2);
    };
    let dir = os.args.get(1).unwrap_or(".");
    let fs = os.fs;
    let mut find = Find { fs: &fs, out: os.stdout, err: os.stderr, found: false, failed: false };
    find.dir(dir, word);
    match (find.failed, find.found) {
        (true, _) => ExitCode::new(2),
        (false, true) => ExitCode::success(),
        (false, false) => ExitCode::failure(),
    }
}
