// A value `iter_mut` gave is lent from the map: nothing can change the
// map until it's done with, as a key put in could move it.
use alloc::map::Map;

fn main() {
    let mut m: Map<u32, u64> = Map::new();
    m.insert(1, 2);
    let mut it = m.iter_mut();
    let (_, v) = it.next().unwrap();
    m.insert(5, 1);
    *v = 3;
}
// error: cannot borrow `m` as mutable more than once at a time
