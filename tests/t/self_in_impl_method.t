// In a method of an impl, `Self` is the impl's type wherever a type is
// written: a `let`'s, a cast's, a closure's parameter's, a type argument,
// and `greatest::<Self>()` in its signature's refinement. Until 0.139.3 it
// was only so in the signature's types and in a path, `Self::new()`, and
// each of these said "unknown type `Self`".
use alloc::list::List;

#[derive(Discard where T: Discard)]
struct W<T> {
    v: List<T>,
}

impl<T: Copy + Discard> W<T> {
    fn of(x: T) -> Self with alloc {
        let mut w: Self = W { v: List::new() };
        w.v.push(x);
        w
    }

    fn none() -> usize {
        let all: List<Self> = List::new();
        all.len()
    }

    fn first(&self) -> Option<T> {
        let me: &Self = self;
        let f = |w: &Self| -> Option<T> { w.v.get(0).copied() };
        f(me)
    }
}

#[derive(Discard)]
struct R<'a> {
    s: &'a str,
}

impl<'a> R<'a> {
    fn len(&self) -> usize {
        let r: Self = R { s: self.s };
        let q: &Self = &r;
        q.s.len()
    }
}

trait Top {
    type Wide;
    fn top() -> Self;
    fn wide(self) -> u64;
}

impl Top for u8 {
    type Wide = u64;

    fn top() -> u8 {
        let t: Self = core::num::greatest::<Self>();
        t
    }

    fn wide(self) -> { x: u64 | x <= core::num::greatest::<Self>() } {
        let w: <Self as Top>::Wide = self as u64;
        w
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let w = W::of(7u8);
    out.line(&w.first().unwrap_or(0))?; // expect: 7
    out.line(&W::<u8>::none())?; // expect: 0
    out.line(&R { s: "abc" }.len())?; // expect: 3
    let t: u8 = Top::top();
    out.line(&t)?; // expect: 255
    out.line(&t.wide())?; // expect: 255
    Ok(())
}
