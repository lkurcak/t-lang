// A library may import a C function, which it wraps in a safe one, and a
// program using it links the C library its `t.toml` says (docs/112-ffi.md).
fn main() {
    let _n = dev::count(c"seven!!");
}
