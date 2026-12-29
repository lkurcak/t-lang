//! A generated family of references used as others (*coerced*), and of
//! functions used as ones that may do more: each chain of `&`, `&mut` and
//! `Box` up to `LONGEST` long, given in each place where another one is
//! wanted, and lent there again by a `&` or a `&mut`, or compared. What's at
//! the end of a chain may hold a slice or a `str` that's wanted: an array, a
//! `List` or a `String`.
//!
//! The checker says of an expression that its value is used as another
//! (`Checker::coerce`), `&**e`, and whatever lowers the expression has to
//! make that other value. The borrow checker's lowering of `&x`, of a `let`
//! with a pattern and of the right side of `==` asked only where `x` is,
//! and used what's there. So from 0.35.0 or before to 0.152.4 a `&m` given
//! where a `&&T` is wanted lent `m` and not `*m`, which could then be freed
//! under it, and `name == n`, of a `&str` and a `&&str`, compared a string
//! with an address. And `&mut f`, of a function that can't panic, was used
//! as a `&mut` of one that may, which could then be written there.
//!
//! Each program is refused, or runs with the interpreter's oracle quiet and
//! prints what it says it should. One with a lie in it writes to what was
//! lent before what was got through it is read, or through it to what isn't
//! `mut`: it's refused, or what's read was a copy, and is what it was.
//!
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone.

use crate::cores::on_all_cores;
use std::panic::catch_unwind;

/// The longest chain, and one in how many of the programs is tried: a prime,
/// so that those tried have each of what the programs are made of. With
/// chains of three and every program of each test, it's half a minute on 48
/// cores with `--profile quick`: for a change to what's coerced, or to what
/// lowers it.
const LONGEST: usize = 2;
const ONE_IN: usize = 11;

/// What's lent: its type, what it's wanted as at the end of a chain, a value,
/// another that's greater, and what's read of a reference `r` to it.
struct Of {
    ty: &'static str,
    wanted: &'static [&'static str],
    first: &'static str,
    second: &'static str,
    read: &'static str,
}

const OF: &[Of] = &[
    Of {
        ty: "u8",
        wanted: &["u8"],
        first: "7u8",
        second: "9u8",
        read: "*r",
    },
    Of {
        ty: "[u8; 1]",
        wanted: &["[u8; 1]", "[u8]"],
        first: "[7u8]",
        second: "[9u8]",
        read: "r[0]",
    },
    Of {
        ty: "&'static str",
        wanted: &["&'static str", "str"],
        first: "\"7\"",
        second: "\"9\"",
        read: "*r",
    },
    Of {
        ty: "List<u8>",
        wanted: &["List<u8>", "[u8]"],
        first: "List::from_slice(&[7u8])",
        second: "List::from_slice(&[9u8])",
        read: "r[0]",
    },
    Of {
        ty: "String",
        wanted: &["String", "str"],
        first: "String::from(\"7\")",
        second: "String::from(\"9\")",
        read: "*r",
    },
    Of {
        ty: "S",
        wanted: &["S"],
        first: "S { v: 7 }",
        second: "S { v: 9 }",
        read: "r.v",
    },
];

const HEAD: &str = "use alloc::boxed::Box;
use alloc::list::List;
use alloc::string::String;

#[derive(Discard, Eq, Ord)]
struct S { v: u8 }

#[derive(Discard)]
struct H<T> { h: T }

trait Get { type G; fn get(&self) -> Self::G; fn take(self) -> Self::G; }

impl<'b> Get for &'b S {
    type G = &'b S;
    fn get(&self) -> &'b S { *self }
    fn take(self) -> &'b S { self }
}

impl S { fn me(&self) -> &S { self } }

