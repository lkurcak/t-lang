// A closure's type has a lifetime for each in its fields' types, and here
// its field's type would have the closure's own in it, with its lifetimes,
// with no end. Rust refuses it too (docs/06c-closures.md, L2).
fn main() with {} {
    let mut slot = None;
    let f = || slot.is_none();
    slot = Some(f);
}
// error: this closure's type would have itself in it: it captures `slot`, of type `Option<{closure}>`
