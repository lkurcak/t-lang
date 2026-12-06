// A struct at its type arguments holds a box of a type too big: a type
// it holds is refused, behind a box too.
use alloc::boxed::Box;

#[allow(dead_code)]
struct P<T> { b: Box<[T; 1000000]> }

fn g<T>(_p: Option<&P<T>>) -> u8 { 0 }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&g::<[u8; 1000]>(Option::None))?;
    out.line(&g::<[u8; 4000]>(Option::None))
}
// error: values of `[[u8; 4000]; 1000000]` would take 4000000000 bytes on a 32-bit machine
