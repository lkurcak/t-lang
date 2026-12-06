// A method alloc adds to a type built into the language is found only
// where no trait in scope has one of its name: so listing alloc doesn't
// change what `[3u8, 4].join(",")` meant without it (docs/126-strings.md).
use alloc::string::String;

trait Join {
    fn join(&self, sep: &str) -> u8;
}

impl Join for [u8; 2] {
    fn join(&self, _sep: &str) -> u8 { self[0] ^ self[1] }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&[3u8, 4].join(","))?; // expect: 7
    // Of three, `Join` has no impl, and alloc's is the one.
    out.line(&[3u8, 4, 5].join(","))?; // expect: 3,4,5
    out.line(&String::from("x"))?;     // expect: x
    Ok(())
}
