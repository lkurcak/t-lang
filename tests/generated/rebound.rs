//! A generated family of programs that move or copy a value out of a
//! variable into one the walk keeps outside places, give the variable a new
//! value, and then read the one kept (retrospective 25): a box got from a
//! call or made, a struct holding a box, a box holding a struct that holds
//! one, a shared reference, a struct holding one; kept as a tuple's or a
//! struct's field, an array's element, a call's argument, an `if`'s
//! operand, a scrutinee, or a capture of a closure given to a call; the
//! variable given its new value in a block, in both arms of an `if`, or in
//! a loop.
//!
//! What's kept points to what it did, the old value: so each program prints
//! it, 5, under the interpreter's oracle; a function that needs it to be the
//! new value's, 3, is refused; and one that needs the old value's is
//! accepted wherever the walk follows what's kept (not an array's elements,
//! nor what a closure gives), and prints it.
//!
//! They're about what programs mean, the same on every platform, so they run
//! on Linux alone.

use std::panic::catch_unwind;

/// What's moved or copied out of `v`: its type, how it's made with `r`
/// as its `M`'s field, and how that field is read of it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    /// `boxed(r)`, a box a call gives, which says what's in it.
    BoxCall,
    /// `Box::new(M { r })`.
    BoxNew,
    /// `Held { b: Box::new(M { r }) }`, a struct holding a box.
    Held,
    /// `Box::new(Held { .. })`, a box holding a struct holding a box.
    Nested,
    /// `&five`, a shared reference, copied.
    Ref,
    /// `Pair { a: &five }`, a struct holding a shared reference.
    Pair,
}

impl Value {
    fn ty(self) -> &'static str {
        match self {
            Value::BoxCall | Value::BoxNew => "Box<M>",
            Value::Held => "Held",
            Value::Nested => "Box<Held>",
            Value::Ref => "&M",
            Value::Pair => "Pair",
        }
    }

    fn make(self, r: usize) -> String {
        let m = match r {
            5 => "&five",
            _ => "&three",
        };
        match self {
            Value::BoxCall => format!("boxed({r})"),
            Value::BoxNew => format!("Box::new(M {{ r: {r} }})"),
            Value::Held => format!("Held {{ b: Box::new(M {{ r: {r} }}) }}"),
            Value::Nested => format!("Box::new(Held {{ b: Box::new(M {{ r: {r} }}) }})"),
            Value::Ref => m.to_string(),
            Value::Pair => format!("Pair {{ a: {m} }}"),
        }
    }

    fn read(self) -> &'static str {
        match self {
            Value::BoxCall | Value::BoxNew | Value::Ref => ".r",
            Value::Held | Value::Nested => ".b.r",
            Value::Pair => ".a.r",
        }
    }
}

/// Where what's moved out of `v` is kept while `v` gets its new value,
/// `NEW` standing for the expression that gives it one and evaluates to a
/// `u8`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Holder {
    /// `(v, NEW).0`.
    Tuple,
    /// `Wrap { x: v, y: NEW }.x`.
    Struct,
    /// `[v, ..][0]`, with `NEW` in the second element.
    Array,
    /// `old(v, NEW)`, whose parameter says the field is 5.
    Arg,
    /// `match (v, NEW) { (c, _) => c }`.
    Scrutinee,
    /// `call(move || v.., NEW)`.
    Closure,
}

impl Holder {
    /// Does the walk follow what's kept, so that what's known of it is?
    fn followed(self) -> bool {
        !matches!(self, Holder::Array | Holder::Closure)
    }
}

/// How `v` gets its new value, in an expression of type `u8`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rebind {
    /// `{ v = ..; 0u8 }`.
    Block,
    /// `if c { v = ..; 0u8 } else { v = ..; 1u8 }`.
    If,
    /// `{ let mut i = 0u8; while i < 1 { v = ..; i = i + 1; } i }`.
    Loop,
}

const VALUES: [Value; 6] = [
    Value::BoxCall,
    Value::BoxNew,
    Value::Held,
    Value::Nested,
    Value::Ref,
    Value::Pair,
];
const HOLDERS: [Holder; 6] = [
    Holder::Tuple,
    Holder::Struct,
    Holder::Array,
    Holder::Arg,
    Holder::Scrutinee,
    Holder::Closure,
];
const REBINDS: [Rebind; 3] = [Rebind::Block, Rebind::If, Rebind::Loop];

