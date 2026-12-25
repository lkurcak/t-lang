// What's after `as` is a type that's there, though not one `as` converts to:
// this said it was unknown.
struct Point { x: u8 }

fn main() {
    let _ = 1u8 as Point;
}
// error: `as` converts between integer and floating-point types and `char`, not to `Point`
