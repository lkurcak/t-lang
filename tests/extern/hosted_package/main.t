// A library imports from a C library its `t.toml` links, which any
// program using it is linked with; the program imports from it too, the
// same C function at another type, with no clash (docs/112-ffi.md).
use core::ffi::Ptr;

extern fn tcount_len(s: Ptr<u8>) -> usize;
extern fn tcount_twice(n: u64) -> u64;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&count::len(c"seven!!"))?;
    let s = b"abc\0";
    // SAFETY: the bytes end in a 0, and `tcount_len` reads up to it.
    let n = unsafe { tcount_len(Ptr::to_first(s)) };
    out.line(&n)?;
    // SAFETY: `tcount_twice` works out a number.
    out.line(&unsafe { tcount_twice(21) })?;
    Ok(())
}
// prints: 7
// prints: 3
// prints: 42
