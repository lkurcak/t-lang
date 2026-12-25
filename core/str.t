//! Strings: text in UTF-8, seen through a reference.

use crate::cmp::{Ord, Ordering};
use crate::iter::{BoundedIterator, Iterator};
use crate::option::Option;
use crate::fmt::{Display, Write};
use crate::result::Result;
use crate::slice;

/// `str`: a string, bytes that are UTF-8, seen through a shared reference,
/// `&str`, which knows how many. Like a slice, it's never a value of its
/// own; unlike one, it's never behind a `&mut`, as changing its bytes
/// could make them not UTF-8.
///
/// That they are is what a `str` adds to its bytes, and what's trusted is
/// what keeps it so: `as_bytes`, which only lends them to be read, and
/// `from_utf8_unchecked`, whose caller promises it. A string literal is
/// UTF-8 too, as the source is. The rest is safe code over them.
impl str {
    /// Its bytes, its UTF-8: as many as it has.
    #[intrinsic]
    export fn as_bytes(&self) -> { b: &[u8] | b.len() == self.len() } ends;

    /// How many bytes it has: not how many characters. It's a measure, of
    /// the reference, as a slice's is, and at most the greatest `isize`.
    #[intrinsic]
    #[measure]
    export fn len(&self) -> { n: usize | n <= crate::num::greatest::<isize>() };

    /// Has it none?
    #[measure]
    export fn is_empty(&self) -> bool { self.len() == 0 }

    /// Does a character start at byte `i`, or is `i` its end? Then it can
    /// be cut there.
    export fn is_char_boundary(&self, i: usize) -> bool ends {
        match self.as_bytes().get(i) {
            Some(b) => !is_continuation(*b),
            None => i == self.len(),
        }
    }

