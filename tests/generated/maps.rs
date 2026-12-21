//! Generated family for ordered maps (docs/111-maps.md): `alloc/map.t`'s
//! own source, as a module of a program, so a checker beside it can see
//! its nodes, under runs of operations: random ones over few keys and many,
//! keys put in in order and in reverse, then every other key taken out, in
//! an order of its own, and the rest popped from both ends. After every
//! hundred operations the program says if the tree has its shape (keys in
//! order, every leaf as deep, each node but the root `MIN` to `CAP` pairs,
//! with room for `CAP`, and `len` of them in all) and what it holds; and
//! every five hundred, and after the keys are taken out, it changes every
//! value in place, by `&mut m` and by `values_mut`
//! (docs/135-map-iter-mut.md), and says what it changed. The
//! oracle is Rust's `BTreeMap`, given the same operations; the program runs
//! in the interpreter, which checks every refinement on the way, and
//! compiled, and both must print what it does.
//!
//! It's about what programs mean, the same on every platform, so it runs
//! on Linux alone.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

/// The checker of a tree's shape, in the map's module, where its fields
/// are seen.
const SHAPE: &str = r#"
/// Has `m`'s tree the shape the code keeps? Keys in order, every leaf as
/// deep, each node but the root of `MIN` to `CAP` pairs, with room for
/// `CAP`, a root of none a leaf, and `len` keys in all.
export fn shape<K: Ord, V>(m: &Map<K, V>) -> bool with panic {
    match &m.root {
        None => m.len == 0,
        Some(b) => {
            let mut count: usize = 0;
            match depth(&**b, true, None, None, &mut count) {
                Some(_) => count == m.len,
                None => false,
            }
        }
    }
}

/// How deep the tree under `n` is, if it has the shape, its keys between
/// `lo` and `hi`; counting its keys in `count`.
fn depth<K: Ord, V>(
    n: &Node<K, V>,
    root: bool,
    lo: Option<&K>,
    hi: Option<&K>,
    count: &mut usize,
) -> Option<usize> with panic {
    let len = n.pairs.len();
    if len > CAP || (!root && len < MIN) || n.pairs.capacity() < CAP {
        return None;
    }
    // A root of no keys is a leaf: one with a child is a level too many.
    if len == 0 && n.first.is_some() {
        return None;
    }
    let s = n.pairs.as_slice();
    let mut prev: Option<&K> = lo;
    for p in s.iter() {
        match prev {
            Some(q) => if !q.lt(&p.key) {
                return None;
            },
            None => {}
        }
        prev = Some(&p.key);
    }
    match (prev, hi) {
        (Some(q), Some(h)) => if !q.lt(h) {
            return None;
        },
        _ => {}
    }
    *count = *count + len;
    let leaf = n.first.is_none();
    let mut d: Option<usize> = None;
    let mut c: usize = 0;
    while c <= len {
        let child = if c == 0 { &n.first } else { &s[c - 1].right };
        match child {
            None => if !leaf {
                return None;
            },
            Some(b) => {
                if leaf {
                    return None;
                }
                let clo = if c == 0 { lo } else { Some(&s[c - 1].key) };
                let chi = if c == len { hi } else { Some(&s[c].key) };
                let cd = depth(&**b, false, clo, chi, count)?;
                match d {
                    Some(x) => if x != cd {
                        return None;
                    },
                    None => d = Some(cd),
                }
            }
        }
        c = c + 1;
    }
    match d {
        Some(x) => Some(x + 1),
        None => Some(0),
    }
}
"#;

/// The operations, with `{seed}`, `{ops}`, `{keys}`, `{mode}`, `{stride}`
/// and `{every}` for the case's.
const OPS: &str = r#"
use core::num::{wrapping_add, wrapping_mul};
use std::io::Stdout;
use tree::{Map, shape};

const SEED: u64 = {seed};
const OPS: u64 = {ops};
const KEYS: u64 = {keys};
/// Which keys: 0 random, 1 rising, 2 falling.
const MODE: u64 = {mode};
const STRIDE: u64 = {stride};
/// How often the sweep says what it has: about 40 times.
const EVERY: u64 = {every};

