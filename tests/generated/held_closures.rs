//! A generated family of programs whose closures hold, take or give other
//! closures ("A closure in a closure", docs/06c-closures.md): a closure
//! `keep` borrows a box, by `&`, by `&mut` or through a reference it owns;
//! another value gets at it, holding it, borrowing it, holding a tuple or a
//! struct it's in, at two removes, given it as an argument, giving it as a
//! result, given it to give one that holds it, through a generic function,
//! behind an `impl Fn`, or made by a closure or a function from the
//! reference; and that value is called
//! while the box is there, or after it's gone. All of it is in `main`, or
//! in a closure that has lifetimes of its own. A closure that's given
//! `keep` is written after it, or before: then its captures, and its
//! lifetimes, are still worked out after `keep`'s, which they're worked out
//! from (L4 and L2).
//!
//! The oracle is the interpreter's: each program that calls it while the
//! box is there is accepted and prints what's in the box; each that calls
//! it after is refused, as something doesn't live long enough; none reads
//! freed memory, "type soundness violated". From 0.8.0 to 0.145.0 a
//! closure's type in another's fields or signature had no lifetimes, and
//! what a closure written in another needs of its lifetimes was asked of
//! the other's: 52 of the 68 that call it after were accepted. And to
//! 0.145.1 a closure's captures were worked out in the order closures are
//! written: each of the 24 with the closure that's given `keep` first
//! stopped `t`.
//!
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone.

use std::panic::catch_unwind;

/// What `keep` borrows of the box `s`, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Inner {
    /// `|| *s + 1`: by `&`.
    Shared,
    /// `|| { *s = *s + 1; *s }`: by `&mut`, so it's `FnMut`.
    Unique,
    /// `move || **r + 1`, of `let r = &s`: a reference, by value.
    Moved,
}

/// How `outer`, the value that's called, gets at `keep`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// `move || keep()`: it holds it.
    Held,
    /// `|| keep()`: it borrows it.
    Borrowed,
    /// `move || (pair.0)()`: it holds a tuple it's in.
    Tuple,
    /// `move || (w.f)()`: it holds a struct it's in, whose type argument
    /// `keep`'s type is.
    Struct,
    /// `move || mid()`, of `let mid = move || keep()`: at two removes.
    Twice,
    /// `id(keep)`, of `let id = |k| k`: a closure is given it, and gives it
    /// back.
    Taken,
    /// `give()`, of `let give = move || keep`: a closure that holds it
    /// gives it.
    Given,
    /// `hold(move || keep())`: a closure that holds it, through a generic
    /// function whose type argument its type is.
    Generic,
    /// `wrap(keep)`: held by a closure of a generic function, behind an
    /// `impl FnMut`.
    Opaque,
    /// `held()`, of `let held = wrap(keep)` and `let wrap = |k| move || k`:
    /// a closure given it gives one that holds it, which gives it. What
    /// the one inside needs of its lifetimes, its body's closure asks.
    Passed,
    /// `curry(&s)`, of `let curry = |x: &Box<u64>| move || **x + 1`: a
    /// closure gives one that holds its argument. No `keep`.
    Curried,
    /// `make(&s)`: a function makes `keep` of its argument, and returns a
    /// closure that holds it.
    Returned,
}

/// Where it all is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    /// In `main`.
    Main,
    /// In a closure that borrows two variables, so its type has two
    /// lifetimes of its own, beside which its body's closures' are checked.
    Closure,
}

const INNERS: [Inner; 3] = [Inner::Shared, Inner::Unique, Inner::Moved];

const WAYS: [Way; 12] = [
    Way::Held,
    Way::Borrowed,
    Way::Tuple,
    Way::Struct,
    Way::Twice,
    Way::Taken,
    Way::Given,
    Way::Passed,
    Way::Generic,
    Way::Opaque,
    Way::Curried,
    Way::Returned,
];

/// What each way needs declared.
const STRUCT: &str = "#[derive(Discard)]\nstruct W<F> { f: F }\n\n";

const HOLD: &str = "fn hold<G: FnMut() -> u64 + Discard>(g: G) -> G { g }\n\n";

const WRAP: &str = "\
fn wrap<F: FnMut() -> u64 + Discard>(mut f: F) -> impl FnMut() -> u64 + Discard { move || f() }

";

const MAKE: &str = "\
fn make(s: &Box<u64>) -> impl Fn() -> u64 + Discard {
    let keep = || **s + 1;
    move || keep()
}

";

/// Its `keep` owns the `&mut`: one that borrowed `s`, the parameter, would
/// borrow what's gone when `make` returns.
const MAKE_MUT: &str = "\
fn make(s: &mut Box<u64>) -> impl FnMut() -> u64 + Discard {
    let mut keep = move || { **s = **s + 1; **s };
    move || keep()
}

";

/// Is there such a program? A way that makes its own closure of the
/// reference has no `keep` to own one; and only a closure that's given
/// `keep` can be written before it, `early`.
fn exists(inner: Inner, way: Way, early: bool) -> bool {
    !(inner == Inner::Moved && matches!(way, Way::Curried | Way::Returned))
        && (!early || matches!(way, Way::Taken | Way::Passed))
}

