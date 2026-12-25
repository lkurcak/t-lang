// What's left of a slice is only ever behind a reference.
fn f(xs: &[u8]) -> usize {
    match xs {
        &[_, rest @ ..] => rest.len(),
        _ => 0,
    }
}

fn main() {}
// error: what `..` stands for here is a `[u8]`, which can only be behind a reference: leave out the `&` before the `[`, and what the pattern binds is borrowed
