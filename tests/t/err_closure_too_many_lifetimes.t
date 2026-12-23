// A closure that holds two of another has twice its lifetimes, so ten such
// steps make 1,024 of `c0`'s one, and what the borrow checker does with a
// closure's lifetimes grows faster than their number: a closure's type may
// have a thousand (docs/06c-closures.md, "A closure in a closure").
fn main() with {} {
    let n = 1u8;
    let c0 = || n;
    let p1 = (c0, c0);
    let c1 = move || { let _ = (p1.0)(); (p1.1)() };
    let p2 = (c1, c1);
    let c2 = move || { let _ = (p2.0)(); (p2.1)() };
    let p3 = (c2, c2);
    let c3 = move || { let _ = (p3.0)(); (p3.1)() };
    let p4 = (c3, c3);
    let c4 = move || { let _ = (p4.0)(); (p4.1)() };
    let p5 = (c4, c4);
    let c5 = move || { let _ = (p5.0)(); (p5.1)() };
    let p6 = (c5, c5);
    let c6 = move || { let _ = (p6.0)(); (p6.1)() };
    let p7 = (c6, c6);
    let c7 = move || { let _ = (p7.0)(); (p7.1)() };
    let p8 = (c7, c7);
    let c8 = move || { let _ = (p8.0)(); (p8.1)() };
    let p9 = (c8, c8);
    let c9 = move || { let _ = (p9.0)(); (p9.1)() };
    let p10 = (c9, c9);
    let c10 = move || { let _ = (p10.0)(); (p10.1)() };
    let _ = c10();
}
// error: this closure's type would have 1024 lifetimes
