# D. The library, in brief

The book's ten programs used what they needed of T's library, and that's a small part of it.
This appendix is the part a first program of your own is most likely to want, as five short
programs that call each thing once, with what they print. The library's own files say the
rest, and are meant to be read: [`core`](../core), [`alloc`](../alloc) and [`std`](../std).

What needs no `use` is little: `Option` and `Result` with their `Some`, `None`, `Ok` and `Err`;
`assert`, `assert_eq` and `panic`; the `checked_` arithmetic; and the traits a `derive` names.
Everything else is named with a `use`, and `t` says which when a function is missing one.

## Text

A `&str` is text that's lent, and a `String` is text that's owned and can grow. What reads
text is `str`'s, so a `String` lends itself first, with `as_str()`.

```rust,file=text.t
use alloc::string::String;

fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    let text = "  name = Ada Lovelace \n".trim();
    os.stdout.line(f"{text.len()} {text.is_empty()}")?;
    let (has, starts, at) = (text.contains("Ada"), text.starts_with("na"), text.find("="));
    os.stdout.line(f"{has} {starts} {at:?}")?;
    if let Some((key, value)) = text.split_once("=") {
        os.stdout.line(f"[{key.trim()}] [{value.trim()}]")?;
    }
    for word in text.split_whitespace() {
        os.stdout.put(f"<{word}>")?;
    }
    for part in "a,b,,c".split(",") {
        os.stdout.put(f"({part})")?;
    }
    os.stdout.line(f" {text.lines().count()}")?;

    let n: Option<u32> = "42".parse().ok();
    let bad: Option<u8> = "300".parse().ok();
    os.stdout.line(f"{n:?} {bad:?}")?;

    let mut shout = String::new();
    for c in text.chars() {
        if c.is_ascii_alphabetic() {
            shout.push(c.to_ascii_uppercase());
        }
    }
    shout.push_str("! \"quoted\" \\");
    let breaks = "\t\r\n";
    os.stdout.line(f"{shout} {breaks.len()}")?;
    os.stdout.line(f"{shout.as_str().as_bytes().first():?} {b'N'} {'7'.to_digit(10):?}")?;
    os.stdout.line(String::of(f"{n.unwrap_or(0):>5}|{7u8:<3}|{255u8:x}"))
}
```

```text
$ t text.t
19 false
true true Some(5)
[name] [Ada Lovelace]
<name><=><Ada><Lovelace>(a)(b)()(c) 1
Some(42) None
NAMEADALOVELACE! "quoted" \ 3
Some(78) 78 Some(7)
   42|7  |ff
```

`trim` takes the space off both ends. `find` gives where a piece starts, in bytes.
`split_once` cuts at the first place and `split` at every one, `split_whitespace` gives the
words, `lines` the lines, and `chars` the characters. `parse` reads a number, of whatever type
is wanted of it, and gives an `Err` for text that isn't one or doesn't fit: `.ok()` makes that
an `Option`. `{x:?}` in a format string shows a value as a programmer would write it, which
is how an `Option` is printed. `{x:>5}` and `{x:<3}` set it right or left in a width, and
`{x:x}` writes it in hexadecimal. A `char`'s tests are of ASCII alone, `is_ascii_alphabetic`,
`is_ascii_digit` and their like, but for `is_whitespace`: T has no tables of the world's
letters. In a string, `\n` is a line break, `\t` a tab, `\r` a
carriage return, `\"` a quote and `\\` a backslash. A hole can't hold a quoted string of its
own, so what needs one gets a `let` first.

## Lists, and what's in them

```rust,file=lists.t
use alloc::list::List;

fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    let mut primes: List<u32> = List::new();
    for p in [7u32, 2, 5, 3] {
        primes.push(p);
    }
    primes.insert(0, 11);
    let last = primes.pop();
    if primes.len() >= 2 {
        primes.swap(0, 1);
        let gone = primes.remove(1);
        os.stdout.line(f"{gone} {last:?}")?;
    }
    os.stdout.line(f"{primes.len()} {primes.is_empty()} {primes.contains(&5)}")?;
    os.stdout.line(f"{primes.first():?} {primes.last():?} {primes.get(9):?}")?;
    for (i, p) in primes.iter().enumerate() {
        os.stdout.put(f"{i}:{p} ")?;
    }
    os.stdout.line("")?;

    let odd = primes.iter().filter(|p| **p % 2 == 1).count();
    let sum = primes.iter().fold(0u32, |sum, p| sum + *p);
    let doubled: List<u32> = primes.iter().map(|p| *p * 2).collect();
    os.stdout.line(f"{odd} {sum} {doubled:?}")?;
    let (any, all) = (primes.iter().any(|p| *p > 10), primes.iter().all(|p| *p > 10));
    os.stdout.line(f"{any} {all}")?;
    for p in primes.iter().rev() {
        os.stdout.put(f"{p} ")?;
    }
    os.stdout.line("")?;

    let third: Option<&u32> = primes.get(2);
    os.stdout.line(f"{third.is_some()} {third.copied().unwrap_or(0)} {third.map(|p| *p + 1):?}")?;
    let none: Option<u32> = None;
    let or: Result<u32, &str> = none.ok_or("nothing");
    os.stdout.line(f"{none.is_none()} {none.unwrap_or(1)} {or:?}")
}
```

