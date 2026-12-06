// `collect` puts an iterator's values in what `FromIterator` makes: a
// list, a string of characters, a map, a set, or a collection of the
// program's own (docs/127-collect.md).
use alloc::list::List;
use alloc::map::Map;
use alloc::set::Set;
use alloc::string::String;
use core::iter::FromIterator;

/// A collection of the program's: how many values it was given, and
/// their sum.
#[derive(Discard)]
struct Tally { n: usize, sum: u32 }

impl FromIterator for Tally {
    type Item = u8;
    effect e = panic;

    fn empty() -> Tally { Tally { n: 0, sum: 0 } }

    fn push(&mut self, x: u8) with panic {
        self.n = self.n + 1;
        self.sum = self.sum + x as u32;
    }
}

/// Any iterator's values in a list, generic in the iterator: `C` is
/// `List<I::Item>`, whose `Item` is `I::Item`.
fn all<I: Iterator + Discard>(it: I) -> List<I::Item> with {I::e, alloc} { it.collect() }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let l: List<usize> = (0usize..5).map(|x| x * 2).collect();
    out.line(&l.join(" "))?; // expect: 0 2 4 6 8
    let s: String = "a-b-c".chars().filter(|c: &char| *c != '-').collect();
    out.line(&s)?; // expect: abc
    let m: Map<char, usize> = "abca".chars().enumerate().map(
        |p: (usize, char)| (p.1, p.0),
    ).collect();
    out.line(&f"{m:?}")?; // expect: {'a': 3, 'b': 1, 'c': 2}
    let set = [3u8, 1, 3, 2].iter().map(|x| *x).collect::<Set<u8>>();
    out.line(&f"{set:?}")?; // expect: {1, 2, 3}
    let t: Tally = [1u8, 2, 3].iter().map(|x| *x * 10).collect();
    out.line(&f"{t.n} {t.sum}")?; // expect: 3 60
    let none: List<u8> = (0u8..0).collect();
    out.line(&none.len())?; // expect: 0
    let refs: List<&usize> = l.iter().collect();
    out.line(&refs.join(","))?;          // expect: 0,2,4,6,8
    out.line(&all("xy".chars()).len())?; // expect: 2
    Ok(())
}
