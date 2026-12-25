fn f(x: Option<u8>) -> u8 {
    match x {
        all @ Some(_) => all.unwrap_or(0),
        None => 0,
    }
}

fn main() {}
// error: only a slice's `..` can have a name, `[first, all @ ..]`; to name a value that a pattern takes apart, bind it, `all`, and `match` on that
