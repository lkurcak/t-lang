//! A generated family for what says that it `ends` (step 138,
//! docs/138-ends.md): programs that do and programs that lie, by
//!
//! - **a loop** of each kind, by each measure that goes down as it goes, a
//!   count up to a bound, a count down, a signed one, two numbers in order,
//!   a list's length, and each way to reach the next time round: past the
//!   step, before it, over it, in a loop inside, through a call;
//! - **a call** that leads back, of a function by itself, by two and three
//!   in turn, of a method, of a trait's default; its measure given by
//!   value, in a `mut` parameter changed before, through a `&mut`, in a
//!   field, as a slice's length; and each argument, less, the same, more,
//!   less only on one path;
//! - **an impl it's given**, which ends, or doesn't say that it does:
//!   whose it is, `Discard`, `Eq`, a trait of the program's; what holds the
//!   type; and what's between the call and the impl;
//! - **at random**, functions and loops with a measure guessed.
//!
//! Each that lies is refused, for that, and each that doesn't is accepted
//! and run. A run has two oracles. The interpreter's compares each measure
//! with the last time round and with the call it's in. The programs' own
//! goes by no measure: each time round a loop and each call spends one of
//! the program's `fuel`, more than any that ends here needs, and one that
//! runs out panics with `ran out`.
//!
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone.

use std::panic::catch_unwind;

/// What the checker and then the interpreter made of a program.
#[derive(Debug, PartialEq)]
enum Verdict {
    /// Refused for how it ends.
    Refused,
    /// Refused for anything else: the program isn't about ending.
    Off(String),
    Ran,
    /// It ran out of fuel, or the interpreter stopped it.
    Broke(String),
}

fn verdict(src: &str) -> Verdict {
    let ran = catch_unwind(|| {
        let run = t_lang::run_source(src);
        match &run.result {
            Ok(_) if run.output == ["done"] => Verdict::Ran,
            Ok(_) => Verdict::Off(format!("printed {:?}", run.output)),
            Err(e) => {
                let e = e.render_in(&run.sources);
                if e.contains("ran out") || e.contains("stack") {
                    Verdict::Broke(e)
                } else if (e.contains("can't prove") && e.contains("goes down"))
                    || (e.contains("can't prove") && e.contains("is less here than"))
                    || e.contains("says it `ends`")
                {
                    Verdict::Refused
                } else {
                    Verdict::Off(e)
                }
            }
        }
    });
    ran.unwrap_or_else(|panic| {
        let why = (panic.downcast_ref::<String>().cloned())
            .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        Verdict::Broke(why)
    })
}

/// Checks that each program that `holds` runs and each other is refused for
/// how it ends.
fn all_as_they_say(programs: Vec<(String, bool, String)>, at_least: usize) {
    let mut off = Vec::new();
    let (mut honest, mut lying) = (0, 0);
    for (label, holds, src) in programs {
        match holds {
            true => honest += 1,
            false => lying += 1,
        }
        let want = if holds {
            Verdict::Ran
        } else {
            Verdict::Refused
        };
        let got = verdict(&src);
        if got != want {
            off.push(format!("{label}: not {want:?} but {got:?}\n{src}"));
        }
    }
    assert!(honest >= at_least && lying >= at_least, "{honest} {lying}");
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}

