// What `f`'s closures are named by leads to `f`'s `Item` again, and that's
// no cycle: its `Item` is a `usize` whatever `peek` is given.
fn f(n: usize) -> impl Iterator<Item: Discard + core::fmt::Display> + Discard {
    let peek = |x| {
        let _ = &x;
        true
    };
    (0..3usize).map(move |i| {
        if n > 0 {
            peek(f(n - 1).next());
        }
        i
    })
}

// One `impl` around itself, at another type.
fn some<I: Iterator<Item: Discard> + Discard>(i: I) -> impl Iterator<Item: Discard> + Discard {
    i.map(|x| Some(x))
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    for x in f(2) {
        out.line(x)?; // expect: 0
        // expect: 1
        // expect: 2
    }
    out.line(some(some(0..3usize)).count())?; // expect: 3
    Ok(())
}
