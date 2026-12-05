// A failed proof hides what's said after it of a function's effects that
// nothing in it has, as what's left to panic may follow from what failed:
// `says` comes after `fails` in the order, which doesn't call it. Checked
// at once, `says` may be checked before `fails` is known to fail; what it
// says of its `with panic` is then dropped (docs/121-errors-at-once.md).
fn need(n: { n: u8 | n < 3 }) -> u8 with {} {
    n
}

fn fails(x: u8) -> u8 with {} {
    need(x) // error: can't prove `n < 3` for argument `n` of `need`
}

fn says() -> u8 with panic {
    1
}

fn main() with panic {
    let _ = fails(1);
    let _ = says();
}
