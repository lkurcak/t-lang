// All of the input at once, by `Stdin`'s own method, as a `ReadFile` has.
use std::io::Error;

fn main(os: std::Os) -> Result<(), Error> with alloc {
    let mut input = os.stdin;
    let mut out = os.stdout;
    let s = input.read_to_string()?;
    out.line(s.len())?;    // expect: 8
    out.put(&s.as_str())?; // expect: one
    s.discard();           // expect: two
    Ok(())
}
// stdin: one
// stdin: two