const ITEMS: &str = "use alloc::boxed::Box;

#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

#[derive(Discard)]
struct Held { b: Box<M> }

#[derive(Discard)]
struct Pair<'a> { a: &'a M }

#[derive(Discard)]
struct Wrap<T> { x: T, y: u8 }

fn boxed(n: usize) -> { b: Box<M> | b.rows() == n } with alloc { Box::new(M { r: n }) }

fn call<F: FnOnce() -> usize>(f: F, _y: u8) -> usize { f() }

fn need(k: { k: usize | k == WANT }) -> usize with {} { k }

";

/// A program whose `get` keeps what's moved out of `v` as `holder` says,
/// while `v` gets a new value as `rebind` says, and gives what's read of
/// it to `need`, which takes only `want`, if there's a `want`.
fn program(value: Value, holder: Holder, rebind: Rebind, want: Option<usize>) -> String {
    let new = format!("v = {}", value.make(3));
    let renew = match rebind {
        Rebind::Block => format!("{{ {new}; 0u8 }}"),
        Rebind::If => format!("if c {{ {new}; 0u8 }} else {{ {new}; 1u8 }}"),
        Rebind::Loop => {
            format!("{{ let mut i = 0u8; while i < 1 {{ {new}; i = i + 1; }} i }}")
        }
    };
    let read = value.read();
    let ty = value.ty();
    let kept = match holder {
        Holder::Tuple => format!("(v, {renew}).0{read}"),
        Holder::Struct => format!("Wrap {{ x: v, y: {renew} }}.x{read}"),
        Holder::Array => format!("[v, {{ let _ = {renew}; {} }}][0]{read}", value.make(5)),
        Holder::Arg => format!("old(v, {renew})"),
        Holder::Scrutinee => format!("match (v, {renew}) {{ (c, _) => c{read} }}"),
        Holder::Closure => format!("call(move || v{read}, {renew})"),
    };
    let (items, k) = match want {
        Some(n) => (ITEMS.replace("WANT", &n.to_string()), "need(k)"),
        None => (ITEMS.replace("WANT", "k"), "k"),
    };
    format!(
        "{items}fn old(x: {{ x: {ty} | x{read} == 5 }}, _y: u8) -> {{ k: usize | k == 5 }} with {{}} {{ x{read} }}

fn get(c: bool) -> usize with {{alloc, panic}} {{
    let five = M {{ r: 5 }};
    let three = M {{ r: 3 }};
    let mut v: {ty} = {};
    let k = {kept};
    let _ = (&five, &three, c);
    {k}
}}

fn main(os: std::Os) -> Result<(), std::io::Error> with {{alloc, panic}} {{
    let mut out = os.stdout;
    out.line(&get(true))?;
    Ok(())
}}
",
        value.make(5)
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

/// Each case, with `need` given what's kept.
fn each(want: Option<usize>, mut ok: impl FnMut(Holder, &Verdict) -> bool) {
    let mut off = Vec::new();
    for value in VALUES {
        for holder in HOLDERS {
            for rebind in REBINDS {
                let src = program(value, holder, rebind, want);
                let got = verdict(&src);
                if !ok(holder, &got) {
                    let got = match got {
                        Verdict::Broke(why) => format!("broke: {why}"),
                        got => format!("{got:?}"),
                    };
                    off.push(format!("{value:?} × {holder:?} × {rebind:?}: {got}\n{src}"));
                }
            }
        }
    }
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}

/// What's kept is the value moved or copied out, whatever `v` holds after:
/// each program prints the old value's 5.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn rebound_keeps_the_old_value() {
    each(
        None,
        |_, got| matches!(got, Verdict::Ran(out) if out == "5"),
    );
}

/// Nothing's known of what's kept as the new value's: needing 3 is refused.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn rebound_is_not_the_new_value() {
    each(
        Some(3),
        |_, got| matches!(got, Verdict::Refused(e) if e.contains("can't prove `k == 3`")),
    );
}

/// What's known of what's kept is the old value's, where the walk follows
/// it: needing 5 is accepted there, and runs.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn rebound_knows_the_old_value() {
    each(Some(5), |holder, got| match got {
        Verdict::Ran(out) => out == "5",
        Verdict::Refused(e) => !holder.followed() && e.contains("can't prove `k == 5`"),
        Verdict::Broke(_) => false,
    });
}
