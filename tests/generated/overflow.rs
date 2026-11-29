//! A generated family for checked integer arithmetic, compiled
//! (docs/105-float-speed.md): `+`, `-` and `*` of each integer type, of
//! values at the edges of its range, where nothing proves the result
//! fits, so it's checked when it runs, by the shim's
//! `__builtin_*_overflow` compiled and by the interpreter's own. Each gives
//! what `i128` arithmetic says: the result where it fits, and a panic
//! where it doesn't.
//!
//! Each case is a test of its own, `#[test]` or `#[test(panics)]`, in one
//! program per type, which `t test` runs compiled and interpreted: so a
//! panic ends only its own case. They're about what programs mean, the
//! same on every platform, so they run on Linux alone.

use std::fmt::Write as _;
use std::path::Path;

/// The integer types, but `isize` and `usize`, whose literals must fit in
/// 32 bits, and which are `i64` and `u64` in C.
const INTS: [(&str, i128, i128); 8] = [
    ("i8", i8::MIN as i128, i8::MAX as i128),
    ("u8", 0, u8::MAX as i128),
    ("i16", i16::MIN as i128, i16::MAX as i128),
    ("u16", 0, u16::MAX as i128),
    ("i32", i32::MIN as i128, i32::MAX as i128),
    ("u32", 0, u32::MAX as i128),
    ("i64", i64::MIN as i128, i64::MAX as i128),
    ("u64", 0, u64::MAX as i128),
];

/// The values of a type, `lo` to `hi`, worth trying: its edges, those next
/// to them, the small ones, and those whose product is about the edge.
fn values(lo: i128, hi: i128) -> Vec<i128> {
    let bits = 128 - hi.leading_zeros();
    let half = 1i128 << (bits / 2);
    let mut v = vec![
        lo,
        lo + 1,
        lo / 2,
        -half,
        -2,
        -1,
        0,
        1,
        2,
        3,
        half - 1,
        half,
        half + 1,
        hi / 2,
        hi / 2 + 1,
        hi - 1,
        hi,
    ];
    v.retain(|n| (lo..=hi).contains(n));
    v.sort();
    v.dedup();
    v
}

/// A literal of `n`, of type `ty`: the least of a signed type is its
/// greatest, negated, less one, as `-128i8` would be `-(128i8)`.
fn lit(n: i128, ty: &str, lo: i128) -> String {
    match n == lo && lo < 0 {
        true => format!("(-{}{ty} - 1)", -(n + 1)),
        false => format!("{n}{ty}"),
    }
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_checked_arithmetic_compiled() {
    let read = |p: &Path| t_lang::no_files(p);
    for (ty, lo, hi) in INTS {
        let vs = values(lo, hi);
        // Each operation in a function of its own, so nothing proves what
        // it gives: the test's arguments are a call away.
        let mut src = format!(
            "fn add(a: {ty}, b: {ty}) -> {ty} with panic {{ a + b }}\n\
             fn sub(a: {ty}, b: {ty}) -> {ty} with panic {{ a - b }}\n\
             fn mul(a: {ty}, b: {ty}) -> {ty} with panic {{ a * b }}\n\
             fn main() {{}}\n"
        );
        let mut want = Vec::new();
        // The exact result, or none where even an `i128` can't hold it,
        // as `u64::MAX * u64::MAX` can't: then it doesn't fit the type either.
        for (op, f, exact) in [
            (
                "add",
                "+",
                i128::checked_add as fn(i128, i128) -> Option<i128>,
            ),
            ("sub", "-", i128::checked_sub),
            ("mul", "*", i128::checked_mul),
        ] {
            for (i, a) in vs.iter().enumerate() {
                for (j, b) in vs.iter().enumerate() {
                    let r = exact(*a, *b);
                    let name = format!("{op}_{i}_{j}");
                    let (a, b) = (lit(*a, ty, lo), lit(*b, ty, lo));
                    match r.filter(|r| (lo..=hi).contains(r)) {
                        Some(r) => writeln!(
                            src,
                            "#[test]\nfn {name}() {{\n    \
                             if {op}({a}, {b}) != {} {{ panic(\"{a} {f} {b}\") }}\n}}",
                            lit(r, ty, lo)
                        ),
                        None => writeln!(
                            src,
                            "#[test(panics)]\nfn {name}() {{ let _ = {op}({a}, {b}); }}"
                        ),
                    }
                    .unwrap();
                    want.push(name);
                }
            }
        }
        let path = Path::new("overflow.t");
        let interpreted = t_lang::test_files(path, &src, &read, None);
        let compiled = t_lang::test_native(path, &src, &read, None, false)
            .unwrap_or_else(|e| panic!("{ty}: {}", String::from(e)));
        for (how, run) in [("interpreted", interpreted), ("compiled", compiled)] {
            let tests = match &run.result {
                Ok(tests) => tests,
                Err(e) => panic!("{ty}: {}\n{src}", e.render_in(&run.sources)),
            };
            assert_eq!(tests.len(), want.len(), "{ty} {how}: how many tests");
            let failed: Vec<String> = (tests.iter())
                .filter_map(|t| {
                    let f = t.failure.as_ref()?;
                    Some(format!("{}: {}", t.name, f.render_in(&run.sources)))
                })
                .collect();
            assert!(failed.is_empty(), "{ty} {how}:\n{}", failed.join("\n"));
        }
    }
}
