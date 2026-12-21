//! Every node of every program in `tests/t` has an id of its own. A test
//! binary of its own, so a job of its own in CI, as `renaming.rs` is: it
//! checks each program and reads its `Debug`, the libraries' nodes with its
//! own, 218 core-seconds of the 530 golden's tests took on four cores here
//! (21 Dec 2026), whose job had become the longest with `generated`'s.
//!
//! It finds the same on any platform, so it's run on Linux alone: elsewhere
//! it's empty, as the test jobs of Windows and macOS build every test binary.

#![cfg(target_os = "linux")]

#[path = "shared/cores.rs"]
mod cores;
#[path = "shared/expect.rs"]
mod expect;
#[path = "shared/programs.rs"]
mod programs;

use cores::on_all_cores;
use programs::{name, programs};
use std::path::Path;

/// Every node of a program has an id of its own (`ast::NodeId`), by which
/// the checker files what it learns about it, so two nodes with the same id
/// must be one node, copied: of the same kind, at the same place. So must
/// every id be one the program's counter has handed out. Checked once the
/// checker has rewritten the program (paths resolved, `for` loops and
/// ranges written out), in programs that check and programs that don't.
#[test]
fn node_ids_are_unique() {
    let results = on_all_cores(&programs(), |path| {
        let files = expect::files_of(path);
        let read = |p: &Path| match files.iter().find(|(f, _)| f == p) {
            Some((_, src)) => Ok(src.clone()),
            None => t_lang::no_files(p),
        };
        let (_, prog) = t_lang::load::load(path, &files[0].1, &read);
        let Ok(mut prog) = prog else {
            return Ok(0);
        };
        let _ = t_lang::check::check(&mut prog, &mut Vec::new());
        let why = |why| format!("{}: {why}", name(path));
        node_ids(&format!("{prog:?}"), prog.next_id).map_err(why)
    });
    let nodes: usize = results.iter().flatten().sum();
    let failures: Vec<&str> = results
        .iter()
        .filter_map(|r| r.as_ref().err().map(String::as_str))
        .collect();
    assert!(nodes > 100_000, "only {nodes} nodes");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Reads the nodes off `debug`, a program's derived `Debug`, which shows
/// every field: each `id: NodeId(n)`,
/// with the struct it's in and that struct's span, if it has one before
/// its id. How many there are, or two different ones with one id.
fn node_ids(debug: &str, next_id: u32) -> Result<usize, String> {
    use std::collections::HashMap;
    const SPAN: &str = "span: Span { start: ";
    const ID: &str = "id: NodeId(";
    let number = |s: &str| -> (u32, usize) {
        let end = s.find(|c: char| !c.is_ascii_digit()).unwrap();
        (s[..end].parse().unwrap(), end)
    };
    // A struct, by name, with its span.
    type Node<'a> = (&'a str, Option<(u32, u32)>);
    // The structs the scan is in, innermost last.
    let mut stack: Vec<Node> = Vec::new();
    let mut seen: HashMap<u32, Node> = HashMap::new();
    let mut count = 0;
    let bytes = debug.as_bytes();
    let mut i = 0;
    // What's read starts at one of these bytes: a character or a text in
    // quotes, which is passed over; the `:` of a span or an id; or a
    // struct's brace. The scan goes from one to the next, as the program's
    // `Debug` is about 7 MB, the libraries' nodes with its own, and 24 GB
    // over every program: read a character at a time, it was most of this
    // test's time, 155 s on four cores to 65.
    let special = |b: &u8| matches!(b, b'\'' | b'"' | b':' | b'{' | b'}');
    while let Some(k) = bytes[i..].iter().position(special) {
        i += k;
        match bytes[i] {
            // A character, which may be a quote or brace: `'"'`, `'}'`,
            // `'\''`.
            b'\'' => {
                let c = &debug[i + 1..];
                let len = match c.strip_prefix('\\') {
                    Some(e) if e.starts_with('u') => e.find('}').map_or(1, |k| k + 2),
                    Some(_) => 2,
                    None => c.chars().next().map_or(0, char::len_utf8),
                };
                i += match c.get(len..).is_some_and(|r| r.starts_with('\'')) {
                    true => 1 + len + 1,
                    false => 1,
                };
            }
            // A name or a doc comment's text, which may hold anything.
            b'"' => {
                let mut k = i + 1;
                while k < bytes.len() && bytes[k] != b'"' {
                    k += 1 + usize::from(bytes[k] == b'\\');
                }
                i = if k < bytes.len() { k + 1 } else { i + 1 };
            }
            b':' if bytes[..i].ends_with(b"span")
                && bytes[i - 4..].starts_with(SPAN.as_bytes()) =>
            {
                let span = &debug[i - 4 + SPAN.len()..];
                let (start, n) = number(span);
                let (end, m) = number(&span[n + ", end: ".len()..]);
                stack.last_mut().expect("in a struct").1 = Some((start, end));
                // Past the span's `}`.
                i += SPAN.len() - 4 + n + ", end: ".len() + m + " }".len();
            }
            b':' if bytes[..i].ends_with(b"id") && bytes[i - 2..].starts_with(ID.as_bytes()) => {
                let (id, n) = number(&debug[i - 2 + ID.len()..]);
                let node = *stack.last().expect("in a struct");
                if id >= next_id {
                    return Err(format!(
                        "`{}` has id {id}, but only {next_id} were made",
                        node.0
                    ));
                }
                if let Some(&other) = seen.get(&id)
                    && other != node
                {
                    return Err(format!("{node:?} and {other:?} have the same id, {id}"));
                }
                seen.insert(id, node);
                count += 1;
                // Past its `)`.
                i += ID.len() - 2 + n + ")".len();
            }
            b'{' => {
                let before = debug[..i].trim_end();
                let start = before
                    .rfind(|c: char| !c.is_alphanumeric() && c != '_')
                    .map_or(0, |k| k + 1);
                stack.push((&before[start..], None));
                i += 1;
            }
            b'}' => {
                stack.pop();
                i += 1;
            }
            _ => i += 1,
        }
    }
    Ok(count)
}

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
