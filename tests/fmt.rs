//! `t fmt`. Every program in `tests/t/` and `examples/`, and the built-in
//! libraries' files in `core/`, `alloc/` and `std/`, must format to the
//! same program (`fmt::format` checks that itself, and fails otherwise),
//! and formatting must be idempotent: formatting the output again changes
//! nothing. `examples/`, `core/`, `alloc/` and `std/` must be formatted
//! already; test programs may keep their own layouts, since some of them
//! test the parser on odd ones.

#[path = "shared/cores.rs"]
mod cores;
#[path = "shared/words.rs"]
mod words;

use cores::on_all_cores;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use t_lang::fmt::{FmtError, format};
use t_lang::lexer::{Tok, Token};

#[test]
fn rejects_malformed_items_between_valid_declarations() {
    for bad in [
        "fn broken(x:) {}",
        "fn broken() { let x = ; }",
        "struct Broken { x: }",
        "#[unknown] fn broken() {}",
        "mod broken { fn nested() {}",
    ] {
        let src = format!("fn before() {{}}\n{bad}\nfn main() {{}}\n");
        assert!(matches!(format(&src), Err(FmtError::Syntax(_))), "{src}");
    }
}

/// Every `*.t` file in `dir`, in order.
fn programs(dir: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    let mut paths: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "t"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no programs in {}", dir.display());
    paths
}

