// `Plain` is sealed: a blanket impl over it doesn't overlap one for a type
// that isn't `Plain`, nor for an array of them.
use core::mem::Plain;

trait Width {
    fn width(&self) -> u8;
}

impl<T: Plain> Width for T {
    fn width(&self) -> u8 { 1 }
}

impl Width for bool {
    fn width(&self) -> u8 { 2 }
}

impl Width for [bool; 2] {
    fn width(&self) -> u8 { 3 }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&5u16.width())?; // expect: 1
    out.line(&[1.5f32, 2.0].width())?; // expect: 1
    out.line(&true.width())?; // expect: 2
    out.line(&[true, false].width())?; // expect: 3
    Ok(())
}
