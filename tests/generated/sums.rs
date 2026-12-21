//! Generated family for `sum` and `dot` of float slices
//! (docs/108-sums.md): slices of every length that a lane, a block or a
//! split could get wrong, of values whose sum depends on the order they're
//! added in, of both types. The oracle is `Float::sum`'s definition,
//! written again here in Rust, a value at a time; the program runs in the
//! interpreter and compiled, as a debug build and a release one, and all
//! must give its bits, but for a NaN's, which aren't said.
//!
//! It's about what programs mean, the same on every platform, so it runs
//! on Linux alone.

use std::path::Path;

/// A generator of pseudo-random numbers, the same in every run: T's
/// `next` below is the same.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// What the oracle needs of a float type.
trait Lane: Copy + std::ops::Add<Output = Self> + std::ops::Mul<Output = Self> {
    /// How many lanes its sums have: 64 bytes of them.
    const LANES: usize;
    const NEG_ZERO: Self;
    fn is_nan(self) -> bool;
    fn bits(self) -> u64;
}

impl Lane for f64 {
    const LANES: usize = 8;
    const NEG_ZERO: f64 = -0.0;
    fn is_nan(self) -> bool {
        self.is_nan()
    }
    fn bits(self) -> u64 {
        self.to_bits()
    }
}

impl Lane for f32 {
    const LANES: usize = 16;
    const NEG_ZERO: f32 = -0.0;
    fn is_nan(self) -> bool {
        self.is_nan()
    }
    fn bits(self) -> u64 {
        u64::from(self.to_bits())
    }
}

/// `Float::sum` of `terms`, as its comment says it: a block is 128 values
/// a lane; in a block, value `i` goes to lane `i % L`, each lane adding
/// from `-0.0`, and then the lanes' second half is added to their first,
/// to one; a longer slice is cut after the greatest block times a power of
/// two below its length.
fn spec<T: Lane>(terms: &[T]) -> T {
    let block = T::LANES * 128;
    if terms.len() <= block {
        let mut lane = vec![T::NEG_ZERO; T::LANES];
        for (i, &x) in terms.iter().enumerate() {
            lane[i % T::LANES] = lane[i % T::LANES] + x;
        }
        let mut w = T::LANES / 2;
        while w >= 1 {
            for k in 0..w {
                lane[k] = lane[k] + lane[k + w];
            }
            w /= 2;
        }
        lane[0]
    } else {
        let mut m = block;
        while 2 * m < terms.len() {
            m *= 2;
        }
        spec(&terms[..m]) + spec(&terms[m..])
    }
}

/// The same lanes, but over the whole slice, without blocks: what the
/// family must tell apart from `spec`, so it isn't passing for nothing.
fn lanes_only<T: Lane>(terms: &[T]) -> T {
    let mut lane = vec![T::NEG_ZERO; T::LANES];
    for (i, &x) in terms.iter().enumerate() {
        lane[i % T::LANES] = lane[i % T::LANES] + x;
    }
    let mut w = T::LANES / 2;
    while w >= 1 {
        for k in 0..w {
            lane[k] = lane[k] + lane[k + w];
        }
        w /= 2;
    }
    lane[0]
}

/// A sum in order, which the family's values must mostly not give.
fn in_order<T: Lane>(terms: &[T]) -> T {
    terms.iter().fold(T::NEG_ZERO, |s, &x| s + x)
}

/// A value's line: its bits, or `nan`.
fn line<T: Lane>(x: T) -> String {
    match x.is_nan() {
        true => "nan\n".to_string(),
        false => format!("{}\n", x.bits()),
    }
}

/// The kinds of values, by case: each case's slices hold values of one
/// kind, `case % 6`. An `f64` of random sign and significand, its
/// exponent field in `lo..hi`.
fn f64_in(rng: &mut Rng, lo: u64, hi: u64) -> f64 {
    let b = rng.next();
    f64::from_bits((b & 0x800F_FFFF_FFFF_FFFF) | ((lo + (b >> 52) % (hi - lo)) << 52))
}

