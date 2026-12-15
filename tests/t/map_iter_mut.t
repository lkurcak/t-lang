// A map's values changed in place (docs/135): `iter_mut`, `values_mut`
// and `for (k, v) in &mut m`, in the keys' order, each value once.
use alloc::map::Map;

/// A ticket: it must be handed in.
struct Ticket { seat: u32 }

fn hand_in(t: Ticket) -> u32 with {} {
    let Ticket { seat } = t;
    seat
}

// What t-aoc26's seventh day wanted: each coefficient divided in place,
// where it rebuilt the map.
fn divide(terms: &mut Map<&str, i64>, factor: { f: i64 | f > 0 }) with {} {
    for coefficient in terms.values_mut() {
        *coefficient = *coefficient / factor;
    }
}

// How many keys it has is known after, as `values_mut` says.
fn halve(m: &mut Map<u32, u32>) -> { r: usize | r == old(m.len()) } with {} {
    for v in m.values_mut() {
        *v = *v / 2;
    }
    m.len()
}

// And by `&mut *m`.
fn clear(m: &mut Map<u32, u32>) -> { r: usize | r == old(m.len()) } with {} {
    for (_, v) in &mut *m {
        *v = 0;
    }
    m.len()
}

// It's bounded by how many keys there are, so `enumerate` can't panic.
fn number(m: &mut Map<u32, usize>) with {} {
    for (i, (_, v)) in m.iter_mut().enumerate() {
        *v = i;
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let mut m: Map<u32, u32> = Map::new();
    let empty = m.iter_mut().next().is_none();
    out.line(&f"{empty} {m.values_mut().most()}")?; // expect: true 0

    m.insert(2, 20);
    m.insert(1, 10);
    m.insert(3, 30);
    for (k, v) in &mut m {
        *v = *v + *k;
    }
    out.line(&f"{m:?}")?; // expect: {1: 11, 2: 22, 3: 33}
    let mut it = m.iter_mut();
    let before = it.most();
    let first = it.next();
    out.line(&f"{before} {first:?} {it.most()}")?; // expect: 3 Some((1, 11)) 2
    out.line(&f"{halve(&mut m)} {m:?}")?;          // expect: 3 {1: 5, 2: 11, 3: 16}

    // Many keys, a tree some nodes deep: each value is changed once, in
    // order, and the map is as it was but for them.
    let mut i: u32 = 0;
    while i < 3000 {
        m.insert(i * 7 % 3000, i);
        i = i + 1;
    }
    let mut prev: u32 = 0;
    let mut sorted = true;
    let mut seen: u32 = 0;
    for (k, v) in m.iter_mut() {
        if seen > 0 && *k <= prev {
            sorted = false;
        }
        prev = *k;
        seen = seen + 1;
        *v = *k * 2 + 1;
    }
    let mut right = true;
    for (k, v) in &m {
        if *v != *k * 2 + 1 {
            right = false;
        }
    }
    out.line(&f"{seen} {sorted} {right} {m.len()}")?; // expect: 3000 true true 3000
    let mut j: u32 = 0;
    while j < 3000 {
        if j % 3 != 0 {
            m.remove(&j);
        }
        j = j + 1;
    }
    for v in m.values_mut() {
        *v = 0;
    }
    let mut zeros: u32 = 0;
    for v in m.values() {
        if *v == 0 {
            zeros = zeros + 1;
        }
    }
    out.line(&f"{m.len()} {zeros} {m.get(&9):?} {m.get(&10):?}")?; // expect: 1000 1000 Some(0) None

    let mut n: Map<u32, usize> = Map::new();
    n.insert(7, 0);
    n.insert(5, 0);
    n.insert(9, 0);
    number(&mut n);
    out.line(&f"{n:?}")?; // expect: {5: 0, 7: 1, 9: 2}
    let mut c: Map<u32, u32> = Map::new();
    c.insert(4, 1);
    c.insert(8, 2);
    out.line(&f"{clear(&mut c)} {c:?}")?; // expect: 2 {4: 0, 8: 0}

    let mut terms: Map<&str, i64> = Map::new();
    terms.insert("a", 6);
    terms.insert("b", -9);
    divide(&mut terms, 3);
    out.line(&f"{terms:?}")?; // expect: {"a": 2, "b": -3}

    // Values that must be used up are changed in place as well.
    let mut tickets: Map<u32, Ticket> = Map::new();
    tickets.entry(1).or_insert_with(|| Ticket { seat: 10 });
    tickets.entry(2).or_insert_with(|| Ticket { seat: 20 });
    for (k, t) in &mut tickets {
        t.seat = t.seat + *k;
    }
    let mut seats: u32 = 0;
    tickets.free_with(|(_, t)| seats = seats * 100 + hand_in(t));
    out.line(&seats) // expect: 1122
}
