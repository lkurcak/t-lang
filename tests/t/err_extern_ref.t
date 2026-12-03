// A `&str` isn't C's: its bytes don't end in a 0, so C would read past
// them. A `CStr` is what C's strings are.
extern fn put(s: &str);
// error: an imported `extern fn` takes integers, floats, `bool`s, `Ptr`s and `CStr`s, and references to them, to arrays of them and to slices of them, which C is lent for the call, not `&str`

fn main() {}
