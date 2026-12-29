// `&s`, used as a `&str`, lends `s`: what's got from it can't outlive it.
use alloc::string::String;

fn name() -> &'static str with alloc {
    let s = String::from("a");
    &s
}

fn main() with alloc { name(); }
// error: `s` doesn't live long enough
