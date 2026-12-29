//! A generated family of programs whose closures capture a value of a type
//! that a copy of the code has to work out ("What a copy's closure holds" in
//! docs/06c-closures.md): a generic iterator's `I::Item`, what a
//! function gives behind an `impl`, or an item of that, an array whose
//! length is a const; by itself, or in an `Option`, a tuple, a box, a list
//! or a struct; by reference, moved in, moved out again, or given by
//! another closure that holds it; and the closure is called, only dropped,
//! copied, kept in a list or a struct, passed on, or held by another.
//!
//! The oracle is what the value says, 7 or 3, which each program prints,
//! the same interpreted, where a copy or a drop of what may not be is
//! "type soundness violated", and compiled. To 0.154.0 a closure's captures
//! stayed as they were in the original: the checker took these programs, and
//! of all but the first two values `t build` stopped.
//!
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone.

use crate::cores::on_all_cores;
use std::panic::catch_unwind;
use std::path::Path;

/// One of how many of all the programs a run tries: a prime, so that it
/// tries some of each value, each thing it's in, and so on. One is all.
const ONE_IN: usize = 5;

/// A value to capture.
struct Value {
    /// What makes it. Of `it`, the case's function is generic in an
    /// iterator `it`, whose item it is, and is given `items`.
    make: &'static str,
    items: &'static str,
    /// What's read of it, a `usize`, where `@` is a reference to it.
    read: &'static str,
    copy: bool,
}

const fn value(make: &'static str, read: &'static str) -> Value {
    Value {
        make,
        items: "",
        read,
        copy: false,
    }
}

const fn item(items: &'static str, copy: bool) -> Value {
    Value {
        make: "it",
        items,
        read: "@.read()",
        copy,
    }
}

const VALUES: [Value; 15] = [
    Value {
        copy: true,
        ..value("7u8", "@.read()")
    },
    value("Box::new(7u8)", "@.read()"),
    // An item of a generic iterator.
    item("one(7u8).into_iter()", true),
    item("one(Box::new(7u8)).into_iter()", false),
    item("one(shown()).into_iter()", false),
    item("one(W { f: || 7usize }).into_iter()", true),
    // What's behind an `impl`: a number, what owns memory, a function, one
    // that captures, and one that calls the function that gave it.
    value("shown()", "@.read()"),
    value("shown_box()", "@.read()"),
    value("doubler()", "(@)(3) + 1"),
    value("adder(Box::new(4))", "(@)(3)"),
    value("down()", "(@)(7)"),
    value("over(doubler())", "(@)(3)"),
    // An item of one, of which only bounds are said.
    value("first(some())", "Read::read(@)"),
    // An array whose length is a const.
    Value {
        copy: true,
        ..value("bytes()", "@[1] as usize")
    },
    value("boxes()", "*@[1] as usize"),
];

const ITEMS: &str = "\
use alloc::boxed::Box;
use alloc::list::List;

const N: usize = 3;

trait Read { fn read(&self) -> usize; }
impl Read for u8 { fn read(&self) -> usize { *self as usize } }
impl<T: Read> Read for Box<T> { fn read(&self) -> usize { (**self).read() } }

#[derive(Discard, Copy)]
struct W<F> { f: F }

impl<F: Fn() -> usize with {}> Read for W<F> { fn read(&self) -> usize { (self.f)() } }

fn one<T>(x: T) -> List<T> {
    let mut l = List::new();
    l.push(x);
    l
}
fn shown() -> impl Read + Discard { 7u8 }
fn shown_box() -> impl Read + Discard { Box::new(7u8) }
fn doubler() -> impl Fn(usize) -> usize + Discard { |n: usize| n * 2 }
fn adder(b: Box<usize>) -> impl Fn(usize) -> usize + Discard { move |n: usize| n + *b }
fn down() -> impl Fn(usize) -> usize + Discard {
    |n: usize| if n == 0 { 7 } else { down()(n - 1) }
}
fn over<F: Fn(usize) -> usize + Discard>(f: F) -> impl Fn(usize) -> usize + Discard {
    move |n: usize| f(n) + 1
}
fn some() -> impl Iterator<Item: Read + Discard> + Discard { one(Box::new(7u8)).into_iter() }
fn first<I: Iterator + Discard>(mut it: I) -> I::Item where I::Item: Discard {
    it.next().unwrap()
}
fn seventh(i: usize) -> u8 { if i == 1 { 7 } else { 0 } }
fn bytes() -> [u8; N] { core::array::from_fn(seventh) }
fn boxes() -> [Box<u8>; N] { core::array::from_fn(|i| Box::new(seventh(i))) }

fn call<F: FnOnce() -> usize>(f: F) -> usize { f() }
fn twice<F: FnOnce() -> usize + Copy>(f: F) -> usize { (f() + f()) / 2 }

";

/// What the value's in: what makes it, of `@`, and a place in it, `#` being
/// what's captured, whose reference is what's read.
const WITHIN: [(&str, &str); 6] = [
    ("@", "&#"),
    ("Some(@)", "#.as_ref().unwrap()"),
    ("(1u8, @)", "&#.1"),
    ("Box::new(@)", "&*#"),
    (
        "{ let mut l = List::new(); l.push(@); l }",
        "#.get(0).unwrap()",
    ),
    ("W { f: @ }", "&#.f"),
];

/// The closure `f`, `$v` being what's read of `v`, and `$r` of an `r` it's
/// moved to.
const HOW: [&str; 4] = [
    "let f = || $v;",
    "let f = move || $v;",
    "let f = move || { let r = v; $r };",
    "let give = move || v;\n    let f = move || { let r = give(); $r };",
];

