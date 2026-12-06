// A list of values below 3 isn't made of every `u8` below 10: nothing
// says what `collect` puts in a collection is what was given, so a
// collection's refined values are never taken to be (docs/127-collect.md,
// "What it doesn't do").
// error: can't prove `x < 3` for `l`
use alloc::list::List;

fn first(l: &List<{ x: u8 | x < 3 }>) -> { x: u8 | x < 3 } with {} {
    match l.get(9) {
        Some(x) => *x,
        None => 0,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let l: List<{ x: u8 | x < 3 }> = (0u8..10).collect();
    out.line(&first(&l))?;
    Ok(())
}
