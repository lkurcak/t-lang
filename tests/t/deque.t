// A deque takes values in and out at both ends, round its buffer's end
// and while it grows; here it's checked against a list doing the same, one
// value at a time (docs/131-queues-and-chains.md).
use alloc::deque::Deque;
use alloc::list::List;

/// The same as `l`, value by value, front to back, by every way to see
/// them: `iter`, from the back, `d[i]`, `get` and `as_slices`.
fn same(d: &Deque<u32>, l: &[u32]) -> bool {
    if d.len() != l.len() {
        return false;
    }
    let mut i: usize = 0;
    for x in d.iter() {
        if i >= l.len() || *x != l[i] {
            return false;
        }
        i = i + 1;
    }
    let mut j = l.len();
    for x in d.iter().rev() {
        if j == 0 || *x != l[j - 1] {
            return false;
        }
        j = j - 1;
    }
    let mut k: usize = 0;
    while k < d.len() {
        if k >= l.len() || d[k] != l[k] || d.get(k) != l.get(k) {
            return false;
        }
        k = k + 1;
    }
    let (a, b) = d.as_slices();
    let mut m: usize = 0;
    for x in a.iter().chain(b.iter()) {
        if m >= l.len() || *x != l[m] {
            return false;
        }
        m = m + 1;
    }
    d.get(d.len()).is_none() && d.front() == l.first() && d.back() == l.last()
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut d: Deque<u32> = Deque::new();
    let mut l: List<u32> = List::new();
    let mut seed: u64 = 7;
    let mut step: u32 = 0;
    let mut ok = true;
    let mut most: usize = 0;
    while step < 600 {
        seed = seed * 1103515245 % 2147483648 + 12345;
        let op = (seed / 65536 % 8) as u32;
        // Pushes more often than pops early on, so it grows while wrapped.
        let push = op < 4 || (step < 150 && op < 6);
        if push {
            if op % 2 == 0 {
                d.push_back(step);
                l.push(step);
            } else {
                d.push_front(step);
                l.insert(0, step);
            }
        } else if op % 2 == 0 {
            let x = d.pop_front();
            let y = if l.is_empty() { None } else { Some(l.remove(0)) };
            ok = ok && x == y;
        } else {
            ok = ok && d.pop_back() == l.pop();
        }
        if d.len() > most {
            most = d.len();
        }
        if step % 16 == 0 {
            ok = ok && same(&d, l.as_slice());
        }
        step = step + 1;
    }
    out.line(&ok)?;          // expect: true
    out.line(&(most > 40))?; // expect: true
    // `d[i] = v` changes the value `i` from the front.
    if d.len() > 2 && l.len() > 2 {
        d[1] = 5;
        l.set(1, 5);
    }
    out.line(&same(&d, l.as_slice()))?; // expect: true
    d.truncate(3);
    l.truncate(3);
    out.line(&same(&d, l.as_slice()))?; // expect: true
    d.clear();
    out.line(&f"{d:?}")?; // expect: []
    // Full with its values round the buffer's end, and then grown: they
    // stay in order.
    let mut w: Deque<u32> = Deque::with_capacity(4);
    w.push_back(1);
    w.push_back(2);
    w.push_front(0);
    w.push_front(9);
    let full = w.capacity() == 4;
    w.push_back(3);
    let grew = w.capacity() > 4;
    out.line(&f"{full} {w:?} {grew}")?; // expect: true [9, 0, 1, 2, 3] true
    // A queue, first in first out.
    let mut q: Deque<char> = "abc".chars().collect();
    q.push_back('d');
    let mut s: List<char> = List::new();
    while let Some(c) = q.pop_front() {
        s.push(c);
    }
    out.line(&s.join(""))?; // expect: abcd
    // Taken by `for`, front to back; and from the back.
    let e: Deque<u8> = [1u8, 2, 3].iter().map(|x| *x).collect();
    let mut sum: u32 = 0;
    for x in e {
        sum = sum * 10 + x as u32;
    }
    out.line(&sum)?; // expect: 123
    let mut f: Deque<u8> = Deque::with_capacity(2);
    f.push_front(1);
    f.push_front(2);
    f.push_front(3);
    let back: List<u8> = f.into_iter().rev().collect();
    out.line(&back.join(" "))?; // expect: 1 2 3
    let g: Deque<u8> = [4u8, 5].iter().map(|x| *x).collect();
    let h: Deque<u8> = [4u8, 5].iter().map(|x| *x).collect();
    out.line(&(g == h))?;                            // expect: true
    out.line(&(g.contains(&5) && !g.contains(&6)))?; // expect: true
    let k: Deque<u8> = [4u8].iter().map(|x| *x).collect();
    let longer = g == k;
    let shorter = k == g;
    out.line(&f"{longer} {shorter}")?; // expect: false false
    // Round the buffer's end: the values past it are found too.
    let mut r: Deque<u8> = Deque::with_capacity(4);
    r.push_back(1);
    r.push_front(2);
    let (front, back) = r.as_slices();
    let round = front.len() == 1 && back.len() == 1;
    let found = r.contains(&1) && r.contains(&2);
    out.line(&f"{round} {found}")?; // expect: true true
    Ok(())
}
