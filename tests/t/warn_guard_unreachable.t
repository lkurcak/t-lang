// An arm with a guard can be unreachable, and makes none of the arms
// after it so.
fn f(o: Option<u8>) -> u8 {
    match o {
        _ => 0,
        Some(x) if x > 1 => x,
    }
}

fn g(o: Option<u8>) -> u8 {
    match o {
        Some(x) if x > 1 => x,
        Some(x) if x > 0 => x,
        Some(_) => 1,
        None => 0,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&f(Some(3)))?; // expect: 0
    out.line(&g(Some(1)))?; // expect: 1
    Ok(())
}
// warning: unreachable pattern: the arms above already match everything it would
