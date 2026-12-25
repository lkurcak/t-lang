//! Strings that grow: text in UTF-8, owned, on the heap.

use core::cmp::{Ord, Ordering};
use core::fmt::{Debug, Display, Write};
use core::iter::FromIterator;
use core::str;
use core::str::Pattern;

use crate::list::List;

/// A string of its own: bytes that are UTF-8, in a list on the heap, which
/// grows as characters and strings are pushed. `as_str` sees them as a
/// `&str`.
///
/// It's `Discard`: dropping it frees its list.
///
/// # Invariant
///
/// The bytes of `bytes` are UTF-8. The one `unsafe` block here, in
/// `as_str`, counts on it, and every method keeps it, though they're safe
/// code: so the block is right only if they are. Its field is private, so
/// nothing else can break it.
///
/// ```
/// use alloc::string::String;
///
/// let mut s = String::from("to");
/// s.push(' ');
/// s.push_str("do");
/// assert_eq(s.as_str(), "to do");
/// ```
#[derive(Discard, Send, Sync)]
export struct String { bytes: List<u8> }

impl String {
    /// An empty string. It allocates nothing until something's pushed.
    export fn new() -> String ends { String { bytes: List::new() } }

    /// An empty string with room for `cap` bytes before it grows.
    #[blame_caller]
    export fn with_capacity(cap: usize) -> String with alloc ends {
        String { bytes: List::with_capacity(cap) }
    }

    /// A string of the characters of `s`.
    #[blame_caller]
    export fn from(s: &str) -> String with alloc ends {
        let mut out = String::with_capacity(s.len());
        out.push_str(s);
        out
    }

    /// `x` as text: what its `Display` writes.
    ///
    /// ```
    /// use alloc::string::String;
    ///
    /// let (name, age) = ("Ada", 36u8);
    /// let s = String::of(&f"{name} is {age}");
    /// assert_eq(s.as_str(), "Ada is 36");
    /// ```
    #[blame_caller]
    export fn of<unsized D: Display>(x: &D) -> String with alloc {
        let mut out = String::new();
        out.put(x);
        out
    }

    /// Bytes `b`, as a string, if they're UTF-8, or else `b` back.
    export fn from_utf8(b: List<u8>) -> Result<String, List<u8>> {
        if str::from_utf8(b.as_slice()).is_some() { Ok(String { bytes: b }) } else { Err(b) }
    }

    /// Its bytes, as a list, which uses it up.
    export fn into_bytes(self) -> List<u8> ends {
        let String { bytes } = self;
        bytes
    }

    /// Its characters, as a `str`, of as many bytes as it has.
    export fn as_str(&self) -> { s: &str | s.len() == self.len() } ends {
        // SAFETY: its bytes are UTF-8, by the invariant.
        unsafe { str::from_utf8_unchecked(self.bytes.as_slice()) }
    }

    /// Its bytes, its UTF-8.
    export fn as_bytes(&self) -> { b: &[u8] | b.len() == self.len() } ends { self.bytes.as_slice() }

    /// How many bytes it has: not how many characters. It's a measure, at
    /// most the greatest `isize`.
    #[measure]
    export fn len(&self) -> { n: usize | n <= core::num::greatest::<isize>() } { self.bytes.len() }

    /// Has it none?
    #[measure]
    export fn is_empty(&self) -> bool { self.len() == 0 }

    /// How many bytes it has room for before it grows.
    export fn capacity(&self) -> usize ends { self.bytes.capacity() }

    /// Puts `c` at the end.
    ///
    /// It pushes a zero byte for each byte `c` takes, and then writes `c`
    /// over them: zeros are UTF-8, so the invariant holds all along.
    #[blame_caller]
    export fn push(&mut self, c: char) with alloc {
        let at = self.bytes.len();
        let n = c.len_utf8();
        let mut i = 0usize;
        while i < n {
            self.bytes.push(0);
            i = i + 1;
        }
        match self.bytes.as_mut_slice().split_at_mut(at) {
            Some((_, tail)) => {
                c.encode_utf8(tail);
            },
            None => {},
        }
    }

    /// Puts the characters of `s` at the end. Its bytes are UTF-8, so
    /// they're UTF-8 after the string's.
    ///
    /// ```
    /// use alloc::string::String;
    ///
    /// let mut s = String::from("to");
    /// s.push(' ');
    /// s.push_str("do");
    /// assert_eq(s.as_str(), "to do");
    /// ```
    #[blame_caller]
    export fn push_str(&mut self, s: &str) with alloc ends {
        for b in s.as_bytes().iter() {
            self.bytes.push(*b);
        }
    }

