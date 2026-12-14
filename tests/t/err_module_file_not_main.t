// Only a program that starts in `main.t`, or in a file the `t.toml` beside it
// lists in `programs`, has modules in files of their own, so a file's program
// is found from where it is.
mod m; // error: only a program that starts in `main.t`, or in a file the `t.toml` beside it lists in `programs`, or a library in `lib.t`, can have
fn main() {}
