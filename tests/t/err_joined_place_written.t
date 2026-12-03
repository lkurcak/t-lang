// A place one branch reads and another writes whole: what was learned of
// the one read says nothing of the one written, which has no room.
use alloc::list::List;

fn f(c: bool, o: &mut Option<List<u8>>) with {} {
    if let Some(r) = o {
        if c {
            *r = List::new();
        } else if r.len() >= r.capacity() {
            return;
        }
        r.push(1);
    }
}

fn main() {}
// error: `push` may allocate, but `f` doesn't say `with alloc`
