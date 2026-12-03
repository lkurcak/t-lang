//! A generated family of programs that use a field of what a call gives a
//! reference to (docs/115-places-through-calls.md): each way of getting
//! the reference (a function, a method, `unwrap` of an `Option`, a `&mut`
//! to a box, a field after it), written each way the place can be
//! (`get(&mut p).a`, `(*get(&mut p)).a`, and `m.a` after `let m =
//! get(&mut p);`), and used each way a place can be (assigned, `+=`,
//! borrowed `&mut` by a `let`, lent to a call, a method's `&mut self`,
//! matched by reference, borrowed `&` by a `let`).
//!
//! The three ways of writing it mean the same: each program prints what
//! the use leaves in the variable the call was given, the same for each.
//! And with a field whose refinement says it's below 5, each writes what's
//! declared there: 3 is accepted, 7 refused, whichever way it's written;
//! the interpreter's oracle checks that none breaks a refinement.
//!
//! They're about what programs mean, the same on every platform, so they run
//! on Linux alone.

use std::panic::catch_unwind;

/// How the reference to a `P` is got: a call, and the `*`s and fields
/// from what it gives to the `P`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Base {
    /// `get(&mut p)`.
    Fn,
    /// `p.me()`.
    Method,
    /// `Some(&mut p).unwrap()`.
    Unwrap,
    /// `boxed(&mut p)`, a `&mut Box<P>`: two `*`s to the `P`.
    Boxed,
    /// `outer(&mut o)`, a `&mut O`, and the `P` in it, `.p`.
    Nested,
}

impl Base {
    /// The variable, the call, how many `*`s, and the fields after them.
    fn parts(self) -> (&'static str, &'static str, usize, &'static str) {
        match self {
            Base::Fn => (
                "let mut p = P { a: 1, k: 1, c: C { n: 1 } };",
                "get(&mut p)",
                1,
                "",
            ),
            Base::Method => (
                "let mut p = P { a: 1, k: 1, c: C { n: 1 } };",
                "p.me()",
                1,
                "",
            ),
            Base::Unwrap => (
                "let mut p = P { a: 1, k: 1, c: C { n: 1 } };",
                "Some(&mut p).unwrap()",
                1,
                "",
            ),
            Base::Boxed => (
                "let mut p = Box::new(P { a: 1, k: 1, c: C { n: 1 } });",
                "boxed(&mut p)",
                2,
                "",
            ),
            Base::Nested => (
                "let mut o = O { p: P { a: 1, k: 1, c: C { n: 1 } } };",
                "outer(&mut o)",
                1,
                ".p",
            ),
        }
    }

    /// The `P`, as the variable has it, to print after.
    fn shown(self) -> &'static str {
        match self {
            Base::Nested => "o.p",
            _ => "p",
        }
    }
}

/// How the place is written.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    /// `get(&mut p).a`: through the reference, as a field of a variable
    /// that's one is.
    Auto,
    /// `(*get(&mut p)).a`.
    Explicit,
    /// `m.a`, after `let m = get(&mut p);`.
    Named,
}

/// What's done to the place.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Use {
    /// `Y.a = v;`
    Assign,
    /// `Y.k += v;`
    Compound,
    /// `let r = &mut Y.a; *r = v;`
    LetMut,
    /// `set(&mut Y.a, v);`, whose parameter says what `a`'s type does.
    Arg,
    /// `set_plain(&mut Y.a, v);`, whose parameter is a `&mut u8`.
    ArgPlain,
    /// `Y.c.put(v);`, a method that takes `&mut self`.
    Method,
    /// `match &mut Y.a { r => *r = v }`
    Match,
    /// `let r = &Y.k;`, read.
    Shared,
}

impl Use {
    /// Does it write `a`, whose refinement the second test varies?
    fn writes_a(self) -> bool {
        matches!(
            self,
            Use::Assign | Use::LetMut | Use::Arg | Use::ArgPlain | Use::Match
        )
    }

    /// What it leaves in `a`, `k` and `c.n`, all 1 before, and what it
    /// read, if it reads.
    fn expect(self, v: u8) -> String {
        match self {
            Use::Assign | Use::LetMut | Use::Arg | Use::ArgPlain | Use::Match => {
                format!("{v} 1 1")
            }
            Use::Compound => format!("1 {} 1", 1 + v),
            Use::Method => format!("1 1 {v}"),
            Use::Shared => "1\n1 1 1".to_string(),
        }
    }
}

const BASES: [Base; 5] = [
    Base::Fn,
    Base::Method,
    Base::Unwrap,
    Base::Boxed,
    Base::Nested,
];
const FORMS: [Form; 3] = [Form::Auto, Form::Explicit, Form::Named];
const USES: [Use; 8] = [
    Use::Assign,
    Use::Compound,
    Use::LetMut,
    Use::Arg,
    Use::ArgPlain,
    Use::Method,
    Use::Match,
    Use::Shared,
];

