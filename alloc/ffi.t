//! C strings of their own: `CString` (see docs/112-ffi.md).

use core::ffi::CStr;

use crate::list::List;

/// A C string on the heap: bytes that end in a 0, and have no other. It
/// lends itself as a `CStr`, which is what C is given.
///
/// It's `Discard`: dropping it frees its list.
///
/// # Invariant
///
/// The last of `bytes` is its one 0. The `unsafe` block in `as_c_str`
/// counts on it; `new` makes it so, and the field is private.
#[derive(Discard, Send, Sync)]
export struct CString {
    bytes: { b: List<u8> | b.len() > 0 },
}

impl CString {
    /// The bytes of `text` and a 0 after them, or `None` if `text` has a 0
    /// in it, where C's string would end.
    #[blame_caller]
    export fn new(text: &[u8]) -> Option<CString> with alloc {
        let mut i = 0;
        while i < text.len() {
            if text[i] == 0 {
                return None;
            }
            i += 1;
        }
        let mut bytes = List::new();
        bytes.extend_from_slice(text);
        bytes.push(0);
        Some(CString { bytes })
    }

    /// It, lent as a C string, to give C.
    export fn as_c_str(&self) -> CStr<'_> with {} {
        // SAFETY: its bytes end in its one 0 (its invariant).
        unsafe { CStr::from_bytes_unchecked(self.bytes.as_slice()) }
    }
}
