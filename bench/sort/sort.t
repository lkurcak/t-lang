// `sort` beside Rust's two and C's `qsort` (sort.rs), on the same values:
// nanoseconds a value, the best of three (docs/140-sorting.md).
//
//     t build --release -o /tmp/sort-t bench/sort/sort.t && /tmp/sort-t
//     rustc --edition 2024 -O -o /tmp/sort-rs bench/sort/sort.rs && /tmp/sort-rs
use alloc::list::List;
use alloc::string::String;
use core::cmp::Ordering;
use core::num::{wrapping_add, wrapping_mul};
use std::time::Clock;

/// 24 bytes, in order by the first eight.
#[derive(Discard, Copy)]
struct Row { key: u64, a: u64, b: u64 }

impl Eq for Row {
    fn eq(&self, other: &Row) -> bool { self.key == other.key }
}

impl Ord for Row {
    fn cmp(&self, other: &Row) -> Ordering { self.key.cmp(&other.key) }
}

/// `n` values of a kind: random, in order, back to front, or one of 16.
fn values(n: usize, kind: usize, seed: u64) -> List<u64> with alloc {
    let mut x = seed;
    let mut l: List<u64> = List::with_capacity(n);
    for i in 0..n {
        x = wrapping_add(wrapping_mul(x, 6364136223846793005), 1442695040888963407);
        l.push(match kind {
            0 => x >> 16,
            1 => i as u64,
            2 => (n - i) as u64,
            _ => (x >> 16) % 16,
        });
    }
    l
}

/// Nanoseconds a value to sort a million values, `n` at a time, each made
/// by `f` of a `u64`.
fn time<T: Ord + Discard, F: Fn(u64) -> T + Discard>(
    clock: Clock,
    n: usize,
    kind: usize,
    f: F,
) -> f64 with {alloc, panic, F::e} {
    let mut best: Option<f64> = None;
    for _round in 0..3usize {
        let mut nanos = 0u64;
        for r in 0..1_000_000 / n {
            let mut l: List<T> = List::with_capacity(n);
            for v in values(n, kind, r as u64 + 1) {
                l.push(f(v));
            }
            let start = clock.now();
            l.sort();
            nanos = nanos + clock.now().since(start).as_nanos();
            for i in 1..l.len() {
                assert(l[i - 1] <= l[i]);
            }
        }
        let t = nanos as f64 / 1.0e6;
        best = match best {
            Some(b) => Some(if b < t { b } else { t }),
            None => Some(t),
        };
    }
    best.unwrap()
}

fn assert(ok: bool) with panic {
    if !ok {
        panic("not in order");
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let kinds = ["random", "in order", "back to front", "16 values"];
    out.line("                 n      u64   24 bytes   String")?;
    for kind in 0..4usize {
        for n in [10usize, 100, 1000, 10_000, 100_000, 1_000_000] {
            let a = time(os.clock, n, kind, |x: u64| x);
            let b = time(os.clock, n, kind, |x: u64| Row { key: x, a: x, b: x });
            let c = time(os.clock, n, kind, |x: u64| String::of(&f"{x:020}"));
            out.line(&f"{kinds[kind]:<13}{n:>8}{a:>9.1}{b:>11.1}{c:>9.1}")?;
        }
    }
    Ok(())
}