/// A program whose `outer` gets at a closure that borrows `s` as `inner`
/// says, the way `way` says, and is called while `s` is there, or, if it
/// `lies`, after; all of it in `place`. If it's `early`, the closure that's
/// given `keep` is written before it.
fn program(inner: Inner, way: Way, place: Place, early: bool, lies: bool) -> String {
    let keep = match inner {
        Inner::Shared => "let mut keep = || *s + 1;",
        Inner::Unique => "let mut keep = || { *s = *s + 1; *s };",
        Inner::Moved => "let r = &s;\n            let mut keep = move || **r + 1;",
    };
    let unique = inner == Inner::Unique;
    let (items, keep, mut outer) = match way {
        Way::Held => ("", keep, "outer = move || keep();"),
        Way::Borrowed => ("", keep, "outer = || keep();"),
        Way::Tuple => (
            "",
            keep,
            "let mut pair = (keep, 0u64);\n            outer = move || (pair.0)() + pair.1;",
        ),
        Way::Struct => (
            STRUCT,
            keep,
            "let mut w = W { f: keep };\n            outer = move || (w.f)();",
        ),
        Way::Twice => (
            "",
            keep,
            "let mut mid = move || keep();\n            outer = move || mid();",
        ),
        Way::Taken => ("", keep, "let id = |k| k;\n            outer = id(keep);"),
        Way::Given => (
            "",
            keep,
            "let give = move || keep;\n            outer = give();",
        ),
        Way::Passed => (
            "",
            keep,
            "let wrap = |k| move || k;\n            let held = wrap(keep);\n            outer = held();",
        ),
        Way::Generic => (HOLD, keep, "outer = hold(move || keep());"),
        Way::Opaque => (WRAP, keep, "outer = wrap(keep);"),
        Way::Curried if unique => (
            "",
            "",
            "let curry = |x: &mut Box<u64>| move || { **x = **x + 1; **x };\n            \
             outer = curry(&mut s);",
        ),
        Way::Curried => (
            "",
            "",
            "let curry = |x: &Box<u64>| move || **x + 1;\n            outer = curry(&s);",
        ),
        Way::Returned if unique => (MAKE_MUT, "", "outer = make(&mut s);"),
        Way::Returned => (MAKE, "", "outer = make(&s);"),
    };
    // What's given `keep` is the first line of `outer`.
    let mut first = "";
    if early {
        (first, outer) = outer.split_once("\n            ").expect("two lines");
    }
    let (within, last) = if lies {
        ("0u64", "outer() + within")
    } else {
        ("outer()", "within")
    };
    let (open, close) = match place {
        Place::Main => ("let got = {", "};"),
        Place::Closure => (
            "let (a, b) = (1u8, 2u8);\n    let whole = || {\n        let _ = (a, b);",
            "};\n    let got = whole();",
        ),
    };
    format!(
        "use alloc::boxed::Box;\n\n{items}\
         fn main(os: std::Os) -> Result<(), std::io::Error> {{\n    \
         let mut out = os.stdout;\n    \
         {open}\n        \
         let mut outer;\n        \
         let within;\n        \
         {{\n            \
         let mut s = Box::new(41u64);\n            \
         {first}\n            \
         {keep}\n            \
         {outer}\n            \
         within = {within};\n        \
         }}\n        \
         {last}\n    \
         {close}\n    \
         out.line(&got)?;\n    \
         Ok(())\n\
         }}\n"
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
        String::from_utf8(terminal.out).unwrap()
    });
    match run {
        Ok(out) => Verdict::Ran(out),
        Err(panic) => {
            let why = (panic.downcast_ref::<String>().cloned())
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            Verdict::Broke(why)
        }
    }
}

/// Each program that calls the closure while what it borrows is there is
/// accepted, and prints it; each that calls it after is refused, as what's
/// borrowed doesn't live long enough; none reads freed memory.
#[test]
fn closures_borrow_what_their_closures_do() {
    let mut off = Vec::new();
    for inner in INNERS {
        for way in WAYS {
            for (place, early, lies) in [Place::Main, Place::Closure]
                .into_iter()
                .flat_map(|p| [false, true].map(|e| (p, e)))
                .flat_map(|(p, e)| [false, true].map(|l| (p, e, l)))
            {
                if !exists(inner, way, early) {
                    continue;
                }
                let src = program(inner, way, place, early, lies);
                let label =
                    format!("{inner:?} × {way:?} × {place:?}, early: {early}, lies: {lies}");
                match (lies, verdict(&src)) {
                    (_, Verdict::Broke(why)) => off.push(format!("{label}: broke: {why}\n{src}")),
                    (false, Verdict::Ran(out)) if out == "42\n" => {}
                    (true, Verdict::Refused(e)) if e.contains("doesn't live long enough") => {}
                    (_, got) => off.push(format!("{label}: {got:?}\n{src}")),
                }
            }
        }
    }
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}
