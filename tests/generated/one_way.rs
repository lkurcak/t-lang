//! A generated family of values a loop changes that only go one way, with
//! no invariant written (docs/130-one-way.md): a variable, a field through
//! a reference and a list's length, each known as the loop starts, and
//! needed as it was each time round, as a divisor of 1 or more, an index
//! from the end, or one of the list's last before the loop. A body that
//! only moves it the way that keeps what's needed is proved; one that may
//! move it the other way, now or on some path, or that lends it to what
//! says nothing of it, is refused.
//!
//! In a `for` over an array, a `while` and a `loop`, of ten values each.
//! A body refused here goes wrong when it runs, by the second time round
//! or soon after, so a program accepted wrongly divides by 0 or reads past
//! an end, and the interpreter's oracle says so. Each accepted has its
//! guesses in `f`, as `t mono` prints it, which the interpreter checks at
//! the loop's head, each time round.
//!
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone.

use std::panic::catch_unwind;

/// What the loop changes, and what it needs of it: `{v}` the value as the
/// bodies say it, `start` what's said before the loop, `need` what reads
/// it each time round.
struct Value {
    name: &'static str,
    v: &'static str,
    start: &'static str,
    need: &'static str,
}

fn values() -> Vec<Value> {
    vec![
        Value {
            name: "variable",
            v: "r",
            start: "let mut r: u8 = 1;",
            need: "q = 100 / r;",
        },
        Value {
            name: "field",
            v: "t.r",
            start: "",
            need: "q = 100 / t.r;",
        },
        Value {
            name: "index down",
            v: "i",
            start: "let mut i: usize = a.len();",
            need: "if i > 0 { q = a[i - 1]; }",
        },
        Value {
            name: "length",
            v: "l",
            start: "",
            need: "q = l[last];",
        },
    ]
}

/// A body: what it does to the value each time round (`{v}`, and `k`,
/// which counts the times round from 1), of which values, and whether it
/// keeps what's needed.
struct Body {
    name: &'static str,
    code: &'static str,
    of: &'static [&'static str],
    holds: bool,
}

fn bodies() -> Vec<Body> {
    let scalar: &[&str] = &["variable", "field"];
    let index: &[&str] = &["index down"];
    let list: &[&str] = &["length"];
    vec![
        Body {
            name: "adds one",
            code: "if {v} < 100 { {v} = {v} + 1; }",
            of: scalar,
            holds: true,
        },
        Body {
            name: "doubles",
            code: "if {v} < 100 { {v} = {v} * 2; }",
            of: scalar,
            holds: true,
        },
        Body {
            name: "adds one some times",
            code: "if k % 3 == 0 && {v} < 100 { {v} = {v} + 1; }",
            of: scalar,
            holds: true,
        },
        // Of the variable, which starts at 1: the field is only known to
        // start at 1 or more, so 1 may be less.
        Body {
            name: "starts again",
            code: "if {v} > 50 { {v} = 1; } else { {v} = {v} + 1; }",
            of: &["variable"],
            holds: true,
        },
        Body {
            name: "takes one",
            code: "if {v} > 0 { {v} = {v} - 1; }",
            of: scalar,
            holds: false,
        },
        Body {
            name: "goes to 0",
            code: "{v} = {v} - {v};",
            of: scalar,
            holds: false,
        },
        Body {
            name: "up and down",
            code: "if k % 2 == 0 && {v} < 100 { {v} = {v} + 1; } else if {v} > 0 { {v} = {v} - 1; }",
            of: scalar,
            holds: false,
        },
        Body {
            name: "down at a continue",
            code: "if k == 1 && {v} > 0 { {v} = {v} - 1; continue; } if {v} < 100 { {v} = {v} + 1; }",
            of: scalar,
            holds: false,
        },
        Body {
            name: "lent to what says nothing",
            code: "zero(&mut {v});",
            of: scalar,
            holds: false,
        },
        Body {
            name: "counts down",
            code: "if {v} > 0 { {v} = {v} - 1; }",
            of: index,
            holds: true,
        },
        Body {
            name: "halves",
            code: "{v} = {v} / 2;",
            of: index,
            holds: true,
        },
        Body {
            name: "counts up",
            code: "if {v} < 100 { {v} = {v} + 1; }",
            of: index,
            holds: false,
        },
        Body {
            name: "counts up at a continue",
            code: "if k == 1 { {v} = {v} + 1; continue; } if {v} > 0 { {v} = {v} - 1; }",
            of: index,
            holds: false,
        },
        Body {
            name: "pushes",
            code: "{v}.push(k as u8);",
            of: list,
            holds: true,
        },
        Body {
            name: "pushes some times",
            code: "if k % 2 == 0 { {v}.push(1); {v}.push(2); }",
            of: list,
            holds: true,
        },
        Body {
            name: "pops",
            code: "let _ = {v}.pop();",
            of: list,
            holds: false,
        },
        Body {
            name: "pushes and pops",
            code: "{v}.push(1); let _ = {v}.pop(); let _ = {v}.pop();",
            of: list,
            holds: false,
        },
        Body {
            name: "lent to what says nothing",
            code: "shrink({v});",
            of: list,
            holds: false,
        },
    ]
}

