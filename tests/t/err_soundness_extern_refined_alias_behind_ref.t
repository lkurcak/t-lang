// Nor through an alias of a refinement.
type Small = { x: u8 | x < 5 };

extern fn small(n: &mut Small);
// error: an `extern fn` takes no refinement behind a reference or an address

fn main() {}
