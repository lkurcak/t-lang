// An error `main` gives back ends it with 1, so a status beside one would
// say two things: `main` gives back an `ExitCode` alone.
use std::ExitCode;
use std::io::Error;

fn main(os: std::Os) -> Result<ExitCode, Error> { // error: `main` gives back `()`, or a `Result<(), E>` whose error is reported, or a `std::ExitCode` it ends with, not `Result<ExitCode, Error>`
    let mut out = os.stdout;
    out.line(&1)?;
    Ok(ExitCode::new(2))
}