/// What every program starts with, and its `main`, which runs `code`.
fn program(items: &str, code: &str) -> String {
    format!(
        "use alloc::boxed::Box;
use alloc::list::List;
use core::cell::Cell;

/// Spends one of `fuel`.
fn tick(fuel: &Cell<u32>) with panic ends {{
    let left = fuel.get();
    if left == 0 {{
        panic(\"ran out\")
    }}
    fuel.set(left - 1);
}}

/// The same for what can't panic: `main` sees that it ran out.
fn spend(fuel: &Cell<u32>) with {{}} ends {{
    let left = fuel.get();
    if left > 0 {{
        fuel.set(left - 1);
    }}
}}

{items}

fn main(os: std::Os) -> Result<(), std::io::Error> {{
    let mut out = os.stdout;
    let fuel = Cell::new(20000u32);
    {code}
    if fuel.get() == 0 {{
        panic(\"ran out\")
    }}
    out.line(\"done\")?;
    Ok(())
}}
"
    )
}

/// What goes down in a loop: how it starts, what's asked before each time
/// round, what's kept, the measure, a step that makes it less and one that
/// makes it what it was.
struct Measure {
    name: &'static str,
    start: &'static str,
    more: &'static str,
    keeps: &'static str,
    by: &'static str,
    step: &'static str,
    undo: &'static str,
}

const MEASURES: [Measure; 6] = [
    Measure {
        name: "up to a bound",
        start: "let mut i: u64 = 0;",
        more: "i < n",
        keeps: "i <= n",
        by: "n - i",
        step: "i += 1;",
        undo: "i -= 1;",
    },
    Measure {
        name: "down",
        start: "let mut i: u64 = n;",
        more: "i > 0",
        keeps: "i <= n",
        by: "i",
        step: "i -= 1;",
        undo: "i += 1;",
    },
    Measure {
        name: "signed",
        start: "let mut i: i64 = -4;",
        more: "i < 5",
        keeps: "i >= -4 && i <= 5",
        by: "5 - i",
        step: "i += 1;",
        undo: "i -= 1;",
    },
    Measure {
        name: "by two at once",
        start: "let mut i: u64 = 0; let mut j: u64 = 12;",
        more: "i < j",
        keeps: "i <= j + 1 && j <= 12",
        by: "j - i + 1",
        step: "i += 1; j -= 1;",
        undo: "i -= 1; j += 1;",
    },
    Measure {
        name: "the first, then the second",
        start: "let mut i: u64 = 3; let mut j: u64 = 3;",
        more: "i > 0",
        keeps: "i <= 3 && j <= 3",
        by: "i, j",
        step: "if j == 0 { i -= 1; j = 3; } else { j -= 1; }",
        undo: "j = 3;",
    },
    Measure {
        name: "a list's length",
        start: "let mut l: List<u8> = List::new(); l.push(1); l.push(2); l.push(3);",
        more: "l.len() > 0",
        keeps: "true",
        by: "l.len()",
        step: "let _ = l.pop();",
        undo: "l.push(1);",
    },
];

/// A body of a loop, with `{step}` and `{undo}` the measure's, and whether
/// the loop ends by it. `odd` is a `bool` of nothing known.
const BODIES: [(&str, &str, bool); 14] = [
    ("the step", "{step}", true),
    ("none", "", false),
    ("over the step", "if odd { continue; } {step}", false),
    (
        "past the step",
        "{step} if odd { continue; } let _x = 1u8;",
        true,
    ),
    (
        "a step on each side",
        "if odd { {step} } else { {step} }",
        true,
    ),
    ("a step on one side", "if odd { {step} }", false),
    ("undone", "{step} {undo}", false),
    ("undone on one side", "{step} if odd { {undo} }", false),
    ("only out", "if odd { break; } return;", true),
    ("out or on", "if odd { break; } {step}", true),
    ("out or round", "if odd { break; }", false),
    (
        "in a loop that may not run",
        "let mut k = 0u8; while k < 2 && odd invariant k <= 2 ends by 2 - k { k += 1; }",
        false,
    ),
    (
        "after a loop",
        "let mut k = 0u8; while k < 2 && odd invariant k <= 2 ends by 2 - k { tick(fuel); k += 1; } {step}",
        true,
    ),
    (
        "on, from a loop inside",
        "'in: for _k in 0..3u8 { tick(fuel); if odd { continue 'out; } } {step}",
        false,
    ),
];

#[test]
fn loops_that_end_and_that_lie() {
    let mut programs = Vec::new();
    for m in &MEASURES {
        for (body, code, holds) in BODIES {
            let code = code.replace("{step}", m.step).replace("{undo}", m.undo);
            for kind in ["while", "loop"] {
                let head = match kind {
                    "while" => format!("'out: while {}", m.more),
                    _ => "'out: loop".to_string(),
                };
                let test = match kind {
                    "while" => String::new(),
                    _ => format!("if !({}) {{ break; }}", m.more),
                };
                let items = format!(
                    "fn f(n: {{ n: u64 | n <= 9 }}, odd: bool, fuel: &Cell<u32>) with {{alloc, panic}} ends {{
    {start}
    {head} invariant {keeps} ends by {by} {{
        tick(fuel);
        {test}
        {code}
    }}
}}",
                    start = m.start,
                    keeps = m.keeps,
                    by = m.by,
                );
                let label = format!("{} / {body} / {kind}", m.name);
                // With `odd` false, too: a loop that ends only if it's
                // true would go round for ever.
                let src = program(&items, "f(9, false, &fuel); f(3, true, &fuel);");
                programs.push((label, holds, src));
            }
        }
    }
    all_as_they_say(programs, 60);
}

/// The ways a function's measure is given to it: the parameter, the
/// measure, what's there before the call back, and arguments, each with
/// whether it's less where `n > 0`.
struct Given {
    name: &'static str,
    param: &'static str,
    by: &'static str,
    /// Asked before the call back.
    more: &'static str,
    before: &'static str,
    args: &'static [(&'static str, bool)],
    /// What `main` gives.
    first: &'static str,
}

