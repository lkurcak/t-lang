use core::ffi::CStr;

extern fn tcount_len(s: CStr) -> u64;

/// How many bytes `s` has before its 0, as the C library counts them.
export fn len(s: CStr) -> u64 {
    // SAFETY: `tcount_len` reads up to the 0, and nothing else.
    unsafe { tcount_len(s) }
}
