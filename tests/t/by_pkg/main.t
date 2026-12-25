// Another package's functions after `by`, one of them given an impl of this
// one's, which ends (docs/139-by.md).
use sums::{gauss, given, Digit};

#[derive(Discard)]
struct Two {}
impl Digit for Two {
    fn digit(&self) -> { d: u32 | d <= 9 } with {} ends { 2 }
}

fn half(n: u32) -> { h: u64 | 2 * h == n * (n + 1) } with {} {
    by given(&Two {}, n);
    n as u64 * (n as u64 + 1) / 2
}
fn half_too(n: u32) -> { h: u64 | 2 * h == n * (n + 1) } with {} {
    by sums::even(n);
    by gauss(n);
    n as u64 * (n as u64 + 1) / 2
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&half(10))?;     // expect: 55
    out.line(&half_too(20))?; // expect: 210
    out.line(&gauss(30))?;    // expect: 465
    Ok(())
}