/// The next of a 64-bit LCG's numbers, its high bits.
fn next(x: &mut u64) -> u64 with {} {
    *x = wrapping_add(wrapping_mul(*x, 6364136223846793005), 1442695040888963407);
    *x >> 33
}

/// Whether it has its shape, how many it says it has, how many it gives,
/// and a hash of them.
fn report(out: &mut Stdout, m: &Map<u64, u64>) -> Result<(), std::io::Error> with panic {
    let mut sum: u64 = 0;
    let mut n: u64 = 0;
    for (k, v) in m.iter() {
        sum = wrapping_add(wrapping_mul(sum, 31), wrapping_add(*k, *v));
        n = n + 1;
    }
    let mut back: u64 = 0;
    for k in m.keys() {
        back = wrapping_add(back, *k);
    }
    for v in m.values() {
        back = wrapping_add(back, *v);
    }
    out.line(&f"s {shape(m)} {m.len()} {n} {sum} {back}")
}

/// Adds to each value its key's remainder by 7, by `&mut m`, and then 1,
/// by `values_mut`; says how many each gave, what they said they'd give,
/// and a hash of the keys and values the first gave.
fn bump(out: &mut Stdout, m: &mut Map<u64, u64>) -> Result<(), std::io::Error> with panic {
    let most = m.iter_mut().most();
    let mut sum: u64 = 0;
    let mut n: u64 = 0;
    for (k, v) in &mut *m {
        *v = wrapping_add(*v, *k % 7);
        sum = wrapping_add(wrapping_mul(sum, 31), wrapping_add(*k, *v));
        n = n + 1;
    }
    let mut values: u64 = 0;
    for v in m.values_mut() {
        *v = wrapping_add(*v, 1);
        values = values + 1;
    }
    out.line(&f"m {most} {n} {values} {sum}")
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let mut rng: u64 = SEED;
    let mut m: Map<u64, u64> = Map::new();
    let mut i: u64 = 0;
    while i < OPS {
        let r = next(&mut rng);
        let k = if MODE == 0 {
            (r >> 4) % KEYS
        } else if MODE == 1 {
            i % KEYS
        } else {
            KEYS - 1 - i % KEYS
        };
        // Puts in more than it takes out for the first half, and the other
        // way round after.
        let op = if i < OPS / 2 { r % 10 } else { (r % 10 + 4) % 10 };
        if op < 4 {
            let old = m.insert(k, i);
            out.line(&f"i {k} {old:?}")?;
        } else if op == 4 {
            let v = m.remove(&k);
            out.line(&f"r {k} {v:?}")?;
        } else if op == 5 {
            let v = m.remove_entry(&k);
            out.line(&f"x {k} {v:?}")?;
        } else if op == 6 {
            let has = m.contains_key(&k);
            match m.get_mut(&k) {
                Some(v) => {
                    *v = *v + 7;
                    let now = *v;
                    out.line(&f"g {k} {has} {now}")?;
                }
                None => out.line(&f"g {k} {has} -")?,
            }
        } else if op == 7 {
            let v = if r % 2 == 0 { m.pop_first() } else { m.pop_last() };
            out.line(&f"p {v:?}")?;
        } else if op == 8 {
            let v = m.entry(k).or_insert(0);
            *v = *v + 1;
            let now = *v;
            out.line(&f"e {k} {now}")?;
        } else {
            let f = m.first_key_value();
            let l = m.last_key_value();
            let g = m.get(&k);
            out.line(&f"f {f:?} {l:?} {g:?}")?;
        }
        if i % 100 == 0 {
            report(&mut out, &m)?;
        } else if i % 500 == 250 {
            bump(&mut out, &mut m)?;
        }
        i = i + 1;
    }
    report(&mut out, &m)?;
    // Every other key out, in an order that isn't theirs.
    let mut j: u64 = 0;
    while j < KEYS {
        let k = j * STRIDE % KEYS;
        if k % 2 == 0 {
            let v = m.remove(&k);
            if j % EVERY == 0 {
                out.line(&f"r {k} {v:?}")?;
                report(&mut out, &m)?;
            }
        }
        j = j + 1;
    }
    bump(&mut out, &mut m)?;
    report(&mut out, &m)?;
    // The rest, from both ends.
    let mut j: u64 = 0;
    while m.len() > 0 {
        let v = if j % 3 == 0 { m.pop_last() } else { m.pop_first() };
        if j % 50 == 0 {
            out.line(&f"d {v:?}")?;
            report(&mut out, &m)?;
        }
        j = j + 1;
    }
    report(&mut out, &m)
}
"#;

