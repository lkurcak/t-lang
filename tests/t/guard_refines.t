// What a guard proves in its arm, and what the arms after it know: that
// it didn't hold, or its pattern didn't match (docs/129-guards.md).
fn small(n: u8) -> { v: u8 | v < 10 } {
    match n {
        x if x < 10 => x,
        _ => 0,
    }
}

fn at(a: [u8; 4], o: Option<usize>) -> u8 with {} {
    match o {
        Some(i) if i >= 4 => 0,
        Some(i) => a[i],
        None => 0,
    }
}

// A chain's `let`, and a `bool` after it that reads what it binds.
fn pick(a: [u8; 4], o: Option<usize>, p: Option<usize>) -> u8 with {} {
    match o {
        Some(i) if let Some(j) = p && i < 4 && j < 4 => a[i] / 2 + a[j] / 2,
        Some(i) if i < 4 => a[i],
        _ => 0,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&small(4))?;  // expect: 4
    out.line(&small(40))?; // expect: 0
    let a = [1u8, 2, 3, 4];
    out.line(&at(a, Some(2)))?;            // expect: 3
    out.line(&at(a, Some(7)))?;            // expect: 0
    out.line(&pick(a, Some(3), Some(1)))?; // expect: 3
    out.line(&pick(a, Some(3), None))?;    // expect: 4
    Ok(())
}
