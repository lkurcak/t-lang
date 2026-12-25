// `[..]` is every slice.
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let xs: &[u8] = &[1, 2];
    if let [all @ ..] = xs {
        out.line(&all.len())?; // expect: 2
    }
    Ok(())
}
// warning: this pattern always matches, so this `if let` always runs its block: use `let`
