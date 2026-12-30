// Whether `W<{closure}>`'s `go` may panic is by whether the closure is `Copy`,
// which is by what it captures, and that's never known here, as `-7u8` is a
// mistake before: it was asked all the same, and `t check` stopped (0.154.1).
trait Go {
    effect e;

    fn go(&self) -> u8 with Self::e;
}

#[derive(Discard where T: Discard)]
struct W<T> { x: T }

impl<T: Discard> Go for W<T> {
    effect e = panic unless T: Copy;

    fn go(&self) -> u8 with Self::e { 1 }
}

fn main() {
    let k = 3u8;
    let _r = ((W { x: -7u8 }).go(), (W { x: || k }).go());
}
// error: `-7` doesn't fit in a `u8`, whose values are 0 to 255
