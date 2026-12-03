use core::ffi::CStr;

extern fn strlen(s: CStr) -> usize;

export fn run() -> usize {
    // SAFETY: the C library's `strlen` reads up to the 0.
    unsafe { strlen(c"abc") }
    // error: `a::strlen` is a C function, which the interpreter can't call
}
