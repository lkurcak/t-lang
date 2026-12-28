// A type of the program's own isn't used as what it holds, whatever its
// methods are called.
use alloc::string::String;

struct Name { text: String }

impl Name {
    fn as_str(&self) -> &str { &self.text }
}

fn f(_s: &str) {}

fn g(n: &Name) { f(n) }

fn main() {}
// error: expected `&str`, found `&Name`
