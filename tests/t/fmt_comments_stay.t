// Comments in places `t fmt` once moved them from, or refused to format: it
// leaves this file as it is (tests/fmt.rs), and so does t-fmt.
type Byte = u8; // after an alias

struct Band {
    lo: Byte,
    hi: { h: u8 | h > 3 },
    // before the `}` of a struct with a refined field
}
enum Level {
    Low,
    High({ h: u8 | h > 3 }), // after a refined variant
    // before the `}` of an enum with one
} // and after it

struct Short { at: { a: u8 | a > 3 }, by: u8 } // after one on a line

mod nothing { // in an empty module
}
mod nothing_yet {
    // on a line of its own

    // and another, past a blank line
}
mod documented {
    //! A module with nothing else in it.
    // just below its doc comment
}
mod apart {
    //! Another.

    // and a line below
}

#[derive(Copy, Discard)]
// above a blank line

pub struct Pair { a: u8, b: u8 }

// above a blank line, too

sealed trait Cap {
    fn cap(&self, most: u8) -> u8;
}
impl Cap for u8 {
    fn cap(&self, most: u8) -> u8 {
        if *self < most { *self } else { most }
    }
}

fn first<
    // an effect

    effect e,
    // one with no size

    unsized D,
    // a length

    const N: usize,
    F: Fn(&D) -> u8 with e + Discard,
>(f: F, d: &D, xs: [u8; N]) -> u8 with e {
    let _ = xs;
    f(d)
}

fn divide(
    a: u8,
    b: u8,
) -> Result<
    u8, // the quotient
    (), // where `b` is 0
> {
    if b == 0 {
        return Err(()); // an error
    }
    Ok(a / b)
}

fn log(
    // of what
) { // after a `{` that starts its line
    // the block's own comment, which is lined up with it by chance
    let _ = 1u8; // on the next line, so the three would be a run

    // after a blank line
}

fn nothing_to_do() {
    // a block of comments

    // with a blank line between
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    type Small = { s: u8 | s < 9 }; // after a local alias
    struct Local {
        s: Small,
        t: { t: u8 | t < 9 },
        // before the `}` of a local struct
    } // and after it

    #[blame_caller] // after an attribute
    fn even(n: u8) -> u8 with panic {
        assert(n & 1 == 0);
        n
    }

    let mut out = os.stdout;
    let band = Band { lo: 1, hi: 4 };
    let Band { lo, hi } = band;
    let level = if lo == 1 { Level::High(5) } else { Level::Low };
    let level = match level {
        Level::Low => 0,
        Level::High(h) => h,
    };
    let Short { at, by } = Short { at: 6, by: 2 };
    let pair = Pair { a: even(8), b: 3 };
    let Local { s, t } = Local { s: 1, t: 2 };
    nothing_to_do();
    log();
    let sum = ({ // in a block in parentheses
        let sum = lo ^ hi;
        sum
    }).cap(level);
    out.line(f"{sum} {at} {by} {pair.a} {pair.b} {s} {t}")?;      // expect: 5 6 2 8 3 1 2
    out.line(first(|s: &str| s.len() as u8 & 7, "abc", [0; 2]))?; // expect: 3
    match divide(7, 2) {
        Ok(q) => out.line(q), // expect: 3
        Err(()) => out.line("by zero"),
    }
}