/// A loop of ten times round, `{body}` its body: its head and what it
/// does each time round before the body.
fn looped(kind: &str, body: &str) -> String {
    match kind {
        "for" => format!("for _x in b {{\n        k = k + 1;\n        {body}\n    }}"),
        "while" => format!("while k < 10 {{\n        k = k + 1;\n        {body}\n    }}"),
        _ => format!(
            "loop {{\n        if k >= 10 {{\n            break;\n        }}\n        k = k + \
             1;\n        {body}\n    }}"
        ),
    }
}

/// The program whose `f` changes `value` with `body` in a loop of `kind`.
fn program(value: &Value, body: &Body, kind: &str) -> String {
    let code = format!(
        "{}\n        {}",
        value.need,
        body.code.replace("{v}", value.v)
    );
    let code = looped(kind, &code);
    format!(
        "// {} / {} / {kind}
use alloc::list::List;

#[derive(Discard)]
struct T {{
    r: u8,
}}

fn zero(r: &mut u8) with {{}} {{
    *r = 0;
}}

fn shrink(l: &mut List<u8>) with {{}} {{
    let _ = l.pop();
    let _ = l.pop();
}}

fn f(a: &[u8; 10], b: &[u8; 10], t: &mut T, l: &mut List<u8>) -> u8 with alloc {{
    if t.r == 0 || l.len() == 0 {{
        return 0;
    }}
    let last = l.len() - 1;
    {start}
    let mut q: u8 = 0;
    let mut k: u8 = 0;
    {code}
    q
}}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {{
    let mut out = os.stdout;
    let mut t = T {{ r: 1 }};
    let mut l: List<u8> = List::new();
    l.push(7);
    out.line(&f(&[3; 10], &[2; 10], &mut t, &mut l))?;
    Ok(())
}}
",
        value.name,
        body.name,
        start = value.start,
    )
}

/// What the checker and then the interpreter made of a program: refused;
/// run, with what it printed, and whether `f` has a guess for the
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
    let guessed = (lowered.render_only(&|name| name == "f")).contains(" guessed ");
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

/// Each body of each value it's of, in a loop of `kind`: accepted and run
/// where it holds, with its guesses for the interpreter to check, else
/// refused for what reads the value.
fn one_way(kind: &str) {
    let mut off = Vec::new();
    let mut ran = 0;
    for value in values() {
        for body in bodies().into_iter().filter(|b| b.of.contains(&value.name)) {
            let src = program(&value, &body, kind);
            ran += 1;
            match (body.holds, verdict(&src)) {
                (true, Verdict::Ran(out, true)) if !out.is_empty() => {}
                (false, Verdict::Refused(e))
                    if e.contains("may panic") || e.contains("can't prove") => {}
                (_, Verdict::Broke(why)) => off.push(format!(
                    "{} / {}: broke: {why}\n{src}",
                    value.name, body.name
                )),
                (_, got) => off.push(format!("{} / {}: {got:?}\n{src}", value.name, body.name)),
            }
        }
    }
    assert!(ran > 20, "{ran}");
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn in_a_for() {
    one_way("for");
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn in_a_while() {
    one_way("while");
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn in_a_loop() {
    one_way("loop");
}
