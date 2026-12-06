// What takes the greatest `isize` of a 32-bit machine's bytes, or less,
// is a type: values of each would fit on every machine.
use core::mem::size_of;

#[allow(dead_code)]
#[derive(Discard)]
struct S { a: [u8; 2147483632], b: u64 }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&size_of::<[u8; 2147483647]>())?;  // expect: 2147483647
    out.line(&size_of::<[u32; 536870911]>())?;  // expect: 2147483644
    // 2^28 `usize`s are 2^30 bytes on a 32-bit machine, 2^31 on this one.
    out.line(&size_of::<[usize; 268435456]>())?; // expect: 2147483648
    let s: Option<&S> = Option::None;
    let r: Option<&[(); 2147483647]> = Option::None;
    out.line(&(s.is_none() && r.is_none())) // expect: true
}
