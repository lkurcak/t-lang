// A `move` closure of a variable it's later put in: whether it takes
// `slot` as a copy is whether its own type is `Copy`, which is what it
// captures. There's no order to work that out in, and its type would have
// itself in it (docs/06c-closures.md, L4 and L2). It stopped `t` 0.145.1.
fn main() with {} {
    let mut slot = None;
    let f = move || slot.is_none();
    slot = Some(f);
}
// error: this closure's type would have itself in it: it captures `slot`, of type `Option<{closure}>`
