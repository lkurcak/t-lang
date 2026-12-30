// An array of a closure is no function, whatever the closure's calls do: that's
// said before it's known, where the borrow checker would look for what a call
// of the array takes and gives. It stopped `t check`, to 0.154.1.
fn call<F: Fn() -> u8 + Discard>(f: F) -> u8 { f() }

fn main() {
    let k = 1u8;
    let _a = call([|| k]);
}
// error: `call` needs its `F` to implement `Fn`, and `[{closure}; 1]` doesn't