#[test]
fn formatting_keeps_the_program_and_is_idempotent() {
    let mut failures = Vec::new();
    let mut formatted = 0;
    for path in programs("tests/t")
        .into_iter()
        .chain(programs("examples"))
        .chain(programs("core"))
        .chain(programs("alloc"))
        .chain(programs("std"))
    {
        let name = path.display().to_string();
        let src = fs::read_to_string(&path).unwrap();
        let once = match format(&src) {
            Ok(once) => once,
            // Tests of syntax errors have nothing to format.
            Err(FmtError::Syntax(_)) => continue,
            Err(e) => {
                failures.push(e.render(&name, &src));
                continue;
            }
        };
        formatted += 1;
        match format(&once) {
            Ok(twice) if twice == once => {}
            Ok(twice) => failures.push(format!(
                "{name}: formatting twice differs from once:\n{}",
                t_lang::fmt::diff(&name, &once, &twice)
            )),
            Err(e) => failures.push(e.render(&name, &once)),
        }
    }
    assert!(formatted > 100, "only {formatted} programs formatted");
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// One style whatever the input looks like: a program's tokens all on one
/// line, and each on a line of its own, format the same. (Without comments
/// or blank lines, which `t fmt` keeps from the input, and so without doc
/// comments that document nothing, which it keeps like comments. A doc
/// comment that documents something is part of the program, but it runs to
/// the end of its line, so one ends the line.)
#[test]
fn layout_does_not_depend_on_the_input() {
    let mut failures = Vec::new();
    let mut compared = 0;
    for path in programs("tests/t")
        .into_iter()
        .chain(programs("examples"))
        .chain(programs("core"))
        .chain(programs("alloc"))
        .chain(programs("std"))
    {
        let name = path.display().to_string();
        let src = fs::read_to_string(&path).unwrap();
        let Ok(toks) = t_lang::lexer::lex(&src) else {
            continue;
        };
        let Ok(program) = t_lang::parser::parse(toks.clone()) else {
            continue;
        };
        let stray = |t: &&Token| {
            let mut lines = program.stray_docs.iter().flat_map(|d| &d.lines);
            lines.any(|l| l.span == t.span)
        };
        let words: Vec<String> = toks
            .iter()
            .filter(|t| !stray(t))
            .map(|t| match t.tok {
                Tok::Doc(_) | Tok::InnerDoc(_) => format!("{}\n", &src[t.span.start..t.span.end]),
                _ => src[t.span.start..t.span.end].to_string(),
            })
            .collect();
        let (Ok(one_line), Ok(tall)) = (format(&words.join(" ")), format(&words.join("\n"))) else {
            continue;
        };
        compared += 1;
        if one_line != tall {
            failures.push(t_lang::fmt::diff(&name, &one_line, &tall));
        }
    }
    assert!(compared > 100, "only {compared} programs compared");
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn examples_are_formatted() {
    for path in programs("examples")
        .into_iter()
        .chain(programs("core"))
        .chain(programs("alloc"))
        .chain(programs("std"))
    {
        let name = path.display().to_string();
        let src = fs::read_to_string(&path).unwrap();
        let formatted = format(&src).unwrap_or_else(|e| panic!("{}", e.render(&name, &src)));
        assert!(
            formatted == src,
            "{name} isn't formatted (run `t fmt {name}`):\n{}",
            t_lang::fmt::diff(&name, &src, &formatted)
        );
    }
}

/// Formats `src`, and checks that the result is already formatted.
fn fmt(src: &str) -> String {
    let out = format(src).unwrap_or_else(|e| panic!("{}", e.render("test.t", src)));
    assert_eq!(format(&out).unwrap(), out, "not idempotent");
    out
}

#[test]
fn keeps_comments() {
    let src = "\
// Leading, at the top.
struct P { x: i64, // the x
  y: i64 }
fn main() { // after the brace
    // before a statement
    let p = P { x: 1, y: 2 };   // trailing
    print(p.x);  // expect: 1
                 // expect: 2
    // before the tail
    p.y
    // dangling at the end
}
// at the end
";
    assert_eq!(
        fmt(src),
        "\
// Leading, at the top.
struct P {
    x: i64, // the x
    y: i64,
}
fn main() { // after the brace
    // before a statement
    let p = P { x: 1, y: 2 }; // trailing
    print(p.x);               // expect: 1
                              // expect: 2
    // before the tail
    p.y
    // dangling at the end
}
// at the end
"
    );
}

/// A comment in each place `t fmt` once moved one from, or refused one in,
/// stays where it is. t-fmt's tests compare it with `t fmt` on this file.
#[test]
fn comments_stay_where_they_are() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/t/fmt_comments_stay.t");
    let src = fs::read_to_string(path).unwrap();
    assert_eq!(fmt(&src), src);
    // Only the built-in libraries have these.
    for item in [
        "struct S {}",
        "pub struct S {}",
        "trait T {}",
        "sealed trait T {}",
    ] {
        for lead in ["", "/// Hi.\n", "#[allow(dead_code)]\n"] {
            for comment in [" // why\n", "\n// why\n", "\n// why\n\n"] {
                let src = format!("fn main() {{}}\n\n{lead}#[intrinsic]{comment}{item}\n");
                assert_eq!(fmt(&src), src);
            }
        }
    }
}

/// Comments anywhere between a program's tokens, several at a time: none is
/// refused, and formatting what comes out changes nothing. Which programs,
/// where and how is drawn at random, the same each time. It's the same on
/// every platform, so Linux alone runs it.
#[test]
#[cfg(target_os = "linux")]
fn a_comment_can_go_anywhere() {
    let programs: Vec<(String, String)> = ["tests/t", "examples", "core", "alloc", "std"]
        .into_iter()
        .flat_map(programs)
        .map(|p| (p.display().to_string(), fs::read_to_string(&p).unwrap()))
        .filter(|(_, src)| format(src).is_ok())
        .collect();
    let tries: Vec<usize> = (0..programs.len() * 4).collect();
    let failures: Vec<String> = on_all_cores(&tries, |&i| {
        let (name, src) = &programs[i % programs.len()];
        let src = with_comments(src, i as u64);
        let once = match format(&src) {
            Ok(once) => once,
            Err(e) => return Some(format!("{}\n{src}", e.render(name, &src))),
        };
        match format(&once) {
            Ok(twice) if twice == once => None,
            Ok(twice) => Some(format!(
                "{name}: formatting twice differs from once:\n{}",
                t_lang::fmt::diff(name, &once, &twice)
            )),
            Err(e) => Some(e.render(name, &once)),
        }
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(tries.len() > 10_000, "only {} programs tried", tries.len());
    assert!(
        failures.is_empty(),
        "{} of {}, among them:\n\n{}",
        failures.len(),
        tries.len(),
        failures[..failures.len().min(5)].join("\n\n")
    );
}

/// `src` with two to nine comments between its tokens, as `seed` says.
#[cfg(target_os = "linux")]
fn with_comments(src: &str, seed: u64) -> String {
    const COMMENTS: [&str; 5] = [
        " // after\n",
        "\n// below\n",
        "\n\n    // apart\n\n",
        "\n//// not a doc comment\n",
        " // one\n       // under another\n",
    ];
    // xorshift64.
    let mut state = (seed + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut below = |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % n as u64) as usize
    };
    let toks = t_lang::lexer::lex(src).unwrap();
    // Not in the middle of a `>>` or a `>=`, which are a `>` and what's next.
    let places: Vec<usize> = toks
        .windows(2)
        .filter(|t| t[0].tok != Tok::Gt || t[0].span.end < t[1].span.start)
        .map(|t| t[0].span.end)
        .collect();
    let mut at: Vec<usize> = (0..2 + below(8))
        .map(|_| places[below(places.len())])
        .collect();
    at.sort_unstable();
    at.dedup();
    let mut out = String::new();
    let mut from = 0;
    for to in at {
        out.push_str(&src[from..to]);
        out.push_str(COMMENTS[below(COMMENTS.len())]);
        from = to;
    }
    out + &src[from..]
}

#[test]
fn prints_doc_comments_from_the_ast() {
    let src = "\
///   Pairs.
///
/// With `b`.
struct P { /// The first.
a: i64, b: i64 }
enum E { /// One.
A, B }
/// Adds.
// plain
fn add(p: P) -> i64 {
    /// documents nothing
    p.a + p.b
}
//// plain, not a doc
";
    assert_eq!(
        fmt(src),
        "\
///   Pairs.
///
/// With `b`.
struct P {
    /// The first.
    a: i64,
    b: i64,
}
enum E {
    /// One.
    A,
    B,
}
/// Adds.
// plain
fn add(p: P) -> i64 {
    /// documents nothing
    p.a + p.b
}
//// plain, not a doc
"
    );
}

/// A nested `fn` is printed like a top-level one, with its doc comment
/// and the comments in and around it, and blank lines around it are kept
/// or dropped as around any statement.
#[test]
fn prints_nested_functions_like_statements() {
    let src = "\
fn main() {


    /// Doubles.
    ///   Indented.
    // plain, between the doc and the `fn`
    fn double(x: i64) -> i64 { x * 2 } // after it
    fn half<T>(x: i64, f: fn(i64) -> T) -> T {
        // inside
        f(x / 2)
    }



    let x = half(double(3), |n| n); fn id(x: i64) -> i64 { x }
    print(id(x))


}
";
    assert_eq!(
        fmt(src),
        "\
fn main() {
    /// Doubles.
    ///   Indented.
    // plain, between the doc and the `fn`
    fn double(x: i64) -> i64 { x * 2 } // after it
    fn half<T>(x: i64, f: fn(i64) -> T) -> T {
        // inside
        f(x / 2)
    }

    let x = half(double(3), |n| n);
    fn id(x: i64) -> i64 { x }
    print(id(x))
}
"
    );
}

