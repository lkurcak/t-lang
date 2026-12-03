// The GPU has no heap of the program's.
use alloc::list::List;

fn count(n: usize) -> usize {
    let mut l = List::new();
    l.push(n);
    l.len()
}

#[kernel]
fn k(i: usize, o: &mut usize) {
// error: a kernel has no effects, and `k` has `alloc`
    *o = count(i);
}

fn main() {}
