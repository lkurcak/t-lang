// A count in an inner loop that the outer one doesn't start again from 0:
// it goes up by 20 with each row, so the outer loop's guess fails, and the
// inner one's is of what `n` was as it started, which nothing bounds then.
// 20 rows of 20 count to 400 (step 123).
fn cells(rows: &[[u8; 20]; 20]) -> u8 with {} {
    let mut n: u8 = 0;
    for row in rows {
        for _c in row {
            n += 1;
        }
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&cells(&[[0; 20]; 20]))?;
    Ok(())
}
// error: `+=` may panic, but `cells` doesn't say `with panic`
