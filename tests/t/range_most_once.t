// What a range has left, `most()`, is an `if`: worked out at each turn of
// two nested loops, or of a zip of two ranges, each would add two cases to
// every proof past it, until they ran out of cases or took minutes. It's
// one value, worked out once, of each range's ends (step 124).
fn need(n: usize, x: { x: usize | x < n }) -> usize { x }

fn last(width: usize, height: usize, n: { n: usize | n == width * height }) -> usize {
    let mut s = 0;
    for y in 0..height {
        for x in 0..width {
            s = need(n, y * width + x);
        }
    }
    s
}

fn low(v: { v: usize | v < 4 }) -> usize { v }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&last(3, 2, 6))?; // expect: 5
    let mut sum = 0;
    for v in (0..4usize).zip(0..100usize).map(|(x, _y)| x) {
        sum = sum + low(v);
    }
    out.line(&sum)?; // expect: 6
    Ok(())
}
