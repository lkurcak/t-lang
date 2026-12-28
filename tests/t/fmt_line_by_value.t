// `put`, `line` and `String::of` take what they write: a format string, a
// number, a string, or a reference to anything.
use alloc::string::String;

fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    let name = String::from("ada");
    os.stdout.put(f"{name}, ")?;
    os.stdout.line(&name)?;                     // expect: ada, ada
    os.stdout.line("a string")?;                // expect: a string
    os.stdout.line(7u8)?;                       // expect: 7
    os.stdout.line(String::of(f"{name:<5}|"))?; // expect: ada  |
    os.stdout.line(name)                        // expect: ada
}
