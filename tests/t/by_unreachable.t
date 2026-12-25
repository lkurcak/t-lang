// A call after `by` where nothing gets to is as any code there: warned of,
// and the block still gives nothing back.
fn low(_n: u32) with {} ends {}
fn first(n: u32) -> u32 with {} {
    return n;
    by low(n); // warning: unreachable code
}
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&first(7))
}
// expect: 7
