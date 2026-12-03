use core::mem::Plain;

fn f<T: Plain>() {}

fn main() {
    f::<[bool; 2]>();
    // error: that needs `bool: core::mem::Plain`
}
