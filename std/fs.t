//! Files: reading them, and writing them whole (see docs/48-files.md).
//!
//! The file system is reached through the `Fs` in the `Os` that `main` is
//! given, as `os.fs`: a function can read or write files only if it was
//! handed it, or a reference to it.
//!
//! A file is written whole, by one call that gives back one `Result`:
//! `fs.write(path, bytes)`, or `fs.append`. Build what's written first, in
//! a `String` or a `List<u8>`, which are each a `Write`. A file is read
//! whole the same way, with `fs.read` or `fs.read_to_string`, or bit by bit,
//! through a `ReadFile` that `fs.open` gives, which is a `Read` as `Stdin`
//! is.
//!
//! A directory is read whole, by `fs.read_dir(path)`, which gives what's
//! in it, each `Entry` its name and its kind, in the order of their names'
//! bytes. `fs.metadata(path)` says what a path is and how long.
//!
//! A path is text, `&str`: relative to the directory the program was
//! started in, or else from the root, `/`.

use core::io::Read;
use core::iter::Iterator;
use core::num::wrap;

use alloc::list::List;
use alloc::string::String;

use crate::io::{Error, ErrorKind};

/// The right to read and write files: what `fn main(os: Os)` is given in
/// its `os.fs`. It's `Sync`, so a `&Fs` may go to a thread.
#[derive(Discard, Send, Sync)]
#[intrinsic]
export struct Fs {}

/// A file opened to be read, by `Fs::open`. It's read through a buffer, as
/// `Stdin` is, so a byte at a time is quick. Dropping it closes it: it's
/// only read, so nothing is lost.
#[derive(Send, Sync)]
#[intrinsic]
export struct ReadFile {}

/// What a path names: a file, a directory, a symbolic link, or something
/// else.
#[derive(Discard, Copy, Debug, Eq, Send, Sync)]
export enum Kind {
    /// A file, of bytes.
    File,
    /// A directory, of other paths.
    Dir,
    /// A symbolic link, to another path: what `Fs::read_dir` and
    /// `Fs::symlink_metadata` say of one, where `Fs::metadata` follows it.
    Symlink,
    /// Something else: a device, a pipe or a socket, say.
    Other,
}

/// What `Fs::metadata` says of a path: what kind it is, and how long.
#[derive(Discard, Copy, Debug, Eq, Send, Sync)]
export struct Metadata {
    /// What kind it is.
    export kind: Kind,
    /// How many bytes a file holds. Of anything else, what the operating
    /// system says, which means little: a directory's differs from one file
    /// system to another.
    export len: u64,
}

/// One of what a directory holds, as `ReadDir` gives it: its name, and its
/// kind, of the entry itself, so a symbolic link is a `Symlink`.
#[derive(Discard, Debug, Send, Sync)]
export struct Entry {
    /// Its name, in the directory: a path to it is the directory's, a `/`,
    /// and this.
    export name: String,
    /// What kind it is.
    export kind: Kind,
}

/// What a directory holds, by `Fs::read_dir`: each `Entry`, by
/// `Iterator::next`, in the order of their names' bytes, without `.` and
/// `..`. It was read whole when it was opened, so what's added to the
/// directory or taken from it since isn't in it. Dropping it frees what's
/// left.
///
/// An entry whose name isn't UTF-8 is an `InvalidFilename` error in its
/// place, and one whose kind couldn't be found the operating system's: the
/// program can say so, and go on to the next.
#[derive(Send, Sync)]
#[intrinsic]
export struct ReadDir {}

impl Fs {
    /// Opens the file at `path` to be read: `NotFound` if there's none,
    /// `PermissionDenied` if it may not be read.
    ///
    /// It's `with alloc`, as its buffer is memory: if there's none, the
    /// program stops.
    ///
    /// ```
    /// use alloc::string::String;
    /// use core::io::Error;
    /// use std::Os;
    ///
    /// fn main(os: Os) -> Result<(), Error> {
    ///     let mut out = os.stdout;
    ///     let mut file = os.fs.open("notes.txt")?;
    ///     let mut line = String::new();
    ///     while file.read_line(&mut line)? {
    ///         out.line(&line)?;
    ///     }
    ///     Ok(())
    /// }
    /// ```
    export fn open(&self, path: &str) -> Result<ReadFile, Error> with alloc {
        checked(path)?;
        match self.os_open(path) {
            Ok(f) => Ok(f),
            Err(r) => Err(crate::io::error(r)),
        }
    }

