fn f(n: u64) with {} where u64: Eq ends {}
fn main() {}
// error: a function says once that it `ends`, right after its effects, before its `where` and `ensures`
