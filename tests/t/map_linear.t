// A map of values that must be used up (docs/111): taken out, or given
// to `free_with` with the map; not dropped.
use alloc::map::Map;

/// A ticket: it must be handed in.
struct Ticket { seat: u32 }

fn hand_in(t: Ticket) -> u32 with {} {
    let Ticket { seat } = t;
    seat
}

fn main(mut os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut m: Map<u32, Ticket> = Map::new();
    let first = match m.insert(2, Ticket { seat: 20 }) {
        Some(t) => hand_in(t),
        None => 0,
    };
    let second = match m.insert(2, Ticket { seat: 21 }) {
        Some(t) => hand_in(t),
        None => 0,
    };
    m.entry(1).or_insert_with(|| Ticket { seat: 10 });
    m.entry(3).or_insert_with(|| Ticket { seat: 30 });
    let third = match m.remove_entry(&3) {
        Some((k, t)) => k * 100 + hand_in(t),
        None => 0,
    };
    let mut seats: u32 = 0;
    m.free_with(|(k, t)| seats = seats * 100 + k * 10 + hand_in(t));
    os.stdout.line(&f"{first} {second} {third} {seats}") // expect: 0 20 330 2041
}
