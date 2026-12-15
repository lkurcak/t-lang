// A value `values_mut` gave is the map's: it goes with the map.
use alloc::map::Map;

fn first() -> &'static mut u64 {
    let mut m: Map<u32, u64> = Map::new();
    m.insert(1, 2);
    m.values_mut().next().unwrap()
}

fn main() {
    *first() = 1;
}
// error: `m` doesn't live long enough
