// What's left of an array would be an array, of a length worked out from
// another (docs/22-arrays.md).
fn f(xs: &[u8; 3]) -> u8 {
    let [_, rest @ ..] = xs;
    rest[0]
}

fn main() {}
// error: only what's left of a slice can have a name, not of an array: match on the array's `as_slice()`, whose `..` is a slice
