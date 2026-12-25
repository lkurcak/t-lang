//! `t doc` (`t_lang::api`): what it shows in the terminal and the pages it
//! writes, of the libraries and of a library of one's own, `tests/api/shapes`,
//! which has one of everything. Run with `BLESS=1` to rewrite what's shown of
//! that, `tests/api/shown.txt` and `tests/api/pages`, and read what changed.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use t_lang::api::Docs;
use t_lang::examples::{Example, How};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/api")
}

fn shapes() -> Docs {
    let path = dir().join("shapes/lib.t");
    let src = fs::read_to_string(&path).unwrap();
    let (sources, docs) = Docs::of_program(&path, &src, &t_lang::load::read_file);
    docs.unwrap_or_else(|e| panic!("{}", e.render_in(&sources)))
}

fn same(path: &Path, now: &str) {
    if std::env::var_os("BLESS").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, now).unwrap();
        return;
    }
    let then = fs::read_to_string(path).unwrap_or_default();
    assert!(
        then == now,
        "{} isn't what `t doc` gives now (BLESS=1 rewrites it):\n{now}",
        path.display()
    );
}

/// What it says of a name, and what of one that's nothing's: of `shapes`, then
/// of the libraries alone.
#[test]
fn a_name_is_shown() {
    let (shapes, libraries) = (shapes(), Docs::of_libraries());
    let mut now = String::new();
    let mut ask = |docs: &Docs, of: &str, names: &[&str]| {
        for name in names {
            let said = docs.show((!name.is_empty()).then_some(name));
            let said = said.unwrap_or_else(|why| format!("error: {why}\n"));
            now += &format!("$ t doc{of} {name}\n{said}\n");
        }
    };
    ask(
        &shapes,
        " shapes/",
        &[
            "",
            "Side",
            "Side::twice",
            "shapes::Side::new",
            "Kind",
            "Kind::Dot",
            "Bag",
            "area",
            "area::Area",
            "Flat",
            "Unit",
            // As this library calls it, and not as `corner` does.
            "count",
            "corners",
            "MADE",
            // What it exports of another's, and a dependency's own.
            "shapes::Ordering",
            "units::Meters",
            // What isn't exported.
            "Private",
            "Side::secret",
            "inside::seen",
        ],
    );
    ask(
        &libraries,
        "",
        &[
            "enumerate",
            "Ordering",
            "str::len",
            // Rust's names, and slips of the hand.
            "HashMap",
            "notify_one",
            "tirm",
            "list::Map",
            "nothing::like_it",
        ],
    );
    same(&dir().join("shown.txt"), &now);
}

/// A trait says what derives it, a dependent's types too, beside what has an
/// impl of it.
#[test]
fn a_trait_says_what_derives_it() {
    let eq = shapes().show(Some("Eq")).unwrap();
    let (written, derived) = eq.split_once("\nderived by ").unwrap();
    assert!(written.contains("\nimpl<T: Eq> Eq for Bag<T>\n"), "{eq}");
    let derived = derived.split_whitespace().collect::<Vec<_>>().join(" ");
    let by: Vec<&str> = derived.split(", ").collect();
    assert!(by.contains(&"core::cmp::Ordering"), "{eq}");
    assert!(by.contains(&"shapes::Side"), "{eq}");
    assert!(!by.contains(&"shapes::Bag"), "{eq}");

    let pages = Docs::of_libraries().pages(None);
    let (_, page) = (pages.iter()).find(|(p, _)| p.ends_with("mem.md")).unwrap();
    let copy = page.split_once("## `Copy` {#Copy}").unwrap().1;
    let derived = copy.split_once("\nDerived by ").unwrap().1;
    let derived = derived.lines().next().unwrap();
    assert!(
        derived.contains("[`Ordering`](cmp.md#Ordering), "),
        "{derived}"
    );
}

