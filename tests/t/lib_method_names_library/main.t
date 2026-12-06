// Calling a method alloc adds to `str` is using alloc, as naming a path
// into it is: so the package needs it listed, and no warning says it
// doesn't (docs/126-strings.md).
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&"1212".replace("12", "5"))?; // expect: 55
    Ok(())
}
