//! A generated family of programs that read a measure of what a call's
//! shared reference or box points to (docs/116-reference-results.md): each
//! way of getting it (a function, a method, `unwrap` of an `Option` whose
//! type argument says it, a `match` of one, a struct's field, a generic
//! function given it, a box, a box in a struct, a box in an `Option`),
//! read each way (straight from the call, after `let`, given to a function
//! whose parameter's refinement needs it, as a field, in a closure).
//!
//! Each program's function says its result is the layer's `inputs()`,
//! which is what the call said of what it gave: every one is accepted and
//! prints 3, and the interpreter's oracle checks that none breaks a
//! refinement. And with a write between, through a box kept in a variable,
//! each is refused, as what was said is of the value before.
//!
//! They're about what programs mean, the same on every platform, so they run
//! on Linux alone.

use std::panic::catch_unwind;

/// How what's behind the reference is got: the expression that gives the
/// reference or box, the expression after it that gets to the `M` from
/// what's kept, and whether it's a box, which a write can change.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Base {
    /// `free(l)`.
    Fn,
    /// `l.weights()`.
    Method,
    /// `l.first().unwrap()`.
    Unwrap,
    /// `pick(l)`, a `match` of `l.first()`.
    Match,
    /// `pair(l).a`, a struct a call gives by value, holding a reference.
    Field,
    /// `id(l.weights())`, a generic function given it.
    Generic,
    /// `boxed(l)`, a `Box<M>`.
    Boxed,
    /// `held(l).b`, a box in a struct.
    Held,
    /// `some_box(l).unwrap()`, a box in an `Option`.
    SomeBox,
}

impl Base {
    fn expr(self) -> &'static str {
        match self {
            Base::Fn => "free(l)",
            Base::Method => "l.weights()",
            Base::Unwrap => "l.first().unwrap()",
            Base::Match => "pick(l)",
            Base::Field => "pair(l).a",
            Base::Generic => "id(l.weights())",
            Base::Boxed => "boxed(l)",
            Base::Held => "held(l).b",
            Base::SomeBox => "some_box(l).unwrap()",
        }
    }

    fn boxed(self) -> bool {
        matches!(self, Base::Boxed | Base::Held | Base::SomeBox)
    }
}

/// How the `M` is read.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Read {
    /// `E.rows()`.
    Direct,
    /// `let w = E; w.rows()`.
    Named,
    /// `need(l, E)`, or of a box `need(l, &*E)`, whose parameter says it.
    Given,
    /// `E.r`, the field the measure reads.
    Field,
    /// `let w = E; let f = || w.rows(); f()`.
    Closure,
}

const BASES: [Base; 9] = [
    Base::Fn,
    Base::Method,
    Base::Unwrap,
    Base::Match,
    Base::Field,
    Base::Generic,
    Base::Boxed,
    Base::Held,
    Base::SomeBox,
];
const READS: [Read; 5] = [
    Read::Direct,
    Read::Named,
    Read::Given,
    Read::Field,
    Read::Closure,
];

const ITEMS: &str = "use alloc::boxed::Box;

#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

#[derive(Discard)]
struct L { w: M }

impl L {
    #[measure]
    fn inputs(&self) -> usize { self.w.r }

    fn weights(&self) -> { w: &M | w.rows() == self.inputs() } with {} { &self.w }

    fn first(&self) -> Option<{ w: &M | w.rows() == self.inputs() }> with {} { Some(&self.w) }
}

#[derive(Discard)]
struct Pair<'a> { a: &'a M }

#[derive(Discard)]
struct Held { b: Box<M> }

fn free(l: &L) -> { w: &M | w.rows() == l.inputs() } with {} { &l.w }

fn pick(l: &L) -> { w: &M | w.rows() == l.inputs() } with {} {
    match l.first() {
        Some(w) => w,
        None => free(l),
    }
}

fn pair(l: &L) -> { p: Pair | p.a.rows() == l.inputs() } with {} { Pair { a: &l.w } }

fn id<T>(x: T) -> T with {} { x }

fn boxed(l: &L) -> { b: Box<M> | b.rows() == l.inputs() } with alloc { Box::new(M { r: l.w.r }) }

fn held(l: &L) -> { h: Held | h.b.rows() == l.inputs() } with alloc {
    Held { b: Box::new(M { r: l.w.r }) }
}

fn some_box(l: &L) -> Option<{ b: Box<M> | b.rows() == l.inputs() }> with alloc {
    Some(Box::new(M { r: l.w.r }))
}

fn need(l: &L, w: { w: &M | w.rows() == l.inputs() }) -> { k: usize | k == l.inputs() } with {} {
    w.rows()
}

";

/// A program whose `get` reads what `base` gives as `read` says, with
/// `between` after it's kept in a variable, if it is.
fn program(base: Base, read: Read, between: &str) -> String {
    let e = base.expr();
    let body = match read {
        Read::Direct => format!("{e}.rows()"),
        Read::Named => format!("let mut w = {e};\n    {between}\n    w.rows()"),
        Read::Given if base.boxed() => format!("need(l, &*{e})"),
        Read::Given => format!("need(l, {e})"),
        Read::Field => format!("{e}.r"),
        Read::Closure => {
            format!("let mut w = {e};\n    {between}\n    let f = || w.rows();\n    f()")
        }
    };
    // A `&M` kept in a variable needs no `mut`, which a box written
    // through does.
    let body = match base.boxed() {
        true => body,
        false => body.replace("let mut w", "let w"),
    };
    format!(
        "{ITEMS}fn get(l: &L) -> {{ n: usize | n == l.inputs() }} with {{alloc, panic}} {{
    {body}
}}

fn main(os: std::Os) -> Result<(), std::io::Error> with {{alloc, panic}} {{
    let mut out = os.stdout;
    let l = L {{ w: M {{ r: 3 }} }};
    out.line(&get(&l))?;
    Ok(())
}}
"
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

/// What the call said is known however the reference is got and read:
/// each program is accepted and prints 3.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn reference_results_are_known() {
    let mut off = Vec::new();
    for base in BASES {
        for read in READS {
            let src = program(base, read, "");
            match verdict(&src) {
                Verdict::Ran(out) if out == "3" => {}
                Verdict::Broke(why) => {
                    off.push(format!("{base:?} × {read:?}: broke: {why}\n{src}"))
                }
                got => off.push(format!("{base:?} × {read:?}: {got:?}\n{src}")),
            }
        }
    }
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}

/// A box kept in a variable and written through, or lent `&mut`, after the
/// call: what it said is of the value before, so each is refused, though
/// the same program without the write is accepted (above).
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn reference_results_forget_boxes_written() {
    let mut off = Vec::new();
    for base in BASES.into_iter().filter(|b| b.boxed()) {
        for read in [Read::Named, Read::Closure] {
            for between in ["w.r = 4;", "bump(&mut w);", "let m = &mut w; m.r = 4;"] {
                let src = program(base, read, between).replace(
                    "fn need(",
                    "fn bump(b: &mut Box<M>) with {} { b.r = 4; }\n\nfn need(",
                );
                match verdict(&src) {
                    Verdict::Refused(e) if e.contains("can't prove `n == l.inputs()`") => {}
                    got => off.push(format!("{base:?} × {read:?} × `{between}`: {got:?}\n{src}")),
                }
            }
        }
    }
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}
