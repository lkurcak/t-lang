//! Lends framed by the types they write (docs/109-what-a-lend-keeps.md):
//! a method gives a `&mut` of each type its result can write (a `u8`, a
//! slice of them, a struct of them, a `usize`, a type parameter), to a
//! place other than what its postcondition names, and the caller writes
//! through it and then counts on what's named (a `usize` field, a `u8`
//! field, a field in a struct, a struct whole, measures reading a list's
//! length and a `u8`, a field of the type parameter). Each is accepted
//! exactly when what's named reads no place of the type written, nor one
//! in such a place, and then runs with the interpreter's oracle quiet.
//!
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone.

use std::panic::catch_unwind;

enum Verdict {
    Refused(String),
    Ran,
    Broke(String),
}

fn verdict(src: &str) -> Verdict {
    let checked = t_lang::check_source(src);
    let program = match checked.result {
        Ok(p) => p,
        Err(e) => return Verdict::Refused(e.render_in(&checked.sources)),
    };
    let lowered = program.lower();
    let run = catch_unwind(|| {
        let mut terminal = t_lang::interp::Captured::default();
        let _ = t_lang::interp::run(&lowered, &mut terminal);
    });
    match run {
        Ok(()) => Verdict::Ran,
        Err(panic) => {
            let why = (panic.downcast_ref::<String>().cloned())
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            Verdict::Broke(why)
        }
    }
}

/// What the result writes: `(label, its type, the method's body, what the
/// caller writes through it, `r`)`.
const WRITES: &[(&str, &str, &str, &str)] = &[
    ("u8", "&mut u8", "&mut self.c", "*r = 99;"),
    (
        "slice",
        "&mut [u8]",
        "self.l.as_mut_slice()",
        "if r.len() > 0 { r[0] = 99; }",
    ),
    ("pixel", "&mut Pixel", "&mut self.q", "r.r = 99;"),
    ("usize", "&mut usize", "&mut self.k", "*r = 99;"),
    ("param", "&mut T", "&mut self.u", "*r = 99;"),
];

/// What's named at return: `(label, the postcondition, what the caller
/// counts on after, the written labels it reads)`.
const NAMED: &[(&str, &str, &str, &[&str])] = &[
    (
        "n",
        "self.n == old(self.n)",
        "let v: { v: usize | v == 1 } = s.n;",
        &["usize"],
    ),
    (
        "b",
        "self.b == old(self.b)",
        "let v: { v: u8 | v == 3 } = s.b;",
        &["u8", "slice"],
    ),
    (
        "p_r",
        "self.p.r == old(self.p.r)",
        "let v: { v: u8 | v == 5 } = s.p.r;",
        &["u8", "slice", "pixel"],
    ),
    (
        "p",
        "self.p == old(self.p)",
        "let v: { v: u8 | v == 5 } = s.p.r;",
        &["u8", "slice", "pixel"],
    ),
    (
        "len",
        "self.len() == old(self.len())",
        "let v: { v: usize | v == 2 } = s.len();",
        &["usize"],
    ),
    (
        "mb",
        "self.mb() == old(self.mb())",
        "let v: { v: u8 | v == 3 } = s.mb();",
        &["u8", "slice"],
    ),
    (
        "t",
        "self.t == old(self.t)",
        "let v: { v: u8 | v == 7 } = s.t;",
        &["param"],
    ),
];

fn program(w: &(&str, &str, &str, &str), n: &(&str, &str, &str, &[&str])) -> String {
    let &(_, ty, body, write) = w;
    let &(_, post, check, _) = n;
    format!(
        "use alloc::list::List;

#[derive(Copy, Discard, Eq)]
struct Pixel {{ r: u8, g: u8 }}

#[derive(Discard where T: Discard)]
struct S<T> {{ n: usize, k: usize, b: u8, c: u8, p: Pixel, q: Pixel, l: List<u8>, t: T, u: T }}

impl<T> S<T> {{
    #[measure]
    fn len(&self) -> usize {{ self.l.len() }}

    #[measure]
    fn mb(&self) -> u8 {{ self.b }}

    fn get(&mut self) -> {ty} ensures {post} {{ {body} }}
}}

fn main() with alloc {{
    let mut s = S {{
        n: 1,
        k: 2,
        b: 3,
        c: 4,
        p: Pixel {{ r: 5, g: 6 }},
        q: Pixel {{ r: 5, g: 6 }},
        l: List::filled(2, 0),
        t: 7u8,
        u: 8u8,
    }};
    let r = s.get();
    {write}
    {check}
    let _ = v;
}}
"
    )
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn a_lend_is_framed_by_the_types_it_writes() {
    let mut off = Vec::new();
    let mut ran = 0;
    for w in WRITES {
        for n in NAMED {
            let src = program(w, n);
            let reads = n.3.contains(&w.0);
            let label = format!("{} writing {}", n.0, w.0);
            match verdict(&src) {
                Verdict::Ran if !reads => ran += 1,
                Verdict::Broke(why) => off.push(format!("{label}: broke: {why}\n{src}")),
                Verdict::Ran if reads => off.push(format!("{label}: accepted\n{src}")),
                Verdict::Refused(e) if !reads => off.push(format!("{label}: refused: {e}\n{src}")),
                Verdict::Refused(e) if !e.contains("can't name") => {
                    off.push(format!("{label}: refused for another reason: {e}\n{src}"))
                }
                _ => {}
            }
        }
    }
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
    let reading: usize = WRITES
        .iter()
        .map(|w| NAMED.iter().filter(|n| n.3.contains(&w.0)).count())
        .sum();
    assert_eq!(ran, WRITES.len() * NAMED.len() - reading);
}
