// `main` ends the program with the status it gives back, here 3, after
// what it printed (docs/136-directories.md); `t test` and the compiled
// tests compare it.
use std::ExitCode;

fn main(os: std::Os) -> ExitCode {
    let mut out = os.stdout;
    let code = ExitCode::new(3);
    let _ = out.line(&code.code());                // expect: 3
    let _ = out.line(&ExitCode::success().code()); // expect: 0
    let _ = out.line(&ExitCode::failure().code()); // expect: 1
    let _ = out.line(&(code == ExitCode::new(3))); // expect: true
    code
}
