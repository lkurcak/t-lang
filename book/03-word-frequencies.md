# 3. Word frequencies

This chapter's program reads a text and prints its commonest words. Given this one, in
`wood.txt`:

```text,file=wood.txt
How much wood would a woodchuck chuck
if a woodchuck could chuck wood?
He would chuck, he would, as much as he could,
and chuck as much wood as a woodchuck would
if a woodchuck could chuck wood.
```

it prints:

```text,finished
$ t words.t < wood.txt
   5 chuck
   4 a
   4 as
   4 wood
   4 woodchuck
12 different words
```

A program that handles text handles memory: each word needs somewhere to be, for as long as it's
wanted, and no longer. In C the questions of whose memory it is, and who gives it back, are
answered in comments, and by care. T answers them in its types. Every value has one owner, and
everything else has it on loan. This chapter is about that, and its program is refused three
times on the way, each time for something that C would have compiled.

## A word

`text.split_whitespace()` gives the pieces of a text between its spaces and line breaks, one at a
time. That's nearly its words: the piece `wood?` should count as `wood`, and `He` as `he`. So the
first function takes a piece and gives its letters, in lower case. The pieces are `&str`s,
strings on loan, so a first try gives back a `&str` too:

```rust,file=words.t,part=use
use alloc::string::String;
```

```rust,file=words.t,part=letters
fn letters(piece: &str) -> &str {
    let mut word = String::new();
    for c in piece.chars() {
        if c.is_ascii_alphabetic() {
            word.push(c.to_ascii_lowercase());
        }
    }
    word.as_str()
}
```

```rust,file=words.t,part=main
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut text = String::new();
    stdin.read_to_string(&mut text)?;
    for piece in text.as_str().split_whitespace() {
        out.line(&letters(piece))?;
    }
    Ok(())
}
```

`String::new()` makes an empty `String`, and `push` adds a character to its end. `main` is
chapter 2's, as far as the reading goes, and then prints each piece's letters on a line.

```text
$ t words.t < wood.txt
type error: `word` doesn't live long enough: it goes away when the function returns, but it's borrowed for longer than that
  --> words.t:11:1
   |
11 | }
   | ^
note: `word` is borrowed here
  --> words.t:10:5
   |
10 |     word.as_str()
   |     ^^^^
```

There are two kinds of string in that function, and the message is about the difference.

A `String` *owns* its text. The letters are in memory that the `String` asked for, and that
memory is given back when the `String` goes away. A variable goes away at the end of the block
it was declared in, so `word` goes away at `letters`' closing brace, where the message points.

A `&str` owns nothing. It's a *reference*: it says where some text is, in memory that is someone
else's. `word.as_str()` is one, to the letters inside `word`, and T calls it a *borrow* of
`word`: the text is lent, and still `word`'s.

So `letters` tried to give back the whereabouts of some text, a moment before giving the text's
memory back. In C that function compiles. What its caller then reads is whatever is in that
memory by then, which in a test is usually the word, still. T's rule is that a loan can't outlast
what's lent, and the rule is checked here, where the program is written.

The cure is to give back the `String` itself:

```rust,file=words.t,part=letters
/// The letters of `piece`, in lower case.
fn letters(piece: &str) -> String {
    let mut word = String::new();
    for c in piece.chars() {
        if c.is_ascii_alphabetic() {
            word.push(c.to_ascii_lowercase());
        }
    }
    word
}
```

```text
$ t words.t < wood.txt
how
much
wood
would
a
woodchuck
chuck
if
...
chuck
wood
```

Giving a value back *moves* it. No letter is copied: the text stays where it is in memory, and
what changes is who owns it. It was `letters`' variable `word`; now it's the caller's. `main`
lends it to `line` to print, with the `&`, and when that statement is done with it, it goes
away, memory and all. Nobody wrote a call to give the memory back, and nobody will.

(A comment that starts `///` is about the item after it, and an editor shows it where the
item is used.)

Until now `as_str()` passed without comment. It's how a `String` lends its text: the functions
that read text, `chars`, `split_whitespace`, `len` and the rest, belong to `str`, and ask only
for a loan.

## Counting

The counts go in a *map*, which holds values by key: here a count for each word. `Map` is in
`alloc`, like `String`, and keeps its keys in order. Counting a word is a function of its own:

