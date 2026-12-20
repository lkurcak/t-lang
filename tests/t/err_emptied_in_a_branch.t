// A list emptied on one path only may still hold its values after.
use alloc::list::List;

fn f(l: List<usize>, b: bool) -> List<{ s: usize | s < 4 }> with alloc {
    let mut l = l;
    if b {
        l.clear();
    }
    l
}

fn main() with alloc {
    let mut l = List::new();
    l.push(9usize);
    let _m = f(l, false);
}
// error: can't prove `s < 4` for the result of `f`
