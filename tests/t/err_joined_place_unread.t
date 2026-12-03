// A place one branch reads and the other doesn't, where what the one learned
// isn't what's needed after on both: `x == 0` leaves the list as it was,
// which may be full.
use alloc::list::List;

fn f(x: u8, o: &mut Option<List<u8>>) with {} {
    if let Some(r) = o {
        if x != 0 && r.len() >= r.capacity() {
            return;
        }
        r.push(1);
    }
}

fn main() {}
// error: `push` may allocate, but `f` doesn't say `with alloc`
