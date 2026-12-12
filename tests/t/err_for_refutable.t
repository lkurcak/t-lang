// A `for`'s pattern must match every value its iterator gives. One that
// can fail to is said as the `for`'s, of the value, not as a `match` of
// the `Option` that `next` gives, which nothing wrote.
enum C {
    A,
    B,
}

fn main() {
    let a: [(C, u8); 2] = [(C::A, 1), (C::B, 2)];
    let mut n: u8 = 0;
    for (C::A, x) in a.iter() {
        n = *x;
    }
    let _ = n;
}
// error: refutable pattern in `for`: `(C::B, _)` not covered; take a name, and `match` on it in the loop
