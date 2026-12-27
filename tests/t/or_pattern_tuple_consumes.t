// Each side of a `|` takes the `Guard` apart, in its module, so its `discard`
// doesn't run, in a tuple as in a struct; and one that isn't `Discard` is used
// up by it.
use core::cell::Cell;

struct Guard<'a> { ran: &'a Cell<u8>, n: u8 }

impl Discard for Guard<'_> {
    fn discard(self) with {} {
        let Guard { ran, n: _ } = self;
        ran.set(ran.get() | 1);
    }
}

struct Ticket { n: u8 }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let ran = Cell::new(0);
    match (Guard { ran: &ran, n: 1 }, 1u8) {
        (Guard { ran: _, n: _ }, 0) | (Guard { ran: _, n: _ }, 1) => {},
        (Guard { ran: _, n: _ }, _) => {},
    }
    out.line(&ran.get())?;                      // expect: 0
    match (Ticket { n: 1 }, 1u8) {
        (Ticket { n: _ }, 0) | (Ticket { n: _ }, 1) => {},
        (Ticket { n: _ }, _) => {},
    }
    Ok(())
}
