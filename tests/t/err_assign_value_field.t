#[derive(Discard)]
struct P { a: u8 }

fn make() -> P { P { a: 1 } }

fn main() {
    make().a = 2;
}
// error: can't assign to a field of a temporary value, which is dropped at the end of the statement
