// What's in another type isn't used as another: an `Option<&String>` isn't an
// `Option<&str>`.
use alloc::string::String;

fn main() with alloc {
    let s = String::from("a");
    let _o: Option<&str> = Some(&s);
}
// error: expected `Option<&str>`, found `Option<&String>`
