// `take(2)` of three gives two, not three.
fn three(xs: { xs: &[u8] | xs.len() == 3 }) -> { n: usize | n == 3 } with {} {
    let it = xs.iter().take(2);
    it.len()
}

fn main() {
    let _ = three([1u8, 2, 3].as_slice());
}
// error: can't prove `n == 3` for the result of `three`
