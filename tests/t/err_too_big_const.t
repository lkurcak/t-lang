// A const's type is refused before its value is worked out, which would
// make it, as the interpreter's slots.
const N: usize = 3000000000;
const A: [u8; N] = [0; N];

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&A[0])
}
// error: values of `[u8; N]` would take 3000000000 bytes on a 32-bit machine
