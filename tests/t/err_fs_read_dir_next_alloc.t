// Each name a `ReadDir` gives is a new `String`: going on is `with alloc`.
use core::iter::Iterator;
use std::fs::ReadDir;

fn next(d: &mut ReadDir) -> bool with {} {
    d.next().is_some() // error: alloc
}

fn main(os: std::Os) with alloc {
    if let Ok(mut d) = os.fs.read_dir(".") {
        let _ = next(&mut d);
    }
}
