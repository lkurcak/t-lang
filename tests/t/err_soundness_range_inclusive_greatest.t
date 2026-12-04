// A range to the greatest `u8` gives 255 (step 118): one more doesn't fit.
fn f() with {} {
    for x in 250u8..=255 {
        let _ = x + 1;
    }
}

fn main() {
    f();
}
// error: `+` may panic, but `f` doesn't say `with panic`
