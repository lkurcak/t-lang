//! Wrong guesses, most of them Rust's names for things, and what the error
//! for each says was meant (`src/check/meant.rs`): the message whole, as
//! what there is to say goes on from it, and what its fix makes of the
//! program, which must check. That holds what's said to what there is: a
//! function or method that's renamed in a library, or takes something else,
//! fails here rather than going on being advised.

use std::path::{Path, PathBuf};

#[path = "../shared/cores.rs"]
mod cores;

/// A program that's refused: its items; what `main` does; the message; and
/// the lines its fix changes, as they become, if it has one.
type Case = (&'static str, &'static str, &'static str, &'static str);

fn program(items: &str, body: &str) -> String {
    let items = match items {
        "" => String::new(),
        items => format!("{items}\n\n"),
    };
    match body {
        "" => format!("{items}fn main() {{}}\n"),
        body => format!("{items}fn main() {{\n    {body}\n}}\n"),
    }
}

/// Checks `src`, a program with `files` beside it, as `t check` does: what
/// the error says, and the program with its fix made, if it has one; or
/// nothing, if the program is right.
fn refused(src: &str, files: &[(&str, &str)]) -> Option<(String, Option<String>)> {
    let read = |path: &Path| match files.iter().find(|(p, _)| Path::new(p) == path) {
        Some((_, text)) => Ok(text.to_string()),
        None => t_lang::no_files(path),
    };
    let main = PathBuf::from("main.t");
    let checked = t_lang::check_only_files(&main, src, &read);
    let error = checked.result.err()?;
    let fixed = error.fixes.first().map(|fix| {
        let edited = checked.sources.edited_files(&fix.edits);
        let (_, text) = edited.into_iter().find(|(p, _)| *p == main).expect("it");
        text
    });
    Some((error.message, fixed))
}

/// What's wrong with `case`, if anything is.
fn wrong(&(items, body, says, becomes): &Case) -> Option<String> {
    let src = program(items, body);
    let Some((message, fixed)) = refused(&src, &[]) else {
        return Some(format!("accepted:\n{src}"));
    };
    if message != says {
        return Some(format!("{src}says    {message}\ninstead {says}\n"));
    }
    let Some(fixed) = fixed else {
        return (!becomes.is_empty()).then(|| format!("{src}{message}\nhas no fix\n"));
    };
    let changed: Vec<&str> = (fixed.lines())
        .filter(|line| !line.is_empty() && !src.lines().any(|l| l == *line))
        .map(str::trim)
        .collect();
    if changed.join("\n") != becomes {
        return Some(format!("{src}{message}\nbecomes\n{fixed}"));
    }
    let (after, _) = refused(&fixed, &[])?;
    Some(format!("{src}{message}\nbecomes\n{fixed}{after}\n"))
}

