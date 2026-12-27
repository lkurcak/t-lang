//! A generated family that asks each of the checker's rules about a value
//! of the value alone, and then of the value in each thing that holds it as
//! it is: a tuple, on either side, an array, a struct and an `Option`, and
//! one of these in another. A tuple is the struct of its fields, and an
//! array is its values (lemma T1 of docs/58-tuples.md, docs/22-arrays.md),
//! so whatever's so of the value alone is so of it there. Each rule has an
//! honest program, which is accepted, runs and prints what it should, and a
//! lying one, which is refused for the rule's reason, whatever holds the
//! value.
//!
//! Arrays came in step 22 and tuples in step 58, each to a checker with a
//! hundred walks over types, and five forgot one or both: an array of
//! values whose `discard` reads what they borrow could outlive it, from
//! 0.35.0 to 0.152.1. A new kind of type that holds values is another
//! `One` here, and a new rule about a value another `Rule`.
//!
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone.

use crate::cores::on_all_cores;

/// Something with a value in it, as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum One {
    /// `(x, 0)`
    First,
    /// `(0, x)`
    Second,
    /// `[x]`
    Array,
    /// `Held { it: x }`
    Struct,
    /// `Some(x)`
    Option,
}

use One::*;

/// What a value is in, the outermost first: none, of a value alone.
type Holder = &'static [One];

const HOLDERS: [Holder; 14] = [
    &[],
    &[First],
    &[Second],
    &[Array],
    &[Struct],
    &[Option],
    &[First, Array],
    &[Second, Struct],
    &[Array, Second],
    &[Array, Array],
    &[Array, Option],
    &[Struct, Array],
    &[Option, First],
    &[Option, Array],
];

impl One {
    fn ty(self, t: &str) -> String {
        match self {
            First => format!("({t}, u8)"),
            Second => format!("(u8, {t})"),
            Array => format!("[{t}; 1]"),
            Struct => format!("Held<{t}>"),
            Option => format!("Option<{t}>"),
        }
    }

    fn value(self, v: &str) -> String {
        match self {
            First => format!("({v}, 0u8)"),
            Second => format!("(0u8, {v})"),
            Array => format!("[{v}]"),
            Struct => format!("Held {{ it: {v} }}"),
            Option => format!("Some({v})"),
        }
    }

    fn pat(self, p: &str) -> String {
        match self {
            First => format!("({p}, _)"),
            Second => format!("(_, {p})"),
            Array | Struct | Option => self.value(p),
        }
    }
}

/// `x`, in each of what `h` says, by `one`.
fn wrap(h: Holder, x: &str, one: fn(One, &str) -> String) -> String {
    h.iter().rev().fold(x.to_string(), |x, o| one(*o, &x))
}

/// Rule `src`'s program with each `@ty(T)`, `@val(v)` and `@pat(p)` in it
/// the type, value and pattern of what `h` has it in, and `@else(a)` the
/// arms, of value `a`, for what's there where that has none.
fn fill(src: &str, h: Holder) -> String {
    let mut src = src.to_string();
    // The last first, so what's inside another is filled before it.
    while let Some(at) = src.rfind('@') {
        let open = at + src[at..].find('(').expect("`@what(`");
        let mut depth = 0;
        let len = src[open..].find(|c| {
            depth += (c == '(') as i32 - (c == ')') as i32;
            depth == 0
        });
        let close = open + len.expect("a `)`");
        let inside = &src[open + 1..close];
        let filled = match &src[at + 1..open] {
            "ty" => wrap(h, inside, One::ty),
            "val" => wrap(h, inside, One::value),
            "pat" => wrap(h, inside, One::pat),
            "else" => (0..h.len())
                .filter(|&i| h[i] == Option)
                .map(|i| format!("{} => {inside}, ", wrap(&h[..i], "None", One::pat)))
                .collect(),
            what => panic!("`@{what}`"),
        };
        src.replace_range(at..=close, &filled);
    }
    src
}

/// A rule of the checker's, about a value.
struct Rule {
    name: &'static str,
    /// What both its programs have.
    items: &'static str,
    /// The body of a `main` that's accepted, and prints `7`.
    honest: &'static str,
    /// And of one that isn't.
    lying: &'static str,
    /// What that's told.
    says: &'static str,
    /// Items only one of them has.
    honest_items: &'static str,
    lying_items: &'static str,
}

