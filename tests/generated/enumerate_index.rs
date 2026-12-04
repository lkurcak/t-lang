//! A generated family of programs that use `enumerate`'s index as less
//! than what its iterator had at most when it was made
//! (docs/117-what-enumerate-counts.md): of each iterator (a slice's, an
//! array's, a list's, a list's by value, `copied`, `rev` and `map` of a
//! slice's, a string's `chars`, `lines` and `split_whitespace`), after
//! nothing, `skip` or `filter`, in a `for`, a `for` that takes a value in
//! its body, or a `while let`, read three ways: taken from the length,
//! indexing a slice as long, and one added to it.
//!
//! Each is accepted and runs, the interpreter's oracle checking that none
//! breaks a refinement. And each taken one further from the length, `n - i
//! - 2`, which the last index would take below 0, is refused.
//!
//! They're about what programs mean, the same on every platform, so they run
//! on Linux alone.

use std::panic::catch_unwind;

/// The iterator `enumerate` is of: the function's parameter, the
/// expression for the iterator, and the one for how many it has at most.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Base {
    Slice,
    Array,
    List,
    ListOwned,
    Copied,
    Rev,
    Map,
    Chars,
    Lines,
    Words,
}

impl Base {
    /// The parameter, the iterator, its length, and the argument `main`
    /// gives.
    fn parts(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Base::Slice => ("a: &[u8]", "a.iter()", "a.len()", "&[1, 2, 3, 4]"),
            Base::Array => ("a: &[u8; 4]", "a.iter()", "a.len()", "&[1, 2, 3, 4]"),
            Base::List => ("l: &List<u8>", "l.iter()", "l.len()", "&list()"),
            Base::ListOwned => ("l: List<u8>", "l.into_iter()", "n", "list()"),
            Base::Copied => ("a: &[u8]", "a.iter().copied()", "a.len()", "&[1, 2, 3, 4]"),
            Base::Rev => ("a: &[u8]", "a.iter().rev()", "a.len()", "&[1, 2, 3, 4]"),
            Base::Map => (
                "a: &[u8]",
                "a.iter().map(|x| *x)",
                "a.len()",
                "&[1, 2, 3, 4]",
            ),
            Base::Chars => ("s: &str", "s.chars()", "s.len()", "\"ab c\""),
            Base::Lines => ("s: &str", "s.lines()", "s.len()", "\"ab\\nc\""),
            Base::Words => ("s: &str", "s.split_whitespace()", "s.len()", "\"ab c\""),
        }
    }
}

const BASES: [Base; 10] = [
    Base::Slice,
    Base::Array,
    Base::List,
    Base::ListOwned,
    Base::Copied,
    Base::Rev,
    Base::Map,
    Base::Chars,
    Base::Lines,
    Base::Words,
];

/// What comes after `enumerate`.
const AFTER: [&str; 3] = ["", ".skip(1)", ".filter(|p| p.0 != 9)"];

/// How the values are taken.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    For,
    /// A `for` that takes a value in its body too.
    ForTaking,
    WhileLet,
}

const FORMS: [Form; 3] = [Form::For, Form::ForTaking, Form::WhileLet];

/// What's done with the index `i`, of length `n`: the expression, a
/// `usize`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Read {
    /// `n - i`.
    FromLength,
    /// `b[i]`, of a slice `b` as long.
    Index,
    /// `i + 1`.
    Next,
}

const READS: [Read; 3] = [Read::FromLength, Read::Index, Read::Next];

/// A program whose `get` reads the index of `base`'s iterator, with
/// `after` after `enumerate`, taken as `form` says, as `read` says, or
/// as `read_by` writes it, if it's given.
fn program(base: Base, after: &str, form: Form, read: Read, read_by: Option<&str>) -> String {
    let (param, iter, n, arg) = base.parts();
    let it = format!("{iter}.enumerate(){after}");
    let value = match read_by {
        Some(r) => r.to_string(),
        None => match read {
            Read::FromLength => format!("{n} - i"),
            Read::Index => "b[i] as usize".to_string(),
            Read::Next => "i + 1".to_string(),
        },
    };
    let lp = match form {
        Form::For => format!("for (i, _x) in {it} {{\n        r = {value};\n    }}"),
        Form::ForTaking => format!(
            "for (i, _x) in it: {it} {{\n        r = {value};\n        let _ = it.next();\n    }}"
        ),
        Form::WhileLet => format!(
            "let mut it = {it};\n    while let Some((i, _x)) = it.next() {{\n        r = {value};\n    }}"
        ),
    };
    // A list given by value: its length is read before the loop uses it up.
    let len = match base {
        Base::ListOwned => "    let n = l.len();\n",
        _ => "",
    };
    // Each argument has 4 values, or bytes. `b`'s refinement can't name
    // `n`, which isn't a parameter: there, `b` is made in `get`.
    let (b_param, b_arg, b_make) = match (base, read) {
        (Base::ListOwned, Read::Index) => (
            String::new(),
            "",
            "    let b = [0u8; 4];\n    if n != 4 {\n        return 0;\n    }\n",
        ),
        (_, Read::Index) => (
            format!(", b: {{ b: &[u8] | b.len() == {n} }}"),
            ", &[0; 4]",
            "",
        ),
        _ => (String::new(), "", ""),
    };
    format!(
        "use alloc::list::List;

fn list() -> {{ l: List<u8> | l.len() == 4 }} with alloc {{
    let mut l = List::new();
    l.push(1);
    l.push(2);
    l.push(3);
    l.push(4);
    l
}}

fn get({param}{b_param}) -> usize with alloc {{
{len}{b_make}    let mut r = 0;
    {lp}
    r
}}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {{
    let mut out = os.stdout;
    out.line(&get({arg}{b_arg}))?;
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

/// The index is less than the length however it's got and read: each
/// program is accepted, and runs.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn enumerate_index_is_below_the_length() {
    let mut off = Vec::new();
    for base in BASES {
        for after in AFTER {
            for form in FORMS {
                for read in READS {
                    let src = program(base, after, form, read, None);
                    match verdict(&src) {
                        Verdict::Ran(out) if !out.is_empty() => {}
                        Verdict::Broke(why) => off.push(format!(
                            "{base:?} × `{after}` × {form:?} × {read:?}: broke: {why}\n{src}"
                        )),
                        got => off.push(format!(
                            "{base:?} × `{after}` × {form:?} × {read:?}: {got:?}\n{src}"
                        )),
                    }
                }
            }
        }
    }
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}

/// And no more: `n - i - 2` would be below 0 at the last index, so each is
/// refused.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn enumerate_index_is_no_further() {
    let mut off = Vec::new();
    for base in BASES {
        for after in AFTER {
            for form in FORMS {
                let (_, _, n, _) = base.parts();
                let by = format!("{n} - i - 2");
                let src = program(base, after, form, Read::FromLength, Some(&by));
                match verdict(&src) {
                    Verdict::Refused(e) if e.contains("`-` may panic") => {}
                    got => off.push(format!("{base:?} × `{after}` × {form:?}: {got:?}\n{src}")),
                }
            }
        }
    }
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}
