// Slices where a pattern gets to them through something else: another
// reference, a struct, an array or a slice of them, an enum's; and what a
// closure and a chain of conditions do with them.
#[derive(Discard)]
struct Text<'a> { words: &'a [&'a str], quiet: bool }

#[derive(Discard)]
enum Shape { Dot, Line(u8, u8), Poly(u8) }

fn greeting<'a>(t: &Text<'a>) -> &'a str {
    match t {
        Text { quiet: true, .. } => "",
        Text { words: ["hello", name, ..], .. } => name,
        Text { words: [rest @ .., "bye"], .. } if rest.len() > 1 => rest[1],
        Text { words: [], .. } => "nobody",
        _ => "somebody",
    }
}

fn through(x: &&[u8]) -> u8 {
    match x {
        [a, ..] => *a,
        [] => 0,
    }
}

fn both(xs: [&[u8]; 2]) -> u8 {
    match xs {
        [[a, ..], [.., b]] => *a ^ *b,
        [[], rest] | [rest, []] => rest.len() as u8,
    }
}

fn nested(xs: &[&[u8]]) -> usize {
    match xs {
        [[_, _, ..], .., []] => 1,
        [[1 | 2], rest @ ..] => rest.len() + 10,
        [..] => xs.len() + 20,
    }
}

fn shapes(xs: &[Shape]) -> u8 {
    match xs {
        [Shape::Dot, Shape::Line(_, to), ..] => *to,
        [.., Shape::Poly(n)] => *n,
        [Shape::Line(from, _)] => *from,
        _ => 0,
    }
}

/// Copied out, behind a `&` of its own.
fn copied(xs: &[u8]) -> u8 {
    match xs {
        &[a, .., b] => a ^ b,
        &[a] => a,
        &[] => 0,
    }
}

fn chained(xs: &[u8], ys: &[u8]) -> u8 {
    if let [a, rest @ ..] = xs && rest.len() == ys.len() && let [.., b] = ys && a != b {
        *a ^ *b
    } else {
        0
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(greeting(&Text { words: &["hello", "you"], quiet: false }))?;      // expect: you
    out.line(greeting(&Text { words: &["so", "long", "bye"], quiet: false }))?; // expect: long
    out.line(greeting(&Text { words: &["bye"], quiet: false }))?;               // expect: somebody
    let xs: &[u8] = &[1, 2, 4];
    let none: &[u8] = &[];
    let one: &[u8] = &[1];
    out.line(&through(&xs))?;                             // expect: 1
    out.line(&both([xs, xs]))?;                           // expect: 5
    out.line(&both([none, xs]))?;                         // expect: 3
    out.line(&nested(&[xs, none]))?;                      // expect: 1
    out.line(&nested(&[one, xs, xs]))?;                   // expect: 12
    out.line(&nested(&[none, xs]))?;                      // expect: 22
    out.line(&shapes(&[Shape::Dot, Shape::Line(1, 9)]))?; // expect: 9
    out.line(&shapes(&[Shape::Dot, Shape::Poly(3)]))?;    // expect: 3
    out.line(&shapes(&[Shape::Line(8, 9)]))?;             // expect: 8
    out.line(&copied(xs))?;                               // expect: 5
    out.line(&chained(xs, &[7, 8]))?;                     // expect: 9
    let first = |k: u8| match xs {
        [a, ..] => *a ^ k,
        [] => k,
    };
    out.line(&first(3))?; // expect: 2
    Ok(())
}
