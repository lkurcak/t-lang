// A module's file in a directory of its own, `sub/x.t`, isn't a program
// that directory's `t.toml` lists either: `sub` is a package of its own,
// whose program `x.t` would be both.
mod sub;
fn main() { sub::x::f(); }
