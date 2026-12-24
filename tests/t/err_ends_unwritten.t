// What a body calls with no call written in it counts: a drop, wherever it is,
// a `for`'s `into_iter`, a `?`'s two methods, and what `==` and `<` look at.
use alloc::list::List;
use core::cmp::Ordering;
use core::ops::{ControlFlow, Range, Try};
#[derive(Discard)]
struct E {}
struct F {}
impl Discard for F {
    fn discard(self) with {} {
        let F {} = self;
        loop {}
    }
}
fn inner(f: F) -> Result<u8, F> with {} ends { Err(f) }
fn q(f: F) -> Result<u8, u8> with {} ends {
    match inner(f) {
        Ok(x) => Ok(x),
        Err(_) => Err(1),
    }
}
fn assign(f: &mut F, g: F) with {} ends {
    *f = g;
}
fn temp() with {} ends {
    let _ = F {};
}
fn early(b: bool) -> u8 with {} ends {
    let f = F {};
    if b {
        return 1;
    }
    let F {} = f;
    2
}
fn cond(b: bool, f: F) -> u8 with {} ends {
    if b {
        let F {} = f;
    }
    2
}
fn brk(f: F) -> u8 with {} ends {
    for i in 0..3u8 {
        if i == 1 {
            return i;
        }
    }
    let F {} = f;
    0
}
fn opt(f: &mut Option<F>) with {} ends {
    *f = None;
}
fn arr() with {} ends {
    let _a = [F {}, F {}];
}
fn clos(f: F) with {} ends {
    let _c = move || {
        let _r = &f;
    };
}
struct Bag {}
impl IntoIterator for Bag {
    type IntoIter = Range<u8>;
    fn into_iter(self) -> Range<u8> {
        loop {}
    }
}
fn bag(b: Bag) with {} ends {
    for _x in b {}
}
#[derive(Discard)]
enum M<T> { Y(T), N }
impl<T> Try for M<T> {
    type Output = T;
    type Residual = M<!>;
    fn branch(self) -> ControlFlow<M<!>, T> {
        loop {}
    }
    fn from_residual(_r: M<!>) -> M<T> {
        loop {}
    }
}
fn some() -> M<u8> with {} ends { M::Y(3) }
fn tried() -> M<u8> with {} ends {
    let x = some()?;
    M::Y(x)
}
fn round() -> M<u8> with {} ends {
    let x = round()?;
    M::Y(x)
}
#[derive(Discard)]
struct S { x: u8 }
impl Eq for S {
    fn eq(&self, _o: &S) -> bool {
        loop {}
    }
}
fn lists(a: &List<S>) -> bool with {} ends { *a == *a }
fn slices(a: &[S]) -> bool with {} ends { a == a }
fn opts(a: &Option<S>) -> bool with {} ends { *a != None }
fn tups(a: &(u8, S)) -> bool with {} ends { *a == *a }
// `<` and the like, of what isn't an integer, are `Ord`'s methods.
#[derive(Eq)]
struct Late { x: u8 }
impl Ord for Late {
    fn cmp(&self, _o: &Late) -> Ordering {
        loop {}
    }
}
fn less(a: &Late, b: &Late) -> bool with {} ends { a < b }
fn at_least(a: &[Late]) -> bool with {} ends { a >= a }
// And they may use `==`, which `Ord` needs, of a derived one too.
#[derive(Ord)]
struct Half { x: u8 }
impl Eq for Half {
    fn eq(&self, _o: &Half) -> bool {
        loop {}
    }
}
fn half(a: &Half, b: &Half) -> bool with {} ends { *a < *b }
// What a pattern leaves of a value it takes apart is dropped.
struct Kept {}
struct Pair { a: Kept, b: F }
fn apart(p: Pair) -> Kept with {} ends {
    let Pair { a, b: _ } = p;
    a
}
fn field(p: (Kept, F)) -> Kept with {} ends { p.0 }
fn main() {}
// error: `q` says it `ends`, but drops a `F`, whose `discard` doesn't say that it does
// error: `assign` says it `ends`, but drops a `F`, whose `discard` doesn't say that it does
// error: `temp` says it `ends`, but drops a `F`, whose `discard` doesn't say that it does
// error: `early` says it `ends`, but drops a `F`, whose `discard` doesn't say that it does
// error: `cond` says it `ends`, but drops a `F`, whose `discard` doesn't say that it does
// error: `brk` says it `ends`, but drops a `F`, whose `discard` doesn't say that it does
// error: `opt` says it `ends`, but drops a `F`, whose `discard` doesn't say that it does
// error: `arr` says it `ends`, but drops a `F`, whose `discard` doesn't say that it does
// error: `clos` says it `ends`, but drops a `F`, whose `discard` doesn't say that it does
// error: `bag` says it `ends`, but calls `into_iter`, which doesn't say that it does
// error: `tried` says it `ends`, but calls `branch`, which doesn't say that it does
// error: `tried` says it `ends`, but calls `from_residual`, which doesn't say that it does
// error: `round` says it `ends`, but calls itself, and nothing says what gets smaller
// error: `round` says it `ends`, but calls `branch`, which doesn't say that it does
// error: `round` says it `ends`, but calls `from_residual`, which doesn't say that it does
// error: `lists` says it `ends`, but compares a `S`, whose `eq` doesn't say that it does
// error: `slices` says it `ends`, but compares a `S`, whose `eq` doesn't say that it does
// error: `opts` says it `ends`, but compares a `S`, whose `eq` doesn't say that it does
// error: `tups` says it `ends`, but compares a `S`, whose `eq` doesn't say that it does
// error: `less` says it `ends`, but uses the `Ord` of a `Late`, whose `cmp` doesn't say that it does
// error: `at_least` says it `ends`, but uses the `Ord` of a `Late`, whose `cmp` doesn't say that it does
// error: `half` says it `ends`, but compares a `Half`, whose `eq` doesn't say that it does
// error: `apart` says it `ends`, but drops a `F`, whose `discard` doesn't say that it does
// error: `field` says it `ends`, but drops a `F`, whose `discard` doesn't say that it does
