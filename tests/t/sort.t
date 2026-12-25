// `sort`, `sort_by` and `sort_by_key` of slices and lists: in order, those
// that tie as they were, with every value still there, whatever says the
// order (docs/140-sorting.md).
use alloc::list::List;
use alloc::string::String;
use core::cmp::Ordering;
use core::num::{wrapping_add, wrapping_mul};

/// A key, many of which tie, and where it was, which nothing compares.
#[derive(Discard, Copy, Debug)]
struct Tag { key: u64, at: usize }

/// A name, of which its order sees only how long it is.
#[derive(Discard, Copy)]
struct Name { name: &'static str }

impl Eq for Name {
    fn eq(&self, other: &Name) -> bool { self.name.len() == other.name.len() }
}

impl Ord for Name {
    fn cmp(&self, other: &Name) -> Ordering { self.name.len().cmp(&other.name.len()) }
}

/// A value that isn't `Discard`, nor `Copy`: sorting neither drops nor
/// copies one.
struct Ticket { n: u64 }

/// Numbers no test can count on: the same ones each run.
#[derive(Discard)]
struct Rng { x: u64 }

impl Rng {
    fn next(&mut self, below: u64) -> u64 {
        self.x = wrapping_add(wrapping_mul(self.x, 6364136223846793005), 1442695040888963407);
        (self.x >> 33) % below
    }
}

/// `n` keys of a kind: of `few` values at random, in order, back to front,
/// two runs in order, and in order but for the last.
fn keys(n: usize, kind: usize, few: u64, r: &mut Rng) -> List<u64> {
    let half = n / 2;
    let mut l: List<u64> = List::new();
    for i in 0..n {
        l.push(match kind {
            0 => r.next(few),
            1 => (i / 3) as u64,
            2 => ((n - i) / 3) as u64,
            3 => if i < half { i } else { i - half } as u64,
            _ => if i == n - 1 { 0 } else { i } as u64,
        });
    }
    l
}

/// Is `l` what sorting `keys` by key gives? By key and then by where each
/// was is an order in which no two tie, so there's one way to be.
fn right(l: &[Tag], keys: &[u64]) -> bool {
    if l.len() != keys.len() {
        return false;
    }
    for t in l {
        if keys.get(t.at) != Some(&t.key) {
            return false;
        }
    }
    for i in 1..l.len() {
        let (a, b) = (l[i - 1], l[i]);
        if a.key > b.key || (a.key == b.key && a.at >= b.at) {
            return false;
        }
    }
    true
}

/// It allocates nothing, can't panic, and ends.
fn tidy(s: &mut [String]) with {} ends {
    s.sort();
}

/// A list is as long after, so it isn't empty: and nothing's in the way of
/// its least.
fn least<T: Ord + Copy>(l: &mut { l: List<T> | l.len() > 0 }) -> T with {} ends {
    l.sort();
    l[0]
}

/// The values are still what the type of each says.
fn pick(at: &mut [{ i: usize | i < 4 }], a: &[u8; 4]) -> u8 with {} {
    at.sort_by(|x, y| y.cmp(x));
    let mut sum = 0u8;
    for i in at.iter() {
        sum = wrapping_add(sum, a[*i]);
    }
    sum
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut r = Rng { x: 1 };

    // Every length to 40, so on both sides of each at which the way it's
    // done changes, and some longer.
    let mut wrong = 0usize;
    let mut done = 0usize;
    for n in (0..41usize).chain((41..200).step_by(53)) {
        for (kind, few) in [(0usize, 2u64), (0, 9), (0, 1000), (1, 0), (2, 0), (3, 0), (4, 0)] {
            let ks = keys(n, kind, few, &mut r);
            let mut l: List<Tag> = ks.iter().enumerate().map(
                |(i, k)| Tag { key: *k, at: i },
            ).collect();
            l.sort_by_key(|t| t.key);
            if !right(l.as_slice(), ks.as_slice()) {
                wrong = wrong + 1;
            }
            done = done + 1;
        }
    }
    out.line(&f"{done} sorted, {wrong} wrong")?; // expect: 308 sorted, 0 wrong

    // Greatest first, and those that tie still as they were.
    let mut l = [3u64, 1, 2, 3, 1].iter().enumerate().map(
        |(i, k)| Tag { key: *k, at: i },
    ).collect::<List<Tag>>();
    l.sort_by(|a, b| b.key.cmp(&a.key));
    let shown: List<String> = l.iter().map(|t| String::of(&f"{t.key}@{t.at}")).collect();
    out.line(&shown.join(" "))?; // expect: 3@0 3@3 2@2 1@1 1@4

    let mut words: List<String> = "the quick brown fox jumps over the lazy dog".split(" ").map(
        |w: &str| String::from(w),
    ).collect();
    tidy(words.as_mut_slice());
    out.line(&words.join(" "))?; // expect: brown dog fox jumps lazy over quick the the
    words.sort_by_key(|w| w.len());
    out.line(&words.join(" "))?; // expect: dog fox the the lazy over brown jumps quick

    // By a type's own order too, those that tie are as they were.
    let mut names = [
        Name { name: "Grace" },
        Name { name: "Ada" },
        Name { name: "Barbara" },
        Name { name: "Alan" },
        Name { name: "Ken" },
    ];
    names.as_mut_slice().sort();
    let shown: List<&str> = names.iter().map(|n| n.name).collect();
    out.line(&shown.join(" "))?; // expect: Ada Ken Alan Grace Barbara

    // Floats, which aren't `Ord`, by the order they have.
    let mut f = [2.5f64, -0.0, 1.0e10, 0.0, -3.0];
    f.as_mut_slice().sort_by(|a, b| a.total_cmp(b));
    out.line(&f"{f:?}")?; // expect: [-3.0, -0.0, 0.0, 2.5, 10000000000.0]

    let mut some: { l: List<char> | l.len() > 0 } = List::filled(1, 'q');
    out.line(&least(&mut some))?; // expect: q
    let mut at: [{ i: usize | i < 4 }; 3] = [3, 0, 3];
    out.line(&pick(&mut at, &[1, 2, 4, 8]))?; // expect: 17

    // Values that can't be dropped or copied: 200 go in, and come out.
    let mut tickets: List<Ticket> = List::new();
    for _i in 0..200usize {
        tickets.push(Ticket { n: r.next(50) });
    }
    tickets.sort_by_key(|t| t.n);
    let mut last = 0u64;
    let mut count = 0usize;
    let mut in_order = true;
    tickets.free_with(|t| {
        let Ticket { n } = t;
        in_order = in_order && last <= n;
        last = n;
        count = count + 1;
    });
    out.line(&f"{count} {in_order}")?; // expect: 200 true

    // What says the order may do as it likes: `f` allocates, and is no
    // order. The values are all there.
    let mut asked: List<(usize, usize)> = List::new();
    let mut l: List<usize> = (0..300).collect();
    l.sort_by(|a, b| {
        asked.push((*a, *b));
        match r.next(3) {
            0 => Ordering::Less,
            1 => Ordering::Equal,
            _ => Ordering::Greater,
        }
    });
    let shuffled = l.iter().enumerate().any(|(i, x)| i != *x);
    out.line(&f"{shuffled} {asked.is_empty()}")?; // expect: true false
    l.sort_by(|_a, _b| Ordering::Less);
    l.sort_by(|_a, _b| Ordering::Greater);
    l.sort();
    let all = l.len() == 300 && l.iter().enumerate().all(|(i, x)| i == *x);
    out.line(&all)?; // expect: true

    // In order already, it asks once for each two neighbors. Of any, half
    // as often again as it must, which is `log2` of 500, 9 a value.
    for step in [1usize, 317] {
        let mut asks = 0usize;
        let mut l: List<usize> = (0..500).map(|i: usize| i * step % 500).collect();
        l.sort_by(|a, b| {
            asks = asks + 1;
            a.cmp(b)
        });
        let right = l.iter().enumerate().all(|(i, x)| i == *x);
        out.line(&f"{asks} {right}")?;
    }
    // expect: 499 true
    // expect: 6771 true
    Ok(())
}