    /// All of the file at `path`, as bytes.
    #[blame_caller]
    export fn read(&self, path: &str) -> Result<List<u8>, Error> with alloc {
        let mut f = self.open(path)?;
        let mut bytes = List::new();
        let _ = f.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// All of the file at `path`, as text: `InvalidData` if it isn't UTF-8.
    ///
    /// ```
    /// use core::io::Error;
    /// use std::Os;
    ///
    /// fn main(os: Os) -> Result<(), Error> {
    ///     let mut out = os.stdout;
    ///     let text = os.fs.read_to_string("notes.txt")?;
    ///     for line in text.as_str().lines() {
    ///         out.line(line)?;
    ///     }
    ///     Ok(())
    /// }
    /// ```
    #[blame_caller]
    export fn read_to_string(&self, path: &str) -> Result<String, Error> with alloc {
        let mut f = self.open(path)?;
        let mut s = String::new();
        let _ = f.read_to_string(&mut s)?;
        Ok(s)
    }

    /// Makes the file at `path` hold `bytes`, and nothing else: it's made
    /// if there's none, and what it held is gone if there is. If it fails,
    /// the file may hold part of `bytes`.
    ///
    /// ```
    /// use alloc::string::String;
    /// use core::io::Error;
    /// use std::Os;
    ///
    /// fn main(os: Os) -> Result<(), Error> {
    ///     let text = String::of(&f"{2 + 2u8}\n");
    ///     os.fs.write("sum.txt", text.as_bytes())
    /// }
    /// ```
    export fn write(&self, path: &str, bytes: &[u8]) -> Result<(), Error> {
        checked(path)?;
        crate::io::status(self.os_write(path, bytes, false))
    }

    /// Adds `bytes` to the end of the file at `path`, which is made if
    /// there's none. If it fails, part of `bytes` may have been added.
    export fn append(&self, path: &str, bytes: &[u8]) -> Result<(), Error> {
        checked(path)?;
        crate::io::status(self.os_write(path, bytes, true))
    }

    /// Removes the file at `path`: `NotFound` if there's none.
    export fn remove(&self, path: &str) -> Result<(), Error> {
        checked(path)?;
        crate::io::status(self.os_remove(path))
    }

    /// What the directory at `path` holds, read whole: `NotFound` if
    /// there's nothing there, and an `Other` error of the operating
    /// system's if it isn't a directory.
    ///
    /// It's `with alloc`, as what it read is memory: if there's none, the
    /// program stops.
    ///
    /// ```
    /// use core::io::Error;
    /// use std::Os;
    ///
    /// fn main(os: Os) -> Result<(), Error> {
    ///     let mut out = os.stdout;
    ///     for entry in os.fs.read_dir(".")? {
    ///         out.line(&entry?.name)?;
    ///     }
    ///     Ok(())
    /// }
    /// ```
    export fn read_dir(&self, path: &str) -> Result<ReadDir, Error> with alloc {
        checked(path)?;
        match self.os_read_dir(path) {
            Ok(d) => Ok(d),
            Err(r) => Err(crate::io::error(r)),
        }
    }

    /// What `path` is, and how long, following a symbolic link to what it
    /// leads to: `NotFound` if there's nothing there, or if it's a link
    /// that leads nowhere.
    export fn metadata(&self, path: &str) -> Result<Metadata, Error> {
        checked(path)?;
        let mut len = 0u64;
        metadata(self.os_metadata(path, true, &mut len), len)
    }

    /// What `path` is, and how long, not following a symbolic link: of a
    /// link, it's a `Symlink`.
    export fn symlink_metadata(&self, path: &str) -> Result<Metadata, Error> {
        checked(path)?;
        let mut len = 0u64;
        metadata(self.os_metadata(path, false, &mut len), len)
    }

    /// Opens the file at `path`, with no `\0` in it, to be read: it, or
    /// the operating system's failure, as `std::io::failure` reads it.
    #[intrinsic]
    fn os_open(&self, path: &str) -> Result<ReadFile, u64> with alloc;

    /// Writes all of `bytes` to the file at `path`, with no `\0` in it,
    /// after what it holds if `append`, or else instead of it: 0, or a
    /// failure, as `std::io::status` reads it.
    #[intrinsic]
    fn os_write(&self, path: &str, bytes: &[u8], append: bool) -> u64;

    /// Removes the file at `path`, with no `\0` in it: 0, or a failure.
    #[intrinsic]
    fn os_remove(&self, path: &str) -> u64;

    /// Reads the directory at `path`, with no `\0` in it, whole: it, or
    /// the operating system's failure, as `std::io::failure` reads it.
    #[intrinsic]
    fn os_read_dir(&self, path: &str) -> Result<ReadDir, u64> with alloc;

    /// What `path`, with no `\0` in it, is, following a symbolic link if
    /// `follow`: its kind, as `kind` reads it, with its length in `len`,
    /// or a failure, which leaves `len` as it was.
    #[intrinsic]
    fn os_metadata(&self, path: &str, follow: bool, len: &mut u64) -> u64;
}

/// The kind the low 8 bits of `r` say: `File`, `Dir`, `Symlink` or
/// `Other`, by their places in `Kind`.
fn kind(r: u64) -> Kind with {} {
    match r & 0xFF {
        0 => Kind::File,
        1 => Kind::Dir,
        2 => Kind::Symlink,
        _ => Kind::Other,
    }
}

/// What `os_metadata` gave back, `r`, with the length `len` it found.
fn metadata(r: u64, len: u64) -> Result<Metadata, Error> with {} {
    match crate::io::failure(r) {
        Some(e) => Err(e),
        None => Ok(Metadata { kind: kind(r), len }),
    }
}

/// `path` can be given to the operating system: it has no `\0`, which
/// would end it there, so that another file would be the one used.
fn checked(path: &str) -> Result<(), Error> with {} {
    for b in path.as_bytes().iter() {
        if *b == 0u8 {
            return Err(Error::new(ErrorKind::InvalidInput));
        }
    }
    Ok(())
}

impl ReadFile {
    /// The next line of the file, without its line break, in `line`,
    /// instead of what it held: `alloc::io::read_line`. `Ok(false)` if
    /// there's no more.
    #[blame_caller]
    export fn read_line(&mut self, line: &mut String) -> Result<bool, Error> with alloc {
        alloc::io::read_line(self, line)
    }

