// A C name is one in a package: two of its modules can't each have one.
mod uart;

extern fn putc(b: u8) {}

fn main() {}
