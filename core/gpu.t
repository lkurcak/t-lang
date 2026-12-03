//! The GPU: kernels, functions it runs a thread of for each index, and
//! their code, PTX, NVIDIA's (docs/114-kernels.md).
//!
//! A kernel is an ordinary function, `#[kernel]`, with no effects. Its
//! first parameter is its thread's index, `i`; an `&mut T` or `&T` is the
//! thread's own element `i` of a buffer, a `&[T]` a whole buffer, which
//! every thread reads, and a value, of a `Plain` type, the same for every
//! thread. It runs for each index below the length of every buffer it's
//! given an element of: what it does is what this loop does, in whatever
//! order, to the bit, but for a NaN's,
//!
//! ```text
//! for i in 0..out.len() { add(i, &mut out[i], &a[i], &b[i]) }
//! ```
//!
//! as each thread writes its own elements, and reads only what none writes.
//! A library such as t-libs' `cuda` loads `ptx()`, and launches each
//! kernel by its name, given what `Ptx::params` says it takes.

use crate::ffi::CStr;
use crate::str::SplitWhitespace;

/// The kernels of a package, as `t build` compiled them: their PTX, one
/// module, each by its function's name, and what each takes. Only `ptx()`
/// makes one, so what it says a kernel takes is the compiler's: a launch
/// that passes each parameter what `params` says, and only that, gives the
/// kernel the buffers it's given, and no other memory (lemma K6 of
/// docs/114-kernels.md).
#[derive(Copy, Discard)]
export struct Ptx {
    /// The PTX, and its 0; then a line for each kernel, of its name and, for
    /// each parameter after its index, a word: `w`, `r`, `a` or `v`, for
    /// `Param::Write`, `Read`, `All` or `Value`, and how many bytes its `T`
    /// takes, as `w4`.
    bytes: { b: &'static [u8] | b.len() > 0 },
}

/// The kernels of the package that calls it: what `t build` compiled them
/// to, with clang, which must have its NVPTX target. The interpreter can't
/// make it.
#[intrinsic]
export fn ptx() -> Ptx;

impl Ptx {
    /// The PTX, for CUDA to load.
    export fn text(self) -> CStr<'static> with {} {
        match CStr::from_bytes(self.bytes) {
            Some(c) => c,
            None => c"",
        }
    }

    /// What kernel `name` takes after its index, a `Param` for each of its
    /// parameters, in order; or `None` if the package has no kernel called
    /// `name`.
    export fn params(self, name: &str) -> Option<Params> with {} {
        let b = self.bytes;
        let mut at = 0;
        while at < b.len() && b[at] != 0 invariant at <= b.len() {
            at += 1;
        }
        if at >= b.len() {
            return None;
        }
        let table = crate::str::from_utf8(b.slice(at + 1..b.len()))?;
        for line in table.lines() {
            let mut words = line.split_whitespace();
            if words.next() == Some(name) {
                return Some(Params { words });
            }
        }
        None
    }
}

/// How a launch passes a kernel's parameter, after its index, and how many
/// bytes its `T` takes, a `Plain` type's, at least one.
#[derive(Copy, Discard, Debug, Eq)]
export enum Param {
    /// `&mut T`: its thread's own element of a buffer of `T`s, to write.
    Write(usize),
    /// `&T`: its thread's own element of a buffer of `T`s, to read.
    Read(usize),
    /// `&[T]`: a whole buffer of `T`s, which every thread reads.
    All(usize),
    /// `T`: a value, the same for every thread.
    Value(usize),
}

/// The parameters of a kernel, after its index, as `Ptx::params` finds
/// them.
#[derive(Copy, Discard)]
export struct Params { words: SplitWhitespace<'static> }

impl Iterator for Params {
    type Item = Param;
    effect e = {};

    fn next(&mut self) -> Option<Param> {
        let word = self.words.next()?;
        let (kind, size) = word.split_at(1)?;
        let size: usize = match size.parse() {
            Ok(n) => n,
            Err(_) => return None,
        };
        match kind {
            "w" => Some(Param::Write(size)),
            "r" => Some(Param::Read(size)),
            "a" => Some(Param::All(size)),
            "v" => Some(Param::Value(size)),
            _ => None,
        }
    }
}
