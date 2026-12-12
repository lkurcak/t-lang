// As `err_index_range.t`, of an array written through: `slice_mut`'s.
fn main() {
    let mut a: [u8; 4] = [1, 2, 3, 4];
    let t = &mut a[1..3];
    t[0] = 9;
}
// error: `[..]` takes one index, not a range: the values from one index up to another are `a.slice_mut(1..3)`, a reference to them, so with no `&mut` before it
