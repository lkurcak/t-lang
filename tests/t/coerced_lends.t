// A reference used as another, in each place that isn't an argument of its
// own: lent again by a `&`, what a call gives, what a `let` with a type is
// given. Each is borrowed again once, and what's lent is that. All but the
// `u8`s stopped `t check`.
use alloc::boxed::Box;

fn same<'a, 'b>(x: &'a mut &'b str) -> &'a mut &'b str { x }

fn boxed(b: &Box<u8>) -> &Box<u8> { b }

fn size(s: &str) -> usize { s.len() }

fn size_of_two(s: &&str) -> usize { s.len() }

fn size_of_mine(s: &mut &str) -> usize { s.len() }

fn count(s: &&[u8]) -> usize { s.len() }

fn value(x: &u8) -> u8 { *x }

fn value_of_two(x: &&u8) -> u8 { **x }

fn call(f: &fn() -> u8) -> u8 { f() }

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let mut s = "abc";
    out.line(&size(same(&mut s)))?;   // expect: 3
    out.line(&size_of_two(&&mut s))?; // expect: 3
    // A value made here can be lent by `&mut` as one, as nothing else has it.
    out.line(&size_of_mine(&mut { &mut s }))?; // expect: 3
    let m = &mut s;
    out.line(&size_of_two(&m))?; // expect: 3

    let b = Box::new(7u8);
    out.line(&value(boxed(&b)))?; // expect: 7
    let p = &b;
    out.line(&value_of_two(&p))?; // expect: 7
    let &x: &u8 = p;
    out.line(&x)?; // expect: 7
    let a = [1u8, 2];
    let p = &a;
    out.line(&count(&p))?; // expect: 2
    let one = || 1u8;
    out.line(&call(&one))?; // expect: 1

    let mut n = 0u8;
    let m = &mut n;
    out.line(&value_of_two(&m))?; // expect: 0
    *m = 5;
    out.line(&n)?; // expect: 5
    lets(&mut out)
}

fn lets(out: &mut std::io::Stdout) -> Result<(), std::io::Error> {
    let mut s = "abc";
    let m = &mut s;
    let two: &&str = &m;
    out.line(*two)?; // expect: abc
    let one: &str = m;
    out.line(one)?; // expect: abc
    let mut n = 3u8;
    let &x: &u8 = &mut n;
    out.line(&x)?; // expect: 3
    let mut l = [3u8, 4, 5];
    let slice: &[u8] = &mut l;
    out.line(&slice.len())?; // expect: 3
    let kept: &[u8] = &mut l.as_slice();
    out.line(&kept.len())?; // expect: 3
    let six: &u8 = &mut (x + 3);
    out.line(six) // expect: 6
}