/// Local types too: from the AST, with their docs, and with the blank
/// lines of any statement around them.
#[test]
fn prints_local_types_like_statements() {
    let src = "\
fn main() {


    /// A point.
    // plain, between the doc and the `struct`
    struct P { /// The x.
    x: i64, y: i64 } // after it
    enum Shape<T> {
        // inside
        Circle(T), Empty
    }



    let p = P { x: 1, y: 2 }; struct Q {}
    print(p.x)


}
";
    assert_eq!(
        fmt(src),
        "\
fn main() {
    /// A point.
    // plain, between the doc and the `struct`
    struct P {
        /// The x.
        x: i64,
        y: i64,
    } // after it
    enum Shape<T> {
        // inside
        Circle(T),
        Empty,
    }

    let p = P { x: 1, y: 2 };
    struct Q {}
    print(p.x)
}
"
    );
}

/// A `///` that documents nothing is kept like a comment, but a comment
/// that can't stay where it is moves to the next place one can go, and
/// before a field a `///` would document it. Inside a struct or enum, they
/// go to the end instead.
#[test]
fn docs_that_document_nothing_keep_documenting_nothing() {
    let src = "\
struct P /// before the brace
{ a: i64 /// before the comma
, b: i64, /// after the comma, so it documents c
c: i64 }
enum E { A(i64 /// in a variant's fields
), /// documents B
B }
fn f(/// before a parameter
x: i64) {}
";
    assert_eq!(
        fmt(src),
        "\
struct P {
    a: i64,
    b: i64,
    /// after the comma, so it documents c
    c: i64,
    /// before the brace
    /// before the comma
}
enum E {
    A(i64),
    /// documents B
    B,
    /// in a variant's fields
}
fn f(
    /// before a parameter
    x: i64,
) {}
"
    );
}