const GIVEN: [Given; 6] = [
    Given {
        name: "by value",
        param: "n: u64",
        by: "n",
        more: "n > 0",
        before: "",
        args: &[
            ("n - 1", true),
            ("n / 2", true),
            ("n", false),
            ("if odd { n - 1 } else { n }", false),
            ("if odd { n - 1 } else { 0 }", true),
            ("n % 3", false),
        ],
        first: "5",
    },
    Given {
        name: "signed, by value",
        param: "n: i64",
        by: "n",
        more: "n != 0",
        before: "if n < -9 { return; }",
        args: &[("if n > 0 { n - 1 } else { 0 }", false), ("n - 1", false)],
        first: "5",
    },
    Given {
        name: "in a mut parameter",
        param: "mut n: { n: u64 | n < 100 }",
        by: "n",
        more: "n > 0",
        before: "if n > 90 { return; } n += 1; if n < 2 { return; }",
        args: &[("n - 2", true), ("n - 1", false), ("n", false)],
        first: "5",
    },
    Given {
        name: "through a &mut",
        param: "n: &mut u64",
        by: "*n",
        more: "*n > 0",
        before: "if odd && *n > 0 { *n -= 1; }",
        args: &[
            ("n", false),
            ("&mut (*n / 2)", true),
            ("&mut 0", true),
            ("&mut (*n + 1)", false),
        ],
        first: "&mut 5",
    },
    Given {
        name: "in a field",
        param: "n: &S",
        by: "n.a",
        more: "n.a > 0",
        before: "",
        args: &[
            ("&S { a: n.a - 1, b: n.b }", true),
            ("&S { a: n.a, b: 0 }", false),
            ("&S { a: n.b, b: n.a }", false),
        ],
        first: "&S { a: 5, b: 5 }",
    },
    Given {
        name: "a slice's length",
        param: "n: &[u8]",
        by: "n.len()",
        more: "n.len() > 0",
        before: "",
        args: &[
            ("n.slice(1..n.len())", true),
            ("n.slice(0..n.len() / 2)", true),
            ("n.slice(0..n.len())", false),
            ("n", false),
        ],
        first: "&[1, 2, 3, 4, 5]",
    },
];

/// Functions that lead back to `f`, `{a}` the argument of the call that
/// may make it less and `{n}` its parameter handed on.
const ROUNDS: [(&str, &str); 5] = [
    (
        "itself",
        "fn f({p}, odd: bool, fuel: &Cell<u32>) with panic ends by {by} { tick(fuel); {before} if {more} { f({a}, odd, fuel) } }",
    ),
    (
        "two",
        "fn f({p}, odd: bool, fuel: &Cell<u32>) with panic ends by {by} { tick(fuel); {before} if {more} { g({a}, odd, fuel) } }
fn g({p}, odd: bool, fuel: &Cell<u32>) with panic ends by {by} { tick(fuel); {before} if {more} { f({a}, odd, fuel) } }",
    ),
    (
        "two, handed on",
        "fn f({p}, odd: bool, fuel: &Cell<u32>) with panic ends by {by}, 1 { tick(fuel); g({n}, odd, fuel) }
fn g({p}, odd: bool, fuel: &Cell<u32>) with panic ends by {by}, 0 { tick(fuel); {before} if {more} { f({a}, odd, fuel) } }",
    ),
    (
        "a method",
        "#[derive(Discard)] struct M {}
impl M { fn go(&self, {p}, odd: bool, fuel: &Cell<u32>) with panic ends by {by} { tick(fuel); {before} if {more} { self.go({a}, odd, fuel) } } }
fn f({p}, odd: bool, fuel: &Cell<u32>) with panic ends { M {}.go({n}, odd, fuel) }",
    ),
    (
        "a trait's default",
        "#[derive(Discard)] struct M {}
trait Go { fn go(&self, {p}, odd: bool, fuel: &Cell<u32>) with panic ends by {by} { tick(fuel); {before} if {more} { self.go({a}, odd, fuel) } } }
impl Go for M {}
fn f({p}, odd: bool, fuel: &Cell<u32>) with panic ends { M {}.go({n}, odd, fuel) }",
    ),
];

#[test]
fn calls_that_end_and_that_lie() {
    let mut programs = Vec::new();
    for g in &GIVEN {
        for &(arg, holds) in g.args {
            for (round, items) in ROUNDS {
                let items = items
                    .replace("{p}", g.param)
                    .replace("{by}", g.by)
                    .replace("{more}", g.more)
                    .replace("{before}", g.before)
                    .replace("{a}", arg)
                    .replace("{n}", "n");
                let items = format!("#[derive(Discard)] struct S {{ a: u64, b: u64 }}\n{items}");
                let label = format!("{} / {arg} / {round}", g.name);
                let first = g.first;
                let code = format!("f({first}, false, &fuel); f({first}, true, &fuel);");
                programs.push((label, holds, program(&items, &code)));
            }
        }
    }
    all_as_they_say(programs, 30);
}

