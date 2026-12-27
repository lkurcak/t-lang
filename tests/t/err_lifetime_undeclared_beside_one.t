// `'b` isn't declared, though another is.
fn shorten<'a>(x: &'a u8) -> &'b u8 { x }

fn main() {}
// error: use of undeclared lifetime `'b`
