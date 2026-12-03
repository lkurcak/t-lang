// Only a program can export a C function, not a library: a library
// couldn't be sure the C name it defines is its own, and adding one would
// break builds. A library may import one (docs/112-ffi.md).
fn main() {
    dev::f();
}
