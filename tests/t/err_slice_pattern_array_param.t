// `N` could be any length, which a slice's pattern is for.
fn f<const N: usize>(xs: &[u8; N]) -> u8 {
    if let [a, ..] = xs { *a } else { 0 }
}

fn main() {}
// error: this pattern is for an array of at least 1, but the value is `[u8; N]`; `as_slice()` lends one: `xs.as_slice()`
