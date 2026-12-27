// A closure is a type of its own, so what's in its variable stays one: a
// `&mut` of it isn't one of a function. It stopped `t check`.
fn two() -> u8 { 2 }

fn set(slot: &mut fn() -> u8) {
    *slot = two;
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut f = || 1u8;
    set(&mut f);
    out.line(&f())
}
// error: expected `fn() -> u8`, found `{closure}`
