// What ends of itself: a derived `==` and a drop of a type that's in itself,
// a `for` over what's bounded, what's given to a generic function.
use alloc::boxed::Box;
use alloc::list::List;
#[derive(Discard, Eq, Debug)]
enum Tree { Leaf, Node(Box<Tree>, i64, Box<Tree>) }
#[derive(Discard, Eq)]
struct Rose { kids: List<Rose>, v: u32 }
fn same(a: &Tree, b: &Tree) -> bool with {} ends { a == b }
fn rose(a: &Rose, b: &Rose) -> bool with {} ends { a == b }
fn drops(_t: Tree, _r: Rose) with {} ends {}
fn sum(xs: &[u32]) -> u64 with panic ends {
    let mut s: u64 = 0;
    for x in xs {
        s += *x as u64;
    }
    for x in xs.iter().rev() {
        s += *x as u64;
    }
    s
}
fn biggest<T: Ord + Copy>(xs: &[T], first: T) -> T with {} ends {
    let mut m = first;
    for x in xs {
        if *x > m {
            m = *x;
        }
    }
    m
}
fn squares(n: usize) -> List<usize> with {alloc, panic} ends {
    let mut l = List::new();
    for i in 0..n {
        l.push(i * i);
    }
    l
}
fn find(xs: &[u32], x: u32) -> Option<usize> with {} ends {
    let mut lo = 0;
    let mut hi = xs.len();
    while lo < hi invariant hi <= xs.len() ends by hi - lo {
        let mid = lo + (hi - lo) / 2;
        if xs[mid] == x {
            return Some(mid);
        }
        if xs[mid] < x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}
fn drain(l: List<u32>) -> u64 with panic ends {
    let mut s: u64 = 0;
    for x in l {
        s += x as u64;
    }
    s
}
fn pops(l: &mut List<u32>) with {} ends {
    while let Some(_) = l.pop() ends by l.len() {}
}
// A type in itself by a written `==`, of what its type holds as its own: the
// reference beside it is to nothing of the kind.
#[derive(Discard where T: Discard)]
struct Named<'a, T> { name: &'a str, of: List<T> }
impl<'a, T: Eq> Eq for Named<'a, T> {
    fn eq(&self, o: &Named<'a, T>) -> bool with {} ends { self.of == o.of }
}
#[derive(Eq, Discard)]
struct Branch<'a> { kids: Named<'a, Branch<'a>> }
fn branch(a: &Branch) -> bool with {} ends { *a == *a }

// A default is given the impl it's in, and hands it on, with less each time.
trait Round {
    fn step(&self) -> u64 with {};
    fn on(&self, n: u64) -> u64 with {} ends by n, 0 {
        if n == 0 { self.step() } else { around(self, n - 1) }
    }
}
fn around<T: Round>(t: &T, n: u64) -> u64 with {} ends by n, 1 { t.on(n) }
#[derive(Discard)]
struct Four {}
impl Round for Four {
    fn step(&self) -> u64 with {} ends { 4 }
}
fn four() -> u64 with {} ends { around(&Four {}, 7) }
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&same(&Tree::Leaf, &Tree::Node(Box::new(Tree::Leaf), 1, Box::new(Tree::Leaf))))?;
    let mut kids = List::new();
    kids.push(Rose { kids: List::new(), v: 2 });
    kids.push(Rose { kids: List::new(), v: 3 });
    let r = Rose { kids, v: 1 };
    out.line(&rose(&r, &r))?;
    drops(Tree::Node(Box::new(Tree::Leaf), 1, Box::new(Tree::Leaf)), r);
    let a = [3u32, 5, 9];
    out.line(&sum(a.as_slice()))?;
    out.line(&biggest(a.as_slice(), 0))?;
    out.line(&squares(5).len())?;
    out.line(&find(a.as_slice(), 9).is_some())?;
    let mut l = List::from_slice(a.as_slice());
    out.line(&drain(List::from_slice(a.as_slice())))?;
    pops(&mut l);
    out.line(&l.len())?;
    out.line(&four())?;
    let mut kids = List::new();
    kids.push(Branch { kids: Named { name: "in", of: List::new() } });
    out.line(&branch(&Branch { kids: Named { name: "out", of: kids } }))?;
    Ok(())
}
// expect: false
// expect: true
// expect: 34
// expect: 9
// expect: 5
// expect: true
// expect: 17
// expect: 0
// expect: 4
// expect: true
