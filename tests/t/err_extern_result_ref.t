// What C gives back has no lifetime T could check: it's an address, a
// `Ptr`, which `unsafe` code lends as a reference.
extern fn current() -> &'static u8;
// error: an `extern fn` gives back an integer, a float, a `bool`, a `Ptr`, `()` or `!`, which are what C's can, not `&'static u8`

fn main() {}
