extern fn getpid() -> i32 ends;
fn main() {}
// error: an `extern fn` can't say it `ends`: an import's body is C's, of which nothing is proved, and nothing of T's calls an export
