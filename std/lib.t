//! The std library: what a program running on an operating system can
//! use, beside `core` and `alloc`. It's written in T, checked like any
//! other code. What the checker takes on trust is its intrinsic types and
//! their intrinsic methods: the streams of `io` (docs/19-std-io.md,
//! docs/47-io.md), with the terminal's raw mode and size; `env`'s
//! arguments and variables; `fs`'s files (docs/48-files.md); `time`'s
//! clock and `entropy`'s bytes (docs/49-time-entropy-terminal.md); and
//! `thread`'s, which start and join threads (docs/41-threads.md).
//!
//! Nothing here is ambient: a function can read or write, tell the time,
//! or take entropy only through what it was given. It all starts out in
//! the `Os` that `main` takes, and no code can make any of it.
//!
//! What a program ends with, its exit status, is what `main` gives back:
//! 0 for `()`, 1 for an `Err`, and any of 0 to 255 for an `ExitCode`.
//!
//! Nothing here is in the prelude: a program says what it uses.

export mod entropy;
export mod env;
export mod fs;
export mod io;
pub mod rt;
export mod thread;
export mod time;

use crate::entropy::Entropy;
use crate::env::{Args, Env};
use crate::fs::Fs;
use crate::io::{Stderr, Stdin, Stdout};
use crate::thread::Threads;
use crate::time::Clock;

/// What a program can do to the world outside it, and what it's told by
/// it: the operating system's streams, the program's arguments and
/// environment, its files, the time, unguessable bytes, and starting
/// threads. `fn main(os: Os)` is given the only one there is, and passes
/// on what each part of the program needs.
///
/// ```
/// use core::io::Error;
/// use std::Os;
///
/// fn main(os: Os) -> Result<(), Error> {
///     let mut out = os.stdout;
///     for arg in os.args.iter() {
///         out.line(&f"hello, {arg}")?;
///     }
///     Ok(())
/// }
/// ```
#[derive(Discard, Send, Sync)]
export struct Os {
    /// Where input comes from: the terminal, or a file or pipe instead.
    export stdin: Stdin,
    /// Where output goes.
    export stdout: Stdout,
    /// Where errors go, so they're seen even when the output isn't.
    export stderr: Stderr,
    /// The arguments it was started with.
    export args: Args,
    /// The variables of its environment.
    export env: Env,
    /// The files it can read and write.
    export fs: Fs,
    /// What time it is.
    export clock: Clock,
    /// Bytes no one can guess.
    export entropy: Entropy,
    /// The right to start threads.
    export threads: Threads,
}

/// The status a program ends with, when `main` gives it back: 0 says it
/// went as it should, and anything else, up to 255, what went wrong, as
/// each program says. A grep ends with 0 when it found something, 1 when
/// it found nothing, and 2 when something failed.
///
/// 101 is what a panic ends with, and 1 what an error `main` gives back
/// does: a program that gives either back itself can't be told from one
/// that panicked, or failed so.
///
/// ```
/// use std::{ExitCode, Os};
///
/// fn main(os: Os) -> ExitCode {
///     if os.args.is_empty() { ExitCode::new(2) } else { ExitCode::success() }
/// }
/// ```
#[derive(Discard, Copy, Debug, Eq, Send, Sync)]
export struct ExitCode { code: u8 }

impl ExitCode {
    /// The status `code`.
    export fn new(code: u8) -> ExitCode { ExitCode { code } }

    /// 0: it went as it should.
    export fn success() -> ExitCode { ExitCode { code: 0 } }

    /// 1: something went wrong.
    export fn failure() -> ExitCode { ExitCode { code: 1 } }

    /// Its number.
    export fn code(&self) -> u8 { self.code }
}
