// A box moved out of a variable, or a shared reference copied from one,
// into a value the walk keeps outside places, as a tuple, an argument or
// a struct being made: the variable given a new value before what's kept
// is read, that's still the old box, and still points where it did. What
// the walk knows of the new value isn't of it (retrospective 25: each was
// accepted, the boxes since 0.78.0 or before, the references since
// 0.124.0, and gave the old value where the checker had proved the new).
use alloc::boxed::Box;

#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

#[derive(Discard)]
struct Held { b: Box<M> }

#[derive(Discard)]
struct Pair<'a> { a: &'a M }

fn boxed(n: usize) -> { b: Box<M> | b.rows() == n } with alloc { Box::new(M { r: n }) }

fn need3(k: { k: usize | k == 3 }) -> usize with {} { k }

fn three(x: { x: Box<M> | x.r == 3 }, _y: u8) -> usize with {} { x.r }

fn of_tuple() -> usize with alloc {
    let mut b = boxed(5);
    let k = (
        b,
        {
            b = boxed(3);
            1u8
        },
    ).0.rows();
    need3(k)
}

fn of_argument() -> usize with alloc {
    let mut b = Box::new(M { r: 5 });
    three(b, {
        b = Box::new(M { r: 3 });
        1u8
    })
}

fn of_if(c: bool) -> usize with alloc {
    let mut b = Box::new(M { r: 5 });
    let k = (
        b,
        if c {
            b = Box::new(M { r: 3 });
            1u8
        } else {
            b = Box::new(M { r: 3 });
            2u8
        },
    ).0.r;
    need3(k)
}

fn of_held() -> usize with alloc {
    let mut s = Held { b: Box::new(M { r: 5 }) };
    let k = (
        s,
        {
            s = Held { b: Box::new(M { r: 3 }) };
            1u8
        },
    ).0.b.r;
    need3(k)
}

fn of_copied_reference() -> usize with {} {
    let five = M { r: 5 };
    let three = M { r: 3 };
    let mut r = &five;
    let k = (
        r,
        {
            r = &three;
            1u8
        },
    ).0.r;
    let _ = r;
    need3(k)
}

fn of_pair() -> usize with {} {
    let five = M { r: 5 };
    let three = M { r: 3 };
    let mut w = Pair { a: &five };
    let k = (
        w,
        {
            w = Pair { a: &three };
            1u8
        },
    ).0.a.r;
    let _ = w;
    need3(k)
}

fn main() with alloc {
    let _ = (of_tuple(), of_argument(), of_if(true), of_held(), of_copied_reference(), of_pair());
}
// error: can't prove `k == 3`
// error: can't prove `x.r == 3`
// error: can't prove `k == 3`
// error: can't prove `k == 3`
// error: can't prove `k == 3`
// error: can't prove `k == 3`
