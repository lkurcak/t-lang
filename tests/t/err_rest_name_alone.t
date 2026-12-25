fn f(xs: &[u8]) -> usize {
    match xs { rest @ .. => rest.len() }
}

fn main() {}
// error: `..` stands for the values of a tuple, a variant, an array or a slice that the patterns beside it don't name, so it can only be one of those: `(a, ..)`