/// A run of operations: a seed, how many, over how many keys, which keys
/// (0 random, 1 rising, 2 falling), and a stride that's coprime to `keys`.
struct Case {
    name: &'static str,
    seed: u64,
    ops: u64,
    keys: u64,
    mode: u64,
    stride: u64,
}

const CASES: [Case; 5] = [
    Case {
        name: "random",
        seed: 1,
        ops: 3000,
        keys: 1500,
        mode: 0,
        stride: 7,
    },
    Case {
        name: "few keys",
        seed: 2,
        ops: 2000,
        keys: 40,
        mode: 0,
        stride: 3,
    },
    Case {
        name: "rising",
        seed: 3,
        ops: 2000,
        keys: 2000,
        mode: 1,
        stride: 3,
    },
    Case {
        name: "falling",
        seed: 4,
        ops: 2000,
        keys: 2000,
        mode: 2,
        stride: 7,
    },
    Case {
        name: "many",
        seed: 5,
        ops: 6000,
        keys: 8000,
        mode: 0,
        stride: 3,
    },
];

/// The program: the map's module, with the checker, and the operations.
fn program(c: &Case) -> String {
    let map = include_str!("../../alloc/map.t");
    let body: Vec<&str> = (map.lines()).filter(|l| !l.starts_with("//!")).collect();
    let module = format!("{}\n{SHAPE}", body.join("\n")).replace("crate::", "alloc::");
    let mut src = String::from("export mod tree {\n");
    for line in module.lines() {
        if !line.is_empty() {
            src.push_str("    ");
        }
        src.push_str(line);
        src.push('\n');
    }
    src.push_str("}\n");
    src.push_str(
        &(OPS.replace("{seed}", &c.seed.to_string()))
            .replace("{ops}", &c.ops.to_string())
            .replace("{keys}", &c.keys.to_string())
            .replace("{mode}", &c.mode.to_string())
            .replace("{stride}", &c.stride.to_string())
            .replace("{every}", &every(c).to_string()),
    );
    src
}