/// The check before writing compares doc comments as part of the program,
/// so moving one to something else would be refused, not written.
#[test]
fn doc_comments_are_part_of_the_program() {
    let parse = |src: &str| t_lang::parser::parse(t_lang::lexer::lex(src).unwrap()).unwrap();
    let documented = parse("/// A.\nfn a() {}\nfn b() {}\n");
    let moved = parse("fn a() {}\n/// A.\nfn b() {}\n");
    assert_ne!(t_lang::fmt::shape(&documented), t_lang::fmt::shape(&moved));
    let nested = parse("fn a() {\n    /// B.\n    fn b() {}\n    fn c() {}\n}\n");
    let moved = parse("fn a() {\n    fn b() {}\n    /// B.\n    fn c() {}\n}\n");
    assert_ne!(t_lang::fmt::shape(&nested), t_lang::fmt::shape(&moved));
    let stray = parse("fn a() {\n    /// A.\n}\n");
    assert_ne!(
        t_lang::fmt::shape(&stray),
        t_lang::fmt::shape(&parse("fn a() {}\n"))
    );
}

#[test]
fn metadata_like_text_formats_without_being_interpreted() {
    for text in [
        "NodeId(",
        "NodeId(a)",
        "Span { ",
        "Span { a }",
        "\\\"NodeId(",
    ] {
        let src = format!("/// {text}\nfn main(){{let _s={text:?};}}\n/// {text}\n");
        let once = fmt(&src);
        assert!(once.contains(&format!("let _s = {text:?};")), "{once}");
        assert_eq!(fmt(&once), once);
    }
}

#[test]
fn comments_inside_lists_break_them() {
    let src = "fn main() { f(1, // one\n 2); g(\n// lone\n) }\n";
    assert_eq!(
        fmt(src),
        "\
fn main() {
    f(
        1, // one
        2,
    );
    g(
        // lone
    )
}
"
    );
}

#[test]
fn a_comment_inside_an_expression_moves_to_the_next_line() {
    // There's no line of its own to keep it on, so it goes after the
    // statement it was in, rather than be lost.
    let src = "fn main() {\n    let x = 1 + // one\n        2;\n    x\n}\n";
    assert_eq!(
        fmt(src),
        "fn main() {\n    let x = 1 + 2;\n    // one\n    x\n}\n"
    );
}

#[test]
fn keeps_single_blank_lines() {
    let src = "\n\n\nfn f() {}\nfn g() {}\n\n\n\nfn main() {\n\n    f();\n\n\n    g();\n    // c\n\n    f()\n\n}\n\n\n";
    assert_eq!(
        fmt(src),
        "fn f() {}\nfn g() {}\n\nfn main() {\n    f();\n\n    g();\n    // c\n\n    f()\n}\n"
    );
}

#[test]
fn parameters_break_before_the_return_type() {
    // Not `-> Result<` with its arguments on lines of their own: the
    // parameters go one to a line, and the return type after the `)`.
    let src = "\
fn parse<'a>(line: &'a str, nodes: &'a [Node<'a>], more: &'a [Node<'a>]) -> Result<Line<'a>, Error<'a>> {
    go(line)
}
";
    assert_eq!(
        fmt(src),
        "\
fn parse<'a>(
    line: &'a str,
    nodes: &'a [Node<'a>],
    more: &'a [Node<'a>],
) -> Result<Line<'a>, Error<'a>> { go(line) }
"
    );
}

#[test]
fn keeps_the_order_of_items() {
    let src = "fn main() { f(P { x: 1 }) }\nstruct P { x: i64 }\nfn f(p: P) -> i64 { p.x }\n";
    let out = fmt(src);
    let main = out.find("fn main").unwrap();
    let p = out.find("struct P").unwrap();
    let f = out.find("fn f").unwrap();
    assert!(main < p && p < f, "{out}");
}

/// `fn main() { <body> }`, formatted, with the `fn main() {` and `}` lines
/// taken off and the rest unindented.
fn fmt_body(body: &str) -> String {
    let out = fmt(&format!("fn main() {{\n{body}\n}}\n"));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.first(), Some(&"fn main() {"), "{out}");
    assert_eq!(lines.last(), Some(&"}"), "{out}");
    let body: Vec<&str> = lines[1..lines.len() - 1]
        .iter()
        .map(|l| l.strip_prefix("    ").unwrap_or(l))
        .collect();
    body.join("\n") + "\n"
}

