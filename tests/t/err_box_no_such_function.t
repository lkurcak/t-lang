// `Box` has a function to make one, `new`, and no other.
use alloc::boxed::Box;

fn main() with alloc {
    let _b: Box<u8> = Box::made(6);
}
// error: `Box` has no `made`
