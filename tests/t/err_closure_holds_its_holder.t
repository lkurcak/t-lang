// `g` holds `f`, which borrows `slot`, which is given `g`: each closure's
// type would have the other's in it, and so its own
// (docs/06c-closures.md, L2).
fn main() with {} {
    let mut slot = None;
    let f = || slot.is_none();
    let g = move || f();
    slot = Some(g);
}
// error: this closure's type would have itself in it
