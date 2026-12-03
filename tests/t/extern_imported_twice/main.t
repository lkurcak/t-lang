// Two libraries may import the same C function, even at different types:
// each calls it through a C name of its own, so neither breaks a program
// using both (docs/112-ffi.md).
fn main() {
    let _x = a::run();
    let _y = b::run();
}
