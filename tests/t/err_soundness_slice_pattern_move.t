// The slice still has it.
struct Fd { n: u8 }

fn f(xs: &[Fd]) -> Option<Fd> {
    match xs {
        &[a] => Some(a),
        _ => None,
    }
}

fn main() {}
// error: cannot move out of `xs[0]`, which is behind a reference: a `Fd` isn't `Copy`, and the reference doesn't own it
