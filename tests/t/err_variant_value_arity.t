#[derive(Copy, Discard)]
enum Op { Add(u8), Stop }

fn main() with {} {
    let f = Op::Add;
    let _ = f(1, 2);
}
// error: this function takes 1 argument but 2 were supplied
