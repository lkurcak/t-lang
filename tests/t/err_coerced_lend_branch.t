// `&m`, of a `m` used as another reference, lends `&*m`, a value of its own,
// which goes away with the branch it's made in, as a `&&*m` written does.
fn two<'a, 'b>(s: &'a &'b u8) -> &'b u8 { *s }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut a = 7u8;
    let m = &mut a;
    let z = &1u8;
    let first = *z == 1;
    out.line(two(if first { &m } else { &z }))
}
// error: a temporary value is dropped here while still borrowed