    /// The bytes before `mid` and those from it on, or `None` if no
    /// character starts at `mid` and it isn't the end.
    export fn split_at<'a>(
        &'a self,
        mid: usize,
    ) -> Option<{ s: (&'a str, &'a str) | s.0.len() == mid && s.1.len() + mid == self.len() }>
    ends
    {
        if !self.is_char_boundary(mid) {
            return None;
        }
        let bytes: &'a [u8] = self.as_bytes();
        match bytes.split_at(mid) {
            // SAFETY: UTF-8 cut where a character starts is UTF-8 on
            // either side.
            Some((head, tail)) => unsafe {
                Some((from_utf8_unchecked(head), from_utf8_unchecked(tail)))
            },
            None => None,
        }
    }

    /// Bytes `lo` up to, not including, `hi`, or `None` if they aren't
    /// where characters start, or the end, or `lo` is past `hi`.
    ///
    /// ```
    /// let s = "né!";
    /// assert_eq(&s.get(0, 1), &Some("n"));
    /// // The `é` takes two bytes.
    /// assert_eq(&s.get(0, 2), &None);
    /// assert_eq(&s.get(3, 9), &None);
    /// ```
    export fn get<'a>(&'a self, lo: usize, hi: usize) -> Option<{ s: &'a str | s.len() + lo == hi }>
    ends
    {
        if lo > hi {
            return None;
        }
        let head: &'a str = match self.split_at(hi) {
            Some((head, _)) => head,
            None => return None,
        };
        match head.split_at(lo) {
            Some((_, tail)) => Some(tail),
            None => None,
        }
    }

    /// Its characters, front to back: no more than it has bytes.
    ///
    /// ```
    /// let mut n = 0u8;
    /// for c in "né".chars() {
    ///     n = checked_add(n, c.len_utf8() as u8).unwrap();
    /// }
    /// assert_eq(&n, &3);
    /// ```
    export fn chars(&self) -> { c: Chars | c.most() == self.len() } ends {
        Chars { bytes: self.as_bytes(), at: 0 }
    }

    /// The pieces between the places `pat` is found, front to back: a
    /// `,` gives `"a"`, `""` and `"b"` of `"a,,b"`, and `""` and `""` of
    /// `","`. An empty string is found before and after each character.
    ///
    /// ```
    /// let mut parts = "a,,b".split(',');
    /// assert_eq(&parts.next(), &Some("a"));
    /// assert_eq(&parts.next(), &Some(""));
    /// assert_eq(&parts.next(), &Some("b"));
    /// assert_eq(&parts.next(), &None);
    /// ```
    export fn split<'a, P: Pattern>(&'a self, pat: P) -> Split<'a, P> ends {
        Split { rest: self, pat, empty: false, done: false }
    }

    /// The words between whitespace, front to back, none of them empty:
    /// `"a"` and `"b"` of `" a\t b\n"`: no more than it has bytes.
    ///
    /// ```
    /// let mut words = " to  do\n".split_whitespace();
    /// assert_eq(&words.next(), &Some("to"));
    /// assert_eq(&words.next(), &Some("do"));
    /// assert_eq(&words.next(), &None);
    /// ```
    export fn split_whitespace<'a>(&'a self) -> { w: SplitWhitespace<'a> | w.most() == self.len() }
    ends
    { SplitWhitespace { rest: self } }

    /// Its lines, front to back, without the `\n` that ends each, or the
    /// `\r\n`. A last line needn't end in one, and an empty string has no
    /// lines: no more than it has bytes.
    export fn lines<'a>(&'a self) -> { l: Lines<'a> | l.most() == self.len() } ends {
        Lines { rest: self }
    }

    /// Without the whitespace at its start and its end, which
    /// `char::is_whitespace` says.
    ///
    /// ```
    /// assert_eq(" to do\n".trim(), "to do");
    /// ```
    export fn trim<'a>(&'a self) -> { t: &'a str | t.len() <= self.len() } {
        self.trim_start().trim_end()
    }

    /// Without the whitespace at its start.
    export fn trim_start<'a>(&'a self) -> { t: &'a str | t.len() <= self.len() } {
        let b = self.as_bytes();
        let mut at = 0usize;
        loop {
            match decode(b, at) {
                Some(d) => match d.c.is_whitespace() {
                    true => at = d.next,
                    false => return after(self, at),
                },
                None => return after(self, at),
            }
        }
    }

    /// Without the whitespace at its end.
    export fn trim_end<'a>(&'a self) -> { t: &'a str | t.len() <= self.len() } {
        let b = self.as_bytes();
        let mut at = 0usize;
        let mut end = 0usize;
        loop {
            match decode(b, at) {
                Some(d) => {
                    if !d.c.is_whitespace() {
                        end = d.next;
                    }
                    at = d.next;
                },
                None => return before(self, end),
            }
        }
    }

    /// Does it start with `pat`?
    export fn starts_with<P: Pattern>(&self, pat: P) -> bool ends { pat.prefix_of(self).is_some() }

    /// Does it end with `pat`?
    export fn ends_with<P: Pattern>(&self, pat: P) -> bool ends { pat.suffix_of(self).is_some() }

    /// What follows `pat`, if it starts with it, or `None`.
    ///
    /// ```
    /// assert_eq(&"--size=3".strip_prefix("--"), &Some("size=3"));
    /// assert_eq(&"size".strip_prefix("--"), &None);
    /// ```
    export fn strip_prefix<'a, P: Pattern>(
        &'a self,
        pat: P,
    ) -> Option<{ t: &'a str | t.len() <= self.len() }> ends {
        match pat.prefix_of(self) {
            Some(n) => Some(after(self, n)),
            None => None,
        }
    }

    /// What comes before `pat`, if it ends with it, or `None`.
    export fn strip_suffix<'a, P: Pattern>(
        &'a self,
        pat: P,
    ) -> Option<{ t: &'a str | t.len() <= self.len() }> ends {
        let Some(n) = pat.suffix_of(self) else { return None };
        if n > self.len() {
            return None;
        }
        Some(before(self, self.len() - n))
    }

    /// The byte where `pat` is first found, or `None` if it isn't.
    ///
    /// ```
    /// assert_eq(&"né!".find('!'), &Some(3));
    /// assert_eq(&"né!".find("no"), &None);
    /// ```
    export fn find<P: Pattern>(&self, pat: P) -> Option<usize> ends {
        match pat.find_in(self, 0) {
            Some(f) => Some(f.start),
            None => None,
        }
    }

    /// What comes before where `pat` is first found, and what comes after
    /// it, or `None` if it isn't: `"12->5".split_once("->")` is `Some(("12",
    /// "5"))`. An empty string is found at the start, so it gives `("", s)`.
    ///
    /// ```
    /// assert_eq(&"size=3=4".split_once('='), &Some(("size", "3=4")));
    /// assert_eq(&"size".split_once('='), &None);
    /// ```
    export fn split_once<'a, P: Pattern>(
        &'a self,
        pat: P,
    ) -> Option<{ s: (&'a str, &'a str) | s.0.len() + s.1.len() <= self.len() }> ends {
        // A pattern is found where characters start, `start` before `end`,
        // so none of the `None`s below is given.
        let Some(f) = pat.find_in(self, 0) else { return None };
        if f.end < f.start {
            return None;
        }
        let Some((head, rest)) = self.split_at(f.start) else { return None };
        let Some((_, tail)) = rest.split_at(f.end - f.start) else { return None };
        Some((head, tail))
    }

    /// Is `pat` in it anywhere?
    export fn contains<P: Pattern>(&self, pat: P) -> bool ends { pat.find_in(self, 0).is_some() }

    /// It, read as a `T`, or what's wrong with it as one: `"42".parse()`
    /// is `Ok(42)` of any integer type that holds 42.
    ///
    /// ```
    /// use core::num::ParseIntError;
    ///
    /// let n: Result<u8, ParseIntError> = "42".parse();
    /// assert_eq(&n, &Ok(42));
    /// assert("256".parse::<u8>().is_err());
    /// assert("4 2".parse::<u8>().is_err());
    /// ```
    export fn parse<T: Parse>(&self) -> Result<T, T::Error> ends { T::parse(self) }
}