fn id<T>(x: T) -> T { x }
fn two<'a, 'b>(s: &'a &'b S) -> &'b S { *s }
fn one<'b>(s: &'b S) -> &'b S { s }
fn list<'a, 'b>(s: &'a [&'b S]) -> &'b S { match s.last() { Some(x) => *x, None => panic(\"\") } }
fn pair<'a, 'b>(s: &'a (&'b S, u8)) -> &'b S { s.0 }
fn maybe<'a, 'b>(s: &'a Option<&'b S>) -> &'b S { match s { Some(x) => *x, None => panic(\"\") } }
fn put<'a, 'b>(d: &'a mut &'b S, s: &'b S) { *d = s; }

";

/// How what's at the end of a chain is given, `@`.
const GIVEN: &[&str] = &[
    "@",
    "&@",
    "&mut @",
    "id(@)",
    "{ @ }",
    "&id(@)",
    "&mut id(@)",
    "&{ @ }",
    "H { h: @ }.h",
    "&mut H { h: @ }.h",
    "if yes { @ } else { @ }",
];

/// What's wanted, before what it's of.
const WANTED: &[&[&str]] = &[
    &["&"],
    &["&", "&"],
    &["&mut "],
    &["&mut ", "&"],
    &["&", "&", "&"],
];

/// More places than an argument's, a `let`'s and a field's, each a `&S`.
const PLACES: &[&str] = &[
    "@.get()",
    "(&@).get()",
    "@.take()",
    "@.me()",
    "list(&[@])",
    "list([@].as_slice())",
    "list(&[&*z, @])",
    "pair(&(@, 1))",
    "maybe(&Some(@))",
    "two(if yes { &@ } else { &z })",
    "two(&loop { break @; })",
    "two(match yes { true => &@, false => &z })",
    "one(if yes { @ } else { z })",
    "(|| two(&@))()",
    "(|| one(@))()",
    "{ let q: &&S = &@; *q }",
    "{ let w: [&S; 1] = [@]; w[0] }",
    "{ let w: (&S, u8) = (@, 1); w.0 }",
    "{ let mut w: &S = z; put(&mut w, @); w }",
    "{ let mut w: &S = z; w = @; w }",
    "{ let w: &[&S] = &[@]; w[0] }",
    "{ let &w: &&S = &@; w }",
    "{ let &w: &&S = @; w }",
    "{ let S { v: _ }: &S = @; @ }",
    "{ let (w, _): (&S, u8) = (@, 2); w }",
    "two(&&*@)",
    "two(&one(@))",
    "two(id(&@))",
    "two(&{ let t: &S = @; t })",
];

const BOTH: &str = "{alloc, panic}";

const LINKS: [&str; 3] = ["&", "&mut ", "box"];

/// Every chain up to `LONGEST` long, the innermost first, which is never a
/// box: that would own what it's of.
fn chains() -> Vec<Vec<&'static str>> {
    let mut all: Vec<Vec<&str>> = vec![vec!["&"], vec!["&mut "]];
    let mut last = all.clone();
    for _ in 1..LONGEST {
        last = (last.iter())
            .flat_map(|c| LINKS.map(|l| [&c[..], &[l]].concat()))
            .collect();
        all.extend(last.clone());
    }
    all
}

/// `a`, a `ty` of `value`, and a chain to it: the `let`s, the name of the
/// chain's end, and each place that can be written that `a` is in.
fn lent(chain: &[&str], ty: &str, value: &str) -> (String, String, Vec<String>) {
    let mut lets = format!("    let mut a: {ty} = {value};\n    let yes = true;\n");
    let mut last = "a".to_string();
    let mut writes = vec!["a".to_string()];
    for (k, link) in chain.iter().enumerate() {
        let value = match *link {
            "box" => format!("Box::new({last})"),
            link => format!("{link}{last}"),
        };
        lets += &format!("    let mut p{k} = {value};\n");
        last = format!("p{k}");
        if chain[..=k].iter().all(|l| *l != "&") {
            writes.push(format!("{}{last}", "*".repeat(k + 1)));
        }
    }
    (lets, last, writes)
}

/// A program, as the function it's checked in, and what it prints if it's
/// taken; and those with a lie in them, tried only if it's taken.
struct Case {
    honest: String,
    lies: Vec<String>,
    prints: &'static str,
}

/// The function that has `items` and `body`, and says it has `effects`.
fn function(items: &str, effects: &str, body: &str) -> String {
    format!(
        "fn @(out: &mut std::io::Stdout) -> Result<(), std::io::Error> with {effects} \
         {{\n{items}{body}    Ok(())\n}}\n"
    )
}

