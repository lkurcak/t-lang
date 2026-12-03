// An array's elements, taken out by a pattern: the walk doesn't follow an
// array's values, and an element was a value nothing was known of, so a
// reference taken out said nothing of what's behind it, and a write through
// it was checked against nothing (since 0.78.0 or before; retrospective
// 23). Now an element has what's said of every element: here, the type.
fn bad(arr: [&mut { v: u8 | v < 3 }; 1]) with {} {
    let [r] = arr;
    *r = 99;
}

#[derive(Discard)]
struct S { a: { v: u8 | v < 3 } }

fn main() with {} {
    let mut s = S { a: 1 };
    bad([&mut s.a]);
    let _ = s;
}
// error: can't prove `v < 3` for what's written through `*r`
