// The right side of a comparison is used as what the left is, as any value
// is where one is wanted: `&**b` where `b` is a `&Box<u8>`, say. What was
// compared was `b` itself, as if it were a `&u8`: a number with an address,
// or a string with what's at one (since 0.60.0 or before).
use alloc::boxed::Box;

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let name = "b";
    let names = ["a", "b", "b", "c"];
    out.line(&names.into_iter().filter(|n| name == n).count())?; // expect: 2
    out.line(&names.into_iter().filter(|n| name != n).count())?; // expect: 2
    out.line(&names.into_iter().filter(|n| name < n).count())?;  // expect: 1
    out.line(&names.into_iter().filter(|n| name >= n).count())?; // expect: 3

    let seven = &7u8;
    let b = Box::new(7u8);
    let p = &b;
    out.line(&(seven == p))?; // expect: true
    out.line(&(seven < p))?;  // expect: false
    let p = &p;
    out.line(&(seven == p))?; // expect: true
    let mut n = 7u8;
    let m = &mut n;
    out.line(&(seven == m))?; // expect: true
    *m = 8;
    out.line(&(seven == m))?; // expect: false

    let a = [1u8, 2];
    let s = a.as_slice();
    let p = &[1u8, 2];
    out.line(&(s == p))?;         // expect: true
    out.line(&(s == &[1u8, 3]))?; // expect: false
    let q = &m;
    let same = || seven == q;
    out.line(&same()) // expect: false
}