fn all_said(cases: &[Case]) {
    let wrong = cores::on_all_cores(cases, wrong);
    let wrong: Vec<String> = wrong.into_iter().flatten().collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Methods that a type hasn't: spelled nearly so, or with the same words.
const METHODS: &[Case] = &[
    (
        "",
        r#"let _ = "a".lenght();"#,
        "`str` has no method `lenght`; it has `len`",
        r#"let _ = "a".len();"#,
    ),
    (
        "",
        r#"let _ = "a".length();"#,
        "`str` has no method `length`; it has `len`",
        r#"let _ = "a".len();"#,
    ),
    (
        "",
        r#"let _ = "a".size();"#,
        "`str` has no method `size`",
        "",
    ),
    (
        "",
        r#"let _ = "a".to_uppercase();"#,
        "`str` has no method `to_uppercase`",
        "",
    ),
    (
        "use alloc::string::String;",
        r#"String::new().psuh_str("a");"#,
        "`String` has no method `psuh_str`; it has `push_str`",
        r#"String::new().push_str("a");"#,
    ),
    (
        "use alloc::map::Map;",
        "let mut m: Map<u8, u8> = Map::new();\n    let _ = m.contains(&1);",
        "`Map<u8, u8>` has no method `contains`; it has `contains_key`",
        "let _ = m.contains_key(&1);",
    ),
    (
        "fn f(input: &mut std::io::Stdin) { let _ = input.read_bytes(); }",
        "",
        "`Stdin` has no method `read_bytes`; it has `read_line`, `read_to_end` and `read_to_string`",
        "",
    ),
    (
        "",
        "let _ = Some(1u8).unwrap_or_default();",
        "`Option<u8>` has no method `unwrap_or_default`; it has `unwrap_or`, `unwrap` and `unwrap_or_else`",
        "",
    ),
    (
        "",
        "let _ = Some(1u8).is_nome();",
        "`Option<u8>` has no method `is_nome`; it has `is_none` and `is_some`",
        "",
    ),
    (
        "",
        "for _ in (0u8..3).iter() {}",
        "`Range<u8>` has no method `iter`; it has `into_iter`",
        "for _ in (0u8..3).into_iter() {}",
    ),
    (
        "use alloc::list::List;",
        "let l = List::from_slice(&[1u8]);\n    for _ in l.iter().mapp(|x| *x) {}",
        "`Iter<u8>` has no method `mapp`; it has `map`",
        "for _ in l.iter().map(|x| *x) {}",
    ),
    (
        "fn f<T: Ord>(a: &T, b: &T) { let _ = a.cpm(b); }",
        "",
        "`T` has no method `cpm`; it has `cmp`",
        "fn f<T: Ord>(a: &T, b: &T) { let _ = a.cmp(b); }",
    ),
    (
        "fn f<T>(a: &T, b: &T) { let _ = a.cmp(b); }",
        "",
        "`T` has no method `cmp`: its bounds don't give it one; `Ord` has one, so a bound `T: Ord` would",
        "",
    ),
    (
        "fn f<I: Iterator<Item = u8> + Discard>(mut a: I) { let _ = a.nxt(); }",
        "",
        "`I` has no method `nxt`; it has `next`",
        "fn f<I: Iterator<Item = u8> + Discard>(mut a: I) { let _ = a.next(); }",
    ),
    (
        "#[derive(Discard)]\nstruct P { w: u8 }\nimpl P { fn area(&self) -> u8 { self.w } }",
        "let p = P { w: 1 };\n    let _ = p.aera();",
        "`P` has no method `aera`; it has `area`",
        "let _ = p.area();",
    ),
    (
        "",
        "let f = || 1u8;\n    let _ = f.clone();",
        "`{closure}` has no method `clone`",
        "",
    ),
    (
        "",
        "let _ = ().len();",
        "`()` has no method `len`; trait `core::iter::ExactSizeIterator` has one, but `()` doesn't implement it",
        "",
    ),
    (
        "",
        "let _ = String::new;",
        "unknown type `String`; import it with `use alloc::string::String;`",
        "use alloc::string::String;",
    ),
];

#[test]
fn methods_named_nearly_so() {
    all_said(METHODS);
}

/// Methods of what a method gives: a `String`'s `as_str`, a list's `iter`.
const GIVEN: &[Case] = &[
    (
        "use alloc::string::String;",
        r#"let _ = String::from("a").trim();"#,
        r#"`String` has no method `trim`; what `as_str()` gives has one: `String::from("a").as_str().trim()`"#,
        r#"let _ = String::from("a").as_str().trim();"#,
    ),
    (
        "use alloc::string::String;",
        "let s = String::from(\"a\");\n    for _ in s.chars() {}",
        "`String` has no method `chars`; what `as_str()` gives has one: `s.as_str().chars()`",
        "for _ in s.as_str().chars() {}",
    ),
    (
        "use alloc::string::String;\nfn f(s: &&String) { let _ = s.find(\"a\"); }",
        "",
        r#"`String` has no method `find`; what `as_str()` gives has one: `s.as_str().find("a")`"#,
        r#"fn f(s: &&String) { let _ = s.as_str().find("a"); }"#,
    ),
    (
        "use alloc::string::String;",
        "let s = String::from(\"a\");\n    let _ = (s).trim();",
        "`String` has no method `trim`; what `as_str()` gives has one: `s.as_str().trim()`",
        "let _ = (s).as_str().trim();",
    ),
    (
        "use alloc::boxed::Box;\nuse alloc::string::String;",
        "let s = Box::new(String::from(\"a\"));\n    let _ = s.trim();",
        "`String` has no method `trim`; what `as_str()` gives has one: `s.as_str().trim()`",
        "let _ = s.as_str().trim();",
    ),
    (
        "use alloc::string::String;\nfn f(s: &Option<String>) -> Option<usize> { Some(s.as_ref()?.trim().len()) }",
        "",
        "`String` has no method `trim`; what `as_str()` gives has one",
        "fn f(s: &Option<String>) -> Option<usize> { Some(s.as_ref()?.as_str().trim().len()) }",
    ),
    (
        "use alloc::string::String;\nfn f(s: &mut String) -> usize { s.trim().len() }",
        "",
        "`String` has no method `trim`; what `as_str()` gives has one: `s.as_str().trim()`",
        "fn f(s: &mut String) -> usize { s.as_str().trim().len() }",
    ),
    (
        "use alloc::list::List;",
        "let l = List::from_slice(&[1u8]);\n    for _ in l.map(|x| *x) {}",
        "`List<u8>` has no method `map`; what `iter()` gives has one: `l.iter().map(|x| *x)`",
        "for _ in l.iter().map(|x| *x) {}",
    ),
    (
        "use alloc::list::List;",
        "let l = List::from_slice(&[1u8]);\n    for _ in l.enumerate() {}",
        "`List<u8>` has no method `enumerate`; what `iter()` gives has one: `l.iter().enumerate()`",
        "for _ in l.iter().enumerate() {}",
    ),
    (
        "use alloc::string::String;",
        r#"let _ = String::from("a rather long text, too long to say again").trim();"#,
        "`String` has no method `trim`; what `as_str()` gives has one",
        r#"let _ = String::from("a rather long text, too long to say again").as_str().trim();"#,
    ),
    (
        "use alloc::list::List;",
        "let mut l = List::from_slice(&[1u8]);\n    let _ = l.split_at_mut(0);",
        "`List<u8>` has no method `split_at_mut`; what `as_mut_slice()` gives has one: `l.as_mut_slice().split_at_mut(0)`",
        "let _ = l.as_mut_slice().split_at_mut(0);",
    ),
    (
        "use core::sync::Mutex;\nuse alloc::list::List;",
        "let mut m = Mutex::new(List::new());\n    m.push(1u8);",
        "`Mutex<List<_>>` has no method `push`; what `get_mut()` gives has one: `m.get_mut().push(1u8)`",
        "m.get_mut().push(1u8);",
    ),
    (
        "use core::cell::Cell;",
        "let c = Cell::new(1u8);\n    let _ = c.wrapping_add(1);",
        "`Cell<u8>` has no method `wrapping_add`",
        "",
    ),
    (
        "use alloc::map::Map;",
        "let m: Map<u8, u8> = Map::new();\n    for _ in m.filter(|_| true) {}",
        "`Map<u8, u8>` has no method `filter`; what `iter()` gives has one: `m.iter().filter(|_| true)`",
        "for _ in m.iter().filter(|_| true) {}",
    ),
    (
        "#[derive(Discard)]\nstruct In { n: u8 }\nimpl In {\n    fn get(&self) -> u8 { self.n }\n    fn set(&mut self) { self.n = 1; }\n    fn into(self) -> u8 { self.n }\n}\n#[derive(Discard)]\nstruct Out { i: In }\nimpl Out { fn inner(&self) -> &In with {} { &self.i } }",
        "let mut o = Out { i: In { n: 1 } };\n    let _ = o.get();",
        "`Out` has no method `get`; what `inner()` gives has one: `o.inner().get()`",
        "let _ = o.inner().get();",
    ),
    (
        "#[derive(Discard)]\nstruct In { n: u8 }\nimpl In {\n    fn get(&self) -> u8 { self.n }\n    fn set(&mut self) { self.n = 1; }\n    fn into(self) -> u8 { self.n }\n}\n#[derive(Discard)]\nstruct Out { i: In }\nimpl Out { fn inner(&self) -> &In with {} { &self.i } }",
        "let mut o = Out { i: In { n: 1 } };\n    let _ = o.set();",
        "`Out` has no method `set`",
        "",
    ),
    (
        "#[derive(Discard)]\nstruct In { n: u8 }\nimpl In {\n    fn get(&self) -> u8 { self.n }\n    fn set(&mut self) { self.n = 1; }\n    fn into(self) -> u8 { self.n }\n}\n#[derive(Discard)]\nstruct Out { i: In }\nimpl Out { fn inner(&self) -> &In with {} { &self.i } }",
        "let mut o = Out { i: In { n: 1 } };\n    let _ = o.into();",
        "`Out` has no method `into`",
        "",
    ),
    (
        "#[derive(Discard)]\nstruct In { n: u8 }\nimpl In {\n    fn get(&self) -> u8 { self.n }\n    fn set(&mut self) { self.n = 1; }\n    fn into(self) -> u8 { self.n }\n}\n#[derive(Discard)]\nstruct Out { i: In }\nimpl Out { fn inner(&self) -> &In { &self.i } }",
        "let mut o = Out { i: In { n: 1 } };\n    let _ = o.get();",
        "`Out` has no method `get`",
        "",
    ),
    (
        "#[derive(Discard)]\nstruct In { n: u8 }\nimpl In {\n    fn get(&self) -> u8 { self.n }\n    fn set(&mut self) { self.n = 1; }\n    fn into(self) -> u8 { self.n }\n}\n#[derive(Discard)]\nstruct Out { i: In }\nimpl Out { fn inner(&mut self) -> &mut In with {} { &mut self.i } }",
        "let mut o = Out { i: In { n: 1 } };\n    let _ = o.set();",
        "`Out` has no method `set`; what `inner()` gives has one: `o.inner().set()`",
        "let _ = o.inner().set();",
    ),
];

#[test]
fn methods_of_what_a_method_gives() {
    all_said(GIVEN);
}

/// Methods of Rust's that are functions here.
const FUNCTIONS: &[Case] = &[
    (
        "",
        "let _ = 1u8.wrapping_add(2);",
        "`u8` has no method `wrapping_add`; it's a function: `core::num::wrapping_add(1u8, 2)`",
        "let _ = core::num::wrapping_add(1u8, 2);",
    ),
    (
        "",
        "let a = 2i32;\n    let _ = (a % 2).min(3);",
        "`i32` has no method `min`; it's a function: `core::cmp::min(a % 2, 3)`",
        "let _ = core::cmp::min((a % 2), 3);",
    ),
    (
        "",
        "let a = 2i32;\n    let _ = a\n        .min(3);",
        "`i32` has no method `min`; it's a function: `core::cmp::min(a, 3)`",
        "let _ = core::cmp::min(a, 3);",
    ),
    (
        "",
        "let a = 2i32;\n    let _ = (-(a % 2)).wrapping_neg();",
        "`i32` has no method `wrapping_neg`; it's a function: `core::num::wrapping_neg(-(a % 2))`",
        "let _ = core::num::wrapping_neg((-(a % 2)));",
    ),
    (
        "",
        "let a = 2u32;\n    let _ = a.checked_add(3,);",
        "`u32` has no method `checked_add`; it's a function: `core::num::checked_add(a, 3)`",
        "let _ = core::num::checked_add(a, 3,);",
    ),
    (
        "fn f(a: &i32) -> i32 { a.wrapping_add(1) }",
        "",
        "`i32` has no method `wrapping_add`; it's a function: `core::num::wrapping_add(*a, 1)`",
        "fn f(a: &i32) -> i32 { core::num::wrapping_add(*a, 1) }",
    ),
    (
        "fn f(a: &&i32) -> i32 { a.wrapping_add(1) }",
        "",
        "`i32` has no method `wrapping_add`; it's a function: `core::num::wrapping_add(**a, 1)`",
        "fn f(a: &&i32) -> i32 { core::num::wrapping_add(**a, 1) }",
    ),
    (
        "",
        "let (mut a, mut b) = (1u8, 2u8);\n    a.swap(&mut b);",
        "`u8` has no method `swap`; it's a function: `core::mem::swap(&mut a, &mut b)`",
        "core::mem::swap(&mut a, &mut b);",
    ),
    (
        "fn f(a: &mut u8, b: &mut u8) { a.swap(b); }",
        "",
        "`u8` has no method `swap`; it's a function: `core::mem::swap(a, b)`",
        "fn f(a: &mut u8, b: &mut u8) { core::mem::swap(a, b); }",
    ),
    (
        "struct P { w: i32 }\nfn f(p: &mut P, b: &mut i32) { p.w.swap(b); }",
        "",
        "`i32` has no method `swap`; it's a function: `core::mem::swap(&mut p.w, b)`",
        "fn f(p: &mut P, b: &mut i32) { core::mem::swap(&mut p.w, b); }",
    ),
    (
        "",
        "let mut a = 1u8;\n    let _ = a.replace(2);",
        "`u8` has no method `replace`; it's a function: `core::mem::replace(&mut a, 2)`",
        "let _ = core::mem::replace(&mut a, 2);",
    ),
    (
        "",
        "let _ = 1i8.abs();",
        "`i8` has no method `abs`; it's a function: `core::num::abs(1i8)`",
        "let _ = core::num::abs(1i8);",
    ),
    (
        "use alloc::list::List;\ntrait Small {}\ntrait Show { fn shown(&self) -> u8; }\nimpl<T: Small> Show for T { fn shown(&self) -> u8 { 1 } }",
        "let l = List::new();\n    let _ = l.shwon();",
        "`List<_>` has no method `shwon`",
        "",
    ),
    (
        "use alloc::list::List;\ntrait Show { fn shown(&self) -> u8; }\nimpl<T> Show for List<T> { fn shown(&self) -> u8 { 1 } }",
        "let mut l = List::new();\n    let _ = l.shwon();\n    l.push(1u8);",
        "`List<_>` has no method `shwon`; it has `shown`",
        "let _ = l.shown();",
    ),
    (
        "trait Show { fn shown(&self) -> u8; }\nfn f<T: Show>(t: &T) -> u8 { t.shwon() }",
        "",
        "`T` has no method `shwon`; it has `shown`",
        "fn f<T: Show>(t: &T) -> u8 { t.shown() }",
    ),
    (
        "",
        "let _ = 1u8.abs();",
        "`u8` has no method `abs`; trait `core::num::Float` has one, but `u8` doesn't implement it",
        "",
    ),
    (
        "#[derive(Discard)]\nstruct P { w: u8 }",
        "let _ = P { w: 1 }.min(P { w: 2 });",
        "`P` has no method `min`; trait `core::num::Float` has one, but `P` doesn't implement it",
        "",
    ),
    (
        "",
        "let _ = 2u8.min();",
        "`u8` has no method `min`; it's a function, `core::cmp::min`",
        "",
    ),
    (
        "",
        "let _ = 2u8.min(3, 4);",
        "`u8` has no method `min`; it's a function, `core::cmp::min`",
        "",
    ),
    (
        "",
        "let _ = 2u8.pow(3);",
        "`u8` has no method `pow`; trait `core::num::Float` has one, but `u8` doesn't implement it",
        "",
    ),
    (
        "",
        "let _ = u8::wrapping_add(1, 2);",
        "`u8` has no method `wrapping_add`; it's a function, `core::num::wrapping_add`",
        "",
    ),
    (
        "",
        "let _ = u64::max(1, 2);",
        "`u64` has no method `max`; it's a function, `core::cmp::max`",
        "",
    ),
    (
        "",
        "let _ = usize::MAX;",
        "`usize` has no method `MAX`; it's `core::num::greatest::<usize>()`",
        "",
    ),
    (
        "",
        "let _ = i32::MIN;",
        "`i32` has no method `MIN`; it's `core::num::least::<i32>()`",
        "",
    ),
    (
        "",
        "let _ = f64::MAX;",
        "`f64` has no method `MAX`; it's `f64::greatest()`",
        "",
    ),
    (
        "",
        "let _ = f32::MIN;",
        "`f32` has no method `MIN`; it's `-f32::greatest()`",
        "",
    ),
    (
        "",
        "let _ = std::u32::MAX;",
        "`std` has no item `u32`; `u32` is built in, and has no module",
        "",
    ),
    (
        "use std::u32::MAX;",
        "",
        "`std` has no item `u32`; it's `core::num::greatest::<u32>()`",
        "",
    ),
    (
        "use std::u32;",
        "",
        "`std` has no item `u32`; `u32` is built in, and has no module",
        "",
    ),
];

#[test]
fn methods_that_are_functions() {
    all_said(FUNCTIONS);
}

/// Rust's names for waking who waits.
const WAKES: &[Case] = &[
    (
        "use core::sync::Condvar;",
        "let c = Condvar::new();\n    c.notify_one();",
        "`Condvar` has no method `notify_one`; it has `wake_one`",
        "c.wake_one();",
    ),
    (
        "use core::sync::Atomic;",
        "let a = Atomic::new(0u32);\n    a.notify_all();",
        "`Atomic<u32>` has no method `notify_all`; it has `wake_all`",
        "a.wake_all();",
    ),
    // Of what has no such method, nothing is said.
    (
        "use core::sync::Atomic;",
        "let a = Atomic::new(0u8);\n    a.notify_all();",
        "`Atomic<u8>` has no method `notify_all`",
        "",
    ),
];

#[test]
fn wakes() {
    all_said(WAKES);
}

/// Rust's `clone`, `to_string`, `to_owned` and `to_vec`.
const COPIES: &[Case] = &[
    (
        "",
        r#"let _ = "a".to_string();"#,
        r#"`str` has no method `to_string`; `alloc::string::String::from("a")` makes one"#,
        r#"let _ = alloc::string::String::from("a");"#,
    ),
    (
        "use alloc::string::String;",
        r#"let _ = "a".to_owned();"#,
        r#"`str` has no method `to_owned`; `String::from("a")` makes one"#,
        r#"let _ = String::from("a");"#,
    ),
    (
        "use alloc::string::String;",
        "let s = String::from(\"a\");\n    let _ = s.clone();",
        "`String` has no method `clone`; `String::from(s.as_str())` makes one",
        "let _ = String::from(s.as_str());",
    ),
    (
        "use alloc::string::String;\nfn f(s: &String) -> String { s.to_owned() }",
        "",
        "`String` has no method `to_owned`; `String::from(s.as_str())` makes one",
        "fn f(s: &String) -> String { String::from(s.as_str()) }",
    ),
    (
        "use alloc::string::String;",
        "let _ = 1u8.to_string();",
        "`u8` has no method `to_string`; `String::of(&1u8)` makes one",
        "let _ = String::of(&1u8);",
    ),
    (
        "use alloc::string::String;\nfn f(n: &u8) -> String { n.to_string() }",
        "",
        "`u8` has no method `to_string`; `String::of(n)` makes one",
        "fn f(n: &u8) -> String { String::of(n) }",
    ),
    (
        "use alloc::string::String;\nfn f(s: &&str) -> String { s.to_string() }",
        "",
        "`str` has no method `to_string`; `String::from(*s)` makes one",
        "fn f(s: &&str) -> String { String::from(*s) }",
    ),
    (
        "fn f(s: &[u8]) { let _ = s.to_vec(); }",
        "",
        "`[u8]` has no method `to_vec`; `alloc::list::List::from_slice(s)` makes one",
        "fn f(s: &[u8]) { let _ = alloc::list::List::from_slice(s); }",
    ),
    (
        "fn f(s: &[u8]) { let _ = s.clone(); }",
        "",
        "`[u8]` has no method `clone`; `alloc::list::List::from_slice(s)` makes one",
        "fn f(s: &[u8]) { let _ = alloc::list::List::from_slice(s); }",
    ),
    (
        "",
        r#"let _ = "a".clone();"#,
        r#"`str` has no method `clone`; `alloc::string::String::from("a")` makes one"#,
        r#"let _ = alloc::string::String::from("a");"#,
    ),
    (
        "use alloc::string::String;\nfn f(s: &[String]) { let _ = s.to_vec(); }",
        "",
        "`[String]` has no method `to_vec`",
        "",
    ),
    (
        "use alloc::list::List;",
        "let l = List::from_slice(&[1u8]);\n    let _ = l.clone();",
        "`List<u8>` has no method `clone`; `List::from_slice(l.as_slice())` makes one",
        "let _ = List::from_slice(l.as_slice());",
    ),
    (
        "use alloc::list::List;\nuse alloc::string::String;",
        "let l: List<String> = List::new();\n    let _ = l.clone();",
        "`List<String>` has no method `clone`",
        "",
    ),
    (
        "",
        "let a = 1u8;\n    let _ = a.clone();",
        "`u8` has no method `clone`; it's `Copy`, so `a` is a copy",
        "let _ = a;",
    ),
    (
        "",
        "let a = 1u8;\n    let _ = (a % 2).clone();",
        "`u8` has no method `clone`; it's `Copy`, so `(a % 2)` is a copy",
        "let _ = (a % 2);",
    ),
    (
        "fn f(a: &u8) -> u8 { a.clone() }",
        "",
        "`u8` has no method `clone`; it's `Copy`, so `*a` is a copy",
        "fn f(a: &u8) -> u8 { *a }",
    ),
    (
        "#[derive(Copy, Discard)]\nstruct P { w: u8 }\nfn f(p: &P) -> P { p.clone() }",
        "",
        "`P` has no method `clone`; it's `Copy`, so `*p` is a copy",
        "fn f(p: &P) -> P { *p }",
    ),
    (
        "#[derive(Discard)]\nstruct P { w: u8 }\nfn f(p: &P) { let _ = p.clone(); }",
        "",
        "`P` has no method `clone`",
        "",
    ),
];

#[test]
fn copies_made_by_functions() {
    all_said(COPIES);
}

/// Values that aren't of the type wanted, where a method lends one or a function makes one.
const VALUES: &[Case] = &[
    (
        "use alloc::string::String;\nfn f(_: &str) {}",
        r#"f(String::from("a"));"#,
        r#"expected `&str`, found `String`; `as_str()` lends one: `String::from("a").as_str()`"#,
        r#"f(String::from("a").as_str());"#,
    ),
    (
        "use alloc::string::String;\nfn f(_: &str) {}",
        "let s = String::from(\"a\");\n    f(&s);",
        "expected `str`, found `String`; `as_str()` lends one: `s.as_str()`",
        "f(s.as_str());",
    ),
    (
        "use alloc::string::String;\nfn f(_: &str) {}",
        "let s = String::from(\"a\");\n    f(&(s));",
        "expected `str`, found `String`; `as_str()` lends one: `s.as_str()`",
        "f((s).as_str());",
    ),
    (
        "use alloc::string::String;\nfn f(_: &str) {}\nfn g(s: &mut String) { f(s); }",
        "",
        "expected `&str`, found `&mut String`; `as_str()` lends one: `s.as_str()`",
        "fn g(s: &mut String) { f(s.as_str()); }",
    ),
    (
        "use alloc::boxed::Box;\nuse alloc::string::String;\nfn f(_: &str) {}",
        "let s = Box::new(String::from(\"a\"));\n    f(&s);",
        "expected `str`, found `Box<String>`; `as_str()` lends one: `s.as_str()`",
        "f(s.as_str());",
    ),
    (
        "use alloc::string::String;\nstruct N { name: String }\nimpl N { fn name(&self) -> &str { self.name } }",
        "",
        "expected `&str`, found `String`; `as_str()` lends one: `self.name.as_str()`",
        "impl N { fn name(&self) -> &str { self.name.as_str() } }",
    ),
    (
        "use alloc::string::String;\nstruct N { name: String }\nimpl N { fn name(&self) -> &str { &self.name } }",
        "",
        "expected `str`, found `String`; `as_str()` lends one: `self.name.as_str()`",
        "impl N { fn name(&self) -> &str { self.name.as_str() } }",
    ),
    (
        "#[derive(Discard)]\nstruct P { w: u8 }\nimpl P { fn unit(&self) -> &str with {} { \"m\" } }\nfn f(_: &str) {}",
        "let p = P { w: 1 };\n    f(&p);",
        "expected `str`, found `P`",
        "",
    ),
    (
        "use alloc::list::List;\nfn f(_: &[u8]) {}",
        "let l = List::from_slice(&[1u8]);\n    f(&l);",
        "expected `[u8]`, found `List<u8>`; `as_slice()` lends one: `l.as_slice()`",
        "f(l.as_slice());",
    ),
    (
        "use alloc::list::List;\nfn f(_: &mut [u8]) {}",
        "let mut l = List::from_slice(&[1u8]);\n    f(&mut l);",
        "expected `[u8]`, found `List<u8>`; `as_mut_slice()` lends one: `l.as_mut_slice()`",
        "f(l.as_mut_slice());",
    ),
    (
        "fn f(_: &[u8]) {}",
        r#"f("a");"#,
        r#"expected `&[u8]`, found `&'static str`; `as_bytes()` lends one: `"a".as_bytes()`"#,
        r#"f("a".as_bytes());"#,
    ),
    (
        "fn f<T>(_: &T) {}",
        r#"f("a");"#,
        "a type parameter that isn't `unsized` can't stand for `str`, which is only ever behind a reference",
        "",
    ),
    (
        "fn f(_: &[u8]) {}",
        "f(7);",
        "expected `&[u8]`, found `{integer}`",
        "",
    ),
    (
        "use alloc::string::String;",
        r#"let _: String = "a";"#,
        r#"expected `String`, found `&'static str`; `String::from` makes one: `String::from("a")`"#,
        r#"let _: String = String::from("a");"#,
    ),
    (
        "use alloc::string::String;\nfn f(s: &str) -> String { s.trim() }",
        "",
        "expected `String`, found `&'a str`; `String::from` makes one: `String::from(s.trim())`",
        "fn f(s: &str) -> String { String::from(s.trim()) }",
    ),
    (
        "fn f(s: &str) -> alloc::string::String { s }",
        "",
        "expected `String`, found `&str`; `alloc::string::String::from` makes one: `alloc::string::String::from(s)`",
        "fn f(s: &str) -> alloc::string::String { alloc::string::String::from(s) }",
    ),
    (
        "use alloc::string::String;\nuse alloc::list::List;",
        "let mut l: List<String> = List::new();\n    l.push(\"a\");",
        r#"expected `String`, found `&'static str`; `String::from` makes one: `String::from("a")`"#,
        r#"l.push(String::from("a"));"#,
    ),
    (
        "use alloc::list::List;",
        "let _: List<u8> = [1, 2];",
        "expected `List<u8>`, found `[{integer}; 2]`; `List::from_slice` makes one: `List::from_slice(&[1, 2])`",
        "let _: List<u8> = List::from_slice(&[1, 2]);",
    ),
    (
        "use alloc::list::List;",
        "let _: List<u8> = &[1u8, 2];",
        "expected `List<u8>`, found `&[u8; 2]`; `List::from_slice` makes one: `List::from_slice(&[1u8, 2])`",
        "let _: List<u8> = List::from_slice(&[1u8, 2]);",
    ),
    (
        "fn f() -> std::ExitCode { 1u8 }",
        "",
        "expected `ExitCode`, found `u8`; `std::ExitCode::new` makes one: `std::ExitCode::new(1u8)`",
        "fn f() -> std::ExitCode { std::ExitCode::new(1u8) }",
    ),
    (
        "fn f() -> core::time::Duration { 1u64 }",
        "",
        "expected `Duration`, found `u64`",
        "",
    ),
    (
        "use alloc::string::String;",
        "let s = String::from(\"a\");\n    let _ = s == \"a\";",
        r#"expected `String`, found `&'static str`; compare what `as_str()` lends: `s.as_str() == "a"`"#,
        r#"let _ = s.as_str() == "a";"#,
    ),
    (
        "use alloc::string::String;",
        "let s = String::from(\"a\");\n    let _ = s != \"a\";",
        r#"expected `String`, found `&'static str`; compare what `as_str()` lends: `s.as_str() != "a"`"#,
        r#"let _ = s.as_str() != "a";"#,
    ),
    (
        "use alloc::string::String;",
        "let s = String::from(\"a\");\n    let _ = (s) == \"a\";",
        r#"expected `String`, found `&'static str`; compare what `as_str()` lends: `s.as_str() == "a"`"#,
        r#"let _ = (s).as_str() == "a";"#,
    ),
    (
        "use alloc::string::String;",
        "let s = String::from(\"a\");\n    let _ = \"a\" == s;",
        "expected `&'static str`, found `String`; `as_str()` lends one: `s.as_str()`",
        r#"let _ = "a" == s.as_str();"#,
    ),
    (
        "use alloc::string::String;\nfn f(s: &String) -> bool { s == \"a\" }",
        "",
        r#"expected `&String`, found `&'static str`; compare what `as_str()` lends: `s.as_str() == "a"`"#,
        r#"fn f(s: &String) -> bool { s.as_str() == "a" }"#,
    ),
];

#[test]
fn values_of_other_types() {
    all_said(VALUES);
}

/// Fields, variants, variables and functions.
const FIELDS: &[Case] = &[
    (
        "#[derive(Discard)]\nstruct P { width: u8 }",
        "let p = P { width: 1 };\n    let _ = p.widht;",
        "`P` has no field `widht`; it has `width`",
        "let _ = p.width;",
    ),
    (
        "#[derive(Discard)]\nstruct P { width: u8 }",
        "let _ = P { widht: 1 };",
        "`P` has no field `widht`; it has `width`",
        "let _ = P { width: 1 };",
    ),
    (
        "#[derive(Discard)]\nstruct P { width: u8 }",
        "let P { widht } = P { width: 1 };",
        "`P` has no field `widht`; it has `width`",
        "let P { width } = P { width: 1 };",
    ),
    (
        "#[derive(Discard)]\nstruct P { width: u8 }\nfn f(p: { p: P | p.widht > 1 }) {}",
        "",
        "`P` has no field `widht`; it has `width`",
        "fn f(p: { p: P | p.width > 1 }) {}",
    ),
    (
        "#[derive(Discard)]\nstruct P { width: u8 }",
        "let p = P { width: 1 };\n    let _ = p.width();",
        "`P` has no method `width`; it's a field: `p.width`",
        "let _ = p.width;",
    ),
    (
        "#[derive(Discard)]\nstruct P { width: u8 }",
        "let p = P { width: 1 };\n    let _ = p.width(1);",
        "`P` has no method `width`; it's a field: `p.width`",
        "",
    ),
    (
        "",
        r#"let _ = "a".len;"#,
        r#"`str` has no field `len`; it has a method: `"a".len()`"#,
        r#"let _ = "a".len();"#,
    ),
    (
        "fn f(s: { s: &[u8] | s.len > 1 }) {}",
        "",
        "`[u8]` has no field `len`; it has a method: `s.len()`",
        "fn f(s: { s: &[u8] | s.len() > 1 }) {}",
    ),
    (
        "use alloc::list::List;",
        "let l = List::from_slice(&[1u8]);\n    let _ = l.len;",
        "field `len` of `List` is private to `alloc::list`; it has a method: `l.len()`",
        "let _ = l.len();",
    ),
    (
        "use alloc::list::List;",
        "let l = List::from_slice(&[1u8]);\n    let _ = l.get;",
        "`List<u8>` has no field `get`; it has a method: `l.get(..)`",
        "",
    ),
    (
        "mod m {\n    #[derive(Discard)]\n    pub struct P { width: u8 }\n    impl P { pub fn new() -> P { P { width: 1 } } fn area(&self) {} }\n}",
        "let _ = m::P::new().widht;",
        "`P` has no field `widht`",
        "",
    ),
    (
        "mod m {\n    #[derive(Discard)]\n    pub struct P { width: u8 }\n    impl P { pub fn new() -> P { P { width: 1 } } fn area(&self) {} }\n}",
        "let _ = m::P::new().width();",
        "`P` has no method `width`",
        "",
    ),
    (
        "mod m {\n    #[derive(Discard)]\n    pub struct P { width: u8 }\n    impl P { pub fn new() -> P { P { width: 1 } } fn area(&self) {} }\n}",
        "let _ = m::P::new().aera();",
        "`P` has no method `aera`",
        "",
    ),
    (
        "#[derive(Discard)]\nenum E { Alpha, Beta }",
        "let _ = E::Alhpa;",
        "`E` has no variant or method `Alhpa`; it has `Alpha`",
        "let _ = E::Alpha;",
    ),
    (
        "#[derive(Discard)]\nenum E { Alpha(u8), Beta }",
        "let _ = E::Alhpa(1);",
        "`E` has no variant or method `Alhpa`; it has `Alpha`",
        "let _ = E::Alpha(1);",
    ),
    (
        "#[derive(Discard)]\nenum E { Alpha, Beta }",
        "match E::Beta { E::Alhpa => {} E::Beta => {} }",
        "`E` has no variant `Alhpa`; it has `Alpha`",
        "match E::Beta { E::Alpha => {} E::Beta => {} }",
    ),
    (
        "enum E { Alpha, Beta }\nuse E::Alhpa;",
        "",
        "enum `E` has no variant `Alhpa`; it has `Alpha`",
        "use E::Alpha;",
    ),
    (
        "",
        "let count = 1u8;\n    let _ = cuont;",
        "unknown variable `cuont`; there's `count`",
        "let _ = count;",
    ),
    (
        "",
        "let count = 1u8;\n    let _ = f\"{cuont}\";",
        "unknown variable `cuont`; there's `count`",
        r#"let _ = f"{count}";"#,
    ),
    (
        "const LIMIT: u8 = 1;",
        "let _ = LIMT;",
        "unknown variable `LIMT`; there's `LIMIT`",
        "let _ = LIMIT;",
    ),
    (
        "",
        "fn helper() {}\n    hepler();",
        "unknown variable `hepler`; there's `helper`",
        "helper();",
    ),
    (
        "mod shapes { pub fn area() {} }",
        "area();",
        "unknown variable `area`; import it with `use crate::shapes::area;`",
        "use crate::shapes::area;",
    ),
    (
        "mod shapes { fn area() {} }",
        "area();",
        "unknown variable `area`",
        "",
    ),
    (
        "struct P { w: u8 }\nimpl P { fn area(&self) -> u8 { self.w } fn twice(&self) -> u8 { area() } }",
        "",
        "unknown variable `area`; it's a method: `self.area(..)`",
        "impl P { fn area(&self) -> u8 { self.w } fn twice(&self) -> u8 { self.area() } }",
    ),
    (
        "struct P { w: u8 }\nimpl P { fn area(&self) -> u8 { self.w } fn none() -> u8 { area() } }",
        "",
        "unknown variable `area`",
        "",
    ),
];

#[test]
fn fields_variants_and_variables() {
    all_said(FIELDS);
}

/// A module's items, and types and traits.
const ITEMS: &[Case] = &[
    (
        "use core::sync::AtomicUsize;",
        "",
        "`sync` has no item `AtomicUsize`; it has `Atomic`",
        "use core::sync::Atomic;",
    ),
    (
        "use std::sync::atomic::{AtomicUsize, Ordering};",
        "",
        "`std` has no item `sync`; there's `core::sync::Atomic`",
        "",
    ),
    (
        "use std::mem;",
        "",
        "`std` has no item `mem`; it's `core::mem`",
        "use core::mem;",
    ),
    (
        "use std::{io, mem};",
        "",
        "`std` has no item `mem`; it's `core::mem`",
        "",
    ),
    (
        "use std::fmt::Display;",
        "",
        "`std` has no item `fmt`; it's `core::fmt::Display`",
        "use core::fmt::Display;",
    ),
    (
        "use std::collections::HashMap;",
        "",
        "`std` has no item `collections`; there's `alloc::map::Map`",
        "",
    ),
    (
        "use std::collections::HashSet;",
        "",
        "`std` has no item `collections`; there's `alloc::set::Set`",
        "",
    ),
    (
        "use std::collections::BTreeMap;",
        "",
        "`std` has no item `collections`; there's `alloc::map::Map`",
        "",
    ),
    (
        "use std::collections::VecDeque;",
        "",
        "`std` has no item `collections`; there's `alloc::deque::Deque`",
        "",
    ),
    (
        "use std::vec::Vec;",
        "",
        "`std` has no item `vec`; there's `alloc::list::List`",
        "",
    ),
    ("use std::rc::Rc;", "", "`std` has no item `rc`", ""),
    (
        "use core::memm::swap;",
        "",
        "`core` has no item `memm`; it has `mem`",
        "use core::mem::swap;",
    ),
    (
        "use core::mem::swp;",
        "",
        "`mem` has no item `swp`; it has `swap`",
        "use core::mem::swap;",
    ),
    (
        "use alloc::list::Map;",
        "",
        "`list` has no item `Map`; there's `alloc::map::Map` and `core::iter::Map`",
        "",
    ),
    (
        "use core::str::FromStr;",
        "",
        "`str` has no item `FromStr`",
        "",
    ),
    (
        "",
        "let _ = std::io::stdin();",
        "`io` has no item `stdin`; there's `std::io::Stdin`",
        "",
    ),
    (
        "mod shapes { pub struct Square {} pub fn area() {} }",
        "let _ = shapes::Square();",
        "`Square` is a type, not a value",
        "",
    ),
    (
        "mod shapes { pub struct Square {} pub fn area() {} }",
        "let _: shapes::area;",
        "`area` is a function, not a type",
        "",
    ),
    (
        "mod shapes { pub struct Square {} pub fn area() {} }",
        "shapes::aera();",
        "`shapes` has no item `aera`; it has `area`",
        "shapes::area();",
    ),
    (
        "mod shapes { pub struct Square {} fn area() {} }",
        "shapes::aera();",
        "`shapes` has no item `aera`",
        "",
    ),
    (
        "mod shapes { pub fn area() {} }",
        "let _: shapes::aera;",
        "`shapes` has no item `aera`",
        "",
    ),
    (
        "mod shapes { pub struct Square {} }\nfn f(s: &Square) {}",
        "",
        "unknown type `Square`; import it with `use crate::shapes::Square;`",
        "use crate::shapes::Square;",
    ),
    (
        "mod shapes { struct Square {} }\nfn f(s: &Square) {}",
        "",
        "unknown type `Square`",
        "",
    ),
    (
        "mod shapes { mod flat { pub struct Square {} } }\nfn f(s: &Square) {}",
        "",
        "unknown type `Square`",
        "",
    ),
    (
        "mod flat { pub struct Square {} }\nmod round { pub struct Square {} }\nfn f(s: &Square) {}",
        "",
        "unknown type `Square`; there's `crate::flat::Square` and `crate::round::Square`",
        "",
    ),
    (
        "mod flat { pub fn area() {} }\nmod round { pub fn area() {} }",
        "area();",
        "unknown variable `area`; there's `crate::flat::area` and `crate::round::area`",
        "",
    ),
    (
        "",
        "let _ = core::cmp::Odr::cmp(&1u8, &2u8);",
        "`cmp` has no item `Odr`; it has `Ord`",
        "let _ = core::cmp::Ord::cmp(&1u8, &2u8);",
    ),
    (
        "struct Square {}\nfn f(s: &Sqaure) {}",
        "",
        "unknown type `Sqaure`; there's `Square`",
        "fn f(s: &Square) {}",
    ),
    (
        "fn f(v: &Vec<u8>) {}",
        "",
        "unknown type `Vec`; there's `alloc::list::List`",
        "",
    ),
    (
        "",
        "let (mut a, mut b) = (1u8, 2u8);\n    mem::swap(&mut a, &mut b);",
        "unknown type or module `mem`; it's `core::mem`",
        "core::mem::swap(&mut a, &mut b);",
    ),
    (
        "",
        "let _ = cor::num::saturating_add(1u8, 2);",
        "unknown module `cor`; there's `core`",
        "let _ = core::num::saturating_add(1u8, 2);",
    ),
    (
        "mod shapes { pub fn area() {} }",
        "shpaes::area();",
        "unknown type or module `shpaes`; there's `shapes`",
        "shapes::area();",
    ),
    (
        "mod shapes { pub mod flat { pub fn area() {} } }",
        "flat::area();",
        "unknown type or module `flat`; it's `crate::shapes::flat`",
        "crate::shapes::flat::area();",
    ),
    (
        "mod shapes { pub mod flat { pub fn area() {} } }\nuse flat::area;",
        "",
        "unknown module `flat`; it's `crate::shapes::flat`",
        "use crate::shapes::flat::area;",
    ),
    (
        "mod shapes { mod flat { pub fn area() {} } }",
        "flat::area();",
        "unknown type or module `flat`",
        "",
    ),
    (
        "mod shapes { pub struct Square {} }\nfn f(s: &shpaes::Square) {}",
        "",
        "unknown type or module `shpaes`; there's `shapes`",
        "fn f(s: &shapes::Square) {}",
    ),
    (
        "mod shapes { pub mod flat { pub struct Square {} } }\nfn f(s: &flat::Square) {}",
        "",
        "unknown type or module `flat`; it's `crate::shapes::flat`",
        "fn f(s: &crate::shapes::flat::Square) {}",
    ),
    (
        "mod shapes { pub mod flat { pub struct Square {} } }\nfn f(s: &flat) {}",
        "",
        "unknown type `flat`",
        "",
    ),
    (
        "use mem::swap;",
        "",
        "unknown module `mem`; it's `core::mem`",
        "use core::mem::swap;",
    ),
    (
        "use shpaes::area;\nmod shapes { pub fn area() {} }",
        "",
        "unknown module `shpaes`; there's `shapes`",
        "use shapes::area;",
    ),
    (
        "fn f(s: &nowhere::Square) {}",
        "",
        "unknown type or module `nowhere`",
        "",
    ),
    (
        "fn f(m: &BTreeMap<u8, u8>) {}",
        "",
        "unknown type `BTreeMap`; there's `alloc::map::Map`",
        "",
    ),
    (
        "fn f(a: &AtomicUsize) {}",
        "",
        "unknown type `AtomicUsize`; there's `core::sync::Atomic`",
        "",
    ),
    (
        "fn f(s: &String) {}",
        "",
        "unknown type `String`; import it with `use alloc::string::String;`",
        "use alloc::string::String;",
    ),
    (
        "fn f<T: Display>(x: &T) {}",
        "",
        "unknown trait `Display`; import it with `use core::fmt::Display;`",
        "use core::fmt::Display;",
    ),
    (
        "fn f<T: Dbug>(x: &T) {}",
        "",
        "unknown trait `Dbug`; there's `core::fmt::Debug`",
        "",
    ),
    (
        "fn f<T: PartialOrd>(x: &T) {}",
        "",
        "unknown trait `PartialOrd`; there's `Ord`",
        "",
    ),
    (
        "trait Shape {}\nstruct P {}\nimpl Shpae for P {}",
        "",
        "unknown trait `Shpae`; there's `Shape`",
        "impl Shape for P {}",
    ),
];

#[test]
fn items_types_and_traits() {
    all_said(ITEMS);
}

/// Nor does an error name a library that the target hasn't got.
#[test]
fn what_a_target_has() {
    let said = |target| {
        let src = program("", "let _ = fs::open();");
        let main = Path::new("main.t");
        let checked = t_lang::check_files_for(main, &src, &t_lang::no_files, target);
        checked.result.expect_err("there's no `fs`").message
    };
    assert_eq!(
        said(t_lang::Target::Hosted),
        "unknown type or module `fs`; it's `std::fs`"
    );
    assert_eq!(
        said(t_lang::Target::Freestanding),
        "unknown type or module `fs`"
    );
}

/// What a package can't name isn't said to be there: a library its `t.toml`
/// doesn't list, and what a dependency doesn't export.
#[test]
fn what_a_package_can_name() {
    let alone = [("t.toml", "libraries = []\n")];
    let with_shapes = [
        (
            "t.toml",
            "libraries = [\"std\"]\n\n[dependencies]\nshapes = { path = \"shapes\" }\n",
        ),
        ("shapes/t.toml", "libraries = []\n"),
        (
            "shapes/lib.t",
            "export mod sq {
                #[derive(Discard)]
                export struct Square { export side: u32, width: u32 }

                impl Square {
                    export fn new(side: u32) -> Square { Square { side, width: side } }
                    export fn area(&self) -> u32 with panic { self.side * self.width }
                    pub fn double(&self) -> u32 with panic { self.width * 2 }
                }
                pub struct Circle {}
                export fn show() {}
            }
            mod own { pub fn inner() {} }
            ",
        ),
    ];
    let square = "let s = shapes::sq::Square::new(1);\n    let _ = ";
    // The files beside the program, then its items, `main` and the message.
    type Packaged<'a> = (&'a [(&'a str, &'a str)], &'a str, &'a str, &'a str);
    let cases: &[Packaged] = &[
        (
            &alone,
            "",
            "let _ = \"a\".to_string();",
            "`str` has no method `to_string`",
        ),
        (&alone, "fn f(v: &Vec<u8>) {}", "", "unknown type `Vec`"),
        (
            &alone,
            "",
            "let _ = 1u8.wrapping_add(2);",
            "`u8` has no method `wrapping_add`; it's a function: `core::num::wrapping_add(1u8, 2)`",
        ),
        (
            &with_shapes,
            "",
            &format!("{square}s.aera();"),
            "`Square` has no method `aera`; it has `area`",
        ),
        (
            &with_shapes,
            "",
            &format!("{square}s.duoble();"),
            "`Square` has no method `duoble`",
        ),
        (
            &with_shapes,
            "",
            &format!("{square}s.sied;"),
            "`Square` has no field `sied`; it has `side`",
        ),
        (
            &with_shapes,
            "",
            &format!("{square}s.widht;"),
            "`Square` has no field `widht`",
        ),
        (
            &with_shapes,
            "use shapes::sq::Sqaure;",
            "",
            "`sq` has no item `Sqaure`; it has `Square`",
        ),
        (
            &with_shapes,
            "use shapes::sq::Cirlce;",
            "",
            "`sq` has no item `Cirlce`",
        ),
        (
            &with_shapes,
            "use shapes::onw::inner;",
            "",
            "`shapes` has no item `onw`",
        ),
        (
            &with_shapes,
            "fn f(s: &Square) {}",
            "",
            "unknown type `Square`; import it with `use shapes::sq::Square;`",
        ),
        (
            &with_shapes,
            "fn f(s: &Circle) {}",
            "",
            "unknown type `Circle`",
        ),
    ];
    for (files, items, body, says) in cases {
        let src = program(items, body);
        let (message, fixed) = refused(&src, files).unwrap_or_else(|| panic!("accepted:\n{src}"));
        assert_eq!(message, *says, "{src}");
        if let Some(fixed) = fixed {
            assert_eq!(refused(&fixed, files), None, "{fixed}");
        }
    }
}
