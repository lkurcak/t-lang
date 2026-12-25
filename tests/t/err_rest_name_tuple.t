fn f(t: (u8, u8, u8)) -> u8 {
    let (a, rest @ ..) = t;
    a
}

fn main() {}
// error: only a slice's `..` can have a name, `[first, rest @ ..]`: these values can be of different types, so they're no slice
