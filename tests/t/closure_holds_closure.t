// A closure that holds another holds what that one borrows: its type has
// the other's lifetimes among its own (docs/06c-closures.md, L1). So do one
// that's given another, and one that gives one.
use alloc::boxed::Box;

fn run<G: FnOnce() -> usize>(g: G) -> usize with G::e { g() }

fn ask<F: Fn(&str) -> bool>(keep: &F, line: &str) -> bool with F::e { keep(line) }

#[derive(Discard)]
struct W<F> { f: F }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    // By `&`, and handed to a generic function: `t` 0.145.0 panicked here,
    // "region `Erased` wasn't numbered".
    let pattern = "abc";
    let len = || pattern.len();
    out.line(&run(|| len()))?;                  // expect: 3
    // By value.
    let s = Box::new(41u64);
    let keep = || *s + 1;
    let outer = move || keep();
    out.line(&outer())?;                        // expect: 42
    // In a tuple, in a struct, and two deep.
    let pair = (keep, 1u64);
    let both = move || (pair.0)() + pair.1;
    out.line(&both())?;                         // expect: 43
    let w = W { f: keep };
    let field = move || (w.f)();
    let deep = move || field() + 1;
    out.line(&deep())?;                         // expect: 43
    // Given one, and giving it back: the one given is the one got.
    let id = |k| k;
    let same = id(keep);
    out.line(&same())?;                         // expect: 42
    let give = move || keep;
    let got = give();
    out.line(&got())?;                          // expect: 42
    // One that gives a closure of what it's given: the closure it gives
    // borrows for as long as the argument does, whatever that is.
    let adder = |x: &Box<u64>| move |y: u64| **x + y;
    let add = adder(&s);
    out.line(&add(9))?;                         // expect: 50
    // A reference another closure gave, moved in, while that closure's
    // result's lifetime is still to work out.
    let first = |x: &Box<u64>| x;
    let r = first(&s);
    let read = move || **r;
    out.line(&read())?;                         // expect: 41
    // One that borrowed a variable later given another closure: its
    // lifetimes come after that one's, though it's written before it, and
    // after those of the closure written in that one's body.
    let n = 7u8;
    let mut slot = None;
    let empty = || slot.is_none();
    out.line(&empty())?;                        // expect: true
    slot = Some(|x: &(u8, u8)| {
        let more = || n;
        if x.0 > more() { &x.0 } else { &x.1 }
    });
    if let Some(pick) = slot {
        out.line(&(*pick(&(9, 2))))?;           // expect: 9
    }
    // Threads lent a closure that captured a `&str`, as a grep's would be.
    let wanted = |line: &str| line.contains(pattern);
    let (a, b) = (
        os.threads.spawn(|| ask(&wanted, "xabcx")),
        os.threads.spawn(|| ask(&wanted, "xacbx")),
    );
    let (a, b) = (a.join(), b.join());
    out.line(&a)?;                              // expect: true
    out.line(&b)?;                              // expect: false
    Ok(())
}