/// The bytes of `s` from `at` on. `at` is where a character starts, or the
/// end, wherever it's used; were it not, it would be the empty string.
fn after<'a>(s: &'a str, at: usize) -> { t: &'a str | t.len() <= s.len() } with {} ends {
    match s.split_at(at) {
        Some((_, tail)) => tail,
        None => "",
    }
}

/// The bytes of `s` before `at`, which is where a character starts or the
/// end, as for `after`.
fn before<'a>(s: &'a str, at: usize) -> { t: &'a str | t.len() <= s.len() } with {} ends {
    match s.split_at(at) {
        Some((head, _)) => head,
        None => "",
    }
}

/// What a `str`'s methods look for: a `char`, or a `&str`. It's sealed, as
/// those methods count on what it finds starting and ending where
/// characters do.
export sealed trait Pattern: Copy {
    /// Where it's first found in `s`, starting at byte `from` or after.
    fn find_in(&self, s: &str, from: usize) -> Option<Found>;

    /// If `s` starts with it, how many bytes of `s` it is.
    fn prefix_of(&self, s: &str) -> Option<usize>;

    /// If `s` ends with it, how many bytes of `s` it is.
    fn suffix_of(&self, s: &str) -> Option<usize>;
}

/// Where a pattern was found: bytes `start` up to, not including, `end`.
#[derive(Copy, Debug, Discard, Eq, Send, Sync)]
export struct Found { export start: usize, export end: usize }

/// A string is found where its bytes are: as it's UTF-8, that's where a
/// character starts, and it ends where one does.
impl<'b> Pattern for &'b str {
    fn find_in(&self, s: &str, from: usize) -> Option<Found> {
        let h = s.as_bytes();
        let n = self.as_bytes();
        if n.len() > h.len() {
            return None;
        }
        let last = h.len() - n.len();
        let mut i = from;
        while i <= last {
            if bytes_at(h, n, i) {
                return Some(Found { start: i, end: i + n.len() });
            }
            if i == last {
                return None;
            }
            i = i + 1;
        }
        None
    }

    fn prefix_of(&self, s: &str) -> Option<usize> {
        let h = s.as_bytes();
        let n = self.as_bytes();
        if n.len() <= h.len() && bytes_at(h, n, 0) { Some(n.len()) } else { None }
    }

    fn suffix_of(&self, s: &str) -> Option<usize> {
        let h = s.as_bytes();
        let n = self.as_bytes();
        if n.len() <= h.len() && bytes_at(h, n, h.len() - n.len()) { Some(n.len()) } else { None }
    }
}

/// A character is found where its UTF-8 is, as a string.
impl Pattern for char {
    fn find_in(&self, s: &str, from: usize) -> Option<Found> {
        let mut buf = [0u8; 4];
        match self.encode_utf8(buf.as_mut_slice()) {
            Some(p) => Pattern::find_in(&p, s, from),
            None => None,
        }
    }

