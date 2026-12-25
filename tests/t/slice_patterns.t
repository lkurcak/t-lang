// `[a, b]` matches a slice of two, and with a `..` among them one of at
// least as many as the others name; `rest @ ..` is what's left, a slice too
// (docs/143-slice-patterns.md).
use alloc::list::List;

/// By its length, and what's in it.
fn command(args: &[&str]) -> &'static str with {} {
    match args {
        [] => "nothing",
        ["help"] | ["help", _] => "help",
        ["play", name] if name.len() > 3 => "play a named one",
        ["play", ..] => "play",
        [_, .., "--quiet"] => "quiet",
        [_] => "one",
        _ => "more",
    }
}

/// `rest` is shorter, as `ends` asks.
fn sum(xs: &[u32]) -> u64 with panic ends by xs.len() {
    match xs {
        [] => 0,
        [x, rest @ ..] => *x as u64 + sum(rest),
    }
}

fn count<T: core::cmp::Eq>(xs: &[T], of: &T) -> usize {
    match xs {
        [] => 0,
        [x, rest @ ..] if x == of => count(rest, of) + 1,
        [_, rest @ ..] => count(rest, of),
    }
}

fn last<T>(xs: &[T]) -> Option<&T> {
    if let [.., x] = xs { Some(x) } else { None }
}

/// A loop over what's left.
fn mixed(xs: &[u8]) -> u8 {
    let mut left = xs;
    let mut out = 0;
    while let [x, y, rest @ ..] = left {
        out ^= *x & *y;
        left = rest;
    }
    out
}

/// The same name in each alternative.
fn left(xs: &[u8]) -> &[u8] {
    match xs {
        [1, rest @ ..] | [2, _, rest @ ..] | [rest @ .., 3] => rest,
        all => all,
    }
}

/// Values of the slice that patterns take apart.
fn pairs(xs: &[(&str, Option<u8>)]) -> u8 {
    match xs {
        [("a", Some(n)), .., (_, Some(m))] => *n ^ *m,
        [("a" | "b", None), ..] => 1,
        [(_, Some(n))] if *n < 10 => *n,
        _ => 0,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut args: List<&str> = List::new();
    out.line(command(args.as_slice()))?; // expect: nothing
    args.push("play");
    out.line(command(args.as_slice()))?; // expect: play
    args.push("maze");
    out.line(command(args.as_slice()))?; // expect: play a named one
    args.push("--quiet");
    out.line(command(args.as_slice()))?;                           // expect: play
    out.line(command(&["help"]))?;                                 // expect: help
    out.line(command(&["help", "me"]))?;                           // expect: help
    out.line(command(&["--quiet"]))?;                              // expect: one
    out.line(command(&["x", "y", "--quiet"]))?;                    // expect: quiet
    out.line(command(&["x", "y"]))?;                               // expect: more
    out.line(&sum(&[1, 2, 3, 4]))?;                                // expect: 10
    out.line(&count(&[1u8, 2, 1, 1], &1))?;                        // expect: 3
    out.line(&f"{last::<u8>(&[1, 2, 3]):?} {last::<u8>(&[]):?}")?; // expect: Some(3) None
    out.line(&mixed(&[3, 1, 7, 2, 9]))?;                           // expect: 3
    for xs in [left(&[1, 5, 6]), left(&[2, 5, 6]), left(&[5, 6, 3]), left(&[5])] {
        out.line(&f"{xs:?}")?;
        // expect: [5, 6]
        // expect: [6]
        // expect: [5, 6]
        // expect: [5]
    }
    out.line(&pairs(&[("a", Some(3)), ("b", None), ("c", Some(5))]))?; // expect: 6
    out.line(&pairs(&[("a", Some(3))]))?;                              // expect: 3
    out.line(&pairs(&[("b", None), ("c", None)]))?;                    // expect: 1
    Ok(())
}
