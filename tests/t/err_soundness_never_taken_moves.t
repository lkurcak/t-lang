// How an iterator type's measures move with each `next` is proved once in
// a function, of every value of the type, and read wherever one is
// iterated. It was proved with what the path that asked first knew: on one
// that's never taken, where what's known can't be, each measure was proved
// never to move at all, and then every `for` over that type in the
// function knew that what its iterator has left is both one fewer and the
// same, so anything was proved in its body (retrospective 27; since
// 0.99.0).
const DEBUG: bool = false;

fn log(_x: &u8) {}

fn last(b: &[u8; 3]) -> u8 with {} {
    if DEBUG {
        for x in b.iter().rev() {
            log(x);
        }
    }
    let mut at: usize = 0;
    let mut found = 0;
    for x in b.iter().rev() {
        at -= 1;
        found = b[at] + *x;
    }
    found
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&last(&[200, 200, 200]))?;
    Ok(())
}
// error: `-=` may panic, but `last` doesn't say `with panic`