```rust,file=words.t,part=use
use alloc::map::Map;
use alloc::string::String;
```

```rust,file=words.t,part=add
/// Counts `word` once more.
fn add(counts: &mut Map<String, usize>, word: String) {
    match counts.get_mut(word.as_str()) {
        Some(n) => *n += 1,
        None => {
            counts.insert(word, 1);
        },
    }
}
```

The two parameters are handed over in two ways, and the types say which. `counts` is a
`&mut Map<String, usize>`: a map from `String`s to `usize`s, lent to `add` to change. It's the
caller's map, and still will be afterwards. `word` is a `String`, with no `&`: `add` is given it,
and owns it from then on.

`counts.get_mut(word.as_str())` looks the word up, and for that it only needs to read the word,
so it's lent. What comes back is an `Option`, T's way of saying "maybe". An `Option<T>` is either
`Some(v)`, with a value `v` of type `T` in it, or `None`. T has no null, and no value that means
"not found" by agreement: a function that may have nothing to give says so in its type, and the
caller can't get at the value without saying what happens when there is none.

`match` is how. It takes a value apart by its shape, an arm for each: `Some(n) =>` runs where the
word was found, with `n` naming what was in the `Some`, and `None =>` where it wasn't. A `match`
that left an arm out would be refused. (A pattern can have a value where this one has a name:
`Some(0) =>` is the arm for a `Some` with 0 in it and no other, and `_` stands for anything.)

What `get_mut` found is a `&mut usize`, a loan of the count inside the map, to change, and
`*n += 1` adds one to what `n` refers to. In the other arm the word is new, and `insert` takes
it, with a count of 1: `word` moves into the map, which owns it from there.

And if the word was found? Then nothing took `word`. It's still `add`'s at the closing brace,
and there it goes away, as `letters`' string would have. So on one path the word's memory ends up
in the map, and on the other it's given back, and neither took a line of code. The three ways of
handing a value on are all in this function:

- **Giving**: `insert(word, 1)`. The value moves. The giver can't use it again.
- **Lending to read**: `word.as_str()`, or `&v` for any `v`. Any number of readers at once.
- **Lending to change**: `&mut v`. One at a time, and no readers meanwhile.

Small values that are only their bits, numbers, characters, `bool`s, and `&` references
themselves, are `Copy`: giving one leaves the giver with its own. Nothing else is copied unless
the program says so.

Counting a text is then a loop:

```rust,file=words.t,part=count
/// How often each word is in `text`.
fn count(text: &str) -> Map<String, usize> {
    let mut counts = Map::new();
    for piece in text.split_whitespace() {
        let word = letters(piece);
        if !word.is_empty() {
            add(&mut counts, word);
        }
    }
    counts
}
```

`count` borrows the text, makes a map, and gives it back. The call of `add` shows both ways
again: `&mut counts` lends the map, and `word` is given. A piece with no letters in it, a dash
between spaces, leaves `word` empty, and it goes away uncounted.

A `for` goes through a `&Map` too, lending each key and its value in the keys' order, as a pair
that a pattern takes apart:

```rust,file=words.t,part=main
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut text = String::new();
    stdin.read_to_string(&mut text)?;
    let counts = count(text.as_str());
    for (word, n) in &counts {
        out.line(&f"{n:>4} {word}")?;
    }
    Ok(())
}
```

```text
$ t words.t < wood.txt
   4 a
   1 and
   4 as
   5 chuck
   3 could
   3 he
   1 how
   2 if
   3 much
   4 wood
   4 woodchuck
   4 would
```

What a `for` goes through is an *iterator*: a value with a function `next`, which gives the
next thing, as `Some(x)`, or `None` when there are no more. `chars()` makes one,
`split_whitespace()` another, and `&counts` a third. Chapter 8 writes one.

## The commonest, first try

The table is in the order of the words, and the program was to print the commonest. Chapter 6
writes a sort. Without one, there's a way that needs only what's here: find the word with the
greatest count, print it, take it out of the map, and do that five times.

