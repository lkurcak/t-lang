// Only a range of `usize`s is bounded: one of `u8`s isn't, so its
// `enumerate` still says it may panic, though no range of `u8`s could
// make it (docs/124-ranges-bounded.md).
fn last(n: u8) -> usize with {} {
    let mut k = 0;
    for (i, _x) in (0..n).enumerate() {
        k = i;
    }
    k
}

fn main() {}
// error: `next` may panic, but `last` doesn't say `with panic`