    /// Reads all of the file that's left onto the end of `buf`, and gives
    /// how many bytes that was: `alloc::io::read_to_end`.
    #[blame_caller]
    export fn read_to_end(&mut self, buf: &mut List<u8>) -> Result<usize, Error> with alloc {
        alloc::io::read_to_end(self, buf)
    }

    /// Reads all of the file that's left onto the end of `s`, which must
    /// be UTF-8: `alloc::io::read_to_string`.
    #[blame_caller]
    export fn read_to_string(&mut self, s: &mut String) -> Result<usize, Error> with alloc {
        alloc::io::read_to_string(self, s)
    }

    /// Reads into `buf`, as `Read::read`: how many bytes, or a failure, as
    /// `std::io::failure` reads it.
    #[intrinsic]
    fn os_read(&mut self, buf: &mut [u8]) -> u64;

    /// Closes the file, and frees its buffer.
    #[intrinsic]
    fn os_close(self);
}

/// Dropping a file closes it. Closing a file that's only been read can't
/// lose anything, so whether it worked doesn't matter.
impl Discard for ReadFile {
    fn discard(self) { self.os_close() }
}

impl ReadDir {
    /// Goes on to the next entry: 0 if there's none, or else its name's
    /// length in the low 32 bits, which isn't 0, and its kind, as `kind`
    /// reads it, in the 8 above them; or the failure finding its kind.
    #[intrinsic]
    fn os_next(&mut self) -> u64;

    /// Writes the name of the entry `os_next` went on to, as much of it as
    /// fits, into `buf`, which is as long as `os_next` said it is.
    #[intrinsic]
    fn os_name(&self, buf: &mut [u8]);

    /// Frees what it read.
    #[intrinsic]
    fn os_close(self);
}

/// Dropping it frees what it read: nothing is lost, as nothing was
/// written.
impl Discard for ReadDir {
    fn discard(self) { self.os_close() }
}

/// Each entry, in the order of their names' bytes: its name and its kind,
/// or `InvalidFilename` if its name isn't UTF-8, which a `String` must be. Each
/// name is a new `String`, so it's `with alloc`.
impl Iterator for ReadDir {
    type Item = Result<Entry, Error>;
    effect e = alloc;

    fn next(&mut self) -> Option<Result<Entry, Error>> with alloc {
        let r = self.os_next();
        if r == 0 {
            return None;
        }
        if let Some(e) = crate::io::failure(r) {
            return Some(Err(e));
        }
        let mut name = List::filled(wrap(r & 0xFFFFFFFF), 0u8);
        self.os_name(name.as_mut_slice());
        match String::from_utf8(name) {
            Ok(name) => Some(Ok(Entry { name, kind: kind(r >> 32) })),
            Err(_) => Some(Err(Error::new(ErrorKind::InvalidFilename))),
        }
    }
}

/// The file's bytes, from where reading is up to. A read gives what's in
/// the buffer, or else what one read of the operating system's gives.
impl Read for ReadFile {
    effect e = {};

    fn read(&mut self, buf: &mut [u8]) -> Result<usize, Error> {
        let r = self.os_read(buf);
        match crate::io::failure(r) {
            Some(e) => Err(e),
            None => crate::io::counted(r, buf.len()),
        }
    }
}
