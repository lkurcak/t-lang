// A slice's, a string's, a list's and a `String`'s length is at most the
// greatest `isize`, so one more than an index that's at most it fits, and
// so does the sum of two lengths (docs/137-t-grep-found.md).
use alloc::list::List;
use alloc::string::String;

fn next(hay: &[u8], i: { i: usize | i <= hay.len() }) -> usize with {} { i + 1 }

fn both(s: &[u8], lit: &[u8], i: { i: usize | i < s.len() }, j: { j: usize | j < lit.len() }) -> usize
with {}
{ i + j }

fn after(l: &List<u8>, i: { i: usize | i <= l.len() }) -> usize with {} { i + 1 }

fn bytes(s: &String, t: &str) -> usize with {} { s.len() + t.len() }

fn room(l: &List<u8>) -> usize with {} { l.capacity() + 1 }

// What a loop changes is forgotten at its head, but not that a length is
// at most the greatest `isize`.
fn grown(l: &mut List<u8>) -> usize with alloc {
    let mut n: usize = 0;
    while n < 3 invariant n <= 3 {
        l.push(1);
        n = n + 1;
    }
    l.len() + 1
}

// Where two branches meet, the list is either one's, and its length is
// at most the greatest `isize` too, though one branch never asked it.
fn either(a: &List<u8>, b: &List<u8>, c: bool) -> usize with {} {
    let l = if c {
        let _ = a.len();
        a
    } else {
        b
    };
    l.len() + 1
}

// The same of a list one branch changes.
fn grow(l: &mut List<u8>, c: bool) -> usize with alloc {
    if c {
        l.push(1);
    } else {
        let _ = l.len();
    }
    l.len() + 1
}

fn make() -> List<u8> with {} { List::new() }

// Where two branches meet, one of which made a list whose length nothing
// asked.
fn reset(l: &mut List<u8>, c: bool) -> usize with {} {
    if c {
        l.clear();
    } else {
        *l = make();
    }
    l.len() + 1
}

// A measure's own result can say what holds of every value it gives, which
// is known where its body isn't seen.
mod gauge {
    #[derive(Discard)]
    pub struct Gauge { n: { n: u32 | n < 100 } }

    impl Gauge {
        pub fn new(n: { n: u32 | n < 100 }) -> Gauge { Gauge { n } }

        #[measure]
        pub fn level(&self) -> { r: u32 | r < 100 } { self.n }

        /// What isn't a bound of it, but a law.
        #[measure]
        pub fn half(&self) -> { r: u32 | 2 * r <= 9 } { if self.n < 5 { self.n } else { 4 } }
    }
}

fn above(g: &gauge::Gauge) -> u32 with {} { g.level() + 1 }

// What a closure made, whose measure its body asked: what's known of it
// after is of a new value of the measure, which the law holds of too.
fn made() -> u32 with {} {
    let f = || {
        let g = gauge::Gauge::new(3);
        let _ = g.half();
        g
    };
    let g = f();
    g.half() + 4294967291
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    out.line(&next(b"abc", 3))?;          // expect: 4
    out.line(&both(b"abc", b"de", 2, 1))?; // expect: 3
    let mut l = List::new();
    l.push(7u8);
    out.line(&after(&l, 1))?;             // expect: 2
    out.line(&grown(&mut l))?;            // expect: 5
    out.line(&(room(&l) > 4))?;           // expect: true
    out.line(&either(&l, &l, false))?;    // expect: 5
    out.line(&grow(&mut l, true))?;       // expect: 6
    let s = String::from("ab");
    out.line(&bytes(&s, "cde"))?;         // expect: 5
    out.line(&above(&gauge::Gauge::new(41)))?; // expect: 42
    out.line(&made())?;                   // expect: 4294967294
    out.line(&reset(&mut l, false))?;     // expect: 1
    Ok(())
}
