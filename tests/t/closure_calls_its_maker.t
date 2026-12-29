// What calls of a closure do may come back to itself: one that calls the
// function that gave it, or one that gives it, does what it does, and nothing
// more by that (lemma V3 of docs/06c.1-opaque-types.md).
use alloc::boxed::Box;

fn down(n: i64) -> impl Fn(i64) -> i64 + Discard {
    move |x: i64| if x <= 0 { n } else { down(n)(x - 1) }
}

fn even() -> impl Fn(u64) -> bool + Discard { |n| if n == 0 { true } else { odd()(n - 1) } }

fn odd() -> impl Fn(u64) -> bool + Discard { |n| if n == 0 { false } else { even()(n - 1) } }

// It does something, too: once, and by way of what it calls.
fn last() -> impl Fn(u64) -> u64 + Discard {
    |n| {
        let next = last();
        let go = move || next(n - 1);
        if n == 0 { *Box::new(4) } else { go() }
    }
}

fn hold<F: Fn() -> i64 + Discard>(f: F) -> impl Fn() -> i64 + Discard { move || f() }

// Its type is an argument of what it calls, and says what it does.
fn within() -> impl Fn() -> i64 + Discard {
    || if *Box::new(1i64) == 1 { 5 } else { hold(again)() }
}

fn again() -> i64 { within()() }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(down(3)(5))?; // expect: 3
    for x in (0..2i64).map(|n| down(n)).map(|h| h(5)) {
        out.line(x)?; // expect: 0
        // expect: 1
    }
    let is_even = even();
    let is_odd = move |n: u64| !is_even(n);
    out.line(is_odd(7))?; // expect: true
    out.line(last()(3))?; // expect: 4
    let kept = within();
    let call = move || kept();
    out.line(call())?; // expect: 5
    Ok(())
}
