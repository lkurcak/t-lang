// `remove` drops the key it finds, and gives only the value: of a map of
// values that must be used up, `remove_entry` gives both.
use alloc::map::Map;

struct Ticket { seat: u32 }

fn main() with alloc {
    let mut m: Map<u32, Ticket> = Map::new();
    let t = m.remove(&1);
}
// error: `Map<K, V>::remove` needs its `V` to implement `Discard`
