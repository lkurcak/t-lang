// `f` is called with what `pass` does for its `b`, at its own `b`, and that's
// worked out with what `f` does, as each calls the other. It turns out to do
// nothing, so it's no bigger an effect each time round, though that isn't
// known yet where it's asked whether one of them is called at bigger types.
fn pass<effect a>(t: Option<fn() with a>) { f(0, pass, t); }

fn f<effect a, effect b>(n: u64, g: fn(Option<fn() with a>) with b, t: Option<fn() with a>) {
    if n > 1 { g(t); }
    let u: Option<fn() with b> = None;
    if n > 0 { f(n - 1, pass, u); }
}

fn stop(_t: Option<fn()>) with panic { panic("stop") }

fn quiet(_t: Option<fn()>) with {} {}

fn all() with {} { f(3, quiet, None); }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    all();
    f(1, stop, None);
    out.line(&"done")?; // expect: done
    Ok(())
}
