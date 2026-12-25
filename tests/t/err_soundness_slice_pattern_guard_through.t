// The same, through a reference to it.
fn f<'a>(s: &mut &'a [u8], ys: &'a [u8]) -> u8 with {} {
    match s {
        [_, x] if {
            *s = ys;
            true
        } => *x,
        _ => 0,
    }
}

fn main() {}
// error: cannot assign to `*s` while `s` is borrowed
