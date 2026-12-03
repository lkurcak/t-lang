use core::mem::Plain;

trait Width {}

impl<T: Plain> Width for T {}

impl Width for [[f32; 2]; 3] {}
// error: overlaps `impl Width for T`

fn main() {}
