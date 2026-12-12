// As `err_index_range.t`, of a list and a range with its end: `slice`
// takes one without.
use alloc::list::List;

fn mid(l: &List<u8>, a: usize, b: usize) -> usize {
    let t = &l[a..=b];
    t.len()
}

fn main() with alloc {
    let l: List<u8> = List::new();
    let _ = mid(&l, 0, 0);
}
// error: are `l.slice(a..end)`, a reference to them, so with no `&` before it; its range leaves its end out, so that's one past `b`