/// The program that calls each of `functions`.
fn program(functions: &[&str]) -> String {
    let named = |(i, f): (usize, &&str)| f.replacen('@', &format!("case_{i}"), 1);
    let functions_text: String = functions.iter().enumerate().map(named).collect();
    let calls: String = (0..functions.len())
        .map(|i| format!("    case_{i}(&mut out)?;\n"))
        .collect();
    format!(
        "{HEAD}{functions_text}\nfn main(os: std::Os) -> Result<(), std::io::Error> \
         with {{alloc, panic}} {{\n    let mut out = os.stdout;\n{calls}    Ok(())\n}}\n"
    )
}

/// What's got through each chain, from each place, and read after what was
/// lent is written to.
fn got() -> Vec<Case> {
    let mut cases = Vec::new();
    for of in OF {
        for chain in chains() {
            let (lets, last, writes) = lent(&chain, of.ty, of.first);
            let mut add = |items: &str, get: String| {
                let body = |write: &str| {
                    let read = format!("    out.line(&{})?;\n", of.read);
                    function(items, BOTH, &format!("{lets}{get}{write}{read}"))
                };
                let lies = (writes.iter())
                    .map(|w| body(&format!("    {w} = {};\n", of.second)))
                    .collect();
                cases.push(Case {
                    honest: body(""),
                    lies,
                    prints: "7\n",
                });
            };
            for (links, to) in WANTED
                .iter()
                .flat_map(|w| of.wanted.iter().map(move |t| (w, t)))
            {
                let outer = links.len() - 1;
                let names = [&["'a", "'c"][..outer], &["'b"]].concat();
                let part = |(l, n): (&&str, &&str)| l.replacen('&', &format!("&{n} "), 1);
                let parts: Vec<String> = links.iter().zip(&names).map(part).collect();
                let items = format!(
                    "fn th<{}>(s: {}{to}) -> {}{to} {{ {}s }}\n",
                    names.join(", "),
                    parts.concat(),
                    parts[outer],
                    "*".repeat(outer),
                );
                let t = format!("{}{to}", links.concat());
                // A reference is never used as one to more of them.
                let enough = |g: &&&str| chain.len() + g.matches('&').count() > outer;
                for given in GIVEN.iter().filter(enough) {
                    let e = given.replace('@', &last);
                    add(&items, format!("    let r = th({e});\n"));
                    add(
                        &items,
                        format!("    let w: {t} = {e};\n    let r = th(w);\n"),
                    );
                    let held =
                        format!("    let h: H<{t}> = H {{ h: {e} }};\n    let r = th(h.h);\n");
                    add(&items, held);
                }
            }
            if of.ty == "S" {
                let z = "    let other = S { v: 1 };\n    let z = &other;\n";
                for place in PLACES {
                    for e in ["@", "*@", "(&@)", "(&mut @)", "(&*@)", "id(@)"] {
                        let get = place.replace('@', &e.replace('@', &last));
                        add("", format!("{z}    let r = {get};\n"));
                    }
                }
            }
        }
    }
    cases
}

/// A `&T` written through each `&mut &T`, and then what the chain points to:
/// `b` isn't `mut`, so it's what it was. Each program has the lie.
fn written() -> Vec<Case> {
    let mut cases = Vec::new();
    for of in OF {
        for chain in chains() {
            let (lets, last, writes) = lent(&chain, of.ty, of.second);
            for given in GIVEN.iter().filter(|g| g.starts_with("&mut")) {
                for write in &writes {
                    let items = format!(
                        "fn set<'a, 'b>(d: &'a mut &'b {0}, s: &'b {0}) {{ *d = s; }}\n",
                        of.ty
                    );
                    let body = format!(
                        "{lets}    let b: {} = {};\n    set({}, &b);\n    {write} = {};\n    \
                         let r = &b;\n    out.line(&{})?;\n",
                        of.ty,
                        of.first,
                        given.replace('@', &last),
                        of.second,
                        of.read
                    );
                    cases.push(Case {
                        honest: function(&items, BOTH, &body),
                        lies: Vec::new(),
                        prints: "7\n",
                    });
                }
            }
        }
    }
    cases
}

