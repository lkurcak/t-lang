use core::ffi::Ptr;

extern fn strlen(s: Ptr<u8>) -> u64;

export fn run() -> u64 {
    let s = b"ab\0";
    // SAFETY: as `a`'s: the bytes end in a 0.
    unsafe { strlen(Ptr::to_first(s)) }
}
