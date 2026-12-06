// Collecting into a list may allocate: its `FromIterator`'s `e` is
// `alloc`, and `collect` does what `C::e` says.
// error: `collect` may allocate, but `f` doesn't say `with alloc`
use alloc::list::List;

fn f() -> List<u8> with {} { (0u8..3).collect() }

fn main() {
    let _l = f();
}
