// What a directory holds, read whole, in the order of its names' bytes, so
// `B` before `a`; what a file written since holds; and what each path is
// (docs/136-directories.md).
use std::fs::{Fs, Kind};
use std::io::{Error, ErrorKind, Stdout};

/// Each name in `.`, with what kind it is and how long.
fn list(fs: &Fs, out: &mut Stdout) -> Result<(), Error> with alloc {
    for entry in fs.read_dir(".")? {
        let entry = entry?;
        out.put(&entry.name.as_str())?;
        out.put(
            &match entry.kind {
                Kind::File => " file ",
                Kind::Dir => " dir ",
                Kind::Symlink => " link ",
                Kind::Other => " other ",
            },
        )?;
        out.line(&fs.metadata(entry.name.as_str())?.len)?;
    }
    Ok(())
}

fn main(os: std::Os) -> Result<(), Error> with alloc {
    let fs = os.fs;
    let mut out = os.stdout;
    list(&fs, &mut out)?; // expect: B.txt file 4
    // expect: a.txt file 2
    fs.write("ab.txt", "xyz".as_bytes())?;
    list(&fs, &mut out)?; // expect: B.txt file 4
    // expect: a.txt file 2
    // expect: ab.txt file 3
    fs.remove("B.txt")?;
    let mut d = fs.read_dir(".")?;
    // Gone through, it gives no more, however often it's asked.
    let mut n = 0u32;
    while let Some(entry) = d.next() {
        entry?.name.discard();
        n = core::num::wrapping_add(n, 1);
    }
    out.line(&n)?;                  // expect: 2
    out.line(&d.next().is_none())?; // expect: true
    let m = fs.metadata(".")?;
    out.line(&(m.kind == Kind::Dir))?; // expect: true
    let m = fs.symlink_metadata("a.txt")?;
    out.line(&(m.kind == Kind::File && m.len == 2))?; // expect: true
    match fs.metadata("B.txt") {
        Ok(_) => out.line(&"there")?,
        Err(e) => out.line(&e)?, // expect: not found (os error 2)
    }
    match fs.read_dir("missing") {
        Ok(_) => out.line(&"read")?,
        Err(e) => out.line(&e)?, // expect: not found (os error 2)
    }
    // A file isn't a directory: the operating system's `ENOTDIR`.
    match fs.read_dir("a.txt") {
        Ok(_) => out.line(&"read")?,
        Err(e) => out.line(&(e.kind() == ErrorKind::Other && e.os_code() == Some(20)))?, // expect: true
    }
    match fs.read_dir(".\0") {
        Ok(_) => out.line(&"read")?,
        Err(e) => out.line(&e)?, // expect: invalid input
    }
    match fs.metadata("a\0") {
        Ok(_) => out.line(&"there"),
        Err(e) => out.line(&e), // expect: invalid input
    }
}
// file: a.txt=a
// file: B.txt=Bee
