// The same in a result's refinement, which is a postcondition too: the
// slice writes `usize`s, and a list's length is one, which the result's
// type can't tell apart (docs/109-what-a-lend-keeps.md).
use alloc::list::List;

fn first(l: &mut List<usize>) -> { s: &mut [usize] | s.len() == l.len() } { l.as_mut_slice() }

fn main() {}
// error: the result's refinement can't name `l.len()` at return: the result can write values of `usize` through what `l` lends it, until that borrow ends, and `l.len()` reads a `usize`; write `old(..)`
