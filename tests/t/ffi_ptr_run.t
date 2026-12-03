// An address T made of its own values, read through in `unsafe` code, as
// C would read it, and C strings, run the same by the interpreter and
// compiled (docs/112-ffi.md).
use alloc::ffi::CString;
use core::ffi::{CStr, Ptr};

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let a: [u32; 3] = [7, 8, 9];
    let p = Ptr::to_first(a.as_slice());
    let one: u32 = 5;
    let q = Ptr::to(&one);
    // SAFETY: `p` is of `a`'s three values, `q` of `one`, which nothing
    // changes while they're read.
    let (first, all, five) = unsafe { (p.read(), p.slice(3), q.read()) };
    out.line(&first)?;  // expect: 7
    out.line(&all[2])?; // expect: 9
    out.line(&five)?;   // expect: 5
    let none: Ptr<u64> = Ptr::null();
    out.line(&none.is_null())?; // expect: true
    out.line(&p.is_null())?;    // expect: false
    // SAFETY: no values are read.
    let empty = unsafe { none.slice(0) };
    out.line(&empty.len())?; // expect: 0
    let c = c"vadd\t\u{e9}";
    out.line(&c.to_bytes().len())?;          // expect: 7
    out.line(&c.to_bytes_with_nul().len())?; // expect: 8
    if let Some(s) = c.to_str() {
        out.line(s)?; // expect: vadd	é
    }
    // SAFETY: the literal's bytes end in a 0, and never change.
    let d = unsafe { CStr::from_ptr(c.as_ptr()) };
    out.line(&d.to_bytes().len())?; // expect: 7
    match CStr::from_bytes(b"ab\0cd") {
        Some(s) => out.line(&s.to_bytes().len())?, // expect: 2
        None => out.line("none")?,
    }
    out.line(&CStr::from_bytes(b"abc").is_none())?; // expect: true
    let owned = CString::new(b"hello");
    if let Some(owned) = owned {
        out.line(&owned.as_c_str().to_bytes_with_nul().len())?; // expect: 6
    }
    out.line(&CString::new(b"a\0b").is_none())?; // expect: true
    Ok(())
}
