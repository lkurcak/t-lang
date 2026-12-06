// A length is a `usize`, which may be 32 bits wide: one that doesn't fit
// in 32 is refused, as a `usize` literal is.
fn first(a: &[(); 4294967296]) -> () { a[0] }

fn main() {
    let _ = first;
}
// error: `4294967296` may not fit in a `usize`, which may be 32 bits wide, whose values are then 0 to 4294967295