/// The pages of `shapes`: links to what has a page, in its docs and beside
/// its signatures, and none to what hasn't.
#[test]
fn a_library_has_pages() {
    let pages = shapes().pages(Some("https://example.com/shapes"));
    let paths: Vec<String> = (pages.iter())
        .map(|(p, _)| p.to_str().unwrap().replace('\\', "/"))
        .collect();
    assert_eq!(paths, ["shapes.md", "shapes/area.md"]);
    for ((_, text), path) in pages.iter().zip(&paths) {
        same(&dir().join("pages").join(path), text);
    }
    links_are_good(&pages);
}

/// Each heading of a page, by its id, with what's under it.
fn sections(text: &str) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find(" {#") {
        let (id, after) = rest[i + 3..].split_once('}').unwrap();
        let end = after.find("\n## ").unwrap_or(after.len());
        let end = end.min(after.find("\n### ").unwrap_or(after.len()));
        found.push((id, &after[..end]));
        rest = &after[end..];
    }
    found
}

/// `text` with the code left out: what's between fences, and in backticks,
/// which may go on over a line's end.
fn prose(text: &str) -> String {
    let mut fenced = false;
    let lines = text.lines().filter(|line| {
        let fence = line.trim_start().starts_with("```");
        fenced ^= fence;
        !fence && !fenced
    });
    let unfenced = lines.collect::<Vec<_>>().join("\n");
    let mut out = String::new();
    for paragraph in unfenced.split("\n\n") {
        let parts: Vec<&str> = paragraph.split('`').step_by(2).collect();
        out += &parts.join("CODE");
        out += "\n\n";
    }
    out
}

/// Every link goes to a page there is, and a heading on it, and no page has
/// two headings of an id.
fn links_are_good(pages: &[(PathBuf, String)]) {
    let ids: HashMap<&Path, HashSet<&str>> = (pages.iter())
        .map(|(path, text)| {
            let ids: Vec<&str> = sections(text).iter().map(|&(id, _)| id).collect();
            let set: HashSet<&str> = ids.iter().copied().collect();
            assert_eq!(set.len(), ids.len(), "{}: {ids:?}", path.display());
            (path.as_path(), set)
        })
        .collect();
    let mut links = 0;
    for (path, text) in pages {
        for link in prose(text).split("](").skip(1) {
            let link = link.split(')').next().unwrap();
            if link.starts_with("https://") {
                continue;
            }
            links += 1;
            let (file, id) = link.split_once('#').unwrap_or((link, ""));
            let mut to = path.parent().unwrap().to_path_buf();
            for part in file.split('/').filter(|p| !p.is_empty()) {
                match part {
                    ".." => assert!(to.pop(), "{}: {link}", path.display()),
                    part => to.push(part),
                }
            }
            let to = if file.is_empty() { path } else { &to };
            let there = (ids.get(to.as_path()))
                .unwrap_or_else(|| panic!("{}: no page for {link}", path.display()));
            assert!(
                id.is_empty() || there.contains(id),
                "{}: no heading for {link}",
                path.display()
            );
        }
    }
    assert!(links > 0);
}

/// What code in an example's file would be: items, then statements, which are
/// those of `main` (`parser::parse_example`), or nothing where it has its own.
fn whole(code: &str) -> String {
    if code.contains("fn main(") {
        return code.to_string();
    }
    // In the libraries' own, only `use`s come before statements.
    let uses: String = (code.split_inclusive('\n'))
        .take_while(|l| l.starts_with("use ") || l.trim().is_empty())
        .collect();
    let body: String = (code[uses.len()..].lines())
        .map(|l| format!("{}{l}\n", if l.is_empty() { "" } else { "    " }))
        .collect();
    format!("{uses}fn main() {{\n{body}}}\n")
}

