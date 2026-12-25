// The other side of sort.t, which says how to run the two.
use std::cmp::Ordering;
use std::hint::black_box;
use std::time::Instant;

#[derive(Clone, Copy)]
struct Row {
    key: u64,
    _a: u64,
    _b: u64,
}

impl PartialEq for Row {
    fn eq(&self, other: &Row) -> bool {
        self.key == other.key
    }
}

impl Eq for Row {}

impl PartialOrd for Row {
    fn partial_cmp(&self, other: &Row) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Row {
    fn cmp(&self, other: &Row) -> Ordering {
        self.key.cmp(&other.key)
    }
}

/// `n` values of a kind: random, in order, back to front, or one of 16.
fn values(n: usize, kind: usize, seed: u64) -> Vec<u64> {
    let mut x = seed;
    (0..n)
        .map(|i| {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            match kind {
                0 => x >> 16,
                1 => i as u64,
                2 => (n - i) as u64,
                _ => (x >> 16) % 16,
            }
        })
        .collect()
}

/// Nanoseconds a value to sort a million values, `n` at a time.
fn time<T>(n: usize, kind: usize, f: impl Fn(u64) -> T, sort: impl Fn(&mut [T])) -> f64 {
    let round = |_| {
        let mut nanos = 0;
        for r in 0..1_000_000 / n {
            let mut l: Vec<T> = values(n, kind, r as u64 + 1).into_iter().map(&f).collect();
            let start = Instant::now();
            sort(&mut l);
            nanos += start.elapsed().as_nanos();
            black_box(&l);
        }
        nanos as f64 / 1.0e6
    };
    (0..3).map(round).fold(f64::INFINITY, f64::min)
}

extern "C" fn compare<T: Ord>(a: *const T, b: *const T) -> i32 {
    unsafe { (*a).cmp(&*b) as i32 }
}

unsafe extern "C" {
    fn qsort(p: *mut u8, n: usize, size: usize, f: *const u8);
}

fn by_qsort<T: Ord>(l: &mut [T]) {
    let f = compare::<T> as extern "C" fn(*const T, *const T) -> i32;
    unsafe { qsort(l.as_mut_ptr().cast(), l.len(), size_of::<T>(), f as *const u8) }
}

fn all<T: Ord>(n: usize, kind: usize, f: impl Fn(u64) -> T) {
    print!("{:>9.1}", time(n, kind, &f, |l: &mut [T]| l.sort()));
    print!("{:>9.1}", time(n, kind, &f, |l: &mut [T]| l.sort_unstable()));
    print!("{:>9.1}", time(n, kind, &f, by_qsort));
}

fn main() {
    println!("{:21}{:^27}{:^27}{:^27}", "", "u64", "24 bytes", "String");
    println!("{:21}{}", "", "     sort unstable    qsort".repeat(3));
    for (kind, name) in ["random", "in order", "back to front", "16 values"].iter().enumerate() {
        for n in [10, 100, 1000, 10_000, 100_000, 1_000_000] {
            print!("{name:<13}{n:>8}");
            all(n, kind, |x| x);
            all(n, kind, |x| Row { key: x, _a: x, _b: x });
            all(n, kind, |x| format!("{x:020}"));
            println!();
        }
    }
}
