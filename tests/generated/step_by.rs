//! A generated family for strides, `(a..b).step_by(s)` (step 128,
//! docs/128-step-by.md): of each integer type, short ranges at the edges
//! of its values, the empty ones too, by steps of 1 to the greatest value
//! of the type, gone through by `next` and by a `for`. Each gives what
//! counting from `a` by `s` while below `b` gives, call by call, and `None`
//! again once it's done, compiled and interpreted: so a stride that would
//! add past the greatest value of its type stops there.
//!
//! In each `for`, `x - a` and `b - x` are checked too: they can't
//! overflow only if what the loop knows of `x` is `a <= x` and `x < b`.
//! Of `usize`s, a stride is bounded: `enumerate` and `count` can't panic,
//! and a count kept by hand in a `u8` is proved to fit, in functions that
//! say they can't panic.
//!
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone.

use std::fmt::Write as _;
use std::path::Path;

/// The integer types, but `isize`, whose literals must fit in 32 bits;
/// `usize`'s values past those are written from its greatest.
const INTS: [(&str, i128, i128); 9] = [
    ("i8", i8::MIN as i128, i8::MAX as i128),
    ("u8", 0, u8::MAX as i128),
    ("i16", i16::MIN as i128, i16::MAX as i128),
    ("u16", 0, u16::MAX as i128),
    ("i32", i32::MIN as i128, i32::MAX as i128),
    ("u32", 0, u32::MAX as i128),
    ("i64", i64::MIN as i128, i64::MAX as i128),
    ("u64", 0, u64::MAX as i128),
    ("usize", 0, u64::MAX as i128),
];

/// A literal of `n`, of type `ty`: the least of a signed type is its
/// greatest, negated, less one, as `-128i8` would be `-(128i8)`, and a
/// `usize` past 32 bits is the greatest less what it's short of it.
fn lit(n: i128, ty: &str, lo: i128, hi: i128) -> String {
    if n == lo && lo < 0 {
        format!("(-{}{ty} - 1)", -(n + 1))
    } else if ty == "usize" && n > u32::MAX as i128 {
        format!("(greatest::<usize>() - {})", hi - n)
    } else {
        format!("{n}{ty}")
    }
}

/// Ranges of a type `lo` to `hi` worth trying: from each edge and from
/// around zero, of none to ten values, and one empty by more than one.
fn ranges(lo: i128, hi: i128) -> Vec<(i128, i128)> {
    let mut out = Vec::new();
    for a in [lo, lo + 1, -3, 0, 1, hi - 10, hi - 4, hi - 1, hi] {
        for d in [-1, 0, 1, 2, 5, 10] {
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

/// What counting from `a` by `s` while below `b` gives.
fn values(a: i128, b: i128, s: i128) -> Vec<i128> {
    let mut out = Vec::new();
    let mut x = a;
    while x < b {
        out.push(x);
        x += s;
    }
    out
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_strides() {
    // A thread for each type: one after another they were the last of
    // `generated_more`'s tests to finish, as libtest starts them in the
    // order of their names, alone for the last 29 s of its 114 on four
    // cores (21 Dec 2026).
    std::thread::scope(|s| {
        for (ty, lo, hi) in INTS {
            s.spawn(move || strides(ty, lo, hi));
        }
    });
}

/// The strides of type `ty`, whose values are `lo` to `hi`, in one
/// program, interpreted and compiled.
fn strides(ty: &str, lo: i128, hi: i128) {
    let read = |p: &Path| t_lang::no_files(p);
    let mut src = String::from("use core::num::greatest;\n\nfn main() {}\n");
    let mut want = Vec::new();
    let mut k = 0;
    for (a, b) in ranges(lo, hi) {
        for s in [1, 2, 3, 9, hi] {
            k += 1;
            let all = values(a, b, s);
            let len = all.len();
            let (la, lb, ls) = (lit(a, ty, lo, hi), lit(b, ty, lo, hi), lit(s, ty, lo, hi));
            let it = format!("({la}..{lb}).step_by({ls})");
            // Two calls more than it has values: those give `None`.
            let name = format!("next_{k}");
            writeln!(src, "#[test]\nfn {name}() {{\n    let mut it = {it};").unwrap();
            let calls = all.iter().map(|&v| Some(v)).chain([None, None]);
            for (i, got) in calls.enumerate() {
                let got = match got {
                    Some(v) => format!("Some({})", lit(v, ty, lo, hi)),
                    None => "None".into(),
                };
                writeln!(
                    src,
                    "    if it.next() != {got} {{ panic(\"{name}: call {i}\") }}"
                )
                .unwrap();
            }
            src.push_str("}\n");
            want.push(name);
            // A `for`: how many, and the last. The differences are in
            // a function that says it can't panic, so they're proved,
            // not checked as it runs.
            let name = format!("for_{k}");
            let last = match all.last() {
                Some(&v) => format!("Some({})", lit(v, ty, lo, hi)),
                None => "None".into(),
            };
            writeln!(
                src,
                "fn {name}_last() -> Option<{ty}> with {{}} {{\n    \
                 let mut last: Option<{ty}> = None;\n    \
                 for x in {it} {{\n        \
                 let _ = x - {la};\n        \
                 let _ = {lb} - x;\n        \
                 last = Some(x);\n    \
                 }}\n    \
                 last\n\
                 }}\n\
                 #[test]\nfn {name}() {{\n    \
                 let mut n: u32 = 0;\n    \
                 for _ in {it} {{\n        \
                 n = n + 1;\n    \
                 }}\n    \
                 if n != {len} {{ panic(\"{name}: how many\") }}\n    \
                 if {name}_last() != {last} {{ panic(\"{name}: the last\") }}\n\
                 }}"
            )
            .unwrap();
            want.push(name);
            // Of `usize`s, bounded: none of these can panic.
            if ty == "usize" && a <= b {
                let name = format!("bounded_{k}");
                // The last value's index, a thousand times, and how far
                // it is from the start.
                let pair = match all.last() {
                    Some(&v) => (len as i128 - 1) * 1000 + (v - a),
                    None => 0,
                };
                writeln!(
                    src,
                    "fn {name}_counted() -> u8 with {{}} {{\n    \
                     let mut n: u8 = 0;\n    \
                     for _ in {it} {{\n        \
                     n += 1;\n    \
                     }}\n    \
                     n\n\
                     }}\n\
                     fn {name}_indexed() -> usize with {{}} {{\n    \
                     let mut last = 0;\n    \
                     for (i, x) in {it}.enumerate() {{\n        \
                     last = i * 1000 + (x - {la});\n    \
                     }}\n    \
                     last\n\
                     }}\n\
                     fn {name}_count() -> usize with {{}} {{ {it}.count() }}\n\
                     #[test]\nfn {name}() {{\n    \
                     if {name}_counted() != {len} {{ panic(\"{name}: counted\") }}\n    \
                     if {name}_count() != {len} {{ panic(\"{name}: count\") }}\n    \
                     if {name}_indexed() != {pair} {{ panic(\"{name}: indexed\") }}\n\
                     }}"
                )
                .unwrap();
                want.push(name);
            }
        }
    }
    let path = Path::new("step_by.t");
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
