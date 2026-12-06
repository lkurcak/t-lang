// The same where a function is named.
fn match(x: u8) -> u8 {
    x
}

fn main() {
    let _ = match(1);
}
// error: `match` is a keyword, so it can't be a name
