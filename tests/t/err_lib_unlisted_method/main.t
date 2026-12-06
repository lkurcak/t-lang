// alloc's methods of `str` are found where alloc is listed, as a path into
// it is: a package that doesn't list alloc can't reach its code
// (docs/126-strings.md).
// error: `str` has a method `replace` from the `alloc` library, which this package's `t.toml` doesn't list in its `libraries`
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&"1212".replace("12", "5"))?;
    Ok(())
}
