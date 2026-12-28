// The ends of what core's text and numbers take, and what alloc's
// collections say of ones that differ: every answer is Rust's.

use alloc::deque::Deque;
use alloc::ffi::CString;
use alloc::heap::Heap;
use alloc::list::List;
use alloc::map::Map;
use alloc::set::Set;
use alloc::string::String;
use core::time::Duration;
use core::num::{checked_sub, least};

/// Where `f` holds, of every character below U+3100, in ranges: `30-39 `.
fn holds<F: Fn(char) -> bool with {} + Discard>(f: F) -> String with alloc {
    let mut said = String::new();
    let mut run: Option<(u32, u32)> = None;
    for n in 0..0x3100u32 {
        let now = match char::from_u32(n) {
            Some(c) => f(c),
            None => false,
        };
        run = match (now, run) {
            (true, None) => Some((n, n)),
            (true, Some((first, _))) => Some((first, n)),
            (false, None) => None,
            (false, Some((first, last))) => {
                said.push_str(String::of(&f"{first:x}-{last:x} ").as_str());
                None
            },
        };
    }
    String::from(said.as_str().trim_end())
}

/// Why `s` isn't an `i8`.
fn why(s: &str) -> String with alloc {
    match s.parse::<i8>() {
        Ok(_) => String::from("it is"),
        Err(e) => String::of(&e),
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;

    out.line(&holds(|c| c.is_ascii()))?;            // expect: 0-7f
    out.line(&holds(|c| c.is_ascii_uppercase()))?;  // expect: 41-5a
    out.line(&holds(|c| c.is_ascii_lowercase()))?;  // expect: 61-7a
    out.line(&holds(|c| c.is_ascii_digit()))?;      // expect: 30-39
    out.line(&holds(|c| c.is_ascii_whitespace()))?; // expect: 9-a c-d 20-20
    // expect: 9-d 20-20 85-85 a0-a0 1680-1680 2000-200a 2028-2029 202f-202f 205f-205f 3000-3000
    out.line(&holds(|c| c.is_whitespace()))?;
    // What each changes.
    out.line(&holds(|c| c.to_ascii_uppercase() != c))?; // expect: 61-7a
    out.line(&holds(|c| c.to_ascii_lowercase() != c))?; // expect: 41-5a
    out.line(&holds(|c| c.to_digit(36).is_some()))?;    // expect: 30-39 41-5a 61-7a
    // A character is a number up to 10FFFF that isn't a surrogate.
    // expect: true false false true true false
    let is = |n: u32| char::from_u32(n).is_some();
    out.line(
        &f"{is(0xD7FF)} {is(0xD800)} {is(0xDFFF)} {is(0xE000)} {is(0x10FFFF)} {is(0x110000)}",
    )?;

    // A pattern as long as the string, at its start, and not there.
    out.line(&"abc".starts_with("abc"))?; // expect: true
    out.line(&"abc".contains("a"))?;      // expect: true
    out.line(&"abc".contains('a'))?;      // expect: true
    let got = "abc".get(1, 1);
    out.line(&f"{got:?}")?; // expect: Some("")
    let got = "abc".get(2, 1);
    out.line(&f"{got:?}")?;                               // expect: None
    out.line(&("abc" < "abd"))?;                          // expect: true
    out.line(&("abc" < "aca"))?;                          // expect: true
    out.line(&"\u{7FF}\u{800}\u{FFFF}".chars().count())?; // expect: 3
    out.line(&"false".parse::<bool>().unwrap_or(true))?;  // expect: false
    out.line(&"1:".parse::<u8>().is_err())?;              // expect: true
    out.line(&"1/".parse::<u8>().is_err())?;              // expect: true

    // The least and the greatest byte after a character's first, and DEL.
    // expect: false false true
    let at = |s: &str| s.is_char_boundary(1);
    let (low, high, del) = (at("\u{80}"), at("\u{BF}"), at("a\u{7F}"));
    out.line(&f"{low} {high} {del}")?;
    let mut one = String::from("é");
    let got = one.pop();
    out.line(&f"{got:?} {one.len()}")?; // expect: Some('é') 0
    // expect: true true false
    let c = |b: &[u8]| CString::new(b).is_none();
    let (first, last, none) = (c(b"\0a"), c(b"a\0"), c(b"a"));
    out.line(&f"{first} {last} {none}")?;
    out.line(&Duration::from_nanos(999_999).as_millis())?; // expect: 0

    // Every escape, and every digit.
    let odd = "\r\u{1F}\u{7F}";
    out.line(&f"{odd:?}")?; // expect: "\r\u{1f}\u{7f}"
    // expect: 123456789abcdef 001234567890
    out.line(&f"{0x0123456789ABCDEFu64:x} {1234567890u32:012}")?;
    let low: i8 = least();
    let got = checked_sub(-1, low);
    out.line(&f"{got:?}")?; // expect: Some(127)
    let got = checked_sub(0, low);
    out.line(&f"{got:?}")?;  // expect: None
    out.line(&why("-129"))?; // expect: number too small to fit in target type
    // expect: cannot parse integer from empty string
    out.line(&why(""))?;
    if let Err(e) = "no".parse::<bool>() {
        out.line(&e)?; // expect: provided string was not `true` or `false`
    }
    if let Err(e) = "".parse::<char>() {
        out.line(&e)?; // expect: cannot parse char from empty string
    }
    if let Err(e) = "ab".parse::<char>() {
        out.line(&e)?; // expect: too many characters in string
    }

    // expect: true false false
    let inf = 1.0f64 / 0.0;
    out.line(&f"{inf.is_infinite()} {1.0f64.is_infinite()} {(inf - inf).is_infinite()}")?;

    // One that's longer isn't equal, whichever side it's on.
    let short: Deque<u8> = [1, 2].iter().copied().collect();
    let long: Deque<u8> = [1, 2, 3].iter().copied().collect();
    out.line(&f"{short == long} {long == short} {long == long}")?; // expect: false false true
    let other: Deque<u8> = [1, 3].iter().copied().collect();
    out.line(&(short == other))?; // expect: false
    let short: Map<u8, u8> = [(1, 1), (2, 2)].iter().copied().collect();
    let long: Map<u8, u8> = [(1, 1), (2, 2), (3, 3)].iter().copied().collect();
    out.line(&f"{short == long} {long == short} {long == long}")?; // expect: false false true

    // A heap of a list gives them all in order, however they came.
    let mut heap = Heap::from_list([
        (7, 'a'),
        (6, 'b'),
        (5, 'c'),
        (4, 'd'),
        (3, 'e'),
        (2, 'f'),
        (1, 'g'),
    ].iter().copied().collect::<List<(u8, char)>>());
    let mut said = String::new();
    while let Some((_, c)) = heap.pop() {
        said.push(c);
    }
    out.line(&said)?; // expect: gfedcba

    // What nothing else in the tests calls.
    heap.push(2, 'b');
    out.line(&f"{heap.is_empty()} {heap:?}")?; // expect: false [(2, 'b')]
    heap.clear();
    out.line(&heap.is_empty())?; // expect: true
    heap.push(1, 'a');
    let list = heap.into_list();
    out.line(&f"{list:?}")?; // expect: [(1, 'a')]
    let mut queue: Deque<u8> = [1, 2].iter().copied().collect();
    if let Some(x) = queue.get_mut(1) {
        *x = 5;
    }
    out.line(&f"{queue:?} {queue.is_empty()}")?; // expect: [1, 5] false
    let set: Set<u8> = [2, 1].iter().copied().collect();
    let mut sum = 0u8;
    out.line(&set.is_empty())?; // expect: false
    set.free_with(|x| sum = core::num::wrapping_add(sum, x));
    out.line(&sum) // expect: 3
}
