// `map_or`, `map_or_else`, `is_some_and` and `filter`, as Rust's. Each
// asks for `Discard` only of what it throws away, so an `Option` of
// something linear has all but `filter`.
use core::cmp::min;

struct Fd { n: i64 }

fn close(fd: Fd) -> i64 {
    let Fd { n } = fd;
    n
}

// What t-aoc26's twelfth day wanted: the least distance yet, or this one.
fn update(best: Option<u64>, distance: u64) -> u64 {
    best.map_or(distance, |previous| min(previous, distance))
}

// Where `is_some_and` says yes, it's a `Some`, so `unwrap` can't panic.
fn big(best: Option<u64>) -> u64 with {} {
    if best.is_some_and(|b| b > 3) { best.unwrap() } else { 0 }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&update(Some(3), 5))?; // expect: 3
    out.line(&update(Some(8), 5))?; // expect: 5
    out.line(&update(None, 5))?;    // expect: 5

    out.line(&big(Some(9)))?; // expect: 9
    out.line(&big(Some(2)))?; // expect: 0
    out.line(&big(None))?;    // expect: 0

    // `map_or_else` makes what it gives either way, so it can be linear;
    // `is_some_and` gives `f` what's in it, so that can be.
    let none: Option<i64> = None;
    out.line(&close(Some(4i64).map_or_else(|| Fd { n: 7 }, |n| Fd { n })))?; // expect: 4
    out.line(&close(none.map_or_else(|| Fd { n: 7 }, |n| Fd { n })))?;       // expect: 7
    out.line(&Some(Fd { n: 1 }).is_some_and(|fd| close(fd) == 1))?;          // expect: true
    let gone: Option<Fd> = None;
    out.line(&gone.is_some_and(|fd| close(fd) == 1))?; // expect: false

    out.line(&(Some(4u8).filter(|x| *x > 3) == Some(4u8)))?; // expect: true
    out.line(&Some(2u8).filter(|x| *x > 3).is_none())?;      // expect: true
    let empty: Option<u8> = None;
    out.line(&empty.filter(|_x| true).is_none())?; // expect: true
    Ok(())
}
