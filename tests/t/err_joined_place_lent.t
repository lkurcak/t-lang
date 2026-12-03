// A place one branch reads and another lends, where they meet: what the one
// that read it learned holds only where it was taken, and of the place
// after, nothing else is known (`joined_place_read_once.t`). `fill` may
// have filled the list, so `push` may allocate.
use alloc::list::List;

fn fill(r: &mut List<u8>) with {} {
    while r.len() < r.capacity() {
        r.push(0);
    }
}

fn f(c: bool, o: &mut Option<List<u8>>) with {} {
    if let Some(r) = o {
        if c {
            fill(r);
        } else if r.len() >= r.capacity() {
            return;
        }
        r.push(1);
    }
}

fn main() {}
// error: `push` may allocate, but `f` doesn't say `with alloc`