/// The items, with `a`'s type `a`.
fn items(a: &str) -> String {
    format!(
        "use alloc::boxed::Box;

#[derive(Discard)]
struct C {{ n: u8 }}

impl C {{
    fn put(&mut self, v: u8) with {{}} {{ self.n = v; }}
}}

#[derive(Discard)]
struct P {{ a: {a}, k: u8, c: C }}

impl P {{
    fn me(&mut self) -> &mut P with {{}} {{ self }}
}}

#[derive(Discard)]
struct O {{ p: P }}

fn get(p: &mut P) -> &mut P with {{}} {{ p }}

fn outer(o: &mut O) -> &mut O with {{}} {{ o }}

fn boxed(b: &mut Box<P>) -> &mut Box<P> with {{}} {{ b }}

fn set(x: &mut {a}, v: {a}) with {{}} {{ *x = v; }}

fn set_plain(x: &mut u8, v: u8) with {{}} {{ *x = v; }}

"
    )
}

/// A program that uses `a`, of type `a`, `use` does with `v`, at the place
/// `base` gives written as `form` says, and prints what's left.
fn program(a: &str, base: Base, form: Form, what: Use, v: u8) -> String {
    let (setup, call, stars, rest) = base.parts();
    let (named, y) = match form {
        Form::Auto => (String::new(), format!("{call}{rest}")),
        Form::Explicit => (
            String::new(),
            format!("({}{call}){rest}", "*".repeat(stars)),
        ),
        Form::Named => (format!("\n    let m = {call};"), format!("m{rest}")),
    };
    let code = match what {
        Use::Assign => format!("{y}.a = {v};"),
        Use::Compound => format!("{y}.k += {v};"),
        Use::LetMut => format!("let r = &mut {y}.a;\n    *r = {v};"),
        Use::Arg => format!("set(&mut {y}.a, {v});"),
        Use::ArgPlain => format!("set_plain(&mut {y}.a, {v});"),
        Use::Method => format!("{y}.c.put({v});"),
        Use::Match => format!("match &mut {y}.a {{\n        r => *r = {v},\n    }}"),
        Use::Shared => format!("let r = &{y}.k;\n    out.line(r)?;"),
    };
    let s = base.shown();
    format!(
        "{items}fn main(os: std::Os) -> Result<(), std::io::Error> with {{alloc, panic}} {{
    let mut out = os.stdout;
    {setup}{named}
    {code}
    out.line(&f\"{{{s}.a}} {{{s}.k}} {{{s}.c.n}}\")?;
    Ok(())
}}
",
        items = items(a)
    )
}

#[derive(Debug)]
enum Verdict {
    Refused(String),
    Ran(String),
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
        terminal.out
    });
    match run {
        Ok(out) => Verdict::Ran(String::from_utf8_lossy(&out).trim_end().to_string()),
        Err(panic) => {
            let why = (panic.downcast_ref::<String>().cloned())
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            Verdict::Broke(why)
        }
    }
}

/// Each way of writing the place means it: every program is accepted and
/// prints what its use leaves in the variable the call was given.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn places_through_calls_mean_the_same() {
    let mut off = Vec::new();
    for base in BASES {
        for what in USES {
            for form in FORMS {
                let src = program("u8", base, form, what, 3);
                let label = format!("{base:?} × {what:?} × {form:?}");
                match verdict(&src) {
                    Verdict::Ran(out) if out == what.expect(3) => {}
                    got => off.push(format!(
                        "{label}: {got:?}, want {:?}\n{src}",
                        what.expect(3)
                    )),
                }
            }
        }
    }
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}

/// Each way of writing the place writes what's declared there: with `a`
/// below 5, a 3 is accepted and a 7 refused, whichever way it's written;
/// and lent to a `&mut u8`, which says nothing of what's written, either
/// is refused, as nothing after the call says what it left.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn places_through_calls_keep_refinements() {
    let mut off = Vec::new();
    for base in BASES {
        for what in USES {
            for form in FORMS {
                let values: &[u8] = if what.writes_a() { &[3, 7] } else { &[3] };
                for &v in values {
                    let src = program("{ a: u8 | a < 5 }", base, form, what, v);
                    let label = format!("{base:?} × {what:?} × {form:?}, {v}");
                    let keeps = v < 5 && what != Use::ArgPlain;
                    match (keeps, verdict(&src)) {
                        (_, Verdict::Broke(why)) => {
                            off.push(format!("{label}: broke: {why}\n{src}"))
                        }
                        (true, Verdict::Ran(out)) if out == what.expect(v) => {}
                        (false, Verdict::Refused(e)) if e.contains("can't prove `a < 5`") => {}
                        (_, got) => off.push(format!("{label}: {got:?}\n{src}")),
                    }
                }
            }
        }
    }
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}
