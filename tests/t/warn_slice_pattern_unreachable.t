// Every slice of two or more is one of one or more; and those of none, of
// one, and of more are all there are.
fn f(xs: &[u8]) -> u8 {
    match xs {
        [a, ..] => *a,
        [a, b, ..] => *a ^ *b,
        [] => 0,
        _ => 1,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&f(&[1, 2]))?; // expect: 1
    Ok(())
}
// warning: unreachable pattern: the arms above already match everything it would
// warning: unreachable pattern: the arms above already match everything it would
