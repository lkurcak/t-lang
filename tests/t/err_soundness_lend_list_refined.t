// A list of small numbers isn't lent as a slice to write any number to.
use alloc::list::List;

fn put(s: &mut [usize]) {
    for x in s {
        *x = 100;
    }
}

fn main() with {alloc, panic} {
    let a = [1u8, 2, 3];
    let mut l: List<{ i: usize | i < 3 }> = List::new();
    l.push(0);
    put(&mut l);
    for i in l {
        assert(a[i] > 0);
    }
}
// error: can't prove `i < 3` of what `put` may write behind argument `s`
