// `f` is given `f`, and does something with it: whether `g` is moved or
// copied is whether `f` is `Copy` (docs/06c-closures.md, L4). It stopped
// `t` 0.145.1, where one that doesn't name its parameter was refused.
fn main() with {} {
    let f = |g| {
        let _h = g;
        0u8
    };
    let _ = f(f);
}
// error: this closure's type would have itself in it: its parameter `g` is of type `{closure}`