fn f32_in(rng: &mut Rng, lo: u32, hi: u32) -> f32 {
    let b = rng.next() as u32;
    f32::from_bits((b & 0x807F_FFFF) | ((lo + (b >> 23) % (hi - lo)) << 23))
}

/// A value of kind `kind`: of either sign, across 2^50; positive, across
/// 2^20; any finite one, subnormals too; any bits, NaNs and infinities too;
/// zeros of both signs and the least subnormals; a quarter of them big,
/// 2^57 to 2^67, which cancel and swallow the rest.
fn f64_value(rng: &mut Rng, kind: usize) -> f64 {
    match kind {
        0 => f64_in(rng, 1000, 1050),
        1 => f64_in(rng, 1010, 1030).abs(),
        2 => f64_in(rng, 0, 2047),
        3 => f64::from_bits(rng.next()),
        4 => {
            let b = rng.next();
            f64::from_bits((b & 0x8000_0000_0000_0000) | (b % 3))
        }
        _ => match rng.next() % 4 {
            0 => f64_in(rng, 1080, 1090),
            _ => f64_in(rng, 1000, 1030),
        },
    }
}

fn f32_value(rng: &mut Rng, kind: usize) -> f32 {
    match kind {
        0 => f32_in(rng, 115, 140),
        1 => f32_in(rng, 120, 130).abs(),
        2 => f32_in(rng, 0, 255),
        3 => f32::from_bits(rng.next() as u32),
        4 => {
            let b = rng.next();
            f32::from_bits(((b & 0x8000_0000) | (b % 3)) as u32)
        }
        _ => match rng.next() % 4 {
            0 => f32_in(rng, 150, 158),
            _ => f32_in(rng, 115, 130),
        },
    }
}

/// The program: for each length, slices `a` and `b` of values of the
/// case's kind, and what it prints of them, as `want` below works out.
const PROGRAM: &str = "use alloc::list::List;
use core::num::{wrap, wrapping_add, wrapping_mul};

