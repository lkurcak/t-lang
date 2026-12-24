//! Calling C, and being called by it (see docs/112-ffi.md): C's
//! addresses, `Ptr`, and its strings, `CStr`.
//!
//! An `extern fn` takes references for the length of a call: `&mut n` for
//! C to write a result in, a `&[f32]` for it to read, a `&mut [u8]` for it
//! to fill. What C keeps between calls, or gives back, is an address, a
//! `Ptr`, which T looks behind only in `unsafe` code.

/// An address of a `T`, or of none, `null()`: one C gave back, or one T
/// gives C to keep. A handle of C's is one, of a type C never shows
/// (`Ptr<Sqlite>`, for an `export struct Sqlite {}` of the program's), and
/// so is memory C owns.
///
/// T looks behind one only in `unsafe` code, a copy at a time: `read` and
/// `write`, or `slice` and `slice_mut`, which lend what's there as a slice.
/// There's no `*p`, and no arithmetic: how far to look is said by `slice`'s
/// length.
///
/// It lends nothing, so it has no lifetime, and it's `Copy`: that what's
/// at the address is there is for the `unsafe` code using it to know. It
/// isn't `Send` or `Sync`: whether a handle may go to another thread is
/// C's to say, which a type wrapping it says, by an `unsafe impl`.
#[derive(Copy, Discard)]
#[intrinsic]
export struct Ptr<T> {}

impl<T> Ptr<T> {
    /// The address of nothing: C's `NULL`.
    #[intrinsic]
    export fn null() -> Ptr<T> ends;

    /// Is it `null()`? C gives back one where it has nothing to give.
    #[intrinsic]
    export fn is_null(self) -> bool ends;

    /// The address of what `r` points to, for C to read, as long as it's
    /// there. Nothing may write through it: what T knows of a value
    /// changes only through a `&mut` (lemma F2 of docs/112-ffi.md).
    #[intrinsic]
    export fn to(r: &T) -> Ptr<T> ends;

    /// The address of `s`'s first value, and so of all of them, in a row,
    /// for C to read: as `to`, but for an empty slice too.
    #[intrinsic]
    export fn to_first(s: &[T]) -> Ptr<T> ends;

    /// The same address, of a `U`: a `void *` of C's, or what it points to
    /// as C says it is.
    #[intrinsic]
    export fn cast<U>(self) -> Ptr<U> ends;

    /// The `n` values at the address, in a row, as a slice.
    ///
    /// # Safety
    ///
    /// Unless `n` is 0, the address isn't null, and is aligned for a `T`,
    /// and `n` values of `T` are there, one after another, which nothing
    /// writes while the slice lives, T or C. They take at most the
    /// greatest `isize` of bytes, as anything in memory does, so a slice's
    /// length is at most that (docs/137-t-grep-found.md).
    #[intrinsic]
    export fn slice<'a>(self, n: usize) -> { s: &'a [T] | s.len() == n } with unsafe ends;

    /// The `n` values at the address, in a row, as a slice to change.
    ///
    /// # Safety
    ///
    /// As `slice`'s, and they're no value of T's but those: memory C owns,
    /// which nothing else reads or writes while the slice lives.
    #[intrinsic]
    export fn slice_mut<'a>(self, n: usize) -> { s: &'a mut [T] | s.len() == n } with unsafe ends;
}

impl<T: Copy> Ptr<T> {
    /// A copy of the value at the address.
    ///
    /// # Safety
    ///
    /// The address isn't null, and is aligned for a `T`, and a `T` is
    /// there.
    #[intrinsic]
    export fn read(self) -> T with unsafe ends;

    /// Writes `value` at the address.
    ///
    /// # Safety
    ///
    /// The address isn't null, and is aligned for a `T`, and is of memory
    /// for one that's no value of T's: C's, as C gave it, or said it may
    /// be written. Not one `to` gave.
    #[intrinsic]
    export fn write(self, value: T) with unsafe ends;
}

/// A C string, borrowed: bytes that end in a 0, which C reads up to, and
/// has no other 0. It's what an `extern fn` that takes a `CStr` gives C, a
/// `const char *`.
///
/// A literal is one, `c"vadd"`, as is what `from_bytes` finds in bytes,
/// and what `alloc::ffi::CString` lends; one of C's, a `Ptr<u8>`, is one by
/// `from_ptr`.
#[derive(Copy, Discard)]
export struct CStr<'a> {
    /// Its bytes and the 0, which is its last and only one.
    bytes: { b: &'a [u8] | b.len() > 0 },
}

impl<'a> CStr<'a> {
    /// The bytes of `b` up to, and with, its first 0, or `None` if it has
    /// none.
    export fn from_bytes(b: &'a [u8]) -> Option<CStr<'a>> with {} {
        let mut i = 0;
        while i < b.len() {
            if b[i] == 0 {
                return Some(CStr { bytes: b.slice(0..i + 1) });
            }
            i += 1;
        }
        None
    }

    /// `b`, as a C string.
    ///
    /// # Safety
    ///
    /// `b`'s last byte is a 0, and it has no other.
    export fn from_bytes_unchecked(b: { b: &'a [u8] | b.len() > 0 }) -> CStr<'a> with unsafe ends {
        CStr { bytes: b }
    }

    /// The C string at `p`, up to its 0.
    ///
    /// # Safety
    ///
    /// `p` isn't null, and the bytes from it on, up to and with a 0, are
    /// there, and nothing writes them while it lives, T or C.
    #[intrinsic]
    export fn from_ptr(p: Ptr<u8>) -> CStr<'a> with unsafe ends;

    /// Its bytes, without the 0.
    export fn to_bytes(self) -> &'a [u8] with {} ends {
        let b = self.bytes;
        b.slice(0..b.len() - 1)
    }

    /// Its bytes and the 0.
    export fn to_bytes_with_nul(self) -> { b: &'a [u8] | b.len() > 0 } with {} ends { self.bytes }

    /// Its text, without the 0, or `None` if its bytes aren't UTF-8.
    export fn to_str(self) -> Option<&'a str> with {} { crate::str::from_utf8(self.to_bytes()) }

    /// Where its first byte is, to give C, as an `extern fn` that takes it
    /// does.
    export fn as_ptr(self) -> Ptr<u8> with {} ends { Ptr::to_first(self.bytes) }
}
