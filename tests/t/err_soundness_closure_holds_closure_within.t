// As `err_soundness_closure_holds_closure.t`, the closure held being in a
// struct's field, a type argument of the type of what's captured.
use alloc::boxed::Box;

#[derive(Discard)]
struct W<F> { f: F }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let outer;
    {
        let s = Box::new(41u64);
        let keep = || *s + 1;
        let w = W { f: (keep, 1u64) };
        outer = move || (w.f.0)() + w.f.1;
    }
    out.line(&outer())?;
    Ok(())
}
// error: `s` doesn't live long enough
