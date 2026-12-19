// What `main` gives back has nowhere to go but the exit status: `()`, an
// error to report, or an `ExitCode`.
fn main() -> i64 { 1 }
// error: `main` gives back `()`, or a `Result<(), E>` whose error is reported, or a `std::ExitCode` it ends with, not `i64`
