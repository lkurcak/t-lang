// As `err_soundness_counts_rounds.t`, with a guess that falls only in the
// fifth walk, past how many the checker takes: then it keeps what it knew
// with none, which proves no index (step 123). Of nine values, `j4` is 0,
// 0, 0, 0, 2, 4, 6, 8 and then 10, past the end.
fn last(a: &[u8]) -> u8 with {} {
    let mut i: usize = 0;
    let mut j1: usize = 0;
    let mut j2: usize = 0;
    let mut j3: usize = 0;
    let mut j4: usize = 0;
    let mut s: u8 = 0;
    for _x in a {
        j4 = j3;
        j3 = j2;
        j2 = j1;
        j1 = i;
        if i < 1000 {
            i = i + 2;
        }
        s = a[j4];
    }
    s
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&last(&[1, 2, 3, 4, 5, 6, 7, 8, 9]))?;
    Ok(())
}
// error: can't prove `i < self.len()` for argument `i` of `index`
