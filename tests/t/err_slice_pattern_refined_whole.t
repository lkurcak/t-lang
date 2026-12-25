// What a slice's own type says of it, a write to one of its values would
// have to prove again, which nothing proves of a slice: so it's refused, as
// `xs[0] = 1` is. `{ xs: &mut [u8] | xs.len() > 2 }`, of the reference, says
// the same, and lends any value.
fn f(xs: &mut { s: [u8] | s.len() > 2 }) {
    if let [x, ..] = xs {
        *x = 1;
    }
}

fn main() {}
// error: can't bind `x` by `&mut`: it's in `*xs`, whose type has a refinement, which a write through the reference could break
