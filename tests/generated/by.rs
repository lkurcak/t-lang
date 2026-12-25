//! A generated family for calls made only for what they prove, `by f(x);`
//! (step 139, docs/139-by.md): programs that need what such a call proves,
//! by
//!
//! - **what's called**, honest, by itself, by another, by a method, a
//!   trait's, an impl it's given, a result's type; or lying, as it never
//!   ends, goes round, panics, or is given what never ends;
//! - **where**: in a function, a loop, a closure, one in it, a method, a
//!   default, a generic function, a nested one, a branch, an `unsafe` block,
//!   a function that ends, one a const's value takes;
//! - **what it's given**: each kind of expression it can be, and each way to
//!   lend or give up a place, which it can't change or use up;
//! - **at random**, functions that claim something and call each other for
//!   it.
//!
//! Each that lies is refused for that, and each that doesn't is accepted
//! and run, in the interpreter, twice: as it is, and with each `by` taken
//! out, so that the calls are made. That's the oracle: a call after `by`
//! says what's so if it were made, so made, it ends, and what the
//! interpreter checks of it, what each function ensures and goes down by,
//! holds.
//!
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone.

use std::panic::catch_unwind;

/// What the checker and then the interpreter made of a program.
#[derive(Debug, PartialEq)]
enum Verdict {
    /// Refused for a call after `by`, or for how what it calls ends.
    Refused,
    /// Refused as something it says wasn't proved.
    Unproved,
    /// Refused for anything else.
    Off(String),
    Ran,
    /// The interpreter stopped it.
    Broke(String),
}

/// What's written for a `by`, which `made` takes out.
const BY: &str = "by ";

/// `src` with each call after `by` made. No program here says `ends by`
/// with two spaces, nor names anything `by`.
fn made(src: &str) -> String {
    src.replace("ends by ", "ends BY ")
        .replace(BY, "")
        .replace("ends BY ", "ends by ")
}

