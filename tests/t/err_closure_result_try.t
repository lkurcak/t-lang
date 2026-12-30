// The inner closure gives a `u64`, from which no `?` can return early. That's
// said before the lifetimes of what the outer one gives are worked out, which
// stopped `t check`, to 0.154.1.
fn f(n: &u64) -> Result<u64, ()> { Ok(*n) }
fn main() {
    let n = 1u64;
    let _g = || || f(&n)?;
}
// error: `?` returns early from this closure, but its result, `u64`, doesn't implement `core::ops::Try`
