// `line` is given the `String`, so it's gone: `line(&name)` lends it.
use alloc::string::String;

fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    let name = String::from("ada");
    os.stdout.line(name)?;
    os.stdout.line(name)
}
// error: use of moved value `name`
