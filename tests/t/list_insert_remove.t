// A list's `insert` and `remove` (docs/111) shift what's after the place;
// what `remove` takes out leaves room, so a `push` after it can't
// allocate.
use alloc::list::List;

/// Moves the value at `i` to the end.
fn to_back(l: &mut List<u8>, i: { i: usize | i < l.len() }) with {} ensures l.len() == old(l.len()) {
    let v = l.remove(i);
    l.push(v);
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut l: List<u8> = List::new();
    l.insert(0, 2);
    l.insert(0, 1);
    l.insert(2, 4);
    l.insert(2, 3);
    out.line(&f"{l:?}")?; // expect: [1, 2, 3, 4]
    to_back(&mut l, 0);
    out.line(&f"{l:?}")?; // expect: [2, 3, 4, 1]
    let v = l.remove(1);
    let w = l.remove(2);
    out.line(&f"{v} {w} {l:?}") // expect: 3 1 [2, 4]
}
