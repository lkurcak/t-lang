// What a directory read is freed when its `ReadDir` is dropped, however
// the loop over it ends: gone through, left by `break` or by `return`, or
// by `?`; and never gone through at all. The interpreter checks that
// each was, as it checks that each file is closed.
use core::iter::Iterator;
use std::fs::Fs;
use std::io::Error;

/// The first name in `.` that starts with `b`, leaving the loop by `return`.
fn first_b(fs: &Fs) -> Result<bool, Error> with alloc {
    for entry in fs.read_dir(".")? {
        if entry?.name.as_str().starts_with("b") {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Fails at the first entry, by `?`.
fn fail_at_first(fs: &Fs) -> Result<(), Error> with alloc {
    for entry in fs.read_dir(".")? {
        entry?.name.discard();
        let _ = fs.metadata("missing")?;
    }
    Ok(())
}

fn main(os: std::Os) -> Result<(), Error> with alloc {
    let fs = os.fs;
    let mut out = os.stdout;
    let mut i = 0u32;
    let mut seen = 0usize;
    while i < 3000 {
        let d = fs.read_dir(".")?;
        if i % 3 == 0 {
            d.discard();
        } else {
            for entry in d {
                seen = core::num::wrapping_add(seen, entry?.name.len());
                if i % 3 == 1 {
                    break;
                }
            }
        }
        i = core::num::wrapping_add(i, 1);
    }
    out.line(&seen)?;                      // expect: 15000
    out.line(&first_b(&fs)?)?;             // expect: true
    out.line(&fail_at_first(&fs).is_err()) // expect: true
}
// file: a.txt=a
// file: b.txt=b
