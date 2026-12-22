/// Sorts `a`, least first: each value sinks to its place among those before it.
fn sort(a: &mut [i64]) with {} {
    let mut i: usize = 0;
    while i < a.len() {
        let mut j = i;
        while j > 0 invariant j <= i, i < a.len() {
            if a[j - 1] <= a[j] { break; }
            a.swap(j - 1, j);
            j = j - 1;
        }
        i = i + 1;
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut a: [i64; 6] = [3, 1, 2, 9, -4, 1];
    sort(a.as_mut_slice());
    for x in a.as_slice() { out.line(x)?; }
    Ok(())
}
