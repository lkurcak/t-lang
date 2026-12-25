// What's called after `by` must end, whether the function it's in says so
// or not: what never gives anything back proves anything of it
// (docs/139-by.md, lemma B3).
use alloc::boxed::Box;

fn never(n: u64) -> { r: u64 | r < n && r > n } with {} { never(n) }
fn first(a: &[u8]) -> u8 with {} {
    by never(5);
    a[1000]
}
// In a closure, one in it, a method, and what a call there is given.
fn in_closures() with {} {
    let f = |n: u64| {
        by never(n);
        let g = |m: u64| {
            by never(m);
        };
        g(n);
    };
    f(3);
    by takes(never(4));
}
fn takes(_n: u64) with {} ends {}
#[derive(Discard)]
struct Seen { n: u32 }
impl Seen {
    fn quiet(&self) with {} {}
    fn all(&self) with {} {
        by self.quiet();
    }
}
const ONE: u32 = {
    by never(1);
    1
};

// By itself, of the same, and in turn.
fn same(n: u64) -> { r: u64 | r < n && r > n } with {} ends by n {
    by same(n);
    0
}
fn less(n: u64) with {} ends by n ensures n >= 0 {
    if n > 0 {
        by less(n - 1);
    }
}
fn nothing_said(n: u64) with {} ends {
    by nothing_said(n);
}
fn ping(n: u64) -> { r: u64 | r < n && r > n } with {} ends by n {
    by pong(n);
    0
}
fn pong(n: u64) -> { r: u64 | r < n && r > n } with {} ends by n { ping(n) }

// Nobody asks whether the impl a type parameter is given ends, where what
// it's a parameter of doesn't say that it does; nor where it does, as `by`
// is asked on its own.
trait Tall {
    fn tall(&self) -> { n: u32 | n > 5 } with {};
}
fn over<T: Tall>(t: &T) with {} ends ensures 1 > 0 {
    let _ = t.tall();
}
fn given<T: Tall>(t: &T) with {} {
    by over(t);
}
fn given_too<T: Tall>(t: &T) with {} ends {
    over(t);
    by over(t);
}
#[derive(Discard)]
struct Low { n: u32 }
impl Tall for Low {
    fn tall(&self) -> { n: u32 | n > 5 } with {} {
        loop {}
    }
}
fn low(l: &Low) with {} {
    by over(l);
}

// What's dropped after it, and what's compared.
struct Slow { n: u32 }
impl Discard for Slow {
    fn discard(self) with {} {
        let Slow { n: _ } = self;
        loop {}
    }
}
impl Eq for Slow {
    fn eq(&self, _to: &Slow) -> bool with {} {
        loop {}
    }
}
fn slow() -> Slow with {} ends { Slow { n: 1 } }
fn drops() with {} {
    by slow();
}
fn yes(_b: bool) with {} ends {}
fn compares(a: &Slow, b: &Slow) with {} {
    by yes(*a == *b);
}
fn main() {}
// error: what's after `by` must end, but it calls `never`, which doesn't say that it does
// error: what's after `by` must end, but it calls `never`, which doesn't say that it does
// error: what's after `by` must end, but it calls `never`, which doesn't say that it does
// error: what's after `by` must end, but it calls `never`, which doesn't say that it does
// error: what's after `by` must end, but it calls `quiet`, which doesn't say that it does
// error: what's after `by` must end, but it calls `never`, which doesn't say that it does
// error: can't prove `n` goes down in this call of `same` by itself
// error: `nothing_said` says it `ends`, but calls itself, and nothing says what gets smaller
// error: can't prove `n`, which `pong` ends by, is less here than what `ping` does, which it may call in turn
// error: can't prove `n`, which `ping` ends by, is less here than what `pong` does, which it may call in turn
// error: what's after `by` must end, but it uses the `Tall` of a `T`, of which nothing says that it ends
// error: what's after `by` must end, but it uses the `Tall` of a `T`, of which nothing says that it ends
// error: what's after `by` must end, but it uses the `Tall` of a `Low`, whose `tall` doesn't say that it does
// error: what's after `by` must end, but it drops a `Slow`, whose `discard` doesn't say that it does
// error: what's after `by` must end, but it compares a `Slow`, whose `eq` doesn't say that it does