/// Each chain on the right of each comparison, of a value that's equal and
/// of one that's greater, with each `&T` and `&&T` on the left.
fn compared() -> Vec<Case> {
    let mut cases = Vec::new();
    for of in OF {
        for chain in chains() {
            let lefts = of.wanted.iter().flat_map(|to| [(to, false), (to, true)]);
            for ((to, two), given) in lefts.flat_map(|l| GIVEN.iter().map(move |g| (l, g))) {
                let mut body = String::new();
                for value in [of.first, of.second] {
                    let (lets, last, _) = lent(&chain, of.ty, value);
                    let e = given.replace('@', &last);
                    let left = match two {
                        true => format!("let k: &{to} = &own;\n    let l = &k;"),
                        false => format!("let l: &{to} = &own;"),
                    };
                    let own = format!("    let own: {} = {};\n    {left}\n", of.ty, of.first);
                    // Each by itself, as what's given may be used up.
                    for op in ["==", "!=", "<", ">="] {
                        body +=
                            &format!("    {{\n{lets}{own}    out.line(&(l {op} {e}))?;\n    }}\n");
                    }
                }
                cases.push(Case {
                    honest: function("", BOTH, &body),
                    lies: Vec::new(),
                    prints: "true\nfalse\nfalse\ntrue\nfalse\ntrue\ntrue\nfalse\n",
                });
            }
        }
    }
    cases
}

