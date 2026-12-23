// `f` is given `f`, so its parameter's type is its own, whose lifetimes
// would be among its own (docs/06c-closures.md, L2).
fn main() with {} {
    let n = 1u8;
    let f = |_g| n;
    let _ = f(f);
}
// error: this closure's type would have itself in it: its parameter `_g` is of type `{closure}`