/// Alternatives in parentheses among others are more of them, and the
/// checker takes them as that: `1 | (2 | 3)` stopped it (since 0.74.0).
#[test]
fn alternatives_of_alternatives_are_one_list() {
    let src = "\
fn main() {
    let _x = match (1u8, true) { ((1 | 2) | (3 | (4 | 5)), true) => 1u8, _ => 0 };
}
";
    let out = fmt(src);
    assert!(out.contains("(1 | 2 | 3 | 4 | 5, true) => 1u8,"), "{out}");
    for src in [src, &out] {
        assert!(t_lang::check_source(src).result.is_ok(), "{src}");
    }
}

#[test]
fn lines_break_after_100_columns() {
    // 100 columns exactly: stays on one line.
    let call = format!("f({}, 1);", "a".repeat(89));
    assert_eq!(4 + call.len(), 100);
    assert_eq!(fmt_body(&call), format!("{call}\n"));
    // 101: breaks, one argument per line, with a comma after the last.
    let call = format!("f({}, 12);", "a".repeat(89));
    assert_eq!(
        fmt_body(&call),
        format!("f(\n    {},\n    12,\n);\n", "a".repeat(89))
    );
}

#[test]
fn groups_break_outermost_first() {
    let src = "let p = Pair { first: compute(alpha, beta, gamma), second: compute(delta, epsilon, zeta, eta, theta) };";
    assert_eq!(
        fmt_body(src),
        "\
let p = Pair {
    first: compute(alpha, beta, gamma),
    second: compute(delta, epsilon, zeta, eta, theta),
};
"
    );
}

#[test]
fn signatures_and_declarations_break_like_lists() {
    let src = "\
struct Configuration { width_in_columns: i64, height_in_rows: i64, depth_in_layers: i64, colour: bool }
enum E<A> { One(A), Two(i64, i64) }
fn combine<Alpha, Beta>(first_argument: Alpha, second_argument: Beta, third_argument: i64) -> i64 { 1 }
fn combine<Alpha, Beta>(first_argument: Alpha, second_argument: Beta, third_argument: i64) -> Option<Beta> { 1 }
";
    assert_eq!(
        fmt(src),
        "\
struct Configuration {
    width_in_columns: i64,
    height_in_rows: i64,
    depth_in_layers: i64,
    colour: bool,
}
enum E<A> { One(A), Two(i64, i64) }
fn combine<Alpha, Beta>(first_argument: Alpha, second_argument: Beta, third_argument: i64) -> i64 {
    1
}
fn combine<Alpha, Beta>(
    first_argument: Alpha,
    second_argument: Beta,
    third_argument: i64,
) -> Option<Beta> { 1 }
"
    );
}

/// A long impl header breaks its `<..>`, keeping a short type on the
/// line, and its `where` clause goes on lines of its own, as a function's.
#[test]
fn impl_headers_break_their_generics_and_wheres() {
    let src = "\
impl<Alpha: Iterator, Beta: FnMut(&Alpha::Item) -> bool with p, effect p, Gamma: Discard> Iterator for Filtered<Alpha, Beta, Gamma> {}
impl<I: Iterator> Iterator for Second<I> where I::Item: Discard { type Item = I::Item; }
impl<I: Iterator> Tr for W<I> where I::Item: Discard, I::Item: Eq, I::Item: Copy, I::Item: Ord, I::Item: Tr {}
";
    assert_eq!(
        fmt(src),
        "\
impl<
    Alpha: Iterator,
    Beta: FnMut(&Alpha::Item) -> bool with p,
    effect p,
    Gamma: Discard,
> Iterator for Filtered<Alpha, Beta, Gamma> {}
impl<I: Iterator> Iterator for Second<I> where I::Item: Discard {
    type Item = I::Item;
}
impl<I: Iterator> Tr for W<I>
where
    I::Item: Discard,
    I::Item: Eq,
    I::Item: Copy,
    I::Item: Ord,
    I::Item: Tr,
{}
"
    );
}

#[test]
fn a_last_closure_or_block_argument_breaks_inside() {
    let src = "\
apply(first_argument, second_argument, |x: i64| -> i64 { let y = x * 2; y + 1 });
print(match some_long_scrutinee { Shape::Circle(radius) => radius, Shape::Empty => 0 });
print(compute_something_long(first_argument, second_argument, third_argument, fourth_argument, fifth));
";
    assert_eq!(
        fmt_body(src),
        "\
apply(first_argument, second_argument, |x: i64| -> i64 {
    let y = x * 2;
    y + 1
});
print(match some_long_scrutinee {
    Shape::Circle(radius) => radius,
    Shape::Empty => 0,
});
print(compute_something_long(
    first_argument,
    second_argument,
    third_argument,
    fourth_argument,
    fifth,
));
"
    );
}