const RULE: Rule = Rule {
    name: "",
    items: "",
    honest: "out.line(&7u8)?;",
    lying: "",
    says: "",
    honest_items: "",
    lying_items: "",
};

/// A value whose `discard` reads what it borrows, and prints it.
const PEEK: &str = "\
struct Peek<'a> { r: &'a i64, out: &'a Cell<i64> }
impl<'a> Discard for Peek<'a> {
    fn discard(self) with {} { self.out.set(*self.r); }
}
";

/// A value that must be used up, one that's moved, and one that's copied.
const TICKET: &str = "struct Ticket { n: u8 }\n";
const OWN: &str = "#[derive(Discard)]\nstruct Own { n: u8 }\n";
const COPIED: &str = "#[derive(Copy, Discard)]\nstruct Copied { n: u8 }\n";

const RULES: &[Rule] = &[
    Rule {
        name: "there's none where there's no value of its type",
        honest: "let r: Result<u8, @ty(!)> = Ok(7);
    match r { Ok(n) => out.line(&n)?, Err(e) => match e { @else({}) }, }",
        lying: "let r: Result<u8, @ty(u8)> = Ok(7);
    match r { Ok(n) => out.line(&n)?, Err(e) => match e { @else({}) }, }",
        says: "not covered",
        ..RULE
    },
    // Lemma D1 of docs/20-destructors.md.
    Rule {
        name: "a drop reads what its value borrows",
        items: PEEK,
        honest: "let seen = Cell::new(0);
    {
        let x = 7i64;
        let _p = @val(Peek { r: &x, out: &seen });
    }
    out.line(&seen.get())?;",
        lying: "let seen = Cell::new(0);
    let _p;
    {
        let x = 7i64;
        _p = @val(Peek { r: &x, out: &seen });
    }",
        says: "`x` doesn't live long enough",
        ..RULE
    },
    Rule {
        name: "so does writing over it",
        items: PEEK,
        honest: "let seen = Cell::new(0);
    let (x, y) = (7, 0);
    let mut p = @val(Peek { r: &x, out: &seen });
    p = @val(Peek { r: &y, out: &seen });
    out.line(&seen.get())?;",
        lying: "let seen = Cell::new(0);
    let y = 7;
    let mut p;
    {
        let x = 0;
        p = @val(Peek { r: &x, out: &seen });
    }
    p = @val(Peek { r: &y, out: &seen });",
        says: "`x` doesn't live long enough",
        ..RULE
    },
    Rule {
        name: "and dropping a closure that holds it",
        items: PEEK,
        honest: "let seen = Cell::new(0);
    {
        let x = 7;
        let p = @val(Peek { r: &x, out: &seen });
        let _f = move || { let _ = &p; };
    }
    out.line(&seen.get())?;",
        lying: "let seen = Cell::new(0);
    let _f;
    {
        let x = 7;
        let p = @val(Peek { r: &x, out: &seen });
        _f = move || { let _ = &p; };
    }",
        says: "`x` doesn't live long enough",
        ..RULE
    },
    // Lemma A9 of docs/68-fail-closed.md.
    Rule {
        name: "what a drop may write",
        items: "struct W<'a, T> { r: &'a mut T }\n",
        honest_items: "impl<'a, T> Discard for W<'a, T> { fn discard(self) with {} {} }\n",
        lying_items: "impl<'a> Discard for W<'a, u8> {
    fn discard(self) with {} { *self.r = 9; }
}
",
        honest: "let mut l: [{ n: u8 | n < 9 }; 1] = [7];
    { let _w = @val(W { r: &mut l[0] }); }
    out.line(&l[0])?;",
        lying: "let mut l: [{ n: u8 | n < 9 }; 1] = [7];
    { let _w = @val(W { r: &mut l[0] }); }
    out.line(&l[0])?;",
        says: "`W<u8>`'s `discard` can change a value of it",
    },
    Rule {
        name: "a type has an end",
        honest_items: "struct A { x: @ty(Box<A>) }\n",
        lying_items: "struct A { x: @ty(A) }\n",
        says: "`A` contains itself, so it would have infinite size",
        ..RULE
    },
    Rule {
        name: "by what an impl says of it too",
        items: "trait Tr { type Out; }\nstruct S<T: Tr> { x: <T as Tr>::Out }\n",
        honest_items: "impl Tr for u8 { type Out = @ty(Box<S<u8>>); }\n",
        lying_items: "impl Tr for u8 { type Out = @ty(S<u8>); }\n",
        says: "contains itself through `<u8 as Tr>::Out`",
        ..RULE
    },
    Rule {
        name: "a lifetime in an impl's header",
        items: "trait Keep { type Out; fn keep(self) -> Self::Out with {}; }
impl<'a> Keep for @ty(&'a i64) {
    type Out = Option<&'a i64>;
    fn keep(self) -> Option<&'a i64> with {} { match self { @pat(r) => Some(r), @else(None) } }
}
fn kept_of<K: Keep>(k: K) -> K::Out { k.keep() }
",
        honest: "let x = 7i64;
    let kept;
    { kept = kept_of(@val(&x)); }
    if let Some(r) = kept { out.line(r)?; }",
        lying: "let kept;
    { let x = 7i64; kept = kept_of(@val(&x)); }
    if let Some(r) = kept { out.line(r)?; }",
        says: "`x` doesn't live long enough",
        ..RULE
    },
    Rule {
        name: "each side of a `|` uses it up",
        items: TICKET,
        honest: "match (@val(Ticket { n: 7 })) {
        @pat(Ticket { n: 0 }) | @pat(Ticket { n: _ }) => out.line(&7u8)?,
        @else({})
    }",
        lying: "match (@val(Ticket { n: 7 })) {
        @pat(Ticket { n: 0 }) | @pat(_) => out.line(&7u8)?,
        @else({})
    }",
        says: "Ticket",
        ..RULE
    },
    Rule {
        name: "a side of a `|` that takes it apart skips its `discard`",
        items: "struct Guard<'a> { ran: &'a Cell<u8>, n: u8 }
impl Discard for Guard<'_> {
    fn discard(self) with {} { let Guard { ran, n: _ } = self; ran.set(1); }
}
",
        honest: "let ran = Cell::new(7);
    match (@val(Guard { ran: &ran, n: 1 })) {
        @pat(Guard { ran: _, n: 0 }) | @pat(Guard { ran: _, n: _ }) => {},
        @else({})
    }
    out.line(&ran.get())?;",
        lying: "let ran = Cell::new(7);
    let g = @val(Guard { ran: &ran, n: 1 });
    match g { @pat(Guard { ran: _, n: 0 }) | @pat(Guard { ran: _, n: _ }) => {}, @else({}) }
    let _again = g;",
        says: "moved",
        ..RULE
    },
    Rule {
        name: "what isn't `Discard` isn't thrown away",
        items: TICKET,
        honest: "match (@val(Ticket { n: 7 })) { @pat(Ticket { n }) => out.line(&n)?, @else({}) }",
        lying: "let _t = @val(Ticket { n: 7 });",
        says: "isn't `Discard`",
        ..RULE
    },
    Rule {
        name: "nor written over",
        items: TICKET,
        honest: "let mut t = @val(Ticket { n: 1 });
    match t { @pat(Ticket { n: _ }) => {}, @else({}) }
    t = @val(Ticket { n: 7 });
    match t { @pat(Ticket { n }) => out.line(&n)?, @else({}) }",
        lying: "let mut t = @val(Ticket { n: 1 });
    t = @val(Ticket { n: 7 });
    match t { @pat(Ticket { n }) => out.line(&n)?, @else({}) }",
        says: "`Discard`",
        ..RULE
    },
    Rule {
        name: "a closure that holds it is as it is",
        items: "fn once<F: FnOnce() -> u8 + Discard>(_f: F) {}\n",
        honest_items: OWN,
        lying_items: "struct Own { n: u8 }\n",
        honest: "let t = @val(Own { n: 7 });
    once(move || match t { @pat(Own { n }) => n, @else(0) });
    out.line(&7u8)?;",
        lying: "let t = @val(Own { n: 7 });
    once(move || match t { @pat(Own { n }) => n, @else(0) });",
        says: "`Discard`",
    },
    Rule {
        name: "a value is moved once",
        honest_items: COPIED,
        lying_items: OWN,
        honest: "let a = @val(Copied { n: 7 });
    let _b = a;
    match a { @pat(Copied { n }) => out.line(&n)?, @else({}) }",
        lying: "let a = @val(Own { n: 7 });
    let _b = a;
    match a { @pat(Own { n }) => out.line(&n)?, @else({}) }",
        says: "moved",
        ..RULE
    },
    Rule {
        name: "nor out from behind a reference",
        honest_items: "#[derive(Copy, Discard)]
struct Copied { n: u8 }
fn out_of(r: &@ty(Copied)) -> @ty(Copied) { *r }
",
        lying_items: "#[derive(Discard)]
struct Own { n: u8 }
fn out_of(r: &@ty(Own)) -> @ty(Own) { *r }
",
        honest: "match (out_of(&@val(Copied { n: 7 }))) { @pat(Copied { n }) => out.line(&n)?, @else({}) }",
        says: "move",
        ..RULE
    },
    Rule {
        name: "`Copy` is of what's in it",
        items: "fn twice<T: Copy + Discard>(_t: T) {}\n",
        honest: "let x = 7i64;\n    twice(@val(&x));\n    out.line(&x)?;",
        lying: "let mut x = 7i64;\n    twice(@val(&mut x));",
        says: "needs its `T` to implement `Copy`",
        ..RULE
    },
    Rule {
        name: "`Send` too",
        items: "fn send<T: Send + Discard>(_t: T) {}\n",
        honest: "let x = 7i64;\n    send(@val(&x));\n    out.line(&x)?;",
        lying: "let x = Cell::new(7u8);\n    send(@val(&x));",
        says: "needs its `T` to implement `Send`",
        ..RULE
    },
    Rule {
        name: "and `==`",
        honest_items: "#[derive(Copy, Discard, Eq)]\nstruct E { n: u8 }\n",
        lying_items: "#[derive(Copy, Discard)]\nstruct E { n: u8 }\n",
        honest: "let same = @val(E { n: 1 }) == @val(E { n: 1 });
    let other = @val(E { n: 1 }) == @val(E { n: 2 });
    if same && !other { out.line(&7u8)?; }",
        lying: "let _same = @val(E { n: 1 }) == @val(E { n: 1 });",
        says: "cannot compare",
        ..RULE
    },
    Rule {
        name: "a static is `Sync`",
        items: "use core::sync::Atomic;\n",
        honest_items: "static S: @ty(Atomic<u8>) = @val(Atomic::new(7));\n",
        lying_items: "static S: @ty(Cell<u8>) = @val(Cell::new(7));\n",
        honest: "match &S { @pat(a) => out.line(&a.load())?, @else({}) }",
        says: "a static must be `Sync`",
        ..RULE
    },
    Rule {
        name: "a const is frozen",
        honest_items: "const C: @ty(u8) = @val(7);\n",
        lying_items: "const C: @ty(Cell<u8>) = @val(Cell::new(7));\n",
        honest: "match C { @pat(n) => out.line(&n)?, @else({}) }",
        says: "a const is frozen",
        ..RULE
    },
    Rule {
        name: "and plain data",
        honest_items: "const C: @ty(&'static str) = @val(\"7\");\n",
        lying_items: "const F: fn() -> u8 = seven;
fn seven() -> u8 { 7 }
const C: @ty(fn() -> u8) = @val(seven);
",
        honest: "match C { @pat(s) => out.line(s)?, @else({}) }",
        says: "a const is plain data",
        ..RULE
    },
    Rule {
        name: "what's borrowed outlives it",
        honest: "let x = 7i64;
    let p;
    { p = @val(&x); }
    match p { @pat(r) => out.line(r)?, @else({}) }",
        lying: "let p;
    { let x = 7i64; p = @val(&x); }
    match p { @pat(r) => out.line(r)?, @else({}) }",
        says: "`x` doesn't live long enough",
        ..RULE
    },
    Rule {
        name: "and isn't written while it's there",
        honest: "let mut x = 1i64;
    { let _p = @val(&mut x); }
    x = 7;
    out.line(&x)?;",
        lying: "let mut x = 1i64;
    let p = @val(&mut x);
    x = 7;
    match p { @pat(r) => *r = 2, @else({}) }",
        says: "borrowed",
        ..RULE
    },
    Rule {
        name: "it lives as long as its type says",
        honest_items: "fn longer<'a>(x: @ty(&'static u8)) -> @ty(&'a u8) { x }\n",
        lying_items: "fn longer<'a>(x: @ty(&'a u8)) -> @ty(&'static u8) { x }\n",
        honest: "let _f = longer;\n    out.line(&7u8)?;",
        says: "lifetime may not live long enough",
        ..RULE
    },
    Rule {
        name: "and as a cell's does, exactly",
        honest_items: "fn keep<'a>(c: &Cell<@ty(&'a u8)>, x: &'a u8) { c.set(@val(x)); }\n",
        lying_items: "fn keep<'a, 'b>(c: &'b Cell<@ty(&'static u8)>) -> &'b Cell<@ty(&'a u8)> { c }\n",
        honest: "let x = 7u8;\n    keep(&Cell::new(@val(&x)), &x);\n    out.line(&x)?;",
        says: "lifetime may not live long enough",
        ..RULE
    },
    Rule {
        name: "`T: 'static` is of what's in it",
        items: "fn forever<T: 'static + Discard>(_t: T) {}\n",
        honest: "forever(@val(\"\"));\n    out.line(&7u8)?;",
        lying: "let x = 7i64;\n    forever(@val(&x));",
        says: "`x` doesn't live long enough",
        ..RULE
    },
    Rule {
        name: "a refinement of what's in it",
        honest: "let v: @ty({ n: u8 | n < 9 }) = @val(7);
    match v { @pat(n) => { let m: { n: u8 | n < 9 } = n; out.line(&m)?; }, @else({}) }",
        lying: "let _v: @ty({ n: u8 | n < 9 }) = @val(9);",
        says: "can't prove",
        ..RULE
    },
    Rule {
        name: "what a lend keeps, but for what's in a cell",
        honest_items: "#[derive(Discard)]
struct S { c: @ty(u8), n: u8 }
fn look<'a>(s: &'a mut S) -> &'a @ty(u8) ensures s.n == old(s.n) { &s.c }
",
        lying_items: "#[derive(Discard)]
