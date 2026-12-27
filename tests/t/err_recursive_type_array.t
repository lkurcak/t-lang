// So in an array, which needs a `Box` round each `Tree`.
enum Tree { Leaf(u8), Node([Tree; 2]) }

fn main() {}
// error: `Tree` contains itself, so it would have infinite size
