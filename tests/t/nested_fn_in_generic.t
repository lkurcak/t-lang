// A function's bounds hold in all of its body, past a nested function too:
// what `F` gives when it's called, what `I`'s items are, and what `I` may
// do. After a nested `fn`, each was the nested one's, or none
// (retrospective 27).
fn call<F: Fn() -> u32 + Discard>(f: F) -> u32 {
    fn five() -> u32 { 5 }
    f() + five()
}

fn after<F: FnOnce() -> u32 + Discard>(f: F) -> u32 {
    let x = f();
    fn six() -> u32 { 6 }
    x + six()
}

fn first<I: Iterator<Item = u64, e = {}> + Discard>(mut it: I) -> u64 with {} {
    fn or(v: Option<u64>) -> u64 with {} {
        match v {
            Some(v) => v,
            None => 0,
        }
    }
    let got: Option<u64> = it.next();
    or(got)
}

// The nested one has bounds of its own, of a parameter with the same name.
fn both<F: Fn() -> u64 + Discard>(f: F) -> u64 {
    fn small<F: Fn() -> u8 + Discard>(g: F) -> u8 { g() }
    let x: u64 = f();
    x + small(|| 2) as u64
}

fn main(os: std::Os) -> Result<(), std::io::Error> with panic {
    let mut out = os.stdout;
    out.line(&call(|| 1))?;  // expect: 6
    out.line(&after(|| 1))?; // expect: 7
    let a = [9u64, 2];
    out.line(&first(a.into_iter()))?;      // expect: 9
    out.line(&both(|| 1000000000000u64))?; // expect: 1000000000002
    Ok(())
}
