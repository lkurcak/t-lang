// `b` is in `rest`.
fn f(xs: &mut [u8]) {
    if let [_, rest @ ..] = xs && let [_, b, ..] = xs {
        *b = 1;
        if let [c, ..] = rest {
            *c = 2;
        }
    }
}

fn main() {}
// error: cannot use `*xs` while `xs[1..]` is mutably borrowed
