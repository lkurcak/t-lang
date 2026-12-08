// A path call lending the list `&mut` straight keeps its length only if
// it ensures so: `push` doesn't. Were its length kept, `l.len() - 1` would
// index `m`, as long as `l` was, but from the second time round it's past
// `m`'s end. That the length only goes up is known, and isn't enough.
use alloc::list::List;

fn f(l: &mut List<u8>, m: &mut List<u8>) with alloc {
    let n = l.len();
    if n == 0 || m.len() != n {
        return;
    }
    let mut i: usize = 0;
    while i < n {
        List::push(&mut *l, 0u8);
        List::set(&mut *m, l.len() - 1, 1u8);
        i = i + 1;
    }
}

fn main() {}
// error: can't prove `i < self.len()` for argument `i` of `set`