    fn prefix_of(&self, s: &str) -> Option<usize> {
        let mut buf = [0u8; 4];
        match self.encode_utf8(buf.as_mut_slice()) {
            Some(p) => Pattern::prefix_of(&p, s),
            None => None,
        }
    }

    fn suffix_of(&self, s: &str) -> Option<usize> {
        let mut buf = [0u8; 4];
        match self.encode_utf8(buf.as_mut_slice()) {
            Some(p) => Pattern::suffix_of(&p, s),
            None => None,
        }
    }
}

/// Are the bytes of `h` from `at` on those of `n`, all of which `h` has?
fn bytes_at(h: &[u8], n: &[u8], at: { a: usize | a + n.len() <= h.len() }) -> bool with {} {
    let mut j = 0usize;
    while j < n.len() {
        if h[at + j] != n[j] {
            return false;
        }
        j = j + 1;
    }
    true
}

/// What `split` gives: the pieces of `rest` between where `pat` is found,
/// `empty` if what was found last was empty, at the start of `rest`, and
/// `done` once the last piece is given.
#[derive(Copy where P: Copy, Discard where P: Discard, Send where P: Send, Sync where P: Sync)]
export struct Split<'a, P> { rest: &'a str, pat: P, empty: bool, done: bool }

impl<'a, P: Pattern> Iterator for Split<'a, P> {
    type Item = &'a str;
    effect e = {};

    fn next(&mut self) -> Option<&'a str> ends {
        if self.done {
            return None;
        }
        let rest = self.rest;
        // Past an empty string found at the start of `rest`, the next is
        // looked for after its first character, if it has one.
        let from = match self.empty {
            true => match decode(rest.as_bytes(), 0) {
                Some(d) => Some(d.next),
                None => None,
            },
            false => Some(0),
        };
        let found = match from {
            Some(from) => self.pat.find_in(rest, from),
            None => None,
        };
        match found {
            Some(f) => {
                self.rest = after(rest, f.end);
                self.empty = f.start == f.end;
                Some(before(rest, f.start))
            },
            None => {
                self.done = true;
                Some(rest)
            },
        }
    }
}

/// What `split_whitespace` gives: the words of `rest`.
#[derive(Copy, Discard, Send, Sync)]
export struct SplitWhitespace<'a> { rest: &'a str }

/// How many words it has yet to give, at most: one a byte, as each takes
/// at least one off what's left.
impl<'a> BoundedIterator for SplitWhitespace<'a> {
    #[measure]
    fn most(&self) -> usize { self.rest.len() }
}

/// Each word starts at the first character that isn't whitespace, and
/// ends before the next that is, or at the end.
impl<'a> Iterator for SplitWhitespace<'a> {
    type Item = &'a str;
    effect e = {};

    fn next(&mut self) -> Option<&'a str> {
        let rest = self.rest;
        let b = rest.as_bytes();
        // Where the word starts, `at`, and where the character after its
        // first does, `end`.
        let mut at = 0usize;
        let mut end = loop invariant at <= b.len() {
            match decode(b, at) {
                Some(d) => match d.c.is_whitespace() {
                    true => at = d.next,
                    false => break d.next,
                },
                None => {
                    self.rest = "";
                    return None;
                },
            }
        };
        loop invariant at < end && end <= b.len() {
            match decode(b, end) {
                Some(d) => match d.c.is_whitespace() {
                    false => end = d.next,
                    true => break,
                },
                None => break,
            }
        }
        // Characters start at both, so `split_at` finds them.
        match rest.split_at(end) {
            Some((word, tail)) => {
                self.rest = tail;
                Some(after(word, at))
            },
            None => {
                self.rest = "";
                None
            },
        }
    }
}

/// What `lines` gives: the lines of `rest`.
#[derive(Copy, Discard, Send, Sync)]
export struct Lines<'a> { rest: &'a str }

/// How many lines it has yet to give, at most: one a byte, as each takes
/// at least one off what's left, its `\n` or what's after it.
impl<'a> BoundedIterator for Lines<'a> {
    #[measure]
    fn most(&self) -> usize { self.rest.len() }
}

/// Each line is what's before the first `\n`, which goes with it, and with
/// a `\r` before it, or all that's left if there's none. A `\r` with no
/// `\n` after it is the line's, as Rust's `lines` has it.
impl<'a> Iterator for Lines<'a> {
    type Item = &'a str;
    effect e = {};

