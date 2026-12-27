// `&mut m`, of a `&mut` variable where a `&mut &T` is wanted: what's written
// there is a `&T`, and would be in `m`, which writes through what it is. `b`
// isn't `mut`, and `*m = 5` wrote to it (since 0.35.0 or before).
fn set<'a, 'b>(slot: &'a mut &'b u8, v: &'b u8) {
    *slot = v;
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut a = 1u8;
    let b = 2u8;
    let mut m = &mut a;
    set(&mut m, &b);
    *m = 5;
    out.line(&b)
}
// error: expected `&'b u8`, found `&mut u8`
