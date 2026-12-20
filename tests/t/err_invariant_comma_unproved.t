// The clause after the comma is an invariant too, proved where the loop
// starts and each time round.
fn f(n: u8) -> u8 with {} {
    let mut i: u8 = 0;
    while i < n invariant i <= n, i < 3 {
        i = i + 1;
    }
    i
}

fn main() {
    let _ = f(5);
}
// error: can't prove `i < 3`