/// What the program prints, worked out with a `BTreeMap`.
fn oracle(c: &Case) -> String {
    let mut out = String::new();
    let mut rng = c.seed;
    let mut next = || {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        rng >> 33
    };
    let mut m: BTreeMap<u64, u64> = BTreeMap::new();
    let report = |out: &mut String, m: &BTreeMap<u64, u64>| {
        let sum = (m.iter()).fold(0u64, |s, (k, v)| {
            s.wrapping_mul(31).wrapping_add(k.wrapping_add(*v))
        });
        let back = (m.keys().chain(m.values())).fold(0u64, |s, x| s.wrapping_add(*x));
        writeln!(out, "s true {} {} {sum} {back}", m.len(), m.len()).unwrap();
    };
    let bump = |out: &mut String, m: &mut BTreeMap<u64, u64>| {
        let most = m.iter_mut().len();
        let mut sum: u64 = 0;
        for (k, v) in m.iter_mut() {
            *v = v.wrapping_add(k % 7);
            sum = sum.wrapping_mul(31).wrapping_add(k.wrapping_add(*v));
        }
        for v in m.values_mut() {
            *v = v.wrapping_add(1);
        }
        writeln!(out, "m {most} {} {} {sum}", m.len(), m.len()).unwrap();
    };
    for i in 0..c.ops {
        let r = next();
        let k = match c.mode {
            0 => (r >> 4) % c.keys,
            1 => i % c.keys,
            _ => c.keys - 1 - i % c.keys,
        };
        let op = if i < c.ops / 2 {
            r % 10
        } else {
            (r % 10 + 4) % 10
        };
        match op {
            0..4 => writeln!(out, "i {k} {:?}", m.insert(k, i)).unwrap(),
            4 => writeln!(out, "r {k} {:?}", m.remove(&k)).unwrap(),
            5 => writeln!(out, "x {k} {:?}", m.remove_entry(&k)).unwrap(),
            6 => {
                let has = m.contains_key(&k);
                match m.get_mut(&k) {
                    Some(v) => {
                        *v += 7;
                        writeln!(out, "g {k} {has} {v}").unwrap();
                    }
                    None => writeln!(out, "g {k} {has} -").unwrap(),
                }
            }
            7 => {
                let v = if r.is_multiple_of(2) {
                    m.pop_first()
                } else {
                    m.pop_last()
                };
                writeln!(out, "p {v:?}").unwrap();
            }
            8 => {
                let v = m.entry(k).or_insert(0);
                *v += 1;
                writeln!(out, "e {k} {v}").unwrap();
            }
            _ => {
                let f = m.first_key_value();
                let l = m.last_key_value();
                writeln!(out, "f {f:?} {l:?} {:?}", m.get(&k)).unwrap();
            }
        }
        if i.is_multiple_of(100) {
            report(&mut out, &m);
        } else if i % 500 == 250 {
            bump(&mut out, &mut m);
        }
    }
    report(&mut out, &m);
    for j in 0..c.keys {
        let k = j * c.stride % c.keys;
        if k.is_multiple_of(2) {
            let v = m.remove(&k);
            if j.is_multiple_of(every(c)) {
                writeln!(out, "r {k} {v:?}").unwrap();
                report(&mut out, &m);
            }
        }
    }
    bump(&mut out, &mut m);
    report(&mut out, &m);
    let mut j: u64 = 0;
    while !m.is_empty() {
        let v = if j.is_multiple_of(3) {
            m.pop_last()
        } else {
            m.pop_first()
        };
        if j.is_multiple_of(50) {
            writeln!(out, "d {v:?}").unwrap();
            report(&mut out, &m);
        }
        j += 1;
    }
    report(&mut out, &m);
    out
}

/// Checks `got` against `want`, line by line.
fn compare(name: &str, got: &str, want: &str) {
    for (i, (g, w)) in got.lines().zip(want.lines()).enumerate() {
        assert_eq!(g, w, "{name}: line {}", i + 1);
    }
    assert_eq!(got.lines().count(), want.lines().count(), "{name}: lines");
}

/// A program's output, compiled and run.
fn native(name: &str, src: &str) -> String {
    let read = |p: &Path| t_lang::no_files(p);
    let options = t_lang::cgen::Options {
        lines: false,
        target: t_lang::Target::Hosted,
        release: false,
    };
    let c = t_lang::build_c(Path::new("maps.t"), src, &read, options)
        .result
        .unwrap_or_else(|e| panic!("{name}: didn't build: {}", e.message));
    let dir = std::env::temp_dir().join(format!("t-lang-maps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join(name.replace(' ', "-"));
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

/// Runs case `c` in the interpreter and compiled, against the oracle.
fn run(c: &Case) {
    assert_eq!(
        gcd(c.stride, c.keys),
        1,
        "{}: the stride isn't coprime",
        c.name
    );
    let src = program(c);
    let want = oracle(c);
    let checked = t_lang::check_source(&src);
    let program = checked
        .result
        .unwrap_or_else(|e| panic!("{}: {}", c.name, e.render_in(&checked.sources)));
    let mut terminal = t_lang::interp::Captured::default();
    if let Err(e) = t_lang::interp::run(&program.lower(), &mut terminal) {
        panic!("{}: the interpreter stopped: {}", c.name, e.message);
    }
    compare(c.name, &String::from_utf8(terminal.out).unwrap(), &want);
    compare(c.name, &native(c.name, &src), &want);
}

/// How often the sweep says what it has.
fn every(c: &Case) -> u64 {
    (c.keys / 40).max(1)
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_maps_random() {
    run(&CASES[0]);
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_maps_few_keys() {
    run(&CASES[1]);
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_maps_rising() {
    run(&CASES[2]);
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_maps_falling() {
    run(&CASES[3]);
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_maps_many() {
    run(&CASES[4]);
}