```rust,file=words.t,part=main
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut text = String::new();
    stdin.read_to_string(&mut text)?;
    let mut counts = count(text.as_str());
    for _ in 0u32..5 {
        let mut best: Option<(&String, &usize)> = None;
        for (word, n) in &counts {
            let better = match best {
                Some((_, most)) => n > most,
                None => true,
            };
            if better {
                best = Some((word, n));
            }
        }
        match best {
            Some((word, n)) => {
                out.line(&f"{n:>4} {word}")?;
                counts.remove(word.as_str());
            },
            None => break,
        }
    }
    Ok(())
}
```

`best` starts as `None` and becomes the best pair seen so far. A `match` has a value, as an `if`
has, so `better` is whichever arm's: whether this count beats the best, or `true` when there's no
best yet. In a pattern, `_` is a part that isn't wanted.

```text
$ t words.t < wood.txt
type error: cannot borrow `counts` as mutable while `counts` is borrowed
  --> words.t:57:17
   |
57 |                 counts.remove(word.as_str());
   |                 ^^^^^^
note: `counts` is borrowed here
  --> words.t:45:26
   |
45 |         for (word, n) in &counts {
   |                          ^^^^^^^
```

The loop over `&counts` borrows the map, and that looks finished by line 57. It isn't. `best`
holds a `&String` and a `&usize` that the loop gave it, and they're references into the map: to
a key and a count where the map keeps them. As long as they're in use, the map is still lent.
Then `remove` asks to change it.

This is the third way of handing on, meeting the second. A loan to change is exclusive: while a
value is lent to read, to anyone, it can't be changed, and while it's lent to change, nobody
else sees it. It can have many readers or one writer.

The line shows why. `remove` is handed `word.as_str()`, the letters of the very key it's asked
to remove. It will take that entry out and give its memory back, while holding a reference to
it. Whether it reads the letters once more after that is a detail of how `remove` is written,
and a program that's right only by such a detail is right until the detail changes. T doesn't
look inside `remove`. It refuses the call.

## Turning the map around

The first try looked at an entry, and then tried to take it. The cure is to take it in the
first place. `pop_first` removes a map's first entry and gives it back, the key and the value
themselves, not references to them, in an `Option` that's `None` once the map is empty. With
that, the whole map can be poured into another, the other way round: from each count to the
words that have it.

```rust,file=words.t,part=use
use alloc::list::List;
use alloc::map::Map;
use alloc::string::String;
```

```rust,file=words.t,part=by_count
/// The words of `counts`, by how often each was counted.
fn by_count(mut counts: Map<String, usize>) -> Map<usize, List<String>> {
    let mut by = Map::new();
    while let Some((word, n)) = counts.pop_first() {
        by.entry(n).or_insert_with(List::new).push(word);
    }
    by
}
```

`counts` has no `&` here: `by_count` is given the map, and uses it up. (The `mut` is there
because the function changes its own parameter, by popping.) `while let` runs its body for as
long as the pattern matches what `pop_first` gave, so until the map is empty.

A `List` is a row of values that can grow, as an array can't. `by.entry(n)` is the place in `by`
for the key `n`, `or_insert_with(List::new)` puts a new list there if there was none, and either
way gives a `&mut` to the list, onto which `push` moves the word. Each word goes from the old
map into a list of the new one, and not a letter of it is copied on the way.

The new map's keys are counts, in order, so its last entry has the commonest words, and
`pop_last` takes it. The list comes out owned, and a `for` over a `List` itself, with no `&`,
uses it up, giving each value in turn. And a last line can say how many words there were:

```rust,file=words.t,part=main
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut text = String::new();
    stdin.read_to_string(&mut text)?;
    let counts = count(text.as_str());
    let mut by = by_count(counts);
    let mut left: u32 = 5;
    while let Some((n, words)) = by.pop_last() {
        for word in words {
            if left > 0 {
                out.line(&f"{n:>4} {word}")?;
                left -= 1;
            }
        }
    }
    out.line(&f"{counts.len()} different words")
}
```

```text
$ t words.t < wood.txt
type error: use of moved value `counts`
  --> words.t:63:18
   |
63 |     out.line(&f"{counts.len()} different words")
   |                  ^^^^^^
note: `counts` was moved here
  --> words.t:53:27
   |
53 |     let mut by = by_count(counts);
   |                           ^^^^^^
note: `counts` is a `Map<String, usize>`, which isn't `Copy`, so using it moves it
  --> words.t:52:9
   |
52 |     let counts = count(text.as_str());
   |         ^^^^^^
```

