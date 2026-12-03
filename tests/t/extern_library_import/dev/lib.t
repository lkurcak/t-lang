use core::ffi::CStr;

extern fn dev_count(name: CStr) -> u64;

/// How long `name` is, as C counts.
export fn count(name: CStr) -> u64 {
    // SAFETY: `dev_count` only reads the name, up to its 0.
    unsafe { dev_count(name) }
    // error: `dev::dev_count` is a C function, which the interpreter can't call
}
