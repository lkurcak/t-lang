// A `ReadDir` dropped can't be gone on with: what it read is freed.
use core::iter::Iterator;

fn main(os: std::Os) with alloc {
    if let Ok(d) = os.fs.read_dir(".") {
        let mut d = d;
        d.discard();
        let _ = d.next(); // error: moved
    }
}
