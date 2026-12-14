// A file the `t.toml` lists is where a program starts, so it's no module's
// file, as `main.t` isn't: which program an editor's file is in is found
// from where it is.
mod part2; // error: a module in a file of its own can't be called `part2`: its file, `part2.t`, is where a program starts
fn main() {}
