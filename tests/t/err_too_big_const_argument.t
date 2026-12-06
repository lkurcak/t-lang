// The same of a const parameter's argument, which is a `usize` in the
// body: on a 32-bit machine, `f` couldn't give it.
fn f<const N: usize>() -> usize { N }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&f::<4294967296>())
}
// error: `4294967296` may not fit in a `usize`, which may be 32 bits wide, whose values are then 0 to 4294967295
