// `str::split_once` is core's; `str::replace`, and `join` of a slice, an
// array or a list of what can be written as text, are alloc's: methods it
// adds to types built into the language, found where alloc is listed, as
// it is for a program of one file (docs/126-strings.md).
use alloc::list::List;
use alloc::string::String;

/// What `split_once` gives is no longer than what it splits, which a
/// function that can't panic can count on.
fn pieces(s: &str) -> usize with {} {
    match s.split_once("->") {
        Some((a, b)) => a.len() + b.len(),
        None => 0,
    }
}

/// `s`'s two pieces around `pat`, in brackets, or `none`.
fn split<P: core::str::Pattern>(s: &str, pat: P) -> String with alloc {
    match s.split_once(pat) {
        Some((a, b)) => String::of(&f"[{a}][{b}]"),
        None => String::from("none"),
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&split("12->5", "->"))?; // expect: [12][5]
    out.line(&split("a=b=c", '='))?;  // expect: [a][b=c]
    out.line(&split("abc", 'x'))?;    // expect: none
    out.line(&split("abc", ""))?;     // expect: [][abc]
    out.line(&split("ab,", ','))?;    // expect: [ab][]
    out.line(&split("αβγ", 'β'))?;    // expect: [α][γ]
    out.line(&pieces("12->5"))?;      // expect: 3
    out.line(&pieces("125"))?;        // expect: 0

    out.line(&"1212".replace("12", "5"))?;   // expect: 55
    out.line(&"aaa".replace("aa", "b"))?;    // expect: ba
    out.line(&"ab".replace("", "-"))?;       // expect: -a-b-
    out.line(&"".replace("", "x"))?;         // expect: x
    out.line(&"a,b,,c".replace(',', "; "))?; // expect: a; b; ; c
    out.line(&"abc".replace("x", "y"))?;     // expect: abc
    out.line(&"héllo".replace('é', "e"))?;   // expect: hello
    out.line(&"a.b".replace('.', ""))?;      // expect: ab

    out.line(&["a", "b"].join(", "))?; // expect: a, b
    out.line(&[1u8, 2, 3].join(" "))?; // expect: 1 2 3
    out.line(&['x', 'y'].join(""))?;   // expect: xy
    let none: [u8; 0] = [];
    out.line(&none.join(",").len())?; // expect: 0
    let mut l: List<String> = List::new();
    l.push(String::from("x"));
    l.push(String::from("y"));
    l.push(String::from("z"));
    out.line(&l.join("+"))?;            // expect: x+y+z
    out.line(&l.as_slice().join("/"))?; // expect: x/y/z
    let mut words: List<&str> = List::new();
    words.push("one");
    out.line(&words.join(", "))?; // expect: one
    Ok(())
}
