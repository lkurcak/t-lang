// A variant's field that its other names, in a slice's value.
#[derive(Copy, Discard)]
enum Key { Range({ lo: u8 | lo < 100 }, { hi: u8 | hi >= lo }) }

fn f(xs: &mut [Key]) {
    if let [.., Key::Range(_, hi)] = xs {
        *hi = 0;
    }
}

fn main() {}
// error: can't bind `hi` by `&mut`: field 1 of `Key::Range` has a refinement that names another field
