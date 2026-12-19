// A list or a deque that's empty has every refinement of its values, as
// it has none: emptied, its values may be said of anything again, and one
// of another type kept to be used again (docs/137-t-grep-found.md).
use alloc::deque::Deque;
use alloc::list::List;

#[derive(Discard)]
struct Threads { at: usize, items: List<{ s: usize | s <= at }> }

impl Threads {
    fn clear(&mut self, at: usize) with {} ensures self.at == at {
        self.items.clear();
        self.at = at;
    }

    fn add(&mut self, s: { s: usize | s <= self.at }) with alloc ensures self.at == old(self.at) {
        self.items.push(s);
    }
}

/// A list kept from one use to the next, of what nothing's said.
fn take(spare: List<usize>, at: usize) -> Threads with {} {
    let mut items = spare;
    items.clear();
    Threads { at, items }
}

fn back(t: Threads) -> List<usize> with {} {
    let Threads { at: _, items } = t;
    items
}

fn none(d: Deque<usize>) -> Deque<{ s: usize | s < 4 }> with {} {
    let mut d = d;
    d.clear();
    d
}

/// A list known empty without being emptied.
fn fresh(l: &List<usize>) -> Option<&List<{ s: usize | s == 7 }>> with {} {
    if l.len() == 0 {
        let r: &List<{ s: usize | s == 7 }> = l;
        Some(r)
    } else {
        None
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut t = take(List::new(), 0);
    t.clear(5);
    t.add(5);
    t.add(2);
    t.clear(0);
    t.add(0);
    out.line(&t.items.len())?; // expect: 1
    let mut spare = back(t);
    spare.push(9);
    out.line(&spare.len())?; // expect: 2
    let t = take(spare, 1);
    out.line(&t.items.len())?; // expect: 0
    let mut d = Deque::new();
    d.push_back(9usize);
    out.line(&none(d).len())?; // expect: 0
    let e: List<usize> = List::new();
    out.line(&fresh(&e).is_some())?; // expect: true
    Ok(())
}