fn next(s: &mut u64) -> u64 {
    *s = wrapping_add(*s, 0x9E37_79B9_7F4A_7C15);
    let mut z = *s;
    z = wrapping_mul(z ^ (z >> 30), 0xBF58_476D_1CE4_E5B9);
    z = wrapping_mul(z ^ (z >> 27), 0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn f64_in(s: &mut u64, lo: u64, hi: u64) -> f64 {
    let b = next(s);
    f64::from_bits((b & 0x800F_FFFF_FFFF_FFFF) | ((lo + (b >> 52) % (hi - lo)) << 52))
}

fn f32_in(s: &mut u64, lo: u32, hi: u32) -> f32 {
    let b: u32 = wrap(next(s));
    f32::from_bits((b & 0x807F_FFFF) | ((lo + (b >> 23) % (hi - lo)) << 23))
}

fn f64_value(s: &mut u64, kind: usize) -> f64 {
    match kind {
        0 => f64_in(s, 1000, 1050),
        1 => f64_in(s, 1010, 1030).abs(),
        2 => f64_in(s, 0, 2047),
        3 => f64::from_bits(next(s)),
        4 => {
            let b = next(s);
            f64::from_bits((b & 0x8000_0000_0000_0000) | (b % 3))
        },
        _ => if next(s) % 4 == 0 { f64_in(s, 1080, 1090) } else { f64_in(s, 1000, 1030) },
    }
}

fn f32_value(s: &mut u64, kind: usize) -> f32 {
    match kind {
        0 => f32_in(s, 115, 140),
        1 => f32_in(s, 120, 130).abs(),
        2 => f32_in(s, 0, 255),
        3 => f32::from_bits(wrap(next(s))),
        4 => {
            let b = next(s);
            f32::from_bits(wrap((b & 0x8000_0000) | (b % 3)))
        },
        _ => if next(s) % 4 == 0 { f32_in(s, 150, 158) } else { f32_in(s, 115, 130) },
    }
}

fn show64<W: core::io::Write>(out: &mut W, x: f64) -> Result<(), core::io::Error> with W::e {
    if x.is_nan() { out.line(\"nan\") } else { out.line(&x.to_bits()) }
}

fn show32<W: core::io::Write>(out: &mut W, x: f32) -> Result<(), core::io::Error> with W::e {
    if x.is_nan() { out.line(\"nan\") } else { out.line(&x.to_bits()) }
}

/// Whether two floats are the same: the same bits, or both NaNs.
fn same64(x: f64, y: f64) -> bool { x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()) }

fn same32(x: f32, y: f32) -> bool { x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()) }

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let mut s: u64 = SEED;
    let lens64: [usize; N64] = LENS64;
    for i in 0..lens64.len() {
        let n = lens64[i];
        let kind = i % 6;
        // Pushed, not written by index: the interpreter checks every
        // slot of a list's buffer each time it's indexed.
        let mut a = List::new();
        let mut b = List::new();
        let mut j = 0;
        while j < n invariant j <= n && a.len() == j && b.len() == j {
            a.push(f64_value(&mut s, kind));
            b.push(f64_value(&mut s, kind));
            j = j + 1;
        }
        let ones = List::filled(n, 1.0);
        let x = a.as_slice();
        show64(&mut out, x.sum())?;
        show64(&mut out, x.dot(b.as_slice()))?;
        // Off by one or two from the front: the same order, by index, if
        // the machine's loads aren't aligned as before.
        let skip = i % 3;
        if skip <= n {
            show64(&mut out, x.slice(skip..n).sum())?;
        }
        // Each product of 1 is exactly the value: the same sum.
        out.line(&same64(x.dot(ones.as_slice()), x.sum()))?;
    }
    let lens32: [usize; N32] = LENS32;
    for i in 0..lens32.len() {
        let n = lens32[i];
        let kind = i % 6;
        // Pushed, not written by index: the interpreter checks every
        // slot of a list's buffer each time it's indexed.
        let mut a = List::new();
        let mut b = List::new();
        let mut j = 0;
        while j < n invariant j <= n && a.len() == j && b.len() == j {
            a.push(f32_value(&mut s, kind));
            b.push(f32_value(&mut s, kind));
            j = j + 1;
        }
        let ones = List::filled(n, 1.0);
        let x = a.as_slice();
        show32(&mut out, x.sum())?;
        show32(&mut out, x.dot(b.as_slice()))?;
        let skip = i % 3;
        if skip <= n {
            show32(&mut out, x.slice(skip..n).sum())?;
        }
        out.line(&same32(x.dot(ones.as_slice()), x.sum()))?;
    }
    Ok(())
}
";

/// What the program prints, and how many of its sums of more than a few
/// values differ from a sum in order and, of more than a block, from lanes
/// without blocks: the cases must tell them apart.
fn want<T: Lane>(
    rng: &mut Rng,
    lens: &[usize],
    value: fn(&mut Rng, usize) -> T,
    out: &mut String,
    told: &mut (usize, usize),
) {
    for (i, &n) in lens.iter().enumerate() {
        let mut a = Vec::with_capacity(n);
        let mut b = Vec::with_capacity(n);
        for _ in 0..n {
            a.push(value(rng, i % 6));
            b.push(value(rng, i % 6));
        }
        let products: Vec<T> = a.iter().zip(&b).map(|(&x, &y)| x * y).collect();
        let sum = spec(&a);
        out.push_str(&line(sum));
        out.push_str(&line(spec(&products)));
        let skip = i % 3;
        if skip <= n {
            out.push_str(&line(spec(&a[skip..])));
        }
        out.push_str("true\n");
        let differ = |x: T, y: T| x.bits() != y.bits() && !(x.is_nan() && y.is_nan());
        if n > T::LANES && differ(sum, in_order(&a)) {
            told.0 += 1;
        }
        if n > T::LANES * 128 && differ(sum, lanes_only(&a)) {
            told.1 += 1;
        }
    }
}

/// Lengths each side of the boundaries of `L` lanes: a row, a block of
/// 128 rows, and two and three blocks, where a slice is cut once and
/// twice. Of a `full` set, each side of two and four rows too, and of four
/// blocks; and `extra` more, at random, up to five blocks.
fn lengths(lanes: usize, full: bool, extra: usize, rng: &mut Rng) -> Vec<usize> {
    let block = lanes * 128;
    let mut out = vec![0, 1, 2, 3, lanes - 1, lanes, lanes + 1];
    out.extend([
        block - 1,
        block,
        block + 1,
        2 * block,
        2 * block + 1,
        3 * block + 1,
    ]);
    if full {
        for edge in [2 * lanes, 4 * lanes, 3 * block, 4 * block] {
            out.extend([edge - 1, edge, edge + 1]);
        }
    }
    for _ in 0..extra {
        out.push((rng.next() % (5 * block as u64)) as usize);
    }
    out
}

/// The program, with these lengths, and what it must print.
fn case(seed: u64, full: bool, extra: usize) -> (String, String) {
    let mut rng = Rng(seed ^ 0x5EED);
    let lens64 = lengths(8, full, extra, &mut rng);
    let lens32 = lengths(16, full, extra, &mut rng);
    let list = |l: &[usize]| {
        let items: Vec<String> = l.iter().map(|n| n.to_string()).collect();
        format!("[{}]", items.join(", "))
    };
    let src = PROGRAM
        .replace("SEED", &seed.to_string())
        .replace("N64", &lens64.len().to_string())
        .replace("LENS64", &list(&lens64))
        .replace("N32", &lens32.len().to_string())
        .replace("LENS32", &list(&lens32));
    let mut rng = Rng(seed);
    let mut out = String::new();
    let mut told = (0, 0);
    want(&mut rng, &lens64, f64_value, &mut out, &mut told);
    want(&mut rng, &lens32, f32_value, &mut out, &mut told);
    assert!(
        told.0 >= lens64.len() / 2 && told.1 >= 4,
        "the cases don't tell the order apart: {told:?} differ from in order, and from lanes only"
    );
    (src, out)
}

/// A program's output, compiled as a debug or release build and run.
fn native(name: &str, src: &str, release: bool) -> String {
    let read = |p: &Path| t_lang::no_files(p);
    let options = t_lang::cgen::Options {
        lines: false,
        target: t_lang::Target::Hosted,
        release,
    };
    let c = t_lang::build_c(Path::new("sums.t"), src, &read, options)
        .result
        .unwrap_or_else(|e| panic!("{name}: didn't build: {}", e.message));
    let dir = std::env::temp_dir().join(format!("t-lang-sums-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join(format!("{name}-{release}"));
    crate::kept::keep_what_the_compiler_makes();
    t_lang::cgen::compile(&c, &exe, t_lang::Target::Hosted)
        .unwrap_or_else(|e| panic!("{name}: didn't compile: {}", String::from(e)));
    let out = std::process::Command::new(&exe).output().unwrap();
    let _ = std::fs::remove_file(&exe);
    assert!(
        out.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// Checks `got` against `want`, line by line.
fn compare(name: &str, got: &str, want: &str) {
    for (i, (g, w)) in got.lines().zip(want.lines()).enumerate() {
        assert_eq!(g, w, "{name}: line {i}");
    }
    assert_eq!(got.lines().count(), want.lines().count(), "{name}: lines");
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_sums() {
    let (src, want) = case(108, false, 0);
    let checked = t_lang::check_source(&src);
    let program = checked
        .result
        .unwrap_or_else(|e| panic!("{}\n{src}", e.render_in(&checked.sources)));
    let mut terminal = t_lang::interp::Captured::default();
    if let Err(e) = t_lang::interp::run(&program.lower(), &mut terminal) {
        panic!("the interpreter stopped: {}", e.message);
    }
    compare(
        "interpreted",
        &String::from_utf8(terminal.out).unwrap(),
        &want,
    );
    compare("debug", &native("sums", &src, false), &want);
    compare("release", &native("sums", &src, true), &want);
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_sums_native() {
    // More lengths, at random, compiled only: the interpreter takes its
    // time over tens of thousands of values.
    let (src, want) = case(1080, true, 60);
    compare("debug", &native("sums_native", &src, false), &want);
    compare("release", &native("sums_native", &src, true), &want);
}