    fn next(&mut self) -> Option<&'a str> {
        let rest = self.rest;
        let b = rest.as_bytes();
        let n = b.len();
        if n == 0 {
            return None;
        }
        let mut i = 0usize;
        while i < n && b[i] != 10 invariant i <= n {
            i = i + 1;
        }
        // `\n` is a character of its own, so characters start on either
        // side of it, and `split_at` finds them.
        match rest.split_at(i) {
            Some((line, from)) => {
                match from.split_at(1) {
                    Some((_, tail)) => self.rest = tail,
                    None => self.rest = "",
                }
                match i < n {
                    true => Some(line.strip_suffix('\r').unwrap_or(line)),
                    false => Some(line),
                }
            },
            None => {
                self.rest = "";
                None
            },
        }
    }
}

/// What can be read from a string: `s.parse::<T>()`, or `T::parse(s)`.
/// The integers, `bool` and `char` can, and other types by impls of their
/// own.
export trait Parse {
    /// What's wrong with a string that isn't one.
    type Error;

    /// `s`, read as one, or what's wrong with it.
    fn parse(s: &str) -> Result<Self, Self::Error>;
}

/// `true` or `false`, written so, and nothing else.
impl Parse for bool {
    type Error = ParseBoolError;

    fn parse(s: &str) -> Result<bool, ParseBoolError> ends {
        match s {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(ParseBoolError {}),
        }
    }
}

/// What's wrong with a string that isn't a `bool`: it's neither `true`
/// nor `false`.
#[derive(Copy, Debug, Discard, Eq, Send, Sync)]
export struct ParseBoolError {}

impl Display for ParseBoolError {
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e ends {
        w.write_str("provided string was not `true` or `false`")
    }
}

/// One character, and nothing else.
impl Parse for char {
    type Error = ParseCharError;

    fn parse(s: &str) -> Result<char, ParseCharError> ends {
        let mut cs = s.chars();
        match cs.next() {
            Some(c) => match cs.next() {
                Some(_) => Err(ParseCharError::TooMany),
                None => Ok(c),
            },
            None => Err(ParseCharError::Empty),
        }
    }
}

/// What's wrong with a string that isn't a `char`.
#[derive(Copy, Debug, Discard, Eq, Send, Sync)]
export enum ParseCharError {
    /// It has none.
    Empty,
    /// It has more than one.
    TooMany,
}

impl Display for ParseCharError {
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e ends {
        match self {
            ParseCharError::Empty => w.write_str("cannot parse char from empty string"),
            ParseCharError::TooMany => w.write_str("too many characters in string"),
        }
    }
}

/// Bytes `b`, as a string, if they're UTF-8, or `None`.
export fn from_utf8(b: &[u8]) -> Option<&str> {
    let n = b.len();
    let mut at = 0usize;
    while at < n {
        match decode(b, at) {
            Some(d) => at = d.next,
            None => return None,
        }
    }
    // SAFETY: every byte is in a character `decode` found.
    Some(unsafe { from_utf8_unchecked(b) })
}

/// Bytes `b`, as a string.
///
/// # Safety
///
/// They're UTF-8.
#[intrinsic]
export fn from_utf8_unchecked(b: &[u8]) -> { s: &str | s.len() == b.len() } with unsafe ends;

/// What `chars` gives: each character of `bytes` from `at` on.
///
/// # Invariant
///
/// `bytes` are a `str`'s, so UTF-8, and a character starts at `at`, or
/// it's their end: `chars` starts it at 0, and `next` moves it past one
/// character. `as_str` counts on it.
#[derive(Discard, Send, Sync)]
export struct Chars<'a> { bytes: &'a [u8], at: { a: usize | a <= bytes.len() } }

impl<'a> Chars<'a> {
    /// What's left of the string: the characters it has yet to give, as a
    /// `str`, as Rust's. Of `"ab".chars()` once it's given `a`, `"b"`.
    export fn as_str(&self) -> { s: &'a str | s.len() == self.most() } ends {
        let rest: &'a [u8] = self.bytes.cut(self.at).1;
        // SAFETY: they're the bytes of a `str` from where a character
        // starts, or none, by the invariant: so they're UTF-8.
        unsafe { from_utf8_unchecked(rest) }
    }
}

/// How many characters it has yet to give, at most: one a byte, as each
/// takes at least one.
impl<'a> BoundedIterator for Chars<'a> {
    #[measure]
    fn most(&self) -> usize { self.bytes.len() - self.at }
}