#[test]
fn operators_break_before_each_in_a_run() {
    let src = "\
let total = width_in_columns + height_in_rows * depth_in_layers + width_in_columns - height_in_rows;
if total > 1000 && colour || width_in_columns == height_in_rows && depth_in_layers != 100000 { print(1) }
";
    assert_eq!(
        fmt_body(src),
        "\
let total = width_in_columns
    + height_in_rows * depth_in_layers
    + width_in_columns
    - height_in_rows;
if (total > 1000 && colour)
    || (width_in_columns == height_in_rows && depth_in_layers != 100000)
{
    print(1)
}
"
    );
}

#[test]
fn short_blocks_go_on_one_line() {
    let src = "\
let a = if c { 1 } else { 2 };
let b = if c { if d { 1 } else { 2 } } else { 3 };
let f = |x| { x + 1 };
let g = |x| { let y = x; y };
";
    assert_eq!(
        fmt_body(src),
        "\
let a = if c { 1 } else { 2 };
let b = if c {
    if d { 1 } else { 2 }
} else {
    3
};
let f = |x| { x + 1 };
let g = |x| {
    let y = x;
    y
};
"
    );
}

#[test]
fn comments_at_line_ends_line_up_in_runs() {
    // A line without one ends the run, so `long_name_here(1)`'s comment
    // only moves its neighbour's.
    let src = "\
print(1); // expect: 1
print(22);   // expect: 22
let x = 1;
long_name_here(1);  // a
f(); // b
";
    assert_eq!(
        fmt_body(src),
        "\
print(1);  // expect: 1
print(22); // expect: 22
let x = 1;
long_name_here(1); // a
f();               // b
"
    );
    // A line that would push a comment past 100 columns starts a new run.
    let long = format!("print({});", "x".repeat(70));
    let src = format!(
        "print(1); // expect: 1\n{long} // expect: 2\nprint(3); // a comment, with more to say\n"
    );
    assert_eq!(
        fmt_body(&src),
        format!(
            "print(1);{} // expect: 1\n{long} // expect: 2\nprint(3); // a comment, with more to say\n",
            " ".repeat(long.len() - 9)
        )
    );
}

#[test]
fn jumps_keep_what_they_take() {
    // What follows `return` or `break` runs as far right as it can, so as
    // an operand one needs parentheses, even with nothing after it:
    // `return - 1` would return `-1`.
    let src = "\
let a = loop { break (return) - 1; };
let b = 1 + (return 2);
let c = (break) || true;
loop { continue; }
'outer:   while c { loop { continue   'outer; } break 'outer; }
return a+b;
";
    assert_eq!(
        fmt_body(src),
        "\
let a = loop {
    break (return) - 1;
};
let b = 1 + (return 2);
let c = (break) || true;
loop {
    continue;
}
'outer: while c {
    loop {
        continue 'outer;
    }
    break 'outer;
}
return a + b;
"
    );
}

#[test]
fn refuses_what_does_not_parse() {
    assert!(matches!(
        format("fn main() { let }"),
        Err(FmtError::Syntax(_))
    ));
}

#[test]
fn cli_rewrites_or_checks() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fmt_cli");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("messy.t");
    let messy = "fn main()   {print(1)}\n";
    fs::write(&path, messy).unwrap();
    let t = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_t"))
            .arg("fmt")
            .args(args)
            .arg(&path)
            .output()
            .unwrap()
    };

    let check = t(&["--check"]);
    assert_eq!(check.status.code(), Some(1));
    let diff = String::from_utf8(check.stdout).unwrap();
    assert!(diff.contains("-fn main()   {print(1)}"), "{diff}");
    assert!(diff.contains("+fn main() {"), "{diff}");
    assert_eq!(fs::read_to_string(&path).unwrap(), messy, "--check wrote");

    assert!(t(&[]).status.success());
    let formatted = fs::read_to_string(&path).unwrap();
    assert_eq!(formatted, format(messy).unwrap());

    let check = t(&["--check"]);
    assert!(check.status.success());
    assert!(check.stdout.is_empty());

    fs::write(&path, "fn main() {").unwrap();
    assert_eq!(t(&[]).status.code(), Some(1));
    assert_eq!(fs::read_to_string(&path).unwrap(), "fn main() {");
}

