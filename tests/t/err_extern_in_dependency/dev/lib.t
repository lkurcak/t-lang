extern fn on_tick(n: u8) {}
// error: only a program can export an `extern fn`, not a library

export fn f() {}
