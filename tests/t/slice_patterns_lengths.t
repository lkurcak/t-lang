// An arm knows how long its slice is, and how long what's left is: none of
// these checks an index as it runs (lemma R1 of docs/143-slice-patterns.md).
fn middle(xs: &[u8]) -> u8 with {} {
    match xs {
        [] => 0,
        [_] => xs[0],
        [_, _] => xs[1],
        _ => xs[xs.len() / 2],
    }
}

/// None of the arms before says anything of a slice of three or more, and a
/// guard may fail.
fn third(xs: &[u8], k: bool) -> u8 with {} {
    match xs {
        [_, _, _, ..] if k => xs[2] ^ 1,
        [] | [_] | [_, _] => 0,
        _ => xs[2],
    }
}

fn index_in(xs: &[u8], i: usize) -> u8 with {} {
    match xs {
        [_, rest @ .., _, _] if i < rest.len() => xs[i + 3],
        [_, rest @ ..] => xs[rest.len()],
        [] => 0,
    }
}

fn without_last(xs: &[u8]) -> { n: usize | n < xs.len() || n == 0 } with {} {
    if let [rest @ .., _] = xs { rest.len() } else { 0 }
}

/// In an option, and a tuple.
fn within(o: Option<&[u8]>, p: (&[u8], bool)) -> u8 with {} {
    match o {
        Some([]) | None => 0,
        Some(xs) => match p {
            ([_, _, ..], true) => xs[0] ^ p.0[1],
            ([_, ..], _) => p.0[0],
            _ => 1,
        },
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let four: &[u8] = &[4];
    let two: &[u8] = &[1, 2];
    out.line(&middle(&[1, 2, 3, 4, 5]))?;         // expect: 3
    out.line(&middle(&[1, 2]))?;                  // expect: 2
    out.line(&third(&[1, 2, 3], true))?;          // expect: 2
    out.line(&third(&[1, 2, 3], false))?;         // expect: 3
    out.line(&index_in(&[1, 2, 3, 4, 5], 1))?;    // expect: 5
    out.line(&index_in(&[1, 2, 3, 4, 5], 2))?;    // expect: 5
    out.line(&index_in(&[1], 2))?;                // expect: 1
    out.line(&without_last(&[1, 2, 3]))?;         // expect: 2
    out.line(&within(Some(four), (two, true)))?;  // expect: 6
    out.line(&within(Some(four), (two, false)))?; // expect: 1
    Ok(())
}