/// Safe code over `decode`. A `str`'s bytes are UTF-8, so it stops only
/// at their end; were they not, it would stop at the first that isn't.
impl<'a> Iterator for Chars<'a> {
    type Item = char;
    effect e = {};

    fn next(&mut self) -> Option<char> ends {
        match decode(self.bytes, self.at) {
            Some(d) => {
                self.at = d.next;
                Some(d.c)
            },
            None => None,
        }
    }
}

/// Bytes in their order, the first that differ deciding: the order of
/// their characters' numbers, as UTF-8 keeps it.
impl Ord for str {
    fn cmp(&self, other: &str) -> Ordering ends {
        let a = self.as_bytes();
        let b = other.as_bytes();
        let n = a.len();
        let m = b.len();
        let mut i = 0usize;
        while i < n && i < m ends by n - i {
            if a[i] != b[i] {
                return a[i].cmp(&b[i]);
            }
            i = i + 1;
        }
        n.cmp(&m)
    }
}

/// Is `b` one of the bytes after a character's first in UTF-8, `10xxxxxx`?
fn is_continuation(b: u8) -> bool with {} ends { b >= 0x80 && b <= 0xBF }

/// What `decode` finds: a character, and where the next one starts.
#[derive(Copy, Discard)]
struct Decoded { c: char, next: usize }

/// The character whose UTF-8 starts at byte `at` of `b`, or `None` if
/// there's none there: if `at` is the end, or what's there isn't UTF-8.
///
/// UTF-8 is, for each character, one byte `0xxxxxxx` for the numbers below
/// `80`, or a byte `110xxxxx`, `1110xxxx` or `11110xxx` and then one, two
/// or three `10xxxxxx`: the number's bits, in as few bytes as hold them.
/// So a character written in more (*overlong*), a surrogate, and anything
/// past `10FFFF` aren't UTF-8.
///
/// Each byte's bits are found by subtracting what's above them, and put
/// together with `+`, as they don't overlap: arithmetic the checker proves
/// can't overflow without splitting into cases, as `&` and `|` would.
fn decode(b: &[u8], at: usize) -> Option<{ d: Decoded | at < d.next && d.next <= b.len() }>
with {} ends
{
    let n = b.len();
    if at >= n {
        return None;
    }
    let x = b[at] as u32;
    if x < 0x80 {
        return Some(Decoded { c: x as char, next: at + 1 });
    }
    // A continuation byte can't come first, `C0` and `C1` could only start
    // an overlong two, and `F5` and up something past `10FFFF`.
    if x < 0xC2 || x > 0xF4 {
        return None;
    }
    if at >= n - 1 {
        return None;
    }
    let c1 = match continuation(b, at + 1) {
        Some(c) => c.bits,
        None => return None,
    };
    if x < 0xE0 {
        let v = (x - 0xC0) * 0x40 + c1;
        return Some(Decoded { c: v as char, next: at + 2 });
    }
    if at + 1 >= n - 1 {
        return None;
    }
    let c2 = match continuation(b, at + 2) {
        Some(c) => c.bits,
        None => return None,
    };
    if x < 0xF0 {
        let v = (x - 0xE0) * 0x1000 + c1 * 0x40 + c2;
        if v < 0x800 || (v >= 0xD800 && v <= 0xDFFF) {
            return None;
        }
        return Some(Decoded { c: v as char, next: at + 3 });
    }
    if at + 2 >= n - 1 {
        return None;
    }
    let c3 = match continuation(b, at + 3) {
        Some(c) => c.bits,
        None => return None,
    };
    let v = (x - 0xF0) * 0x40000 + c1 * 0x1000 + c2 * 0x40 + c3;
    if v < 0x10000 || v > 0x10FFFF {
        return None;
    }
    Some(Decoded { c: v as char, next: at + 4 })
}

/// The six bits of a continuation byte, `10xxxxxx`.
#[derive(Copy, Discard)]
struct Six { bits: { c: u32 | c <= 0x3F } }

/// The six bits of byte `i` of `b`, if it's a continuation byte.
fn continuation(b: &[u8], i: { i: usize | i < b.len() }) -> Option<Six> with {} ends {
    let y = b[i];
    if y < 0x80 || y > 0xBF {
        return None;
    }
    Some(Six { bits: (y - 0x80) as u32 })
}
