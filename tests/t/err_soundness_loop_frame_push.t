// A loop that lends the list to a call ensuring its length stays and to
// one that grows it: the length isn't kept at the head. Were it, `l.len()
// - 1` would index `m`, as long as `l` was, but from the second time
// round it's past `m`'s end.
use alloc::list::List;

fn f(l: &mut List<u8>, m: &mut List<u8>) with alloc {
    let n = l.len();
    if n == 0 || m.len() != n {
        return;
    }
    let mut i: usize = 0;
    while i < n {
        l.set(i, 1u8);
        m.set(l.len() - 1, 1u8);
        l.push(0u8);
        i = i + 1;
    }
}

fn main() {}
// error: can't prove `i < self.len()` for argument `i` of `set`
