// `g` holds `f`, which holds `slot`, which is given `g`: how each captures
// what it does waits for the other (docs/06c-closures.md, L4), and each
// type would have the other's in it. It stopped `t` 0.145.1.
fn main() with {} {
    let mut slot = None;
    let f = move || slot.is_none();
    let g = move || f();
    slot = Some(g);
}
// error: this closure's type would have itself in it: it captures `f`, of type `{closure}`, and that closure's type has this one in it
