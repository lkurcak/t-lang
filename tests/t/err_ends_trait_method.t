trait Go { fn go(&self) with {} ends; }
fn main() {}
// error: a trait's method can't say that every impl's `ends`: only a body is checked to, so an impl's method says it, or a default's here
