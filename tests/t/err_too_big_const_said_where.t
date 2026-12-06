// A const too big is said where it's declared.
const A: [u8; 3000000000] = [0; 3000000000];

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&A[0])
}
// error: err_too_big_const_said_where.t:2:7