    /// Takes the last character out, or `None` if it's empty.
    ///
    /// ```
    /// use alloc::string::String;
    ///
    /// let mut s = String::from("né");
    /// assert_eq(&s.pop(), &Some('é'));
    /// assert_eq(s.as_str(), "n");
    /// ```
    export fn pop(&mut self) -> Option<char> {
        let n = self.bytes.len();
        if n == 0 {
            return None;
        }
        let mut at = n - 1;
        while at > 0 && !self.as_str().is_char_boundary(at) {
            at = at - 1;
        }
        let c = match self.as_str().get(at, n) {
            Some(last) => last.chars().next(),
            None => None,
        };
        // Cut where the last character starts, so the rest is UTF-8.
        self.bytes.truncate(at);
        c
    }

    /// Throws away the bytes from index `n` on, if there are any, so it
    /// holds at most `n`, and says `true`; or, if no character starts at
    /// `n`, leaves it as it is, and says `false`.
    export fn truncate(&mut self, n: usize) -> bool ends {
        if n >= self.bytes.len() {
            return true;
        }
        if !self.as_str().is_char_boundary(n) {
            return false;
        }
        // Cut where a character starts, so the rest is UTF-8.
        self.bytes.truncate(n);
        true
    }

    /// Throws its characters away, keeping the buffer for more.
    export fn clear(&mut self) ends { self.bytes.clear() }
}

/// The same characters.
impl Eq for String {
    fn eq(&self, other: &String) -> bool ends { self.as_str() == other.as_str() }
}

/// As their `str`s order.
impl Ord for String {
    fn cmp(&self, other: &String) -> Ordering ends { self.as_str().cmp(other.as_str()) }
}

/// Its characters, as they are.
impl Display for String {
    #[blame_caller]
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e ends {
        w.write_str(self.as_str())
    }
}

/// In double quotes, escaped, as its `str`'s: `"say \"hi\"\n"`.
impl Debug for String {
    #[blame_caller]
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        Debug::fmt(self.as_str(), w)
    }
}

/// Writing to a string puts the text at its end. It can't fail, so its
/// `Error` is `!`, but it can run out of memory, as `push` can.
impl Write for String {
    type Error = !;
    effect e = alloc;

    #[blame_caller]
    fn write_str(&mut self, s: &str) -> Result<(), !> with alloc ends {
        self.push_str(s);
        Ok(())
    }

    #[blame_caller]
    fn write_char(&mut self, c: char) -> Result<(), !> with alloc {
        self.push(c);
        Ok(())
    }
}

/// A string of an iterator's characters, in order: what `it.collect()`
/// makes, where it's a string.
impl FromIterator for String {
    type Item = char;
    effect e = alloc;

    fn empty() -> String ends { String::new() }

    #[blame_caller]
    fn push(&mut self, c: char) with alloc { self.push(c) }
}

/// What `str` has beside its own methods, core's, that gives a `String`.
/// A package that lists `alloc` in its `t.toml` finds them, after core's
/// methods and those of the traits in scope (docs/126-strings.md).
impl str {
    /// Its characters, with `to` in place of each place `from` is found,
    /// front to back, none of them overlapping: `"1212".replace("12", "5")`
    /// is `"55"`, and `"aaa".replace("aa", "b")` is `"ba"`. An empty string
    /// is found before and after each character, as `split` finds it.
    ///
    /// ```
    /// assert_eq("a-b-c".replace('-', "::").as_str(), "a::b::c");
    /// ```
    #[blame_caller]
    export fn replace<P: Pattern>(&self, from: P, to: &str) -> String with alloc {
        let mut out = String::with_capacity(self.len());
        let mut first = true;
        for piece in self.split(from) {
            if !first {
                out.push_str(to);
            }
            out.push_str(piece);
            first = false;
        }
        out
    }
}

/// What a slice of values that can be written as text has beside its own
/// methods, core's: found where a package lists `alloc`, as `str`'s above.
impl<D: Display> [D] {
    /// Its values written as text, as `f"{x}"` writes each, with `sep`
    /// between each two: `["a", "b"].join(", ")` is `"a, b"`, and
    /// `[1u8, 2, 3].join(" ")` is `"1 2 3"`. Of no values it's empty.
    #[blame_caller]
    export fn join(&self, sep: &str) -> String with alloc {
        let mut out = String::new();
        let mut first = true;
        for x in self.iter() {
            if !first {
                out.push_str(sep);
            }
            out.put(x);
            first = false;
        }
        out
    }
}

/// An array's values joined as its slice's are.
impl<D: Display, const N: usize> [D; N] {
    /// Its values written as text, as `f"{x}"` writes each, with `sep`
    /// between each two, as its slice's `join`.
    #[blame_caller]
    export fn join(&self, sep: &str) -> String with alloc { self.as_slice().join(sep) }
}
