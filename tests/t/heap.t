// A heap gives back a value of least priority first, comparing only
// priorities: its values needn't be `Ord`, nor `Discard`, and two may have
// the same priority. Here it's checked against a list, a pair at a time
// (docs/131-queues-and-chains.md).
use alloc::heap::Heap;
use alloc::list::List;

/// A value that isn't `Ord`.
#[derive(Discard, Copy, Eq, Debug)]
struct Job { id: u32 }

/// A value that isn't `Discard`: it's used up by `done`.
struct Ticket { n: u8 }

fn done(t: Ticket) -> u8 {
    let Ticket { n } = t;
    n
}

/// Takes the pair `(p, v)` out of `l`, if it's there.
fn take(l: &mut List<(u32, Job)>, p: u32, v: Job) -> bool {
    let mut i: usize = 0;
    while i < l.len() {
        if l[i].0 == p && l[i].1 == v {
            let _ = l.remove(i);
            return true;
        }
        i = i + 1;
    }
    false
}

/// The least priority in `l`.
fn least(l: &List<(u32, Job)>) -> Option<u32> {
    let mut m: Option<u32> = None;
    for pv in l.iter() {
        m = match m {
            Some(x) => if pv.0 < x { Some(pv.0) } else { Some(x) },
            None => Some(pv.0),
        };
    }
    m
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut h: Heap<u32, Job> = Heap::new();
    let mut l: List<(u32, Job)> = List::new();
    let mut seed: u64 = 11;
    let mut step: u32 = 0;
    let mut ok = true;
    while step < 500 {
        seed = seed * 1103515245 % 2147483648 + 12345;
        let op = (seed / 65536 % 8) as u32;
        // Few priorities, so many tie.
        let p = (seed / 524288 % 6) as u32;
        if op < 5 {
            h.push(p, Job { id: step });
            l.push((p, Job { id: step }));
        } else {
            let want = least(&l);
            match h.pop() {
                Some((q, v)) => ok = ok && want == Some(q) && take(&mut l, q, v),
                None => ok = ok && want.is_none(),
            }
        }
        ok = ok && h.len() == l.len() && h.peek().map(|pv: (&u32, &Job)| *pv.0) == least(&l);
        step = step + 1;
    }
    out.line(&ok)?; // expect: true
    // What's left comes out least first, priorities in order.
    let rest = h.into_sorted();
    let mut sorted = true;
    let mut i: usize = 1;
    while i < rest.len() {
        sorted = sorted && rest[i - 1].0 <= rest[i].0;
        i = i + 1;
    }
    let same = rest.len() == l.len();
    out.line(&f"{sorted} {same}")?; // expect: true true
    // From a list, in linear time; and collected.
    let f = Heap::from_list(List::from_slice(&[(5u8, 'e'), (1, 'a'), (4, 'd'), (1, 'b')]));
    let first = f.peek().map(|pv: (&u8, &char)| *pv.0);
    out.line(&f"{first:?}")?;     // expect: Some(1)
    out.line(&f.iter().count())?; // expect: 4
    let g: Heap<u8, char> = [(2u8, 'b'), (0, 'z')].iter().map(|pv| *pv).collect();
    let gs = g.into_sorted();
    out.line(&f"{gs:?}")?; // expect: [(0, 'z'), (2, 'b')]
    // Values that aren't `Discard`: a heap of them is used up by popping
    // them all, after which it's known to be empty, or by `free_with`.
    let mut t: Heap<u8, Ticket> = Heap::with_capacity(4);
    t.push(2, Ticket { n: 20 });
    t.push(1, Ticket { n: 10 });
    let mut sum: u32 = 0;
    while let Some((_, x)) = t.pop() {
        sum = sum + done(x) as u32;
    }
    out.line(&sum)?; // expect: 30
    let mut u: Heap<u8, Ticket> = Heap::new();
    u.push(9, Ticket { n: 1 });
    let mut v: u32 = 0;
    u.free_with(|pv: (u8, Ticket)| {
        v = v + pv.0 as u32 + done(pv.1) as u32;
    });
    out.line(&v)?; // expect: 10
    Ok(())
}
