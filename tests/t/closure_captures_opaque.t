// What a closure captures, takes and gives may be of a type that only a copy
// of the code works out: what's behind an `impl`, an iterator's `I::Item`, an
// array whose length is a const. To 0.154.0 all of this checked, and none of
// it could be built: "no C type for `impl ..`".
use alloc::boxed::Box;
use alloc::list::List;

const N: usize = 3;

fn halver() -> impl Fn(i64) -> i64 + Discard { |x: i64| x / 2 }

fn adder(l: List<i64>) -> impl Fn(i64) -> i64 + Discard { move |x: i64| x + l.len() as i64 }

// A closure made of what's behind another `impl`.
fn quarterer() -> impl Fn(i64) -> i64 + Discard {
    let h = halver();
    move |x: i64| h(h(x))
}

fn keep_all<I: Iterator + Discard>(mut it: I) -> usize where I::Item: Discard {
    let mut kept = List::new();
    while let Some(x) = it.next() {
        kept.push(move || {
            let _ = &x;
            1usize
        });
    }
    let mut n = 0;
    for one in kept {
        n += one();
    }
    n
}

// Closures that capture nothing, used as functions, whose types say so.
fn same<I: Iterator>(x: I::Item) -> I::Item {
    let id: fn(I::Item) -> I::Item = |y| y;
    id(x)
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let h = halver();
    let twice = move |x: i64| h(h(x));
    out.line(twice(8))?;        // expect: 2
    out.line(quarterer()(12))?; // expect: 3
    // Its captures are dropped with it, or handed on.
    let add = adder(List::from_slice([1i64, 2].as_slice()));
    let give = move || add;
    out.line(give()(8))?; // expect: 10
    let add = adder(List::from_slice([1i64].as_slice()));
    let _kept = move || add;
    // One whose calls do what its argument's do.
    for x in (0..2i64).map(|_n| halver()).map(|h| h(6)) {
        out.line(x)?; // expect: 3
        // expect: 3
    }
    let mut boxes = List::new();
    boxes.push(Box::new(1u8));
    boxes.push(Box::new(2));
    out.line(keep_all(boxes.into_iter()))?;              // expect: 2
    out.line(keep_all((0..3usize).map(|_i| halver())))?; // expect: 3
    out.line(same::<core::ops::Range<usize>>(8))?;       // expect: 8
    let mut a: [Box<u8>; N] = core::array::from_fn(|_i| Box::new(5u8));
    let mut set = || a[1] = Box::new(6);
    set();
    let read = move || *a[0] + *a[1];
    out.line(read())?; // expect: 11
    let second: fn([u8; N]) -> u8 = |b| b[1];
    let b: [u8; N] = core::array::from_fn(|i| if i == 1 { 9 } else { 0 });
    out.line(second(b))?; // expect: 9
    let c: [u8; N] = core::array::from_fn(|i| if i == 1 { 9 } else { 0 });
    let same = move || c == b;
    out.line(same())?; // expect: true
    Ok(())
}
