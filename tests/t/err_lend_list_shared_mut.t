// A shared reference to a list lends no `&mut` slice.
use alloc::list::List;

fn zero(s: &mut [u8]) {
    for x in s {
        *x = 0;
    }
}

fn f(l: &List<u8>) { zero(l) }

fn main() {}
// error: expected `&mut [u8]`, found `&List<u8>`
