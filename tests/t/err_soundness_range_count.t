// A count kept by hand in a `for` over a range is bounded by the range's
// length, which may not fit a `u8` (docs/124-ranges-bounded.md).
fn count(a: usize, b: usize) -> u8 with {} {
    let mut n: u8 = 0;
    for _i in a..b {
        n += 1;
    }
    n
}

fn main() {}
// error: `+=` may panic, but `count` doesn't say `with panic`