/// `t fmt --check | head`: once what reads the diff stops, `t` stops
/// writing it, with no panic, and still says it isn't formatted.
#[test]
fn cli_check_into_a_closed_pipe() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fmt_pipe");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("messy.t");
    fs::write(&path, "fn main()   {print(1)}\n").unwrap();
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let out = Command::new(env!("CARGO_BIN_EXE_t"))
        .args(["fmt", "--check"])
        .arg(&path)
        .stdout(writer)
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.is_empty(), "{stderr}");
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn prints_try_as_tightly_as_a_call() {
    let src = "fn f() { let a = - x ?; let b = ( - x ) ?; let c = ( a . b ) ?; let d = (a?)?.c()?; let e = (*r)?; let f = (if c { a } else { b })?; }\n";
    assert_eq!(
        fmt(src),
        "\
fn f() {
    let a = -x?;
    let b = (-x)?;
    let c = a.b?;
    let d = a??.c()?;
    let e = (*r)?;
    let f = (if c { a } else { b })?;
}
"
    );
}

#[test]
fn prints_if_let_like_if_and_let_else_like_let() {
    let src = "fn f() { if let Option::Some(x) = o { x } else if let Option::Some(y) = p { y } else { 0 }; 'a: while let Option::Some(x) = it.next() { g(x); } let Option::Some(x) = o else { return 0 }; let Result::Ok(v) = r else { log(1); return 0; }; }\n";
    assert_eq!(
        fmt(src),
        "\
fn f() {
    if let Option::Some(x) = o { x } else if let Option::Some(y) = p { y } else { 0 };
    'a: while let Option::Some(x) = it.next() {
        g(x);
    }
    let Option::Some(x) = o else { return 0 };
    let Result::Ok(v) = r else {
        log(1);
        return 0;
    };
}
"
    );
}

#[test]
fn keeps_the_parentheses_a_let_needs() {
    // An `&&` would start a chain, and a `}` before `else` would end an `if`.
    let src = "fn f() { if let true = (a && b) { 1 } else { 2 }; while let true = (a || b) {} let true = (a && b) else { return }; let Option::Some(x) = (if c { o } else { p }) else { return }; let P { x } = (P { x: 1 }) else { return }; let Option::Some(x) = (match o { q => q }) else { return }; }\n";
    assert_eq!(
        fmt(src),
        "\
fn f() {
    if let true = (a && b) { 1 } else { 2 };
    while let true = (a || b) {}
    let true = (a && b) else { return };
    let Option::Some(x) = (if c { o } else { p }) else { return };
    let P { x } = (P { x: 1 }) else { return };
    let Option::Some(x) = (match o {
        q => q,
    }) else {
        return
    };
}
"
    );
}

#[test]
fn breaks_a_long_let_else() {
    let src = "fn f() { let Option::Some(something_long) = a_function_with_a_long_name(and_an_argument, and_another) else { return Result::Err(an_error) }; }\n";
    assert_eq!(
        fmt(src),
        "\
fn f() {
    let Option::Some(something_long) = a_function_with_a_long_name(
        and_an_argument,
        and_another,
    ) else {
        return Result::Err(an_error)
    };
}
"
    );
}

#[test]
fn breaks_a_long_use_list_one_name_to_a_line() {
    let src = "\
mod board {
    pub const BISHOP: u8 = 0;
    pub const KNIGHT_JUMPS_AND_THEN_SOME_MORE: u8 = 1;
    pub mod moves { pub fn apply() {} pub fn checked() {} pub fn forward() {} }
    pub fn initial_position() {}
}
use board::{BISHOP, KNIGHT_JUMPS_AND_THEN_SOME_MORE, initial_position, moves::{apply, checked, forward}};
use board::{BISHOP as B, // the bishop
initial_position as start};
fn main() {}
";
    assert_eq!(
        fmt(src),
        "\
mod board {
    pub const BISHOP: u8 = 0;
    pub const KNIGHT_JUMPS_AND_THEN_SOME_MORE: u8 = 1;
    pub mod moves {
        pub fn apply() {}
        pub fn checked() {}
        pub fn forward() {}
    }
    pub fn initial_position() {}
}
use board::{
    BISHOP,
    KNIGHT_JUMPS_AND_THEN_SOME_MORE,
    initial_position,
    moves::{apply, checked, forward},
};
use board::{
    BISHOP as B, // the bishop
    initial_position as start,
};
fn main() {}
"
    );
}

