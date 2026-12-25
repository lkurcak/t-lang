// What a pattern binds of a `&mut [T]` is each a `&mut` of its own, all at
// once, as no two are of the same value (lemma B1 of
// docs/143-slice-patterns.md).
fn reverse<T>(xs: &mut [T]) with {} ends by xs.len() {
    if let [first, rest @ .., last] = xs {
        core::mem::swap(first, last);
        reverse(rest);
    }
}

fn rotate(xs: &mut [u8]) {
    let [a, b, .., y, z] = xs else { return };
    let was = *a;
    *a = *b;
    *b = *y;
    *y = *z;
    *z = was;
}

/// Through what's left, as long as the slice lives.
fn fill<'a>(xs: &'a mut [u8], with_: u8) with {} {
    let mut left: &'a mut [u8] = xs;
    while let [x, rest @ ..] = left {
        *x = with_;
        left = rest;
    }
}

/// Two at once that outlive the pattern.
fn ends<'a>(xs: &'a mut [u8]) -> Option<(&'a mut u8, &'a mut u8)> {
    match xs {
        [a, .., z] => Some((a, z)),
        _ => None,
    }
}

type Digit = { d: u8 | d < 10 };

/// What's written keeps what the slice's type says of its values.
fn carry(xs: &mut [Digit]) {
    if let [high, rest @ ..] = xs {
        *high = 9;
        if let [.., low] = rest {
            *low = *high - 1;
        }
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut xs = [1u8, 2, 3, 4, 5];
    reverse(xs.as_mut_slice());
    out.line(&f"{xs:?}")?; // expect: [5, 4, 3, 2, 1]
    rotate(xs.as_mut_slice());
    out.line(&f"{xs:?}")?; // expect: [4, 2, 3, 1, 5]
    if let Some((a, z)) = ends(xs.as_mut_slice()) {
        *a = 7;
        *z = *a + 1;
    }
    out.line(&f"{xs:?}")?; // expect: [7, 2, 3, 1, 8]
    fill(xs.as_mut_slice(), 6);
    out.line(&f"{xs:?}")?; // expect: [6, 6, 6, 6, 6]
    let mut ds: [Digit; 3] = [1, 2, 3];
    carry(ds.as_mut_slice());
    out.line(&f"{ds:?}")?; // expect: [9, 2, 8]
    let mut units = [(), (), ()];
    reverse(units.as_mut_slice());
    out.line(&f"{units:?}")?; // expect: [(), (), ()]
    Ok(())
}
