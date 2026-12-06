//! A generated family of counts kept by hand in a `for`, with no invariant
//! written (docs/123-counts-inferred.md): a `u8` that a body changes by at
//! most one with each value, up from 0 or down from 255, is proved not to
//! overflow where its iterator has 255 values at most, and refused where it
//! has 256; a body that may change it by more, or give the iterator more
//! than it had, is refused either way.
//!
//! The iterators: an array by reference, by value and by `&mut`, a slice
//! and its `iter`, `copied`, `filter`, `map`, `enumerate` and `rev`, a list
//! by reference and by value, and a string's `chars`, `lines` and
//! `split_whitespace`. Each value they give is as big as it can be for the
//! body (a count's condition holds of every one), so a program accepted
//! wrongly overflows when it runs, and the interpreter's oracle says so.
//! It checks the guesses themselves too, at the loop's head, each time
//! round: each program accepted has them in its `count`, as `t mono`
//! prints it, and runs with none failing.
//!
//! They're about what programs mean, the same on every platform, so they run
//! on Linux alone.

use std::panic::catch_unwind;

/// An iterator: the parameter it's made from (`{N}` its length), the
/// `for`'s head, its value read as a `u8` from 0 to 4, an iterator of the
/// head's type with none left and one that starts again, if those can be
/// written, and the argument `main` gives (`{N}` again).
struct Head {
    name: &'static str,
    param: &'static str,
    head: &'static str,
    read: &'static str,
    empty: Option<&'static str>,
    again: Option<&'static str>,
    arg: Arg,
}

