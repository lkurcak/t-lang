// What calls of `half` do is `same`'s `e`, which isn't known until `main`'s
// proofs are done. But no function is `Display`, whatever it does: that's
// said without waiting.
fn same<effect e>(f: fn(i64) -> i64 with e) -> fn(i64) -> i64 with e { f }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let half = same(|n: i64| n / 2);
    out.line(&half)?;
    Ok(())
}
// error: `Stdout::line` needs its `D` to implement `core::fmt::Display`, and `&fn(i64) -> i64` doesn't