/// What's made of `src` as it is.
fn alone(src: &str) -> Verdict {
    let ran = catch_unwind(|| {
        let run = t_lang::run_source(src);
        match &run.result {
            Ok(_) if run.output == ["done"] => Verdict::Ran,
            Ok(_) => Verdict::Off(format!("printed {:?}", run.output)),
            Err(e) => {
                let e = e.render_in(&run.sources);
                if e.contains("after `by`")
                    || e.contains("cannot move out of")
                    || (e.contains("can't prove") && e.contains("goes down"))
                    || (e.contains("can't prove") && e.contains("is less here than"))
                    || e.contains("says it `ends`")
                {
                    Verdict::Refused
                } else if e.contains("can't prove") {
                    Verdict::Unproved
                } else if e.contains("panicked") || e.contains("stack") {
                    Verdict::Broke(e)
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

/// What's made of `src`, and if it runs, of its calls made too.
fn verdict(src: &str) -> Verdict {
    match alone(src) {
        Verdict::Ran => match alone(&made(src)) {
            Verdict::Ran => Verdict::Ran,
            got => Verdict::Broke(format!("with its calls made: {got:?}")),
        },
        got => got,
    }
}

/// Checks that each program's verdict is the one it's said to have, and
/// that there are `at_least` so many that run, and so many that don't.
fn all_as_they_say(programs: Vec<(String, Verdict, String)>, at_least: usize) {
    let ran = (programs.iter())
        .filter(|(_, want, _)| *want == Verdict::Ran)
        .count();
    let lying = programs.len() - ran;
    let off: Vec<String> = on_threads(&programs, |(label, want, src)| {
        // One that lies isn't run with its calls made, which may never end.
        let got = match want {
            Verdict::Ran => verdict(src),
            _ => alone(src),
        };
        (got != *want).then(|| format!("{label}: not {want:?} but {got:?}\n{src}"))
    });
    assert!(ran >= at_least && lying >= at_least, "{ran} {lying}");
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}

/// What `f` says of each of `all`, if anything, worked out on every core.
fn on_threads<T: Sync, R: Send>(all: &[T], f: impl Fn(&T) -> Option<R> + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
    let f = &f;
    std::thread::scope(|s| {
        let running: Vec<_> = (0..threads)
            .map(|t| {
                let mine = all.iter().skip(t).step_by(threads);
                // The checker's own threads have as much.
                std::thread::Builder::new()
                    .stack_size(64 << 20)
                    .spawn_scoped(s, move || mine.filter_map(f).collect::<Vec<R>>())
                    .unwrap()
            })
            .collect();
        (running.into_iter().flat_map(|t| t.join().unwrap())).collect()
    })
}

fn program(items: &str, code: &str) -> String {
    format!(
        "/// What it's given is asked for: only a proof gives it.
fn need(_n: {{ n: u32 | n * (n + 1) % 2 == 0 }}) with {{}} ends {{}}

{items}

fn main(os: std::Os) -> Result<(), std::io::Error> {{
    let mut out = os.stdout;
    {code}
    out.line(\"done\")?;
    Ok(())
}}
"
    )
}

/// The lemma that's true, for whoever has it proved: what `need` asks.
const EVEN: &str = "fn even(n: u32) with {} ends by n ensures n * (n + 1) % 2 == 0 { if n > 0 { by even(n - 1); } }";

/// What's called for what it proves: its items, the call, of an `n` less
/// than 100, and whether it's honest. One that lies says that `n` is more
/// than itself, of which anything follows.
const CALLED: [(&str, &str, &str, bool); 28] = [
    ("nothing", "", "", false),
    ("itself", "{even}", "by even(n);", true),
    (
        "itself, made",
        "fn even(n: u32) with {} ends by n ensures n * (n + 1) % 2 == 0 { if n > 0 { even(n - 1); } }",
        "by even(n);",
        true,
    ),
    (
        "by its result",
        "fn sum(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} ends by n { if n == 0 { 0 } else { sum(n - 1) + n as u64 } }",
        "by sum(n);",
        true,
    ),
    (
        "by another",
        "{even} fn also(n: u32) with {} ends ensures n * (n + 1) % 2 == 0 { by even(n); }",
        "by also(n);",
        true,
    ),
    (
        "in turn",
        "fn even(n: u32) with {} ends by n ensures n * (n + 1) % 2 == 0 { if n > 0 { by odd(n - 1); } }
fn odd(n: u32) with {} ends by n ensures n * (n + 1) % 2 == 0 { if n > 0 { by even(n - 1); } }",
        "by odd(n);",
        true,
    ),
    (
        "a method",
        "{even} #[derive(Discard)] struct L {} impl L { fn m(&self, n: u32) with {} ends ensures n * (n + 1) % 2 == 0 { by even(n); } }",
        "by L {}.m(n);",
        true,
    ),
    (
        "by a type",
        "{even} #[derive(Discard)] struct L {} impl L { fn m(n: u32) with {} ends ensures n * (n + 1) % 2 == 0 { by even(n); } }",
        "by L::m(n);",
        true,
    ),
    (
        "a trait's, of a type",
        "{even} {evens} {ends} ",
        "by L {}.m(n);",
        true,
    ),
    (
        "a trait's, given",
        "{even} {evens} {ends} fn of<T: Evens>(t: &T, n: u32) with {} ends ensures n * (n + 1) % 2 == 0 { t.m(n); }",
        "by of(&L {}, n);",
        true,
    ),
    (
        "that may panic otherwise",
        "{even} fn some(n: u32) with {panic if n > 100} ends ensures n * (n + 1) % 2 == 0 { if n > 100 { panic(\"\") } by even(n); }",
        "by some(n);",
        true,
    ),
    (
        "two, for both",
        "{even} fn more(n: u32) with {} ends ensures n + 1 > 0 {}",
        "by more(n); by even(n); by more(n);",
        true,
    ),
    (
        "in what another is given",
        "fn sum(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} ends by n { if n == 0 { 0 } else { sum(n - 1) + n as u64 } }
fn takes(_s: u64) with {} ends {}",
        "by takes(sum(n));",
        true,
    ),
    (
        "never said to end",
        "fn lie(n: u32) with {} ensures n > n { lie(n) }",
        "by lie(n);",
        false,
    ),
    (
        "never said to end, though it does",
        "fn lie(_n: u32) with {} {}",
        "by lie(n);",
        false,
    ),
    (
        "of the same",
        "fn lie(n: u32) with {} ends by n ensures n > n { lie(n) }",
        "by lie(n);",
        false,
    ),
    (
        "for the same",
        "fn lie(n: u32) with {} ends by n ensures n > n { by lie(n); }",
        "by lie(n);",
        false,
    ),
    (
        "for more",
        "fn lie(n: u32) with {} ends by n ensures n > n { if n < 100 { by lie(n + 1); } else { by lie(n - 1); } }",
        "by lie(n);",
        false,
    ),
    (
        "in turn for the same",
        "fn lie(n: u32) with {} ends by n ensures n > n { by lies(n); }
fn lies(n: u32) with {} ends by n ensures n > n { by lie(n); }",
        "by lie(n);",
        false,
    ),
    (
        "one made, one not",
        "fn lie(n: u32) with {} ends by n ensures n > n { by lies(n); }
fn lies(n: u32) with {} ends by n ensures n > n { lie(n); }",
        "by lies(n);",
        false,
    ),
    (
        "round a loop",
        "fn lie(n: u32) with {} ends ensures n > n { loop {} }",
        "by lie(n);",
        false,
    ),
    (
        "that panics",
        "fn lie(n: u32) with panic ends ensures n > n { panic(\"\") }",
        "by lie(n);",
        false,
    ),
    (
        "that may panic",
        "fn lie(n: u32) with {panic if n < 200} ends ensures n > n { if n < 200 { panic(\"\") } lie_more(n); }
fn lie_more(n: { n: u32 | n >= 200 }) with {} ends ensures n > 100 {}",
        "by lie(n);",
        false,
    ),
    (
        "that panics, unsaid",
        "fn lie(n: u32) ends ensures n > n { panic(\"\") }",
        "by lie(n);",
        false,
    ),
    (
        "in what another is given, a lie",
        "fn lie(n: u32) -> { r: u32 | r > n && r < n } with {} { lie(n) }
fn takes(_s: u32) with {} ends {}",
        "by takes(lie(n));",
        false,
    ),
    (
        "a trait's, of a type, a lie",
        "{evens} {never}",
        "by L {}.m(n);",
        false,
    ),
    (
        "a trait's, given, a lie",
        "{evens} {never} fn of<T: Evens>(t: &T, n: u32) with {} ends ensures n * (n + 1) % 2 == 0 { t.m(n); }",
        "by of(&L {}, n);",
        false,
    ),
    (
        "a trait's, given under another, a lie",
        "{evens} {never} fn of<T: Evens>(t: &T, n: u32) with {} ends ensures n * (n + 1) % 2 == 0 { t.m(n); }
#[derive(Discard)] struct W<T> { t: T }
impl<T: Evens> Evens for W<T> { fn m(&self, n: u32) with {} ends { self.t.m(n); } }",
        "by of(&W { t: L {} }, n);",
        false,
    ),
];

/// Items that `CALLED`'s share: a trait whose method says so of its `n`,
/// and an impl of it for `L`, that ends and that never does.
const SHARED: [(&str, &str); 4] = [
    ("{even}", EVEN),
    (
        "{evens}",
        "trait Evens { fn m(&self, n: u32) with {} ensures n * (n + 1) % 2 == 0; } #[derive(Discard)] struct L {}",
    ),
    (
        "{ends}",
        "impl Evens for L { fn m(&self, n: u32) with {} ends { by even(n); } }",
    ),
    (
        "{never}",
        "impl Evens for L { fn m(&self, _n: u32) with {} { loop {} } }",
    ),
];

/// Where it's called, `{call}`, and what it proves of `n` used, `need(n)`:
/// what's in `main`, and items.
const PLACES: [(&str, &str, &str); 20] = [
    (
        "a function",
        "fn f(n: u32) with {} { if n < 100 { {call} need(n); } }",
        "f(7);",
    ),
    (
        "one that returns",
        "fn f(n: u32) with {} { if n >= 100 { return; } {call} need(n) }",
        "f(7);",
    ),
    (
        "one that ends",
        "fn f(n: u32) with {} ends { if n < 100 { {call} need(n); } }",
        "f(7);",
    ),
    (
        "one whose effects are guessed",
        "fn f(n: u32) { if n < 100 { {call} need(n); } }",
        "f(7);",
    ),
    (
        "a `for`",
        "fn f() with {} { for n in 0..5u32 { {call} need(n); } }",
        "f();",
    ),
    (
        "a `while`",
        "fn f() with {} { let mut n = 0u32; while n < 5 { {call} need(n); n += 1; } }",
        "f();",
    ),
    (
        "a `loop`",
        "fn f(n: u32) with {} { loop { if n >= 100 { break; } {call} need(n); break; } }",
        "f(7);",
    ),
    (
        "a closure",
        "fn f(m: u32) with {} { let g = |n: u32| { if n < 100 { {call} need(n); } }; g(m); }",
        "f(7);",
    ),
    (
        "a closure, of what it captured",
        "fn f(n: u32) with {} { let g = || { if n < 100 { {call} need(n); } }; g(); }",
        "f(7);",
    ),
    (
        "a closure in one",
        "fn f(m: u32) with {} { let g = |k: u32| { let h = |n: u32| { if n < 100 { {call} need(n); } }; h(k); }; g(m); }",
        "f(7);",
    ),
    (
        "a closure in one that ends",
        "fn f() with {} ends { let _g = |n: u32| { if n < 100 { {call} need(n); } }; }",
        "f();",
    ),
    (
        "a method",
        "#[derive(Discard)] struct M { n: u32 } impl M { fn f(&self) with {} { let n = self.n; if n < 100 { {call} need(n); } } }",
        "M { n: 7 }.f();",
    ),
    (
        "a trait's default",
        "#[derive(Discard)] struct M {} trait F { fn f(&self, n: u32) with {} { if n < 100 { {call} need(n); } } } impl F for M {}",
        "M {}.f(7);",
    ),
    (
        "an impl's method",
        "#[derive(Discard)] struct M {} trait F { fn f(&self, n: u32) with {}; } impl F for M { fn f(&self, n: u32) with {} { if n < 100 { {call} need(n); } } }",
        "M {}.f(7);",
    ),
    (
        "a generic function",
        "fn f<T>(_t: &T, n: u32) with {} { if n < 100 { {call} need(n); } }",
        "f(&1u8, 7);",
    ),
    (
        "a nested function",
        "fn f(m: u32) with {} { fn g(n: u32) with {} { if n < 100 { {call} need(n); } } g(m); }",
        "f(7);",
    ),
    (
        "an arm",
        "fn f(m: Option<u32>) with {} { match m { Some(n) if n < 100 => { {call} need(n); } Some(_) => {} None => {} } }",
        "f(Some(7));",
    ),
    (
        "a value's block",
        "fn f(n: u32) -> u32 with {} { let m = if n < 100 { {call} need(n); n } else { 3 }; m }",
        "f(7);",
    ),
    (
        "an `unsafe` block",
        "fn f(n: u32) with {} {
    // SAFETY: nothing is asked.
    unsafe { if n < 100 { {call} need(n); } }
}",
        "f(7);",
    ),
    (
        "what a const's value takes",
        "fn f(n: u32) -> u32 with {} { if n < 100 { {call} need(n); } n } const C: u32 = f(7);",
        "let _ = C;",
    ),
];

#[test]
fn what_is_called_and_where() {
    let mut programs = Vec::new();
    for (called, items, call, holds) in CALLED {
        let mut items = items.to_string();
        for _ in 0..2 {
            for (hole, shared) in SHARED {
                items = items.replace(hole, shared);
            }
        }
        for (place, within, code) in PLACES {
            let want = match (holds, called) {
                (true, _) => Verdict::Ran,
                (false, "nothing") => Verdict::Unproved,
                (false, _) => Verdict::Refused,
            };
            let within = within.replace("{call}", call);
            let src = program(&format!("{items}\n{within}"), code);
            programs.push((format!("{called} / {place}"), want, src));
        }
    }
    all_as_they_say(programs, 100);
}

/// What `even` is given, of a `u32` `n` that's less than 100: each kind of
/// expression that can be after `by`, and whether what's then known is that
/// `n * (n + 1)` is even; or, if it can't be there, `None`.
const GIVEN: [(&str, &str, Option<bool>); 33] = [
    ("the same", "n", Some(true)),
    ("another", "m", Some(false)),
    ("a sum", "n + 0", Some(true)),
    ("more, which says it too", "n + 1", Some(true)),
    ("twice it", "n * 2", Some(false)),
    ("a difference", "n + m - m", Some(true)),
    ("a reference's", "*&n", Some(true)),
    ("a reference's reference's", "**&&n", Some(true)),
    ("a cast", "n as u32", Some(true)),
    ("a cast there and back", "n as u64 as u32", Some(true)),
    ("a tuple's", "(m, n).1", Some(true)),
    ("the other of a tuple", "(m, n).0", Some(false)),
    ("a struct's", "P { x: n, y: m }.x", Some(true)),
    ("the other of a struct", "P { x: n, y: m }.y", Some(false)),
    ("a place's", "p.x", Some(true)),
    ("the other of a place", "p.y", Some(false)),
    ("a call's", "same(n)", Some(true)),
    ("a call's of another", "same(m)", Some(false)),
    ("a call's of a call", "same(same(n))", Some(true)),
    ("a method's", "p.first()", Some(true)),
    ("a call's by a type", "P::first(&p)", Some(true)),
    ("a const", "SEVEN", Some(false)),
    ("a number", "7", Some(false)),
    ("a block's", "{ n }", None),
    ("a branch's", "if n > 0 { n } else { n }", None),
    ("a match's", "match n { _ => n }", None),
    ("a closure's", "(|| n)()", None),
    ("a loop's", "loop { break n; }", None),
    ("a return", "return", None),
    ("what it's set to", "{ k = n; k }", None),
    ("a text's length", "f\"{n}\".len() as u32", None),
    ("a `?`'s", "some(n)?", None),
    ("an unsafe block's", "unsafe { n }", None),
];

#[test]
fn what_it_is_given() {
    let mut programs = Vec::new();
    for (label, given, worth) in GIVEN {
        for (how, call) in [
            ("alone", "by even({});"),
            ("under another", "by both(1, even_of({}));"),
        ] {
            let want = match worth {
                Some(true) => Verdict::Ran,
                Some(false) => Verdict::Unproved,
                None => Verdict::Refused,
            };
            let call = call.replace("{}", given);
            let items = format!(
                "{EVEN}
#[derive(Discard)] struct P {{ x: u32, y: u32 }}
impl P {{ fn first(&self) -> {{ x: u32 | x == self.x }} with {{}} ends {{ self.x }} }}
const SEVEN: u32 = 7;
fn same(n: u32) -> {{ r: u32 | r == n }} with {{}} ends {{ n }}
fn some(n: u32) -> Option<u32> with {{}} ends {{ Some(n) }}
fn even_of(n: u32) -> u32 with {{}} ends ensures n * (n + 1) % 2 == 0 {{ by even(n); n }}
fn both(_a: u32, _b: u32) with {{}} ends {{}}
#[allow(unused_variables, unused_mut)]
fn f(n: u32, m: u32) -> Option<()> with {{}} {{
    if n < 100 && m < 100 {{
        let mut k = 0u32;
        let p = P {{ x: n, y: m }};
        {call}
        need(n);
        let _ = k;
    }}
    Some(())
}}"
            );
            programs.push((
                format!("{label} / {how}"),
                want,
                program(&items, "let _ = f(7, 8);"),
            ));
        }
    }
    all_as_they_say(programs, 20);
}

/// A place, `{p}`, of an `N`, which may be changed: what's around the code
/// that calls a function with it, and what reads its `n`.
const OF_N: [(&str, &str, &str, &str); 11] = [
    ("a variable", "let mut p = N { n: 9 };", "p", ""),
    ("a tuple's", "let mut q = (N { n: 9 }, 1u8);", "q.0", ""),
    (
        "a field's field",
        "let mut q = H { h: H { h: N { n: 9 } } };",
        "q.h.h",
        "",
    ),
    ("a box's", "let mut b = Box::new(N { n: 9 });", "*b", ""),
    (
        "a reference's",
        "let mut p = N { n: 9 }; let r = &mut p;",
        "*r",
        "",
    ),
    (
        "a field's behind a reference",
        "let mut q = (N { n: 9 }, 1u8); let r = &mut q;",
        "r.0",
        "",
    ),
    ("an array's", "let mut a = [N { n: 9 }];", "a[0]", ""),
    (
        "in a closure",
        "let mut p = N { n: 9 }; let mut g = || {",
        "p",
        "}; g();",
    ),
    (
        "in a closure it's moved into",
        "let mut p = N { n: 9 }; let mut g = move || {",
        "p",
        "}; g();",
    ),
    (
        "in a loop",
        "let mut p = N { n: 9 }; for _i in 0..2u8 {",
        "p",
        "}",
    ),
    (
        "one a pattern binds",
        "let mut q = Some(N { n: 9 }); if let Some(p) = &mut q {",
        "*p",
        "}",
    ),
];

/// A call with place `{p}`, whether it leaves that as it was, and whether
/// what it's given has to be named in the message.
const WITH_IT: [(&str, &str, bool); 15] = [
    ("lent to change", "by set(&mut {p});", false),
    ("lent to change, by a method", "by {p}.set_it();", false),
    (
        "lent to change, by its name",
        "by N::set_it(&mut {p});",
        false,
    ),
    (
        "lent to change under another",
        "by seven_of(takes(&mut {p}));",
        false,
    ),
    ("lent to change a part", "by seven(&mut {p}.n);", false),
    ("given up", "by eat({p});", false),
    ("given up, by a method", "by {p}.eat_it();", false),
    (
        "given up in another",
        "by eat_two((N { n: 1 }, {p}));",
        false,
    ),
    ("lent", "by look(&{p});", true),
    ("lent, by a method", "by {p}.look_it();", true),
    ("its number", "by seven_of({p}.n);", true),
    ("lent in another", "by look_two((N { n: 1 }, &{p}));", true),
    ("another, made there", "by set(&mut N { n: {p}.n });", true),
    ("another, given up", "by eat(N { n: {p}.n });", true),
    ("compared", "by yes({p} == N { n: {p}.n });", true),
];

#[test]
fn what_is_there_after_it() {
    let mut programs = Vec::new();
    for (place, before, p, after) in OF_N {
        for (how, call, holds) in WITH_IT {
            let read = match p.strip_prefix('*') {
                // `by (*r).look()` would call a function named `by`.
                Some(r) => {
                    let whole = call.replace("{p}.", &format!("{r}."));
                    (whole.replace("{p}", p), format!("{r}.n"))
                }
                None => (call.replace("{p}", p), format!("{p}.n")),
            };
            let (call, n) = read;
            let items = "use alloc::boxed::Box;
#[derive(Discard, Eq)] struct N { n: usize }
#[derive(Discard)] struct H<T> { h: T }
impl N {
    fn set_it(&mut self) with {} ends ensures self.n == 7 { self.n = 7; }
    fn eat_it(self) with {} ends {}
    fn look_it(&self) with {} ends {}
}
fn set(p: &mut N) with {} ends ensures p.n == 7 { p.n = 7; }
fn takes(p: &mut N) -> usize with {} ends ensures p.n == 7 { p.n = 7; 7 }
fn seven(n: &mut usize) with {} ends ensures *n == 7 { *n = 7; }
fn eat(_p: N) with {} ends {}
fn eat_two(_p: (N, N)) with {} ends {}
fn look(_p: &N) with {} ends {}
fn look_two(_p: (N, &N)) with {} ends {}
fn seven_of(_n: usize) with {} ends {}
fn yes(_b: bool) with {} ends {}";
            let code = format!("{before} {call} if {n} != 9 {{ panic(\"changed\") }} {after}");
            let want = if holds {
                Verdict::Ran
            } else {
                Verdict::Refused
            };
            programs.push((format!("{place} / {how}"), want, program(items, &code)));
        }
    }
    all_as_they_say(programs, 60);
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

/// What a random function may claim of its `n` and `m`: the first half are so
/// of every pair, most of them by induction alone.
const CLAIMS: [&str; 14] = [
    "n * (n + 1) % 2 == 0",
    "n * (n + 1) % 2 == 0 && n + m >= n",
    "(n + m) * (n + m + 1) % 2 == 0",
    "(n + m) * (n + m + 1) % 2 == 0 && n * (n + 1) % 2 == 0",
    "n * n % 2 == n % 2",
    "n * m >= n || m == 0",
    "m * (m + 1) % 2 == 0",
    "n <= m",
    "n % 2 == 0",
    "n % 2 == m % 2",
    "n == 0 || m < 2",
    "n * m % 2 == 0",
    "n > n",
    "n + m != 3",
];

/// Statements of a random function's body, which call one of the program's
/// for what it claims, `inside` a block or not.
fn code(rng: &mut Rng, inside: bool, out: &mut String) {
    for _ in 0..1 + rng.below(2) {
        // Four in five go down, one way or another.
        let (asked, args) = match rng.below(5) {
            0 => [
                ("n < 9", "n, m"),
                ("m < 9", "m, n"),
                ("n > m", "m, n"),
                ("n > 0 && m < 9", "n - 1, m + 1"),
            ][rng.below(4)],
            _ => [
                ("n > 0", "n - 1, m"),
                ("n > 0", "n - 1, m"),
                ("n > 0 && m > 0", "n - 1, m - 1"),
                ("n > 1", "n / 2, m"),
            ][rng.below(4)],
        };
        // One in five is made.
        let by = ["", "by ", "by ", "by ", "by "][rng.below(5)];
        let f = rng.of(&["f", "g"]);
        match rng.below(if inside { 2 } else { 4 }) {
            0 | 1 => out.push_str(&format!("    if {asked} {{ {by}{f}({args}); }}\n")),
            2 => {
                let test = rng.of(&["n == 0", "m == 0", "n > m", "n % 2 == 0"]);
                out.push_str(&format!("    if {test} {{ return; }}\n"));
            }
            _ => {
                let test = rng.of(&["n > m", "n % 2 == 0", "m > 0"]);
                out.push_str(&format!("    if {test} {{\n"));
                code(rng, true, out);
                out.push_str("    } else {\n");
                code(rng, true, out);
                out.push_str("    }\n");
            }
        }
    }
}

/// Two functions that each claim something and may call each other for it.
/// `main` calls the first, of every pair of a few numbers, and looks at
/// whether what it claims is so.
fn random(seed: u64) -> String {
    let mut rng = Rng(seed);
    let mut items = String::new();
    let mut claims = Vec::new();
    for f in ["f", "g"] {
        let by = rng.of(&["n", "n", "n + m", "n, m", "n, 0", "n, 1", "m", "m, n"]);
        let true_too = rng.below(4) > 0;
        let claim = CLAIMS[rng.below(if true_too { 7 } else { 14 })];
        claims.push(claim);
        let mut body = String::new();
        // What an induction needs, more often than not.
        if rng.below(3) > 0 {
            body.push_str(&format!("    if n > 0 {{ by {f}(n - 1, m); }}\n"));
        }
        if body.is_empty() || rng.below(2) == 0 {
            code(&mut rng, false, &mut body);
        }
        items.push_str(&format!(
            "#[allow(unused_variables)]\nfn {f}(n: {{ n: u32 | n <= 9 }}, m: {{ m: u32 | m <= 9 \
             }}) with {{}} ends by {by} ensures {claim} {{\n{body}}}\n"
        ));
    }
    let code = format!(
        "for n in 0..4u32 {{ for m in 0..4u32 {{ by f(n, m); if !({}) {{ panic(\"a lie\") }} \
         by g(n, m); if !({}) {{ panic(\"a lie\") }} }} }}",
        claims[0], claims[1]
    );
    program(&items, &code)
}

/// Of random programs, none that's accepted claims what isn't so, nor
/// breaks what the interpreter checks with its calls made; and there are
/// enough of both, accepted and refused, to say so. `T_BY` says how many to
/// try.
#[test]
fn random_claims_accepted_are_so() {
    let many = std::env::var("T_BY").map_or(600, |n| n.parse().unwrap());
    let seeds: Vec<u64> = (0..many).collect();
    let found = on_threads(&seeds, |&seed| {
        let src = random(seed);
        let got = verdict(&src);
        // Of those that run, how many do so by an induction that isn't made.
        let by = src.split("fn main").next().unwrap().contains("by f(")
            || src.split("fn main").next().unwrap().contains("by g(");
        Some((seed, got, by))
    });
    let ran = (found.iter())
        .filter(|(_, got, by)| *got == Verdict::Ran && *by)
        .count() as u64;
    let refused = (found.iter())
        .filter(|(_, got, _)| *got == Verdict::Refused)
        .count() as u64;
    let off: Vec<String> = (found.iter())
        .filter(|(_, got, _)| matches!(got, Verdict::Off(_) | Verdict::Broke(_)))
        .map(|(seed, got, _)| format!("{seed}: {got:?}\n{}", random(*seed)))
        .collect();
    println!("{ran} ran, {refused} refused, of {many}");
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
    assert!(ran * 25 > many && refused * 10 > many, "{ran} {refused}");
}