#[test]
fn one_effect_in_braces_loses_them() {
    let src = "\
trait W {
    effect e;
    fn w(&self) with Self::e;
}
struct P {}
impl W for P {
    effect e = {panic};
    fn w(&self) with {panic} {}
}
fn f() with {alloc, panic} {}
fn g() with {} {}
";
    assert_eq!(
        fmt(src),
        "\
trait W {
    effect e;
    fn w(&self) with Self::e;
}
struct P {}
impl W for P {
    effect e = panic;
    fn w(&self) with panic {}
}
fn f() with {alloc, panic} {}
fn g() with {} {}
"
    );
}

/// A declaration's `where` clause on lines of its own ends with its `;`,
/// not with a comma before it, as an `ensures` does; one with a body keeps
/// the comma, as rustfmt does.
#[test]
fn a_declaration_where_clause_ends_without_a_comma() {
    let src = "\
trait Run {
    fn pair<'a, 'b, I: Discard, J: Discard>(i: I, j: J) -> u8 where I: Iterator<Item = &'a u8>, J: Iterator<Item = &'b u8>;
}
";
    assert_eq!(
        fmt(src),
        "\
trait Run {
    fn pair<'a, 'b, I: Discard, J: Discard>(i: I, j: J) -> u8
    where
        I: Iterator<Item = &'a u8>,
        J: Iterator<Item = &'b u8>;
}
"
    );
}

#[test]
fn a_mut_binding_of_a_field_of_its_name_is_written_short() {
    let out = fmt_body("let P { x: mut x, y: mut z, mut w } = p;");
    assert_eq!(out, "let P { mut x, y: mut z, mut w } = p;\n");
}

#[test]
fn widths_in_format_strings_are_kept() {
    let body = r#"let s = f"{a:<6}|{b:>8}|{c:^3?}|{d:*>4x}|{e:05}|{n:08x}|{f:-<w$}|{g:>9}";"#;
    assert_eq!(fmt_body(body), format!("{body}\n"));
}

/// Every `*.t` file under `dir`, in its directories too, in order.
fn programs_under(dir: &str) -> Vec<PathBuf> {
    let mut dirs = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join(dir)];
    let mut paths = Vec::new();
    while let Some(dir) = dirs.pop() {
        for p in fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|ext| ext == "t") {
                paths.push(p);
            }
        }
    }
    paths.sort();
    paths
}

/// T's own keywords (`lexer::WORDS`) are names wherever a name can be, and
/// keywords where they were (docs/125-keywords-as-names.md). In every program
/// here, every name is written as one of them, the same word everywhere,
/// and the program must parse as it does with every name written as an
/// ordinary one: `fn with(with: with) -> with with with { with }` is a
/// function `with` that says `with with`. (Its names but some: see
/// `words::names`.)
#[test]
fn names_that_are_keywords_change_nothing() {
    use t_lang::lexer::WORDS;
    const PLAIN: &str = "zz_plain_name";
    let parsed = |src: &str| {
        let toks = t_lang::lexer::lex(src).map_err(|e| e.render("", src))?;
        let program = t_lang::parser::parse(toks).map_err(|e| e.render("", src))?;
        Ok::<_, String>(t_lang::fmt::shape(&program))
    };
    let mut failures = Vec::new();
    let mut checked = 0;
    for path in ["tests/t", "examples", "core", "alloc", "std"]
        .into_iter()
        .flat_map(programs_under)
    {
        let name = path.display().to_string();
        let src = fs::read_to_string(&path).unwrap();
        let Ok(toks) = t_lang::lexer::lex(&src) else {
            continue;
        };
        if t_lang::parser::parse(toks.clone()).is_err() {
            continue;
        }
        let names = words::names(&toks);
        let want = match parsed(&words::renamed(&src, &names, PLAIN)) {
            Ok(shape) => shape,
            Err(e) => {
                failures.push(format!("{name}, every name `{PLAIN}`:\n{e}"));
                continue;
            }
        };
        checked += 1;
        for word in WORDS {
            match parsed(&words::renamed(&src, &names, word)) {
                Ok(shape) if shape == want.replace(PLAIN, word) => {}
                Ok(_) => failures.push(format!("{name}, every name `{word}`: parsed otherwise")),
                Err(e) => failures.push(format!("{name}, every name `{word}`:\n{e}")),
            }
        }
    }
    assert!(checked > 1000, "only {checked} programs checked");
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