```text
$ t lists.t
11 Some(3)
3 false true
Some(7) Some(5) None
0:7 1:2 2:5 
2 14 [14, 4, 10]
false false
5 2 7 
true 5 Some(6)
true 1 Err("nothing")
```

`insert`, `remove` and `swap` ask that their places are in the list, as indexing does, which
is what the `if` is for. `get`, `first`, `last` and `pop` ask nothing, and give an `Option`. A
list lends its values as a slice, `as_slice()`, and most of what reads a list is the slice's.

A hole can't show a list as `{doubled}`, as a list has no one way to be written. `{doubled:?}`
shows it as a programmer would write it, and anything else is a loop with `put`. `sort()` puts
a list in order, least first, as the one that [chapter 6](06-search-and-sort.md#a-sort) wrote.

`iter()` goes through the values, lending each: the closures here are handed a `&u32`, or in
`filter` a reference to that, which is what the `*`s undo. `enumerate` numbers them, `rev`
turns them round, `map` and `filter` make an iterator from another, and `count`, `fold`, `any`,
`all` and `collect` use one up. `collect` makes whatever its result's type says, here a list.

Of an `Option`: `is_some` and `is_none`, `unwrap_or` with a value for the `None`, `map` to
change what's in a `Some`, `copied` to get a value from a reference to one, and `ok_or` to make
it a `Result`. A `Result` has the same, and `ok()` to go the other way.

`==` and `!=` compare two values of one type, whatever is `Eq`: numbers, characters, texts,
and `Option`s, tuples and references of those, so `list.last() != Some(&3)` is fine.

## Maps

```rust,file=maps.t
use alloc::map::Map;
use alloc::string::String;

fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    let mut ages: Map<String, u32> = Map::new();
    ages.insert(String::from("Ada"), 36);
    ages.insert(String::from("Alan"), 41);
    let before = ages.insert(String::from("Ada"), 37);
    let (ada, kurt) = (ages.get("Ada"), ages.get("Kurt"));
    os.stdout.line(f"{ages.len()} {before:?} {ada:?} {kurt:?}")?;
    if let Some(age) = ages.get_mut("Alan") {
        *age += 1;
    }
    *ages.entry(String::from("Grace")).or_insert(0) += 85;
    let gone = ages.remove("Ada");
    let still = ages.contains_key("Ada");
    os.stdout.line(f"{gone:?} {still} {ages.is_empty()}")?;
    for (name, age) in ages.iter() {
        os.stdout.line(f"{name} is {age}")?;
    }
    let oldest = ages.values().fold(0u32, |most, age| if *age > most { *age } else { most });
    os.stdout.line(f"{ages.keys().count()} {oldest} {ages.first_key_value():?}")
}
```

```text
$ t maps.t
2 Some(36) Some(37) None
Some(37) false false
Alan is 42
Grace is 85
2 85 Some(("Alan", 42))
```

A map keeps its keys in order, so they have to be `Ord`. `insert` gives back what was there
before. A `Map<String, _>` is looked up by a `&str`. `entry(key).or_insert(v)` is the value at
a key, put there first if there was none, lent to be changed: counting in one line.

## Reading and writing

```text,file=notes.txt
one two
three
```

```rust,file=files.t
use alloc::list::List;
use alloc::string::String;
use std::io::Error;

fn main(mut os: std::Os) -> Result<(), Error> {
    // A line at a time: `true` until the input ends.
    let mut line = String::new();
    while os.stdin.read_line(&mut line)? {
        os.stdout.line(f"[{line}]")?;
    }

    // A file whole, as text and as bytes.
    let text: String = os.fs.read_to_string("notes.txt")?;
    let bytes: List<u8> = os.fs.read("notes.txt")?;
    os.stdout.line(f"{text.as_str().lines().count()} lines, {bytes.len()} bytes")?;

    // Or opened, and read as the input is.
    let mut file = os.fs.open("notes.txt")?;
    let mut rest: List<u8> = List::new();
    let first = file.read_line(&mut line)?;
    let read = file.read_to_end(&mut rest)?;
    os.stdout.line(f"{first} [{line}] then {read} bytes")?;

    // What can't be read is an `Err`, with its reason.
    let missing: Result<String, Error> = os.fs.read_to_string("nothere.txt");
    if let Err(e) = &missing {
        os.stderr.line(f"files: nothere.txt: {e}")?;
    }
    os.stdout.put("no line break yet")?;
    os.stdout.put(f", {missing.is_err()}")?;
    os.stdout.line("")?;
    os.stdout.flush()
}
```

```text
$ printf 'in one\nin two\n' | t files.t
[in one]
[in two]
2 lines, 14 bytes
true [one two] then 6 bytes
files: nothere.txt: not found (os error 2)
no line break yet, true
```

The input, `os.stdin`, and an open file read the same three ways: `read_line`, a line into a
`String`, without its line break, and `true` until there are no more; `read_to_string`, all
that's left as text; and `read_to_end`, all that's left as bytes, into a `List<u8>`. Text has
to be UTF-8, and a file that isn't gives an `Err` from the first two: read bytes when the
file may be anything. `os.fs.read_to_string(path)` and `os.fs.read(path)` open, read and close
in one.

`os.stdout.put` writes with no line break and `os.stdout.line` with one, and both take anything
that can be shown. What's written is kept and sent on in pieces; `flush` sends what's kept now.
`os.stderr` has the same three.

## Numbers

```rust,file=numbers.t
use core::cmp::{max, min};
use core::num::{greatest, least, saturating_add, wrapping_add};

fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    let big: u8 = 250;
    os.stdout.line(f"{checked_add(big, 5):?} {checked_add(big, 6):?} {checked_sub(big, 251):?}")?;
    os.stdout.line(f"{saturating_add(big, 6)} {wrapping_add(big, 6)} {checked_div(big, 0):?}")?;
    os.stdout.line(f"{7i32 / 2} {-7i32 / 2} {7i32 % 2} {-7i32 % 2}")?;
    os.stdout.line(f"{greatest::<u8>()} {least::<i8>()} {greatest::<i64>()}")?;
    let wide = big as u32 * 1000;
    let narrow: Option<u8> = if wide <= 255 { Some(wide as u8) } else { None };
    os.stdout.line(f"{wide} {narrow:?} {min(big, 7)} {max(big, 7)}")
}
```

```text
$ t numbers.t
Some(255) None None
255 0 None
3 -3 1 -1
255 -128 9223372036854775807
250000 None 7 250
```

`checked_add`, `checked_sub`, `checked_mul`, `checked_div`, `checked_rem` and `checked_neg`
give `None` where the operator would stop the program. `saturating_add` stops at the type's
end, and `wrapping_add` goes round it, for the few places that's wanted. Division rounds
toward zero, and a remainder has the sign of what was divided. `greatest::<u8>()` and
`least::<i8>()` are a type's ends. `as` changes a number's type, and stops the program if it
doesn't fit, so the `if` here is what lets the checker see that it does.

## The rest of `os`

What `main` is handed has nine parts. The book's programs used six:

| Part | Is | Where |
| --- | --- | --- |
| `os.stdin`, `os.stdout`, `os.stderr` | the input, the output, and where errors go | above; [1](01-a-table-of-powers.md#hello), [2](02-counting-letters.md#the-text), [8](08-a-grep.md) |
| `os.args` | the arguments: `iter()`, `get(i)` | [8](08-a-grep.md#files-and-how-it-ended) |
| `os.fs` | the files | above; [8](08-a-grep.md#files-and-how-it-ended) |
| `os.threads` | threads: `spawn`, `available()` | [9](09-many-hands.md#a-thread-for-each) |
| `os.env`, `os.clock`, `os.entropy` | the environment's variables, the time, and random numbers | [`std`](../std) |

Beside them: `std::ExitCode`, the status a `main` may give back
([chapter 8](08-a-grep.md#files-and-how-it-ended)), and in `core::sync` the `Mutex` and the
`Atomic` that threads share ([chapter 9](09-many-hands.md#a-count-shared)).