/// A function that can't panic, and a closure, lent as one that may, by
/// each chain: one that's called there, and one that's replaced there by a
/// function that does and then called where it is, by a `main` that says it
/// can't panic.
fn functions() -> Vec<Case> {
    let items = "    fn seven() -> u8 with {} { 7 }
fn boom() -> u8 with panic { panic(\"boom\") }
fn call(f: &fn() -> u8 with panic) -> u8 with panic { f() }
fn call_two(f: &&fn() -> u8 with panic) -> u8 with panic { f() }
fn set(f: &mut fn() -> u8 with panic) { *f = boom; }
";
    let mut cases = Vec::new();
    let all = [vec![Vec::new()], chains()].concat();
    let of = all.iter().flat_map(|c| [(c, "seven"), (c, "|| 7u8")]);
    for ((chain, value), given) in of.flat_map(|c| GIVEN.iter().map(move |g| (c, g))) {
        let ty = if value == "seven" {
            "fn() -> u8 with {}"
        } else {
            "_"
        };
        let (lets, last, _) = lent(chain, ty, value);
        let f = format!("{}{last}", "*".repeat(chain.len()));
        let e = given.replace('@', &f);
        for (effects, use_it) in [
            (BOTH, format!("let n = call({e});")),
            (BOTH, format!("let n = call_two(&{e});")),
            ("alloc", format!("set({e});\n    let n = ({f})();")),
        ] {
            let body = format!("{lets}    {use_it}\n    out.line(&n)?;\n");
            cases.push(Case {
                honest: function(items, effects, &body),
                lies: Vec::new(),
                prints: "7\n",
            });
        }
    }
    cases
}

/// Whether the program of `function` is taken, or that it stops `t`.
fn taken(function: &str) -> Result<bool, String> {
    let src = program(&[function]);
    let path = std::path::Path::new("a.t");
    catch_unwind(|| {
        t_lang::check_only_files(path, &src, &t_lang::no_files)
            .result
            .is_ok()
    })
    .map_err(|_| format!("stops `t`:\n{src}"))
}

/// Runs the program of `cases`, each taken alone, and says what's wrong with
/// what it prints: one program, as each would have what it calls of the
/// library proved again. If it stops, each of the halves is asked.
fn run(cases: &[(&str, &str)]) -> Vec<String> {
    let functions: Vec<&str> = cases.iter().map(|(f, _)| *f).collect();
    let src = program(&functions);
    let ran = catch_unwind(|| {
        let checked = t_lang::check_source(&src);
        let program = checked.result.map_err(|e| e.message)?;
        let mut terminal = t_lang::interp::Captured::default();
        t_lang::interp::run(&program.lower(), &mut terminal).map_err(|e| e.message)?;
        Ok::<_, String>(String::from_utf8_lossy(&terminal.out).to_string())
    });
    let wants: String = cases.iter().map(|(_, prints)| *prints).collect();
    match (ran, cases) {
        (Ok(Ok(printed)), _) if printed == wants => Vec::new(),
        (ran, [_]) => vec![match ran {
            Ok(Ok(printed)) => format!("prints {printed:?}:\n{src}"),
            Ok(Err(e)) => format!("runs into {e:?}:\n{src}"),
            Err(_) => format!("breaks its run:\n{src}"),
        }],
        (_, cases) => {
            let (a, b) = cases.split_at(cases.len() / 2);
            [run(a), run(b)].concat()
        }
    }
}

/// Tries one of each `one_in` of `cases`, of which at least `least` are to
/// be taken.
fn try_all(cases: Vec<Case>, one_in: usize, least: usize) {
    let cases: Vec<Case> = cases.into_iter().step_by(one_in).collect();
    // What's taken of each, the honest one first.
    let asked = on_all_cores(&cases, |case| {
        let mut all = vec![(taken(&case.honest), case.honest.clone())];
        if all[0].0 == Ok(true) {
            all.extend(case.lies.iter().map(|l| (taken(l), l.clone())));
        }
        all
    });
    let mut off = Vec::new();
    let mut runs = Vec::new();
    let mut honest = 0;
    for (case, asked) in cases.iter().zip(&asked) {
        honest += usize::from(asked[0].0 == Ok(true));
        for (taken, function) in asked {
            match taken {
                Ok(true) => runs.push((&function[..], case.prints)),
                Ok(false) => {}
                Err(e) => off.push(e.clone()),
            }
        }
    }
    let runs: Vec<&[(&str, &str)]> = runs.chunks(50).collect();
    off.extend(on_all_cores(&runs, |r| run(r)).concat());
    let shown = off[..off.len().min(5)].join("\n");
    let of = cases.len();
    assert!(off.is_empty(), "{} of {of} off:\n\n{shown}", off.len());
    assert!(honest >= least, "{honest} of {of} taken");
}

#[test]
fn what_is_got_through_a_coerced_reference_is_lent() {
    try_all(got(), ONE_IN, 150);
}

#[test]
fn nothing_is_written_through_a_shared_reference() {
    try_all(written(), 1, 75);
}

#[test]
fn a_comparison_is_of_what_both_sides_are() {
    try_all(compared(), 5, 70);
}

#[test]
fn a_function_lent_as_one_that_may_do_more_stays_what_it_is() {
    try_all(functions(), 1, 60);
}

/// Two refusals that say what doesn't show: why `&mut m` lends `m` as it is,
/// and that the `&m` of a `m` used as another is a temporary's.
#[test]
fn a_refusal_says_what_was_lent() {
    let says = |items: &str, body: &str, note: &str| {
        let checked = t_lang::check_source(&program(&[&function(items, BOTH, body)]));
        let said = checked.result.unwrap_err().render_in(&checked.sources);
        assert!(said.contains(note), "{note:?} isn't in\n{said}");
    };
    let lets = "let mut a = 7u8;\nlet mut m = &mut a;\nlet z = &1u8;\nlet first = *z == 1;\n";
    says(
        "fn set<'a, 'b>(d: &'a mut &'b u8, s: &'b u8) { *d = s; }\n",
        &format!("{lets}set(&mut m, z);\n"),
        "a `&'b u8` written through `&mut m` would be in `m`, which is a `&mut u8`",
    );
    says(
        "fn two<'a, 'b>(s: &'a &'b u8) -> &'b u8 { *s }\n",
        &format!("{lets}out.line(two(if first {{ &m }} else {{ &z }}))?;\n"),
        "the temporary value is borrowed here: `m`, used as a `&u8`",
    );
}
