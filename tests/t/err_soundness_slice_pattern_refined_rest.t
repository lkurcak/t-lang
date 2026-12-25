// What's left is a slice of the same values: a `&mut [u8]` could put a 200
// there.
type Digit = { d: u8 | d < 10 };

fn fill(xs: &mut [u8]) {
    for x in xs.iter_mut() {
        *x = 200;
    }
}

fn f(xs: &mut [Digit]) {
    if let [_, rest @ ..] = xs {
        fill(rest);
    }
}

fn main() {}
// error: can't prove `d < 10` of what `fill` may write behind argument `xs`
