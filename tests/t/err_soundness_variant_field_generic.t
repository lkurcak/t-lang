// A generic function writes through the reference what it's given: the
// place's refinement is proved again after the call, of what it may have
// left there.
#[derive(Copy, Discard)]
enum Key { Digit({ d: u8 | d < 10 }), Other }

fn put<T: Discard>(r: &mut T, v: T) {
    *r = v;
}

fn main() {
    let mut k = Key::Digit(3);
    match &mut k {
        Key::Digit(d) => put(d, 10),
        Key::Other => {},
    }
}
// error: can't prove `d < 10` for `*d` after the call to `put`
