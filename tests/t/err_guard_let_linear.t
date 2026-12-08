struct Fd { n: u8 }

fn close(fd: Fd) -> u8 {
    let Fd { n } = fd;
    n
}

fn open(n: u8) -> Option<Fd> { Some(Fd { n }) }

// A linear value a guard's `let` takes is still there where a condition
// after it doesn't hold, and nothing there uses it up.
fn f(o: Option<u8>, c: bool) -> u8 {
    match o {
        Some(x) if let Some(fd) = open(x) && c => close(fd),
        _ => 0,
    }
}

fn main() {
    let _ = f(None, true);
}
// error: `fd` is never used up, and its type, `Fd`, isn't `Discard`
