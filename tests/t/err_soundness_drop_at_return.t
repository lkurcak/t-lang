// What a drop at a `return` may write is asked as at a block's end.
use alloc::list::List;

struct W<'a, T> { r: &'a mut T }

impl<'a> Discard for W<'a, usize> {
    fn discard(self) {
        *self.r = 99;
    }
}

fn f(l: &mut List<{ t: usize | t < 5 }>) with alloc {
    if l.len() == 0 {
        let _ws: List<W<{ t: usize | t < 5 }>> = List::new();
        return;
    }
    l.push(1);
}

fn main() {}
// error: can't prove `t < 5` of what dropping `_ws` may write
