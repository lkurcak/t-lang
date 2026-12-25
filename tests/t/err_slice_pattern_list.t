// A `List` isn't a slice, but lends one.
use alloc::list::List;

fn f(xs: List<u8>) -> u8 {
    match xs {
        [a, ..] => a,
        _ => 0,
    }
}

fn main() {}
// error: this pattern is for an array or a slice of at least 1, but the value is `List<u8>`; `as_slice()` lends one: `xs.as_slice()`
