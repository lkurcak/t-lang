// A string's lines, characters and words are bounded iterators, so
// numbering them can't panic (docs/110), and they give what they gave.
use core::fmt::Display;
use std::io::Stdout;

fn lines(out: &mut Stdout, s: &str) -> Result<(), std::io::Error> with {} {
    let mut n = 0usize;
    for (i, line) in s.lines().enumerate() {
        f"[{i}:{line}]".fmt(out)?;
        n = i;
    }
    out.line(&f"; last {n}")
}

fn chars(out: &mut Stdout, s: &str) -> Result<(), std::io::Error> with {} {
    for (i, c) in s.chars().enumerate() {
        f"[{i}:{c}]".fmt(out)?;
    }
    out.line(";")
}

fn words(out: &mut Stdout, s: &str) -> Result<(), std::io::Error> with {} {
    for (i, w) in s.split_whitespace().enumerate() {
        f"[{i}:{w}]".fmt(out)?;
    }
    out.line(";")
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {} {
    let mut out = os.stdout;
    lines(&mut out, "")?;           // expect: ; last 0
    lines(&mut out, "\n")?;         // expect: [0:]; last 0
    lines(&mut out, "\n\n")?;       // expect: [0:][1:]; last 1
    lines(&mut out, "a")?;          // expect: [0:a]; last 0
    lines(&mut out, "a\n")?;        // expect: [0:a]; last 0
    lines(&mut out, "a\r\nb\r\n")?; // expect: [0:a][1:b]; last 1
    lines(&mut out, "\r\n")?;       // expect: [0:]; last 0
    // A `\r` that isn't before a `\n` stays.
    let first = "a\rb\nc".lines().next().map(|l| l.len());
    out.line(&first.unwrap_or(0))?;    // expect: 3
    lines(&mut out, "é\n€\n𝄞")?;       // expect: [0:é][1:€][2:𝄞]; last 2
    chars(&mut out, "")?;              // expect: ;
    chars(&mut out, "aé€𝄞z")?;         // expect: [0:a][1:é][2:€][3:𝄞][4:z];
    words(&mut out, "")?;              // expect: ;
    words(&mut out, " \t\n ")?;        // expect: ;
    words(&mut out, "one")?;           // expect: [0:one];
    words(&mut out, "  a\tb\n\nc  ")?; // expect: [0:a][1:b][2:c];
    words(&mut out, "é\u{3000}€")?;    // expect: [0:é][1:€];
    Ok(())
}