struct S { c: @ty(Cell<u8>), n: u8 }
fn look<'a>(s: &'a mut S) -> &'a @ty(Cell<u8>) ensures s.n == old(s.n) { &s.c }
",
        honest: "let mut s = S { c: @val(1), n: 7 };
    let _ = look(&mut s);
    out.line(&s.n)?;",
        says: "`ensures` can't name `s.n` at return",
        ..RULE
    },
];

/// The program of `items` and a `main` of `body`, in what `h` says.
fn program(h: Holder, rule: &Rule, own: &str, body: &str) -> String {
    let src = format!(
        "use alloc::boxed::Box;
use core::cell::Cell;

#[derive(Copy, Discard, Eq, Send, Sync)]
struct Held<T> {{ it: T }}

{}{own}
fn main(os: std::Os) -> Result<(), std::io::Error> with {{alloc, global, panic}} {{
    let mut out = os.stdout;
    {body}
    Ok(())
}}
",
        rule.items
    );
    fill(&src, h)
}

/// What's wrong with what the checker makes of `rule`'s two programs, of a
/// value that's in what `h` says.
fn off(h: Holder, rule: &Rule) -> Vec<String> {
    let mut out = Vec::new();
    let mut say = |what: String, src: &str| {
        out.push(format!("{}, in {h:?}: {what}\n{src}", rule.name));
    };
    let src = program(h, rule, rule.honest_items, rule.honest);
    let ran = std::panic::catch_unwind(|| {
        let checked = t_lang::check_source(&src);
        let program = (checked.result).map_err(|e| e.render_in(&checked.sources))?;
        let mut terminal = t_lang::interp::Captured::default();
        t_lang::interp::run(&program.lower(), &mut terminal)
            .map_err(|e| e.render_in(&checked.sources))?;
        Ok::<_, String>(String::from_utf8_lossy(&terminal.out).to_string())
    });
    match ran {
        Ok(Ok(printed)) if printed == "7\n" => {}
        Ok(Ok(printed)) => say(format!("the honest one prints {printed:?}"), &src),
        Ok(Err(e)) => say(format!("the honest one is refused: {e}"), &src),
        Err(_) => say("the honest one stops `t`, or its run".to_string(), &src),
    }
    let src = program(h, rule, rule.lying_items, rule.lying);
    let checked = std::panic::catch_unwind(|| {
        let checked = t_lang::check_source(&src);
        checked.result.err().map(|e| e.message)
    });
    match checked {
        Ok(Some(said)) if said.contains(rule.says) => {}
        Ok(Some(said)) => say(format!("the lying one is told {said:?}"), &src),
        Ok(None) => say("the lying one is accepted".to_string(), &src),
        Err(_) => say("the lying one stops `t`".to_string(), &src),
    }
    out
}

#[test]
fn what_holds_a_value_changes_no_rule_about_it() {
    let asked: Vec<(Holder, &Rule)> = (RULES.iter())
        .flat_map(|r| HOLDERS.iter().map(move |h| (*h, r)))
        .collect();
    let off: Vec<String> = on_all_cores(&asked, |(h, r)| off(h, r)).concat();
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}