This one is the first way of handing on, and the message says it all. `by_count(counts)` gave
the map away. `main` has nothing left by that name: the entries are in `by`, and what `counts`
was is an empty map that `by_count` let go. A program that could still ask it for its length
would be asking memory that's been given back.

The count is wanted, so it's asked for while `main` still has the map. A `usize` is `Copy`, and
stays behind when the map goes:

```rust,file=words.t,part=main
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut text = String::new();
    stdin.read_to_string(&mut text)?;
    let counts = count(text.as_str());
    let different = counts.len();
    let mut by = by_count(counts);
    let mut left: u32 = 5;
    while let Some((n, words)) = by.pop_last() {
        for word in words {
            if left > 0 {
                out.line(&f"{n:>4} {word}")?;
                left -= 1;
            }
        }
    }
    out.line(&f"{different} different words")
}
```

That prints what the top of the chapter shows. Words with the same count come out in their own
order, as they went into each list in the order of the first map's keys.

## The whole program

```rust,file=words.t
use alloc::list::List;
use alloc::map::Map;
use alloc::string::String;

/// The letters of `piece`, in lower case.
fn letters(piece: &str) -> String {
    let mut word = String::new();
    for c in piece.chars() {
        if c.is_ascii_alphabetic() {
            word.push(c.to_ascii_lowercase());
        }
    }
    word
}

/// Counts `word` once more.
fn add(counts: &mut Map<String, usize>, word: String) {
    match counts.get_mut(word.as_str()) {
        Some(n) => *n += 1,
        None => {
            counts.insert(word, 1);
        },
    }
}

/// How often each word is in `text`.
fn count(text: &str) -> Map<String, usize> {
    let mut counts = Map::new();
    for piece in text.split_whitespace() {
        let word = letters(piece);
        if !word.is_empty() {
            add(&mut counts, word);
        }
    }
    counts
}

/// The words of `counts`, by how often each was counted.
fn by_count(mut counts: Map<String, usize>) -> Map<usize, List<String>> {
    let mut by = Map::new();
    while let Some((word, n)) = counts.pop_first() {
        by.entry(n).or_insert_with(List::new).push(word);
    }
    by
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut text = String::new();
    stdin.read_to_string(&mut text)?;
    let counts = count(text.as_str());
    let different = counts.len();
    let mut by = by_count(counts);
    let mut left: u32 = 5;
    while let Some((n, words)) = by.pop_last() {
        for word in words {
            if left > 0 {
                out.line(&f"{n:>4} {word}")?;
                left -= 1;
            }
        }
    }
    out.line(&f"{different} different words")
}
```

There's no line in it that gives memory back, and none is missing. Each `String` is made in
`letters` and has one owner at every moment after: `count`'s loop, then `add`, then the first
map or nobody; then `by_count`'s loop, a list, `main`'s loop; and it goes away where its last
owner does. That's settled when the program is checked. Nothing keeps track of it while the
program runs, and there's no collector that comes round to tidy up.

## What this chapter used

- Moves, `Copy`, `&` and `&mut`, and how long a borrow lasts:
  [ownership and borrowing](../docs/reference.md#ownership-and-borrowing), in the reference.
- `match`, patterns, `while let`: [programs and types](../docs/reference.md#programs-and-types).
- `Option`, and the libraries' `String`, `List` and `Map`:
  [errors and libraries](../docs/reference.md#errors-and-libraries); their own files say what
  each can do: [`alloc/string.t`](../alloc/string.t), [`alloc/list.t`](../alloc/list.t),
  [`alloc/map.t`](../alloc/map.t), [`core/option.t`](../core/option.t).

## Exercises

1. `add` makes a `String` for every word of the text, and gives most of them straight back.
   Count without `letters`: keep one `String` in `count`, `clear` it for each piece, and hand
   `add` a `&str`. Where does `add` now have to make a `String`? (`String::from(s)` copies a
   `&str` into a new one.)
2. Print every word that's in the text exactly once, in order. Then do it without building the
   second map.
3. Write `fn longest(text: &str) -> &str`, the longest piece of a text, and print it. It gives
   back a `&str`, as the first `letters` did, and this one is accepted. What's lent, and by whom?
4. Go back to the first try at the commonest, and make it work as it is, by giving `remove` a
   key of its own. What does it cost, for each word printed?
