// C may write any `u8` through a `&mut`, which would break a refinement of
// what it points to, which T would go on believing.
extern fn small(n: &mut { x: u8 | x < 5 });
// error: an `extern fn` takes no refinement behind a reference or an address

fn main() {}
