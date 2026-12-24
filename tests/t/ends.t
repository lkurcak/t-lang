// What a function that says it `ends` goes down by, in calls that lead back
// to it (docs/138-ends.md): by itself, in turn with another, by two integers
// in order; and in its loops, and those that need not say.
fn fact(n: u64) -> u64 with panic ends by n {
    if n == 0 { 1 } else { n * fact(n - 1) }
}
fn even(n: u64) -> bool with {} ends by n {
    if n == 0 { true } else { odd(n - 1) }
}
fn odd(n: u64) -> bool with {} ends by n {
    if n == 0 { false } else { even(n - 1) }
}
fn ack(m: u64, n: u64) -> u64 with panic ends by m, n {
    if m == 0 { n + 1 } else if n == 0 { ack(m - 1, 1) } else { ack(m - 1, ack(m, n - 1)) }
}
fn gcd(a: u64, b: u64) -> u64 with {} ends by b {
    if b == 0 { a } else { gcd(b, a % b) }
}
fn half(n: u64) -> u64 with {} ends {
    let mut lo = 0;
    let mut hi = n;
    while lo < hi invariant lo <= hi && hi <= n ends by hi - lo {
        lo += 1;
        if lo < hi {
            hi -= 1;
        }
    }
    lo
}
fn sum(n: u64) -> u64 with panic ends {
    let mut s = 0;
    for i in 0..n {
        s += i;
    }
    for i in 0..=n {
        s += i;
    }
    for i in (0..n).step_by(3) {
        s += i;
    }
    s
}
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&fact(5))?;
    out.line(&even(10))?;
    out.line(&ack(2, 3))?;
    out.line(&gcd(12, 18))?;
    out.line(&half(9))?;
    out.line(&sum(10))?;
    Ok(())
}
// expect: 120
// expect: true
// expect: 9
// expect: 6
// expect: 5
// expect: 118
