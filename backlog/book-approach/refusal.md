[← T's book: which shape?](../book-approach.md)

*A sample of "A refusal a chapter": its chapter 4, whole. The reader knows Rust's syntax, or
reads it. Chapter 1 read one program from top to bottom; chapters 2 and 3 were "cannot infer the
type of this integer" and "`+` may panic, but `f` doesn't say `with panic`", so integer types
and `with` are known.*

# 4. can't prove `i < self.len()`

```text
type error: can't prove `i < self.len()` for argument `i` of `index`
```

You'll get this one early: the first time a program indexes with a number it worked out, or was
given. Here it is at its smallest.

```rust,error
fn at(s: &[u8], i: usize) -> u8 { s[i] }
// error: can't prove `i < self.len()` for argument `i` of `index`
```

```text
type error: can't prove `i < self.len()` for argument `i` of `index`
 --> at.t:1:37
  |
1 | fn at(s: &[u8], i: usize) -> u8 { s[i] }
  |                                     ^
  = note: required condition: i < s.len()
  = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
  = note: known here: 0 <= i; i <= 2 * core::num::greatest::<isize>() + 1; 0 <= s.len(); s.len() <= core::num::greatest::<isize>()
```

## Why it's asked

`s[i]` is a call. For a slice it calls this, in `core/slice.t`:

```rust,module
impl<T> [T] {
    #[intrinsic]
    export fn index(&self, i: { i: usize | i < self.len() }) -> &T;
}
```

It has no body, as the compiler provides it. What matters is the type of `i`: a `usize` with a
condition on it, a *refinement*. A condition on a parameter is a question to every caller, and
it's answered where the call is, when the program is checked. So the answer never waits for the
program to run, and no index is out of range in a program that got as far as running.

Rust asks the same question while the program runs, and panics on a wrong answer. T's arithmetic
works that way too: chapter 3's `+` may stop the program, and a function may let it. An index
may not. `with panic` on `at` changes nothing here, because `at` isn't refused for what it may
do: it's refused for calling `index` without what `index` asks for.

## Reading it

Every "can't prove" has these parts.

- **The first line** names the condition as the function wrote it, `i < self.len()`, and whose
  argument it's about. Arrays and lists have an `index` of their own that asks the same, and a
  slot that's assigned to goes through `index_mut`.
- **`required condition`** is that condition about this call: `i < s.len()`, in the caller's
  names.
- **`known here`** is what the checker has to work with at that point, about the numbers in the
  condition. Here it's only what their types say: `i` is a `usize`, so from 0 to twice the
  greatest `isize` and one more; and no slice is longer than the greatest `isize`. Nothing
  relates `i` to `s.len()`. That's what's missing, and usually this note is where you see it.
- **The note between** says what kind of claim this is. The checker didn't find the index out
  of range. It failed to show it's in, which also happens when the index is fine and the reason
  is past what the checker can follow (chapter 12).

So the way out is always the same: get a fact that relates the index to the length into `known
here`. There are six places a fact comes from.

## Where facts come from

**A condition.** Inside an `if`, its condition is known; in its `else`, the opposite.

```rust
fn at(s: &[u8], i: usize) -> u8 with {} {
    if i < s.len() { s[i] } else { 0 }
}
```

`assert(i < s.len())` gives the same fact to what comes after it, having stopped the program if
it's false; so does a `return` or a `break` in the branch where it's false.

**A loop's range.** `for i in a..b` knows `a <= i` and `i < b`, so a range up to the length
needs nothing more.

```rust
fn largest(s: &[u8]) -> u8 with {} {
    let mut best = 0;
    for i in 0..s.len() {
        if s[i] > best {
            best = s[i];
        }
    }
    best
}
```

`for (i, x) in s.iter().enumerate()` knows the same of its `i`. (And a loop that wants only the
values, `for x in s`, has no index to prove.)

**The index's own type.** A `u8` is at most 255, so it indexes anything 256 long.

```rust
fn class(table: &[char; 256], byte: u8) -> char with {} { table[byte as usize] }
```

**Arithmetic on what's known.** The checker does arithmetic with its facts: sums, differences,
multiples, and division and remainder.

```rust
fn middle(s: &[u8]) -> u8 with {} {
    if s.len() == 0 { 0 } else { s[s.len() / 2] }
}

fn around(s: &[u8], i: usize) -> u8 with {} {
    if s.len() == 0 { 0 } else { s[i % s.len()] }
}
```

**What a call says.** A function's result can carry a condition as a parameter can, and its
callers know it. `push` says the list is one longer than it was, so after it there's a last
value to read:

```rust
use alloc::list::List;

fn push_and_read(l: &mut List<u8>, x: u8) -> u8 with alloc {
    l.push(x);
    l[l.len() - 1]
}
```

**The caller.** When the function can't know and its callers do, it asks them, as `index` does.
Now `at` has `index`'s question in its own signature, and each call of `at` has to answer it.

```rust
fn at(s: &[u8], i: { i: usize | i < s.len() }) -> u8 with {} { s[i] }
```

A parameter's condition can name only the parameters before it, so `s` comes first. With the
two the other way round, `t` says so, and says to swap them.

## When there's no fact to have

An index a user typed, or one read from a file, is in range or it isn't, and no proof will say
which. `get` asks nothing of its argument and gives back an `Option`:

```rust
fn at(s: &[u8], i: usize) -> Option<u8> with {} {
    match s.get(i) {
        Some(x) => Some(*x),
        None => None,
    }
}
```

The check still happens, when the program runs, and its answer is a value the program has to
look at. `get` is never wrong, and never the short way: reach for it when the index comes from
outside, not to get past a refusal about an index the program made itself.

## Facts that go away

A fact is about a value. Change the variable, and what was known of the old value is not known
of the new one:

```rust,error
fn after(s: &[u8], i: usize) -> u8 {
    let mut i = i;
    if i < s.len() {
        i += 1;
        s[i]
    } else {
        0
    }
}
// error: can't prove `i < self.len()` for argument `i` of `index`
```

The message ends with what did it, and it found a real mistake: one past the last value is past
the end.

```text
note: assignment invalidated facts about the previous value of `i`
 --> after.t:4:9
  |
4 |         i += 1;
  |         ^^^^^^
```

Two more things forget. A loop forgets, at its head, what its body changes, as the body may have
run any number of times: chapter 6 is about what a loop keeps. And lending something `&mut` to a
call forgets what was known of it, except what the call says it leaves: that's why `push` says
what it does to the length.

## Which answer

Take the first of these that fits.

1. **No index.** `for x in s`, `s.iter().enumerate()`, `first()`, `last()`. The best proof is of
   nothing.
2. **A range that's already right.** `for i in 0..s.len()`.
3. **A condition the program needs anyway.** If the index can really be out of range there, the
   refusal found a bug, and the `if` is the fix.
4. **The signature.** If every caller knows, and the function would only be testing again what
   they tested, ask them: `i: { i: usize | i < s.len() }`. The question moves to where the
   answer is.
5. **`get`.** For an index from outside the program.

What doesn't fit: an `if` whose `else` can't happen and returns something made up. That hides
the question where the next reader won't look for it. If the index is always in range, there's
a fact that says why, and the job is to find where it got lost. `known here` shows how far it
got.
