// `to_digit` gives a digit less than its radix, so a number of base 10
// made a digit at a time is at most ten times what it was, plus 9.
fn number(s: &str) -> Option<u32> with {} {
    let mut n: u32 = 0;
    for c in s.chars() {
        let d = c.to_digit(10)?;
        if n > 400_000_000 {
            return None;
        }
        n = n * 10 + d;
    }
    Some(n)
}

fn hex(c: char) -> u8 with {} {
    match c.to_digit(16) {
        Some(d) => d as u8 * 16,
        None => 0,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&number("4096").unwrap_or(0))?;     // expect: 4096
    out.line(&number("40x").is_none())?;         // expect: true
    out.line(&number("9999999999").is_none())?;  // expect: true
    out.line(&hex('f'))?;                        // expect: 240
    out.line(&hex('g'))?;                        // expect: 0
    Ok(())
}
