// A const named as a later parameter is what an earlier parameter's
// refinement names: the later one isn't in scope there, so it hides
// nothing.
#[allow(non_upper_case_globals)]
const width: usize = 3;

fn cell(row: { r: usize | r < width }, width: usize) -> usize {
    row + width
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&cell(2, 40))?; // expect: 42
    Ok(())
}