/// Every example in the doc comments of core, alloc and std does what it says,
/// with no warning, in the interpreter, which checks what the checker proved,
/// and is written as `t fmt` would.
#[test]
fn the_libraries_examples_work() {
    let examples = t_lang::examples::of_libraries();
    let each: Vec<&Example> = examples.iter().collect();
    let mut wrong = Vec::new();
    let mut hows = vec![How::Interpreted];
    if cfg!(target_os = "linux") {
        hows.push(How::Compiled { release: false });
    }
    for how in hows {
        let went = t_lang::examples::run(&each, &t_lang::load::read_file, how);
        for (e, went) in examples.iter().zip(went) {
            let said = went.failure.iter().chain(&went.warnings);
            wrong.extend(said.map(|why| format!("{}, {how:?}\n{why}\n", e.name)));
        }
    }
    for e in &examples {
        let whole = whole(&e.code);
        match t_lang::fmt::format(&whole) {
            Ok(formatted) if formatted == whole => {}
            Ok(formatted) => wrong.push(format!(
                "{}: `t fmt` writes it\n{}",
                e.name,
                t_lang::fmt::diff("it", &whole, &formatted)
            )),
            Err(_) => {}
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(examples.len() >= 90, "{}", examples.len());
}

/// The libraries' `.t` files, as a page's links to them say where they are.
fn library_files() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    let mut dirs: Vec<PathBuf> = ["core", "alloc", "std"].map(|d| root.join(d)).into();
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "t") {
                let name = path.strip_prefix(root).unwrap().to_str().unwrap();
                files.push((name.replace('\\', "/"), fs::read_to_string(&path).unwrap()));
            }
        }
    }
    files
}

/// Every type, trait, function, method and constant that core, alloc and std
/// export is on one of their pages, once, and says what it is.
#[test]
fn the_libraries_have_pages() {
    let pages = Docs::of_libraries().pages(Some("https://example.com"));
    links_are_good(&pages);

    let mut at: HashMap<String, Vec<&str>> = HashMap::new();
    let mut unsaid = Vec::new();
    for (path, text) in &pages {
        assert!(text.starts_with("# "), "{}", path.display());
        for (id, body) in sections(text) {
            let link = "[source](https://example.com/";
            let source = body.split_once(link).unwrap().1.split_once(')').unwrap().0;
            at.entry(source.to_string()).or_default().push(id);
            // What's before that, its declaration and the traits it asks of
            // an impl apart, is its doc comment.
            let said = prose(body.split("<small>").next().unwrap());
            let said = said.lines().filter(|l| !l.starts_with("An impl writes "));
            if said.collect::<String>().trim().is_empty() {
                unsaid.push(format!("{}#{id}", path.display()));
            }
        }
        // Tags in a doc comment, `List<T>` with no backticks, would be HTML.
        let tags = [
            "small", "/small", "details", "/details", "summary", "/summary",
        ];
        for tag in prose(text).split('<').skip(1) {
            let is_tag = tag.starts_with(|c: char| c.is_alphabetic() || c == '/');
            assert!(
                !is_tag || tags.iter().any(|t| tag.starts_with(&format!("{t}>"))),
                "{}: <{tag}",
                path.display()
            );
        }
    }
    assert!(unsaid.is_empty(), "no doc comment: {unsaid:?}");

    let (mut missing, mut exports) = (Vec::new(), 0);
    for (file, text) in library_files() {
        for (i, line) in text.lines().enumerate() {
            let Some(rest) = line.trim_start().strip_prefix("export ") else {
                continue;
            };
            let words: Vec<&str> = rest.split_whitespace().collect();
            let kinds = ["struct", "enum", "type", "trait", "fn", "const", "static"];
            let Some(name) = (words.iter().position(|w| kinds.contains(w))).map(|k| words[k + 1])
            else {
                // A field, a `mod` or a `use`.
                continue;
            };
            let end = name.find(|c: char| !(c.is_alphanumeric() || c == '_'));
            let name = &name[..end.unwrap_or(name.len())];
            exports += 1;
            match at.get(&format!("{file}#L{}", i + 1)).map(Vec::as_slice) {
                Some([id]) if id.rsplit('.').next() == Some(name) => {}
                found => missing.push(format!("{file}:{}: {name}: {found:?}", i + 1)),
            }
        }
    }
    assert!(exports > 500, "{exports}");
    assert!(missing.is_empty(), "not on a page: {missing:#?}");
}
