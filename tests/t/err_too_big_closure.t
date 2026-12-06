// A closure holds what it captures, as a struct of them: two arrays that
// each fit don't together.
fn two<T: Copy>(x: T) -> usize {
    let a = [x; 1500000000];
    let b = [x; 1500000000];
    let c = move || a.len() + b.len();
    c()
}

fn main(os: std::Os) -> Result<(), std::io::Error> with panic {
    let mut out = os.stdout;
    out.line(&two(0u8))
}
// error: values of `{closure}` would take 3000000000 bytes on a 32-bit machine