/// An impl given to what ends: the trait, with a method of `W`'s that ends
/// or runs till `fuel` is out, how a generic function uses it, and what
/// `W` has to say besides.
struct Impl {
    name: &'static str,
    /// The impl for `W`, `{e}` its method's `ends`, `{body}` what it does.
    item: &'static str,
    bound: &'static str,
    /// What a function given `t: T` does.
    uses: &'static str,
    /// The impl for a struct `H<T>` that holds a `T`, by `T`'s.
    held: &'static str,
}

const IMPLS: [Impl; 6] = [
    Impl {
        name: "a drop",
        item: "impl<'a> Discard for W<'a> { fn discard(self) with {} {e} { let W { fuel } = self; {body} } }",
        bound: "Discard",
        uses: "let _x = t;",
        held: "#[derive(Discard where T: Discard)] struct H<T> { t: T }",
    },
    Impl {
        name: "==",
        item: "impl<'a> Discard for W<'a> { fn discard(self) with {} ends { let W { fuel: _ } = self; } }
impl<'a> Eq for W<'a> { fn eq(&self, _o: &W<'a>) -> bool with {} {e} { let fuel = self.fuel; {body} true } }",
        bound: "Eq + Discard",
        uses: "let _x = t == t;",
        held: "#[derive(Discard where T: Discard, Eq where T: Eq)] struct H<T> { t: T }",
    },
    Impl {
        name: "<",
        item: "impl<'a> Discard for W<'a> { fn discard(self) with {} ends { let W { fuel: _ } = self; } }
impl<'a> Eq for W<'a> { fn eq(&self, _o: &W<'a>) -> bool with {} ends { true } }
impl<'a> Ord for W<'a> { fn cmp(&self, _o: &W<'a>) -> core::cmp::Ordering with {} {e} { let fuel = self.fuel; {body} core::cmp::Ordering::Equal } }",
        bound: "Ord + Discard",
        uses: "let _x = t < t;",
        held: "#[derive(Discard where T: Discard, Eq where T: Eq, Ord where T: Ord)] struct H<T> { t: T }",
    },
    Impl {
        name: "Ord's methods",
        item: "impl<'a> Discard for W<'a> { fn discard(self) with {} ends { let W { fuel: _ } = self; } }
impl<'a> Eq for W<'a> { fn eq(&self, _o: &W<'a>) -> bool with {} ends { true } }
impl<'a> Ord for W<'a> { fn cmp(&self, _o: &W<'a>) -> core::cmp::Ordering with {} {e} { let fuel = self.fuel; {body} core::cmp::Ordering::Equal } }",
        bound: "Ord + Discard",
        uses: "let _x = t.ge(&t) && t.cmp(&t) == core::cmp::Ordering::Less;",
        held: "#[derive(Discard where T: Discard, Eq where T: Eq, Ord where T: Ord)] struct H<T> { t: T }",
    },
    Impl {
        name: "a trait's method",
        item: "impl<'a> Discard for W<'a> { fn discard(self) with {} ends { let W { fuel: _ } = self; } }
trait Go { fn go(&self) with {}; }
impl<'a> Go for W<'a> { fn go(&self) with {} {e} { let fuel = self.fuel; {body} } }",
        bound: "Go + Discard",
        uses: "t.go();",
        held: "#[derive(Discard where T: Discard)] struct H<T> { t: T }
impl<T: Go> Go for H<T> { fn go(&self) with {} ends { self.t.go() } }",
    },
    Impl {
        name: "a trait's default",
        item: "impl<'a> Discard for W<'a> { fn discard(self) with {} ends { let W { fuel: _ } = self; } }
trait Go { fn on(&self) with {}; fn go(&self) with {} ends { self.on() } }
impl<'a> Go for W<'a> { fn on(&self) with {} {e} { let fuel = self.fuel; {body} } }",
        bound: "Go + Discard",
        uses: "t.go();",
        held: "#[derive(Discard where T: Discard)] struct H<T> { t: T }
impl<T: Go> Go for H<T> { fn on(&self) with {} ends { self.t.on() } }",
    },
];

/// What holds the `W`, as a type and a value of it, for the traits that
/// have an impl for it.
const HOLDERS: [(&str, &str, bool); 7] = [
    ("W<'a>", "{w}", true),
    ("H<W<'a>>", "H { t: {w} }", true),
    ("H<H<W<'a>>>", "H { t: H { t: {w} } }", true),
    ("Option<W<'a>>", "Some({w})", false),
    ("(u8, W<'a>)", "(1, {w})", false),
    ("[W<'a>; 2]", "[{w}, {w}]", false),
    ("Box<W<'a>>", "Box::new({w})", false),
];

/// What's between `f` and the impl. With nothing there, `f` uses it itself,
/// of a type it knows: an operator is then a call of the impl's that nothing
/// asks a caller of.
const BETWEEN: [(&str, &str, &str); 4] = [
    ("", "nothing", "{uses}"),
    ("", "a call", "g(t)"),
    (
        "fn h<T: {bound}>(t: T) with alloc ends { g(t) }",
        "two calls",
        "h(t)",
    ),
    ("", "a call that says the type", "g::<{ty}>(t)"),
];

#[test]
fn impls_that_end_and_that_dont_say() {
    let mut programs = Vec::new();
    for i in &IMPLS {
        for (ty, value, any) in HOLDERS {
            if !any && i.name != "a drop" && i.name != "==" {
                continue;
            }
            for (more, between, call) in BETWEEN {
                for (e, body, holds) in [
                    ("ends", "spend(fuel);", true),
                    ("", "spend(fuel);", false),
                    ("", "while fuel.get() > 0 { spend(fuel); }", false),
                ] {
                    let item = i.item.replace("{e}", e).replace("{body}", body);
                    let bound = i.bound;
                    let items = format!(
                        "struct W<'a> {{ fuel: &'a Cell<u32> }}
{item}
{held}
fn g<T: {bound}>(t: T) with alloc ends {{ {uses} }}
{more}
fn f<'a>(t: {ty}) with alloc ends {{ {call} }}",
                        held = i.held,
                        uses = i.uses,
                        more = more.replace("{bound}", bound),
                        call = call.replace("{ty}", ty).replace("{uses}", i.uses),
                    );
                    let value = value.replace("{w}", "W { fuel: &fuel }");
                    let label = format!("{} / {ty} / {between} / {e}: {body}", i.name);
                    programs.push((label, holds, program(&items, &format!("f({value});"))));
                }
            }
        }
    }
    all_as_they_say(programs, 60);
}

/// Types that are in themselves, `R`, through what's written here, `M<T>`,
/// by itself or after another way round that's fine; a value of each; and one
/// made of nothing.
const ROUND: [(&str, &str, &str, &str); 5] = [
    (
        "through M",
        "#[derive({d})] struct R { m: M<R> }",
        "R { m: M { t: Some(Box::new(R { m: M { t: None } })) } }",
        "R { m: M { t: None } }",
    ),
    (
        "through M, after a way without",
        "#[derive({d})] struct R { y: Y, m: M<Y> }
#[derive({d})] struct Y { r: Option<Box<R>> }",
        "R { y: Y { r: None }, m: M { t: Some(Box::new(Y { r: None })) } }",
        "R { y: Y { r: None }, m: M { t: None } }",
    ),
    (
        "through M, before a way without",
        "#[derive({d})] struct R { m: M<Y>, y: Y }
#[derive({d})] struct Y { r: Option<Box<R>> }",
        "R { m: M { t: Some(Box::new(Y { r: None })) }, y: Y { r: None } }",
        "R { m: M { t: None }, y: Y { r: None } }",
    ),
    (
        "through a list of M",
        "#[derive({d})] struct R { m: List<M<R>> }",
        "R { m: List::new() }",
        "R { m: List::new() }",
    ),
    (
        "through a tuple and an array",
        "#[derive({d})] struct R { m: [(u8, M<R>); 1] }",
        "R { m: [(1, M { t: None })] }",
        "R { m: [(1, M { t: None })] }",
    ),
];

/// The impl of `Eq` for `M<T>`: what it's given of `T`, what it does, and
/// whether `==` of an `R` is known to end.
const OF_M: [(&str, &str, bool); 5] = [
    ("Eq", "self.t == o.t", true),
    ("Ord", "self.t == o.t", true),
    // It could make another each time, whether or not it does.
    ("Eq + Make", "self.t == o.t", false),
    ("Eq + Make + Discard", "T::make() == T::make()", false),
    (
        "Eq + Same",
        "match &self.t { Some(t) => t.same(), None => true }",
        false,
    ),
];

#[test]
fn types_in_themselves() {
    let mut programs = Vec::new();
    for (round, types, value, least) in ROUND {
        for (bound, body, holds) in OF_M {
            for between in ["a == a", "same(a, a)", "&Some(a) == &Some(a)"] {
                let ord = bound == "Ord";
                // Neither an `Option` nor a list is `Ord`.
                if ord && (types.contains("Option") || types.contains("List")) {
                    continue;
                }
                let types = types.replace(
                    "{d}",
                    if ord {
                        "Discard, Eq, Ord"
                    } else {
                        "Discard, Eq"
                    },
                );
                let of_ord = match ord {
                    true => {
                        "impl<T: Ord> Ord for M<T> { fn cmp(&self, o: &M<T>) -> \
                         core::cmp::Ordering with {} ends { match (&self.t, &o.t) { (Some(a), \
                         Some(b)) => a.cmp(b), _ => core::cmp::Ordering::Equal } } }"
                    }
                    false => "",
                };
                // Each `T` that `M` is of in some `R`.
                let mut made = String::new();
                for (t, v) in [("R", least), ("Y", "Y { r: None }")] {
                    if types.contains(&format!("struct {t} ")) {
                        made.push_str(&format!(
                            "impl Make for {t} {{ fn make() -> {t} with {{}} ends {{ {v} }} }}
impl Same for {t} {{ fn same(&self) -> bool with {{}} ends {{ self == self }} }}\n"
                        ));
                    }
                }
                let items = format!(
                    "trait Make {{ fn make() -> Self with {{}}; }}
trait Same {{ fn same(&self) -> bool with {{}}; }}
#[derive(Discard where T: Discard)] struct M<T> {{ t: Option<Box<T>> }}
impl<T: {bound}> Eq for M<T> {{ fn eq(&self, o: &M<T>) -> bool with {{}} ends {{ {body} }} }}
{of_ord}
{types}
{made}
fn same<T: Eq>(a: &T, b: &T) -> bool with {{}} ends {{ a == b }}
fn f(a: &R) -> bool with {{}} ends {{ {between} }}"
                );
                let label = format!("{round} / {bound} / {body} / {between}");
                programs.push((label, holds, program(&items, &format!("f(&{value});"))));
            }
        }
    }
    all_as_they_say(programs, 20);
}

/// How an `M<'a, T>` holds what its written impl compares, for a type that's
/// in itself by an `M` of it: what's said of it, `M` and what it's made of,
/// the type the impl is for, the one a type `R` has in it, what's compared,
/// in `self` and in `o` alike, an empty one, and whether it ends.
struct Holds {
    how: &'static str,
    of: &'static str,
    given: &'static str,
    has: &'static str,
    compared: &'static str,
    empty: &'static str,
    ends: bool,
}

const HOLDS: [Holds; 9] = [
    Holds {
        how: "its own, beside a reference to none",
        of: "struct M<'a, T> { s: &'a str, t: Option<Box<T>> }",
        given: "M<'a, T>",
        has: "M<'a, R<'a>>",
        compared: "{s}.t",
        empty: "M { s: \"\", t: None }",
        ends: true,
    },
    Holds {
        how: "a list of its own, in one of its own",
        of: "struct I<T> { t: List<T> } #[derive(Discard where T: Discard)] struct M<'a, T> { s: &'a str, i: I<T> }",
        given: "M<'a, T>",
        has: "M<'a, R<'a>>",
        compared: "{s}.i.t.get(0)",
        empty: "M { s: \"\", i: I { t: List::new() } }",
        ends: true,
    },
    Holds {
        how: "a reference",
        of: "struct M<'a, T> { t: Option<&'a T> }",
        given: "M<'a, T>",
        has: "M<'a, R<'a>>",
        compared: "{s}.t",
        empty: "M { t: None }",
        ends: false,
    },
    Holds {
        how: "a reference in a cell",
        of: "struct M<'a, T> { t: Cell<Option<&'a T>> }",
        given: "M<'a, T>",
        has: "M<'a, R<'a>>",
        compared: "{s}.t.get()",
        empty: "M { t: Cell::new(None) }",
        ends: false,
    },
    Holds {
        how: "a slice",
        of: "struct M<'a, T> { t: &'a [T] }",
        given: "M<'a, T>",
        has: "M<'a, R<'a>>",
        compared: "{s}.t.get(0)",
        empty: "M { t: &[] }",
        ends: false,
    },
    Holds {
        how: "a reference to a list",
        of: "struct M<'a, T> { t: Option<&'a List<T>> }",
        given: "M<'a, T>",
        has: "M<'a, R<'a>>",
        compared: "(match {s}.t { Some(l) => l.get(0), None => None })",
        empty: "M { t: None }",
        ends: false,
    },
    Holds {
        how: "a reference in one of its own",
        of: "struct I<'a, T> { t: Option<&'a T> } #[derive(Discard)] struct M<'a, T> { i: I<'a, T> }",
        given: "M<'a, T>",
        has: "M<'a, R<'a>>",
        compared: "{s}.i.t",
        empty: "M { i: I { t: None } }",
        ends: false,
    },
    Holds {
        how: "what the impl says is a reference",
        of: "struct M<T> { s: u8, t: Option<T> }",
        given: "M<&'a T>",
        has: "M<&'a R<'a>>",
        compared: "{s}.t",
        empty: "M { s: 1, t: None }",
        ends: false,
    },
    Holds {
        how: "an address",
        of: "struct M<'a, T> { s: &'a str, t: Ptr<T> }",
        given: "M<'a, T>",
        has: "M<'a, R<'a>>",
        compared: "(match {s}.t.is_null() { true => None, false => Some(unsafe { &{s}.t.slice(1)[0] }) })",
        empty: "M { s: \"\", t: Ptr::null() }",
        ends: false,
    },
];

/// A type in itself by a written impl's: what the impl compares is what its
/// type holds, and is a part of it only if it's held as its own. The
/// reference is nowhere among the types the impls are of.
#[test]
fn what_types_in_themselves_hold() {
    let rounds = [
        ("struct R<'a> { m: {has} }", "R { m: {empty} }"),
        (
            "struct R<'a> { y: Y<'a> } {d} struct Y<'a> { m: ({has}, u8) }",
            "R { y: Y { m: ({empty}, 1) } }",
        ),
        (
            "struct R<'a> { m: Option<{has}> }",
            "R { m: Some({empty}) }",
        ),
    ];
    let mut programs = Vec::new();
    for h in &HOLDS {
        for ord in [false, true] {
            for (types, value) in rounds {
                // Neither an `Option` nor a tuple is `Ord`.
                if ord && (types.contains("Option") || types.contains("u8")) {
                    continue;
                }
                let (a, b) = (
                    h.compared.replace("{s}", "self"),
                    h.compared.replace("{s}", "o"),
                );
                let of = h.given;
                // The one looked at alone goes round: `==` of what's ordered
                // looks at nothing.
                let (d, impls, f) = match ord {
                    false => (
                        "#[derive(Discard, Eq)]",
                        format!("impl<'a, T: Eq> Eq for {of} {{ fn eq(&self, o: &{of}) -> bool with {{}} ends {{ {a} == {b} }} }}"),
                        "*a == *a",
                    ),
                    true => (
                        "#[derive(Discard, Eq, Ord)]",
                        format!(
                            "impl<'a, T> Eq for {of} {{ fn eq(&self, _o: &{of}) -> bool with {{}} ends {{ true }} }}
impl<'a, T: Ord> Ord for {of} {{ fn cmp(&self, o: &{of}) -> Ordering with {{}} ends {{ match (&{a}, &{b}) {{ (Some(a), Some(b)) => a.cmp(b), _ => Ordering::Equal }} }} }}"
                        ),
                        "a.cmp(a) == Ordering::Equal",
                    ),
                };
                let fill = |s: &str| {
                    (s.replace("{has}", h.has).replace("{empty}", h.empty)).replace("{d}", d)
                };
                let items = format!(
                    "use core::cmp::Ordering;
use core::ffi::Ptr;
#[derive(Discard where T: Discard)] {}
{impls}
{d} {}
fn f(a: &R) -> bool with {{}} ends {{ {f} }}",
                    h.of,
                    fill(types)
                );
                let label = format!("{} / {f} / {types}", h.how);
                programs.push((
                    label,
                    h.ends,
                    program(&items, &format!("f(&{});", fill(value))),
                ));
            }
        }
    }
    all_as_they_say(programs, 6);
}

/// A deterministic stream of numbers (SplitMix64).
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len())]
    }
}

/// Statements of a random function, `depth` blocks in, of the variables `x`
/// and `y`, both at most 9: each may change them, call one of the program's
/// functions back, or go out of or round a loop if they're `looped`. Loops
/// and blocks are `left` deep at most.
fn code(rng: &mut Rng, depth: usize, looped: bool, left: usize, out: &mut String) {
    let pad = "    ".repeat(depth + 1);
    for _ in 0..1 + rng.below(3) {
        let test = rng.of(&["x > 0", "y > 0", "x < y", "x > y", "y < 9", "x != y", "c"]);
        match rng.below(if left == 0 { 6 } else { 9 }) {
            0 | 1 => {
                let step = rng.of(&[
                    "if x > 0 { x -= 1; }",
                    "if y > 0 { y -= 1; }",
                    "if x < 9 { x += 1; }",
                    "if y < 9 { y += 1; }",
                    "x = x / 2;",
                    "y = x;",
                    "if x > 0 { x -= 1; y = 9; }",
                ]);
                out.push_str(&format!("{pad}{step}\n"));
            }
            2 | 3 => {
                let f = rng.of(&["f", "g"]);
                let args = rng.of(&[
                    "x, y", "x - 1, y", "x, y - 1", "y, x", "x / 2, 9", "x - 1, 9",
                ]);
                let asked = match args {
                    a if a.contains("x - 1") => "x > 0",
                    a if a.contains("y - 1") => "y > 0",
                    _ => test,
                };
                out.push_str(&format!("{pad}if {asked} {{ {f}({args}, !c, fuel); }}\n"));
            }
            4 if looped => {
                let jump = rng.of(&["continue", "break", "return"]);
                out.push_str(&format!("{pad}if {test} {{ {jump}; }}\n"));
            }
            4 | 5 => out.push_str(&format!("{pad}if {test} {{ return; }}\n")),
            6 => {
                out.push_str(&format!("{pad}if {test} {{\n"));
                code(rng, depth + 1, looped, left - 1, out);
                out.push_str(&format!("{pad}}}\n"));
            }
            _ => {
                let by = rng.of(&["x", "y", "9 - x", "9 - y", "x + y", "x, y", "y, x"]);
                out.push_str(&format!(
                    "{pad}while {test} invariant x <= 9 && y <= 9 ends by {by} {{\n\
                     {pad}    tick(fuel);\n"
                ));
                code(rng, depth + 1, true, left - 1, out);
                // Something that goes down, more often than not.
                let step = rng.of(&[
                    "if x == 0 { break; } x -= 1;",
                    "if y == 0 { break; } y -= 1;",
                    "if x == 9 { break; } x += 1;",
                    "if y == 9 { break; } y += 1;",
                    "",
                ]);
                out.push_str(&format!("{pad}    {step}\n{pad}}}\n"));
            }
        }
    }
}

/// Two functions that may call each other, with measures guessed. `main`
/// calls the first with every pair of a few numbers.
fn random(seed: u64) -> String {
    let mut rng = Rng(seed);
    let mut items = String::new();
    for f in ["f", "g"] {
        let by = rng.of(&["x", "y", "x, y", "y, x", "x + y", "x, 0", "x, 1"]);
        let mut body = String::new();
        code(&mut rng, 0, false, 2, &mut body);
        items.push_str(&format!(
            "fn {f}(x: {{ x: u32 | x <= 9 }}, y: {{ y: u32 | y <= 9 }}, c: bool, fuel: \
             &Cell<u32>) with panic ends by {by} {{\n    tick(fuel);\n    let mut x: u32 = \
             x;\n    let mut y: u32 = y;\n{body}}}\n"
        ));
    }
    let mut calls = String::new();
    for (x, y) in [(0, 0), (1, 0), (0, 1), (2, 3), (3, 1)] {
        for c in [true, false] {
            calls.push_str(&format!("fuel.set(100000); f({x}, {y}, {c}, &fuel); "));
        }
    }
    program(&items, &calls)
}

/// Of random programs, none that's accepted runs out of fuel, nor breaks
/// what the interpreter checks; and there are enough of both, accepted and
/// refused, to say so. `T_ENDS` says how many to try.
#[test]
fn random_programs_accepted_end() {
    let many = std::env::var("T_ENDS").map_or(400, |n| n.parse().unwrap());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get() as u64);
    let threads = threads.min(16);
    let counts: Vec<(u64, u64, Vec<String>)> = std::thread::scope(|s| {
        let all: Vec<_> = (0..threads)
            .map(|t| {
                let of_mine = (0..many).filter(move |seed| seed % threads == t);
                // The checker's own threads have as much.
                std::thread::Builder::new()
                    .stack_size(64 << 20)
                    .spawn_scoped(s, move || tried(of_mine))
                    .unwrap()
            })
            .collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let ran: u64 = counts.iter().map(|c| c.0).sum();
    let refused: u64 = counts.iter().map(|c| c.1).sum();
    let off: Vec<String> = counts.into_iter().flat_map(|c| c.2).collect();
    println!("{ran} ran, {refused} refused");
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
    assert!(ran * 20 > many && refused * 5 > many, "{ran} {refused}");
}

/// How many of the random programs of `seeds` ran and were refused, and
/// what's wrong with the others.
fn tried(seeds: impl Iterator<Item = u64>) -> (u64, u64, Vec<String>) {
    let (mut ran, mut refused, mut off) = (0, 0, Vec::new());
    for seed in seeds {
        let src = random(seed);
        match verdict(&src) {
            Verdict::Ran => ran += 1,
            Verdict::Refused => refused += 1,
            got => off.push(format!("{seed}: {got:?}\n{src}")),
        }
    }
    (ran, refused, off)
}
