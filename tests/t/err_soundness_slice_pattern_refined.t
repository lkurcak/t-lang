// A value of the slice, by a pattern, is as its type says.
type Digit = { d: u8 | d < 10 };

fn f(xs: &mut [Digit]) {
    if let [.., last] = xs {
        *last = 10;
    }
}

fn main() {}
// error: can't prove `d < 10` for what's written through `*last`
