// A count kept by hand in a `for` over a stride is bounded by what's from
// its start to its end, which may not fit a `u8`: `(0..600).step_by(2)`
// gives 300 values (docs/128-step-by.md).
fn count(a: usize, b: usize) -> u8 with {} {
    let mut n: u8 = 0;
    for _i in (a..b).step_by(2) {
        n += 1;
    }
    n
}

fn main() {}
// error: `+=` may panic, but `count` doesn't say `with panic`
