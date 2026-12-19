// `Chars::as_str` is what's left of the string: t-grep's `-j4`, after `j`.
fn value(arg: &str) -> &str {
    let mut c = arg.chars();
    let _ = c.next();
    let _ = c.next();
    c.as_str()
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&value("-j4"))?;          // expect: 4
    let mut c = "aé!".chars();
    out.line(&c.as_str())?;            // expect: aé!
    let _ = c.next();
    out.line(&c.as_str())?;            // expect: é!
    let _ = c.next();
    out.line(&c.as_str())?;            // expect: !
    let _ = c.next();
    out.line(&c.as_str().is_empty())?; // expect: true
    Ok(())
}
