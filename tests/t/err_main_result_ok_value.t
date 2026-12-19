fn main() -> Result<i64, std::io::Error> { Ok(1) }
// error: `main` gives back `()`, or a `Result<(), E>` whose error is reported, or a `std::ExitCode` it ends with, not `Result<i64, Error>`
