// A type too big only at a copy's types is said in the program's copy,
// though a library's free function, `replace`, lowered before it, has it
// too.
fn f<T: Copy>(x: T) -> usize {
    let mut a = [x; 1000000000];
    let _old = core::mem::replace(&mut a, [x; 1000000000]);
    a.len()
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&f(1u8))?;
    out.line(&f(1u64))
}
// error: err_too_big_said_in_the_program.t:5:13
