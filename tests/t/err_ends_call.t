// A call that leads back to a function that says it ends, where what it
// ends by isn't less, or isn't said (docs/138-ends.md, lemma E3).
fn same(n: u64) with {} ends by n {
    if n > 0 { same(n) }
}
// The parameter is what it was when the function was called.
fn put_back(mut n: { n: u64 | n < 9 }) with {} ends by n {
    if n < 8 {
        n = n + 1;
    }
    if n > 1 { put_back(n - 1) }
}
fn below_zero(n: i64) with panic ends by n { below_zero(n - 1) }
fn nothing_said(n: u64) with {} ends {
    if n > 0 { nothing_said(n - 1) }
}
fn ping(n: u64) with {} ends by n {
    if n > 0 { pong(n) }
}
fn pong(n: u64) with {} ends by n {
    if n > 0 { ping(n - 1) }
}
// What it calls has to say so too, and what it's given says nothing.
fn quiet() with {} {}
fn asks() with {} ends { quiet() }
fn given(f: fn(u64) with {}) with {} ends { f(1) }
fn closure() with {} ends {
    let f = |_x: u64| {
        loop {}
    };
    f(1)
}
// The theorem that no number is less than itself and more: only a call that
// never gives back says so.
fn absurd(n: u64) -> { r: u64 | r < n && r > n } with {} ends by n { absurd(n) }
fn main() {}
// error: can't prove `n` goes down in this call of `same` by itself
// error: can't prove `n` goes down in this call of `put_back` by itself
// error: can't prove `n` goes down in this call of `below_zero` by itself
// error: `nothing_said` says it `ends`, but calls itself, and nothing says what gets smaller
// error: can't prove `n`, which `pong` ends by, is less here than what `ping` does, which it may call in turn
// error: `asks` says it `ends`, but calls `quiet`, which doesn't say that it does
// error: `given` says it `ends`, but calls a function it's given, or a closure, of which nothing says that it ends
// error: `closure` says it `ends`, but calls a function it's given, or a closure, of which nothing says that it ends
// error: can't prove `n` goes down in this call of `absurd` by itself
