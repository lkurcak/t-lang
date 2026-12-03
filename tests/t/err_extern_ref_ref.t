// A reference to a reference would lend C a T reference, laid out as T
// lays it out: a `Ptr` is what C keeps.
extern fn keep(r: &mut &u8);
// error: an imported `extern fn` takes integers, floats, `bool`s, `Ptr`s and `CStr`s, and references to them, to arrays of them and to slices of them, which C is lent for the call, not `&mut &u8`

fn main() {}