/// What's done with it, giving what it does, or 3 where it isn't called.
const USES: [&str; 8] = [
    "f()",
    "call(f)",
    "{ let _kept = f; 3 }",
    "{ let w = Some(W { f }); if let Some(w) = w { let W { f } = w; f() } else { 0 } }",
    "{ let mut l = List::new(); l.push(f); let mut n = 0; for g in l { n = g(); } n }",
    "{ let mut l = List::new(); l.push((f, 1u8)); 2 + l.len() }",
    "{ let g = move || f(); g() }",
    "twice(f)",
];

/// A function whose result is what's wanted of it, and the call.
struct Case {
    function: String,
    call: String,
    wants: usize,
}

/// Case `n`, or `None` if there's no such program: what isn't `Copy` isn't
/// called twice.
fn case(n: usize, v: &Value, w: usize, h: usize, u: usize) -> Option<Case> {
    let (within, place) = WITHIN[w];
    // A list isn't `Copy`, nor is a box; and a closure that captured by
    // reference is, whatever it did.
    let copies = v.copy && !matches!(w, 3 | 4);
    if USES[u].starts_with("twice") && h != 0 && !copies {
        return None;
    }
    let read = |name: &str| {
        let at = format!("({})", place.replace('#', name));
        v.read.replace('@', &at)
    };
    let how = HOW[h].replace("$v", &read("v")).replace("$r", &read("r"));
    let generic = !v.items.is_empty();
    let make = match generic {
        true => "it.next().unwrap()",
        false => v.make,
    };
    let copy = if v.copy { " + Copy" } else { "" };
    let (params, given) = match generic {
        true => (
            format!(
                "<I: Iterator + Discard>(mut it: I) -> usize where I::Item: Read + Discard{copy}"
            ),
            v.items,
        ),
        false => ("() -> usize".to_string(), ""),
    };
    Some(Case {
        function: format!(
            "fn case{n}{params} {{\n    let v = {};\n    {how}\n    {}\n}}\n",
            within.replace('@', make),
            USES[u]
        ),
        call: format!("case{n}({given})"),
        wants: match USES[u].contains(" 3 ") || USES[u].contains("2 +") {
            true => 3,
            false => 7,
        },
    })
}

fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    let mut n = 0;
    for v in &VALUES {
        for w in 0..WITHIN.len() {
            for h in 0..HOW.len() {
                for u in 0..USES.len() {
                    n += 1;
                    out.extend(case(n, v, w, h, u));
                }
            }
        }
    }
    out
}

/// A program of `cases`, each of which it calls in turn.
fn program(cases: &[Case]) -> String {
    let mut src = ITEMS.to_string();
    for c in cases {
        src.push_str(&c.function);
    }
    src.push_str("\nfn main(os: std::Os) -> Result<(), std::io::Error> {\n");
    src.push_str("    let mut out = os.stdout;\n");
    for c in cases {
        src.push_str(&format!("    out.line({})?;\n", c.call));
    }
    src.push_str("    Ok(())\n}\n");
    src
}

/// What `src` prints interpreted, and compiled as program `name`.
fn run_both(name: &str, src: &str) -> Result<[String; 2], String> {
    let checked = t_lang::check_source(src);
    let program = (checked.result).map_err(|e| e.render_in(&checked.sources))?;
    let mut terminal = t_lang::interp::Captured::default();
    t_lang::interp::run(&program.lower(), &mut terminal).map_err(|e| e.message)?;
    let options = t_lang::cgen::Options {
        lines: false,
        target: t_lang::Target::Hosted,
        release: false,
    };
    let c = t_lang::build_c(Path::new("main.t"), src, &t_lang::no_files, options);
    let c = c.result.map_err(|e| e.message)?;
    let dir = std::env::temp_dir().join(format!("t-lang-captured-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join(name);
    crate::kept::keep_what_the_compiler_makes();
    t_lang::cgen::compile(&c, &exe, t_lang::Target::Hosted).map_err(String::from)?;
    let ran = std::process::Command::new(&exe).output().unwrap();
    let _ = std::fs::remove_file(&exe);
    if !ran.status.success() {
        return Err(String::from_utf8_lossy(&ran.stderr).to_string());
    }
    let text = |b: &[u8]| String::from_utf8_lossy(b).to_string();
    Ok([text(&terminal.out), text(&ran.stdout)])
}

/// What's wrong with `cases`, one program: if anything is, each half of
/// them is asked, down to the ones that are.
fn wrong(name: &str, cases: &[Case]) -> Vec<String> {
    let src = program(cases);
    let wants: String = cases.iter().map(|c| format!("{}\n", c.wants)).collect();
    let ran = catch_unwind(|| run_both(name, &src));
    match (ran, cases) {
        (Ok(Ok(out)), _) if out.iter().all(|o| *o == wants) => Vec::new(),
        (ran, [c]) => vec![format!("{}: {ran:?}", c.function)],
        (_, cases) => {
            let (a, b) = cases.split_at(cases.len() / 2);
            [wrong(name, a), wrong(name, b)].concat()
        }
    }
}

#[test]
fn a_closure_holds_what_its_captures_types_come_to() {
    let cases: Vec<Case> = cases().into_iter().step_by(ONE_IN).collect();
    let programs: Vec<(usize, &[Case])> = cases.chunks(50).enumerate().collect();
    let off = on_all_cores(&programs, |(i, cs)| wrong(&i.to_string(), cs)).concat();
    let shown = off[..off.len().min(5)].join("\n");
    let of = cases.len();
    assert!(off.is_empty(), "{} of {of} off:\n\n{shown}", off.len());
}
