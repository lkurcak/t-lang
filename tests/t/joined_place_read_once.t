// A place one branch reads and another doesn't, as the right of an `||`
// whose left is true: where they meet, what the branch that read it learned
// is still known, where that's the branch that was taken (retrospective 23:
// `alloc/map.t` had to read `r.pairs.len()` before the `||`, or `insert`
// was said to maybe allocate).
use alloc::list::List;

fn room(x: u8, right: &mut Option<List<u8>>) with {} {
    if let Some(r) = right {
        if x == 0 || r.len() >= r.capacity() {
            return;
        }
        r.push(x);
    }
}

fn both(left: &mut Option<List<u8>>, right: &mut Option<List<u8>>) with {} {
    if let Some(l) = left {
        if let Some(r) = right {
            if l.len() == 0 || r.len() >= r.capacity() {
                return;
            }
            let Some(v) = l.pop() else { return };
            r.insert(0, v);
        }
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut l: List<u8> = List::with_capacity(4);
    l.push(1);
    let mut left = Some(l);
    let mut right = Some(List::with_capacity(4));
    room(5, &mut right);
    room(0, &mut right);
    both(&mut left, &mut right);
    out.line(&f"{left:?} {right:?}") // expect: Some([]) Some([1, 5])
}
