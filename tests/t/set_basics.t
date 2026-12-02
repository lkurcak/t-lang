// An ordered set (docs/111): each value once, in order.
use alloc::set::Set;
use alloc::string::String;

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let mut s: Set<u32> = Set::new();
    let (a, b, c) = (s.insert(3), s.insert(1), s.insert(3));
    out.line(&f"{a} {b} {c} {s:?} {s.len()}")?; // expect: true true false {1, 3} 2
    out.line(&f"{s.contains(&1)} {s.contains(&2)} {s.get(&3):?}")?; // expect: true false Some(3)
    out.line(&f"{s.first():?} {s.last():?}")?; // expect: Some(1) Some(3)
    let (r, t) = (s.remove(&1), s.remove(&1));
    out.line(&f"{r} {t} {s:?}")?; // expect: true false {3}
    let mut i: u32 = 0;
    while i < 100 {
        s.insert(i * 37 % 100);
        i = i + 1;
    }
    let mut n: u32 = 0;
    for v in &s {
        if *v == n {
            n = n + 1;
        }
    }
    let (lo, hi) = (s.pop_first(), s.pop_last());
    out.line(&f"{n} {lo:?} {hi:?} {s.len()} {s.take(&50):?}")?; // expect: 100 Some(0) Some(99) 98 Some(50)
    let mut names: Set<String> = Set::new();
    for w in "b a c a b".split_whitespace() {
        names.insert(String::from(w));
    }
    let mut other: Set<String> = Set::new();
    other.insert(String::from("c"));
    other.insert(String::from("a"));
    let has = names.contains("a");
    out.line(&f"{names:?} {has} {names == other}")?; // expect: {"a", "b", "c"} true false
    other.insert(String::from("b"));
    out.line(&f"{names == other}") // expect: true
}
