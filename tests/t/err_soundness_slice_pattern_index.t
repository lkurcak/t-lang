// `xs[i]` may be `*a`.
fn f(xs: &mut [u8], i: { i: usize | i < xs.len() }) {
    if let [a, ..] = xs {
        xs[i] = 1;
        *a = 2;
    }
}

fn main() {}
// error: cannot borrow `*xs` as mutable more than once at a time: `xs[0]` is already mutably borrowed
