//! A generated family for inclusive ranges, `a..=b` (step 118,
//! docs/118-inclusive-ranges.md): of each integer type, short ranges at
//! the edges of its values, the empty ones too, gone through by `next`,
//! by `next_back`, by the two in turn, and by `for` loops, forward and
//! reversed. Each gives what Rust's `a..=b` gives, call by call, and
//! `None` again once it's done, compiled and interpreted: so a range that
//! ends at the greatest value of its type, or starts at the least, gives
//! it once and stops, where adding one past it would overflow.
//!
//! In each `for`, `x - a` and `b - x` are checked too: they can't
//! overflow only if what the loop knows of `x` is `a <= x` and `x <= b`.
//!
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone.

use std::fmt::Write as _;
use std::path::Path;

/// The integer types, but `isize` and `usize`, whose literals must fit in
/// 32 bits (those are in `tests/t/range_inclusive.t`).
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

/// A literal of `n`, of type `ty`: the least of a signed type is its
/// greatest, negated, less one, as `-128i8` would be `-(128i8)`.
fn lit(n: i128, ty: &str, lo: i128) -> String {
    match n == lo && lo < 0 {
        true => format!("(-{}{ty} - 1)", -(n + 1)),
        false => format!("{n}{ty}"),
    }
}

/// Ranges of a type `lo` to `hi` worth trying: from each edge and from
/// around zero, of none to four values, and some empty by more than one.
fn ranges(lo: i128, hi: i128) -> Vec<(i128, i128)> {
    let mut out = Vec::new();
    for a in [lo, lo + 1, lo + 2, -2, -1, 0, 1, hi - 3, hi - 2, hi - 1, hi] {
        for d in [-2, -1, 0, 1, 2, 3] {
            let b = a + d;
            if (lo..=hi).contains(&a) && (lo..=hi).contains(&b) {
                out.push((a, b));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// What calling `next` (`true`) and `next_back` (`false`) in the order
/// `ends` gives of Rust's `a..=b`, a call each.
fn calls(a: i128, b: i128, ends: &[bool]) -> Vec<Option<i128>> {
    let mut it = a..=b;
    (ends.iter())
        .map(|&front| if front { it.next() } else { it.next_back() })
        .collect()
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_inclusive_ranges() {
    let read = |p: &Path| t_lang::no_files(p);
    for (ty, lo, hi) in INTS {
        let mut src = String::from("fn main() {}\n");
        let mut want = Vec::new();
        for (k, (a, b)) in ranges(lo, hi).into_iter().enumerate() {
            let len = usize::try_from(b - a + 1).unwrap_or(0);
            let (la, lb) = (lit(a, ty, lo), lit(b, ty, lo));
            // Two calls more than it has values: those give `None`.
            let n = len + 2;
            let orders: [(&str, Vec<bool>); 4] = [
                ("next", vec![true; n]),
                ("back", vec![false; n]),
                ("front_first", (0..n).map(|i| i % 2 == 0).collect()),
                ("back_first", (0..n).map(|i| i % 2 == 1).collect()),
            ];
            for (how, ends) in orders {
                let name = format!("{how}_{k}");
                writeln!(
                    src,
                    "#[test]\nfn {name}() {{\n    let mut it = {la}..={lb};"
                )
                .unwrap();
                for (i, (front, got)) in ends.iter().zip(calls(a, b, &ends)).enumerate() {
                    let call = if *front { "next" } else { "next_back" };
                    let got = match got {
                        Some(v) => format!("Some({})", lit(v, ty, lo)),
                        None => "None".into(),
                    };
                    writeln!(
                        src,
                        "    if it.{call}() != {got} {{ panic(\"{name}: call {i}\") }}"
                    )
                    .unwrap();
                }
                src.push_str("}\n");
                want.push(name);
            }
            // `for`, forward and reversed: how many, and the last. The
            // differences are in a function that says it can't panic, so
            // they're proved, not checked as it runs.
            for (how, iter, last) in [
                ("for", format!("{la}..={lb}"), b),
                ("for_rev", format!("({la}..={lb}).rev()"), a),
            ] {
                let name = format!("{how}_{k}");
                let last = match len {
                    0 => "None".to_string(),
                    _ => format!("Some({})", lit(last, ty, lo)),
                };
                writeln!(
                    src,
                    "fn {name}_last() -> Option<{ty}> with {{}} {{\n    \
                     let mut last: Option<{ty}> = None;\n    \
                     for x in {iter} {{\n        \
                     let _ = x - {la};\n        \
                     let _ = {lb} - x;\n        \
                     last = Some(x);\n    \
                     }}\n    \
                     last\n\
                     }}\n\
                     #[test]\nfn {name}() {{\n    \
                     let mut n: u32 = 0;\n    \
                     for _ in {iter} {{\n        \
                     n = n + 1;\n    \
                     }}\n    \
                     if n != {len} {{ panic(\"{name}: how many\") }}\n    \
                     if {name}_last() != {last} {{ panic(\"{name}: the last\") }}\n\
                     }}"
                )
                .unwrap();
                want.push(name);
            }
        }
        let path = Path::new("inclusive.t");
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
