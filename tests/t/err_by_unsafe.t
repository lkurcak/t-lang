use core::ffi::Ptr;
fn dares(p: Ptr<u32>) with unsafe ends {
    let _ = p.read();
}
fn asks(p: Ptr<u32>) {
    // SAFETY: a block says so only of what's run.
    unsafe {
        by dares(p);
    }
}
fn main() {}
// error: `dares` is unsafe, but what's after `by` isn't run, so it can have no effects
