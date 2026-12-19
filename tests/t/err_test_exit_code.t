// A test passes or fails: it has no status of its own to give back.
use std::ExitCode;

#[test]
fn ends() -> ExitCode { // error: a test gives back `()`, or a `Result<(), E>` whose error is reported, not `ExitCode`
    ExitCode::new(0)
}

fn main() {}
