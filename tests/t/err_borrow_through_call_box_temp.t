use alloc::boxed::Box;

#[derive(Discard)]
struct P { a: u8 }

fn make() -> Box<P> with alloc { Box::new(P { a: 1 }) }

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    // The box is a temporary, dropped at the end of the `let`, as for
    // `&*Box::new(1)` (`err_borrow_temp.t`).
    let r = &mut make().a;
    *r = 2;
    out.line(&*r)?;
    Ok(())
}
// error: a temporary value is dropped here while still borrowed
