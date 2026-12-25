// The `else` of an `if let` takes apart what the pattern didn't match, made
// with no types to go by (docs/28): `[a, b]` matches every array of two, but
// not every slice, so it has an alternative for `Some` that no array gets
// to. Building it would throw away what isn't `Discard` (lemma E2 of
// docs/143-slice-patterns.md).
struct Fd { n: u8 }

fn close(f: Fd) -> u8 with {} {
    let Fd { n } = f;
    n
}

fn both(x: Option<[Fd; 2]>) -> u8 with {} {
    if let Some([a, b]) = x { close(a) ^ close(b) } else { 9 }
}

fn or_leave(x: Option<([Fd; 1], u8)>) -> u8 with {} {
    let Some(([a], n)) = x else { return 8 };
    close(a) ^ n
}

// Of a slice, that alternative is what's left: one of another length.
fn two(x: Option<&[u8]>) -> u8 with {} {
    if let Some([a, b]) = x { *a ^ *b } else { 7 }
}

fn two_or_leave(x: (Option<&[u8]>, u8)) -> u8 with {} {
    let (Some([a, _]), n) = x else { return 6 };
    *a ^ n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&both(Some([Fd { n: 1 }, Fd { n: 2 }])))?; // expect: 3
    out.line(&both(None))?;                             // expect: 9
    out.line(&or_leave(Some(([Fd { n: 1 }], 4))))?;     // expect: 5
    out.line(&or_leave(None))?;                         // expect: 8
    let three = [1u8, 2, 3];
    let xs = three.as_slice();
    let ys = xs.split_at(2).unwrap().0;
    out.line(&two(Some(ys)))?;               // expect: 3
    out.line(&two(Some(xs)))?;               // expect: 7
    out.line(&two(None))?;                   // expect: 7
    out.line(&two_or_leave((Some(ys), 4)))?; // expect: 5
    out.line(&two_or_leave((Some(xs), 4)))?; // expect: 6
    Ok(())
}
