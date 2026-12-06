// In a function, `export` is a name, unless an item follows: then it's the
// keyword, which can't be there.
fn main() {
    let export = 1u8;
    let _ = export;
    export struct S {}
}
// error: what's in a function can't be `export`: only it can see it
