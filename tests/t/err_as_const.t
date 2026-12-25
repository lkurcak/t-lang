// A const's name after `as` is no type, and is said to be a const's, as it
// is after a `:`.
const LEN: usize = 3;

fn main() {
    let _ = 1u8 as LEN;
}
// error: `LEN` is a const: it can be a length, not a type
