// The same, of a field.
struct S<'a> { of: &'a [u8] }

fn f<'a>(s: &mut S<'a>, ys: &'a [u8]) -> u8 with {} {
    match s.of {
        [_, x] if {
            s.of = ys;
            true
        } => *x,
        _ => 0,
    }
}

fn main() {}
// error: cannot assign to `s.of` while `s.of` is borrowed