/// What `main` gives: an array of 2s, a list of 2s, or a string of `N`
/// copies of a character.
#[derive(Clone, Copy)]
enum Arg {
    Array(&'static str),
    List(&'static str),
    Str(char),
}

fn heads() -> Vec<Head> {
    let slice = "s: { s: &[u8] | s.len() == {N} }";
    let empty = Some("core::slice::empty::<u8>().iter()");
    vec![
        Head {
            name: "array by reference",
            param: "a: &[u8; {N}]",
            head: "a",
            read: "*x % 3",
            empty,
            again: Some("a.iter()"),
            arg: Arg::Array("&a"),
        },
        Head {
            name: "array by value",
            param: "a: [u8; {N}]",
            head: "a",
            read: "x % 3",
            empty: None,
            again: None,
            arg: Arg::Array("a"),
        },
        Head {
            name: "array by mutable reference",
            param: "a: &mut [u8; {N}]",
            head: "a",
            read: "*x % 3",
            empty: Some("core::slice::empty_mut::<u8>().iter_mut()"),
            again: None,
            arg: Arg::Array("&mut a"),
        },
        Head {
            name: "slice",
            param: slice,
            head: "s",
            read: "*x % 3",
            empty,
            again: Some("s.iter()"),
            arg: Arg::Array("&a"),
        },
        Head {
            name: "slice's iter",
            param: slice,
            head: "s.iter()",
            read: "*x % 3",
            empty,
            again: Some("s.iter()"),
            arg: Arg::Array("&a"),
        },
        Head {
            name: "copied",
            param: slice,
            head: "s.iter().copied()",
            read: "x % 3",
            empty: Some("core::slice::empty::<u8>().iter().copied()"),
            again: Some("s.iter().copied()"),
            arg: Arg::Array("&a"),
        },
        Head {
            name: "filter",
            param: slice,
            head: "s.iter().filter(|x| **x != 9)",
            read: "*x % 3",
            empty: None,
            again: None,
            arg: Arg::Array("&a"),
        },
        Head {
            name: "map",
            param: slice,
            head: "s.iter().map(|x| *x)",
            read: "x % 3",
            empty: None,
            again: None,
            arg: Arg::Array("&a"),
        },
        Head {
            name: "enumerate",
            param: slice,
            head: "s.iter().enumerate()",
            read: "*x.1 % 3",
            empty: None,
            again: Some("s.iter().enumerate()"),
            arg: Arg::Array("&a"),
        },
        Head {
            name: "rev",
            param: slice,
            head: "s.iter().rev()",
            read: "*x % 3",
            empty: None,
            again: Some("s.iter().rev()"),
            arg: Arg::Array("&a"),
        },
        Head {
            name: "list by reference",
            param: "l: { l: &List<u8> | l.len() == {N} }",
            head: "l",
            read: "*x % 3",
            empty,
            again: Some("l.iter()"),
            arg: Arg::List("&list()"),
        },
        Head {
            name: "list by value",
            param: "l: { l: List<u8> | l.len() == {N} }",
            head: "l",
            read: "x % 3",
            empty: None,
            again: None,
            arg: Arg::List("list()"),
        },
        Head {
            name: "chars",
            param: "t: { t: &str | t.len() == {N} }",
            head: "t.chars()",
            read: "(x as u32 % 3) as u8",
            empty: None,
            again: Some("t.chars()"),
            arg: Arg::Str('b'),
        },
        Head {
            name: "lines",
            param: "t: { t: &str | t.len() == {N} }",
            head: "t.lines()",
            read: "(x.len() % 3) as u8 + 2",
            empty: None,
            again: Some("t.lines()"),
            arg: Arg::Str('\n'),
        },
        Head {
            name: "words",
            param: "t: { t: &str | t.len() == {N} }",
            head: "t.split_whitespace()",
            read: "(x.len() % 3) as u8",
            empty: None,
            again: Some("t.split_whitespace()"),
            arg: Arg::Str('b'),
        },
    ]
}

/// A body: what it does with each value (`{read}` the value, `{empty}`
/// and `{again}` the head's iterators), where `n` starts, and whether it's
/// proved where the iterator has 255 values.
struct Body {
    name: &'static str,
    code: &'static str,
    start: u8,
    holds: bool,
}

fn bodies() -> Vec<Body> {
    let up = |name, code, holds| Body {
        name,
        code,
        start: 0,
        holds,
    };
    let down = |name, code, holds| Body {
        name,
        code,
        start: 255,
        holds,
    };
    vec![
        up("counts each", "n = n + 1;", true),
        up("counts some", "if {read} > 1 { n += 1; }", true),
        up(
            "counts on both branches",
            "if {read} > 1 { n += 1; } else { n = n + 1; }",
            true,
        ),
        up(
            "counts and skips",
            "n += 1; if {read} == 1 { let _ = it.next(); }",
            true,
        ),
        up(
            "counts at a continue",
            "if {read} > 1 { n += 1; continue; } n += 1;",
            true,
        ),
        up(
            "counts and breaks",
            "n += 1; if {read} == 1 { break; }",
            true,
        ),
        up("starts from 0", "if {read} == 0 { n = 0; } n += 1;", true),
        up(
            "empties it",
            "n += 1; if {read} == 1 { it = {empty}; }",
            true,
        ),
        up("counts twice", "n += 1; n += 1;", false),
        up(
            "counts twice at a continue",
            "n += 1; if {read} > 1 { n += 1; continue; }",
            false,
        ),
        // Each `+=` fits, but the guess doesn't hold along the `continue`:
        // after 50 values `n` is 100, and the other 205 take it past 255.
        up(
            "counts two at a continue while there's room",
            "if n < 100 { n += 2; continue; } n += 1;",
            false,
        ),
        up("adds the value", "n = n + {read};", false),
        up(
            "starts it again",
            "n += 1; if n == 9 { it = {again}; }",
            false,
        ),
        up("lends it out", "n += 1; drain(&mut it);", false),
        down("counts down", "n = n - 1;", true),
        down("counts some down", "if {read} > 1 { n -= 1; }", true),
        down("counts down twice", "n -= 1; n -= 1;", false),
    ]
}

/// The program that counts with `body` over `head`'s `n` values.
fn program(head: &Head, body: &Body, n: usize) -> Option<String> {
    let mut code = body.code.replace("{read}", head.read);
    if code.contains("{empty}") {
        code = code.replace("{empty}", head.empty?);
    }
    if code.contains("{again}") {
        code = code.replace("{again}", head.again?);
    }
    let param = head.param.replace("{N}", &n.to_string());
    let (setup, arg) = match head.arg {
        Arg::Array(arg) => (format!("let mut a = [2u8; {n}];"), arg.to_string()),
        Arg::List(arg) => (String::new(), arg.to_string()),
        Arg::Str(c) => (String::new(), format!("{:?}", c.to_string().repeat(n))),
    };
    Some(format!(
        "// {} / {} / {n}
use alloc::list::List;

fn list() -> {{ l: List<u8> | l.len() == {n} }} with alloc {{
    let mut l = List::new();
    let mut i: usize = 0;
    while i < {n} invariant l.len() == i && i <= {n} {{
        l.push(2);
        i = i + 1;
    }}
    l
}}

fn drain<I: Iterator>(it: &mut I) where I::Item: Discard {{
    while let Some(_x) = it.next() {{}}
}}

fn count({param}) -> u8 with alloc {{
    let mut n: u8 = {start};
    for x in it: {head} {{
        {code}
    }}
    n
}}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {{
    let mut out = os.stdout;
    {setup}
    out.line(&count({arg}))?;
    Ok(())
}}
",
        head.name,
        body.name,
        start = body.start,
        head = head.head,
    ))
}

/// What the checker and then the interpreter made of a program: refused;
/// run, with what it printed, and whether `count` has a guess for the
/// interpreter to check; or stopped as the checker's mistake.
#[derive(Debug)]
enum Verdict {
    Refused(String),
    Ran(String, bool),
    Broke(String),
}

fn verdict(src: &str) -> Verdict {
    let checked = t_lang::check_source(src);
    let program = match checked.result {
        Ok(p) => p,
        Err(e) => return Verdict::Refused(e.render_in(&checked.sources)),
    };
    let lowered = program.lower();
    let guessed = (lowered.render_only(&|name| name == "count")).contains(" guessed ");
    let run = catch_unwind(|| {
        let mut terminal = t_lang::interp::Captured::default();
        let _ = t_lang::interp::run(&lowered, &mut terminal);
        terminal.out
    });
    match run {
        Ok(out) => {
            let out = String::from_utf8_lossy(&out).trim_end().to_string();
            Verdict::Ran(out, guessed)
        }
        Err(panic) => {
            let why = (panic.downcast_ref::<String>().cloned())
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            Verdict::Broke(why)
        }
    }
}

/// Each body over each head of `n` values, `n` 255 or 256: accepted and
/// run where it holds and fits, with its guesses for the interpreter to
/// check, else refused for the count.
fn counts(n: usize, up: bool) {
    let mut off = Vec::new();
    let mut ran = 0;
    for head in heads() {
        for body in bodies().into_iter().filter(|b| (b.start == 0) == up) {
            let Some(src) = program(&head, &body, n) else {
                continue;
            };
            ran += 1;
            let fits = body.holds && n == 255;
            match (fits, verdict(&src)) {
                (true, Verdict::Ran(out, true)) if !out.is_empty() => {}
                (false, Verdict::Refused(e)) if e.contains("may panic") => {}
                (_, Verdict::Broke(why)) => off.push(format!(
                    "{} / {}: broke: {why}\n{src}",
                    head.name, body.name
                )),
                (_, got) => off.push(format!("{} / {}: {got:?}\n{src}", head.name, body.name)),
            }
        }
    }
    assert!(ran > 40, "{ran}");
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn counts_up_fit_in_what_the_iterator_had() {
    counts(255, true);
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn counts_up_past_it_are_refused() {
    counts(256, true);
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn counts_down_fit_too() {
    counts(255, false);
    counts(256, false);
}
