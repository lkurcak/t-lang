// An array made of references, written through: what's declared behind
// each element is what's declared behind the reference it was made of, not
// what was there then, which the write changes (retrospective 23; lemma W8
// of docs/63-what-is-declared.md).
use alloc::boxed::Box;
use alloc::list::List;

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut l: List<u8> = List::new();
    let mut a = [&mut l];
    a[0].push(1u8);
    out.line(&f"{l:?}")?; // expect: [1]
    let mut b = Box::new(1u8);
    let [k] = [&mut b];
    **k = 2;
    out.line(&b) // expect: 2
}
