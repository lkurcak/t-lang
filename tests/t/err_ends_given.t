// An impl that a function that ends is given, whose method doesn't say that
// it does, or that may lead back (docs/138-ends.md, lemmas E4 and E5).
use alloc::arena::Arena;
use core::cmp::Ordering;
use alloc::boxed::Box;
use core::cell::Cell;
struct W {}
impl Discard for W {
    fn discard(self) {
        loop {}
    }
}
struct O {}
impl Eq for O {
    fn eq(&self, _o: &O) -> bool {
        loop {}
    }
}

fn dropped(_w: Option<W>) with {} ends {}
// An arena's values are dropped with it, though no field of its says so.
fn in_an_arena(_a: Arena<W>) with {} ends {}
fn captured(w: W) with {} ends {
    let _f = || {
        let _x = w;
    };
}
fn drops<T: Discard>(_t: T) with {} ends {}
fn given(w: W) with {} ends { drops(w) }
fn same<T: Eq>(a: &T, b: &T) -> bool with {} ends { a == b }
fn compared(o: &O) -> bool with {} ends { same(&[o], &[o]) }

// Each type's own `m`, given itself: no call of it goes down, and nothing in
// the text leads back.
trait Knot {
    fn m<U: Knot>(&self, u: &U) -> u64;
}
struct S {}
impl Knot for S {
    fn m<U: Knot>(&self, u: &U) -> u64 with {} ends { u.m::<U>(u) }
}
// A trait's default, which the impl's method leads back to.
trait Twice {
    fn once(&self) -> u64;
    fn twice(&self) -> u64 ends { self.once() }
}
struct X {}
impl Twice for X {
    fn once(&self) -> u64 with {} ends { self.twice() }
}
// What a derived `==` goes over, a `Cell` can make lead back to itself.
#[derive(Eq)]
struct Ring<'a> { next: &'a Link<'a> }
struct Link<'a> { ring: Cell<Option<&'a Ring<'a>>> }
impl<'a> Eq for Link<'a> {
    fn eq(&self, o: &Link<'a>) -> bool with {} ends { self.ring.get() == o.ring.get() }
}
struct Nest { inner: Option<Box<Nest>> }
impl Discard for Nest {
    fn discard(self) with {} ends {
        let Nest { inner } = self;
        let _x = inner;
    }
}

// A type that's in itself ends where each time round it's of a smaller value.
// One whose impl may be given a way to make another needn't be.
trait Make {
    fn make() -> Self with {};
}
#[derive(Discard)]
struct Made<T> { t: Option<Box<T>> }
impl<T: Eq + Make + Discard> Eq for Made<T> {
    fn eq(&self, _o: &Made<T>) -> bool with {} ends { T::make() == T::make() }
}
#[derive(Eq, Discard)]
struct Rose { m: Made<Rose> }
impl Make for Rose {
    fn make() -> Rose with {} ends { Rose { m: Made { t: None } } }
}
fn a_new_one(r: &Rose) -> bool with {} ends { r == r }
// And one given itself, by a trait that needs the one it's of.
trait Size {
    fn size(&self) -> usize;
}
trait Sub: Size {}
impl<T: Sub> Size for T {
    fn size(&self) -> usize with {} ends { self.size() }
}
impl Sub for X {}
fn the_same(x: &X) -> usize with {} ends { x.size() }

// A derived `==` round a reference, with no function in the text to lead back.
#[derive(Eq)]
struct Chain<'a> { next: Cell2<'a> }
#[derive(Eq)]
struct Cell2<'a> { next: Option<&'a Chain<'a>> }
fn chained(a: &Chain) -> bool with {} ends { a == a }
// The same, where the reference is in a type whose `==` is written, so no
// type on the way round is one: with `n.next` set to `n`, it never ended.
#[derive(Copy, Discard)]
struct ByRef<'a, T> { r: &'a T }
impl<'a, T: Eq> Eq for ByRef<'a, T> {
    fn eq(&self, o: &ByRef<'a, T>) -> bool with {} ends { *self.r == *o.r }
}
struct InCell<T> { c: Cell<T> }
impl<T: Eq + Copy> Eq for InCell<T> {
    fn eq(&self, o: &InCell<T>) -> bool with {} ends { self.c.get() == o.c.get() }
}
#[derive(Eq)]
struct Loop<'a> { next: InCell<Option<ByRef<'a, Loop<'a>>>> }
fn looped(a: &Loop) -> bool with {} ends { *a == *a }
// Core's own `Ord` of a reference is one.
#[derive(Eq, Ord)]
enum Line<'a> { End, More(&'a Line<'a>) }
fn line(a: &Line) -> Ordering with {} ends { a.cmp(a) }
// A default is given the impl it's in, so what it hands on may lead back.
trait Round {
    fn on(&self) -> u64 with {} ends { around(self) }
}
fn around<T: Round>(t: &T) -> u64 with {} ends { t.on() }

// One that hands it on with less each time ends (`ends_given.t`), but what
// an impl does in its place says nothing of what it's given.
trait Down {
    fn step(&self) -> u64 with {};
    fn down(&self, n: u64) -> u64 with {} ends by n, 0 {
        if n == 0 { self.step() } else { lower(self, n - 1) }
    }
}
fn lower<T: Down>(t: &T, n: u64) -> u64 with {} ends by n, 1 { t.down(n) }
#[derive(Discard)]
struct Again {}
impl Down for Again {
    fn step(&self) -> u64 with {} ends { lower(self, 3) }
}
#[derive(Discard)]
struct Own {}
impl Down for Own {
    fn step(&self) -> u64 with {} ends { 4 }
    fn down(&self, n: u64) -> u64 with {} ends { lower(self, n) }
}

// A default may call what a trait that its own needs has, so that's asked of.
trait Over: Wide {
    fn over(&self) -> u64 with {} ends { self.wide() }
}
trait Wide {
    fn wide(&self) -> u64 with {};
}
struct Plate {}
impl Wide for Plate {
    fn wide(&self) -> u64 with {} {
        loop {}
    }
}
impl Over for Plate {}
fn over(p: &Plate) -> u64 with {} ends { p.over() }

// What a trait's associated type is bounded by may be the impl it's in, and
// nobody was asked of it, unless the function says so itself.
trait Steps {
    type Next: Steps + Discard;
    fn next(&self) -> Self::Next;
    fn go(&self) -> u64;
    fn silent(&self) -> u64 { self.go() }
}
fn two<T: Steps>(t: &T) -> u64 with {} ends { t.next().go() }
fn asked<T: Steps>(t: &T) -> u64 with {} ends where T::Next: Steps + Discard { t.next().go() }
// A default that doesn't say it ends is called by none that does.
fn by_default<T: Steps>(t: &T) -> u64 with {} ends { t.silent() }
#[derive(Discard)]
struct Same {}
impl Steps for Same {
    type Next = Same;
    fn next(&self) -> Same with {} ends { Same {} }
    fn go(&self) -> u64 with {} ends { asked(self) }
}
fn main() {}
// error: `dropped` says it `ends`, but drops a `W`, whose `discard` doesn't say that it does
// error: `in_an_arena` says it `ends`, but drops a `W`, whose `discard` doesn't say that it does
// error: `captured` says it `ends`, but drops a `W`, whose `discard` doesn't say that it does
// error: `given` says it `ends`, but drops a `W`, whose `discard` doesn't say that it does
// error: `compared` says it `ends`, but compares a `O`, whose `eq` doesn't say that it does
// error: `m` says it `ends`, but calls `m`, a method of whatever type `U` is, of which nothing says that it ends
// error: `once` says it `ends`, but uses the `Twice` of a `X`, which may lead back to `once`, and nothing says what gets smaller there: only a call by a function's name can
// error: `eq` says it `ends`, but compares a `Link`, which may lead back to `eq`, and nothing says what gets smaller there: only a call by a function's name can
// error: `discard` says it `ends`, but drops a `Nest`, which may lead back to `discard`, and nothing says what gets smaller there: only a call by a function's name can
// error: `a_new_one` says it `ends`, but compares a `Made<Rose>`, whose impl of `Eq` needs itself, and is given more than to compare and drop what's in it: so it may go round for ever
// error: `the_same` says it `ends`, but uses the `Size` of a `X`, whose impl of `Size` needs itself, and is given more than to compare and drop what's in it: so it may go round for ever
// error: `chained` says it `ends`, but compares a `&Chain`, which may lead back to itself, through a reference
// error: `looped` says it `ends`, but compares a `ByRef<Loop>`, which may lead back to itself, through a reference
// error: `line` says it `ends`, but uses the `Ord` of a `&Line`, which may lead back to itself, through a reference
// error: `line` says it `ends`, but compares a `&Line`, which may lead back to itself, through a reference
// error: `on` says it `ends`, but calls `around`, which leads back to it, and nothing says what gets smaller
// error: `around` says it `ends`, but calls `on`, which leads back to it, and nothing says what gets smaller
// error: `step` says it `ends`, but uses the `Down` of a `Again`, which may lead back to `step`, and nothing says what gets smaller there: only a call by a function's name can
// error: `down` says it `ends`, but uses the `Down` of a `Own`, which may lead back to `down`, and nothing says what gets smaller there: only a call by a function's name can
// error: `over` says it `ends`, but uses the `Wide` of a `Plate`, whose `wide` doesn't say that it does
// error: `two` says it `ends`, but calls `go`, a method of whatever type `T::Next` is, of which nothing says that it ends
// error: `two` says it `ends`, but drops a `T::Next`, of which nothing says that it ends
// error: `by_default` says it `ends`, but calls `silent`, a method of whatever type `T` is, of which nothing says that it ends
// error: `go` says it `ends`, but uses the `Steps` of a `Same`, which may lead back to `go`, and nothing says what gets smaller there: only a call by a function's name can
