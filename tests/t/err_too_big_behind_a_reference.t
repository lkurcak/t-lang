// A type is refused even where only a reference to it is: C would have a
// struct for it, as T has the type.
fn main() {
    let _r: Option<&[[u8; 100000]; 100000]> = Option::None;
}
// error: values of `[[u8; 100000]; 100000]` would take 10000000000 bytes on a 32-bit machine
