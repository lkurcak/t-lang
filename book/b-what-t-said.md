# B. What `t` said

Every refusal in the book, by its first line, with what it means and the section that meets
it. The names in a message are those of the program it was said to: yours will have others.

## Reading a refusal

A refusal that's about a proof has notes under it, and they're where to look first.
[Chapter 1](01-a-table-of-powers.md#functions-and-what-a-call-may-do) and
[chapter 2](02-counting-letters.md#what-the-checker-said) read one each, slowly.

- `required condition` is what would have to be true, at that line, for the code to be safe.
- `known here` is what the checker knows of the numbers in it, at that line. What's missing
  from it is usually the answer: a bound nobody stated, or a case nobody thought of.
- `the current proof procedure could not establish this condition from the available facts;
  this does not show that it is false` is under nearly every one. Nearly always in this book the
  condition *was* false for some input, and the fix was to the program.
  [Chapter 7](07-proofs-about-numbers.md#where-the-checker-stops) has the one that was true.
  Where the condition is false every time, the note is `this is false whenever the program gets
  here` instead.
- `facts from before this loop are not assumed for every iteration` says the missing fact is
  one a loop has to keep: an `invariant`. [Chapter 6](06-search-and-sort.md#the-least-of-them).

Some things in the notes look odder than they are. `core::num::greatest::<usize>()` is the
greatest `usize`, said so that it's right on a machine of any size. A condition is often
the arithmetic's own, solved for a variable: `-1 <= n && n <= 254` is what it takes for
`n + 1` to fit a `u8`. And a remainder is written as the division it comes from: `6 * (n / 6)
<= n && n <= 6 * (n / 6) + 5` says that `n % 6` is from 0 to 5, which is false of an `n` below
zero.

Once in a while the second note is another, that the proof `exceeded the solver's checked
integer arithmetic range`. The numbers in the proof outgrew what the checker reckons with, as
products of big unknowns can, and it gave up. What it wants is what the other notes say, as
ever.

After a `can't prove`, a check goes on to the next. Any other error is the last one it
reports, a `may panic` among them. So there may be more to come: fix what's said and ask
again.

## What a function may do

| `t` said | It means | Where |
| --- | --- | --- |
| `` `*` may panic, but `double` doesn't say `with panic` `` | The function promised not to stop the program, and this operation could: an overflow, a division by zero. Prove it can't, handle the case, or say `with panic`. | [1](01-a-table-of-powers.md#functions-and-what-a-call-may-do), [4](04-a-calculator.md#what-the-checker-knew), [6](06-search-and-sort.md#a-search), [7](07-proofs-about-numbers.md#a-square-root) |
| ``warning: `+=` may panic: it wasn't proved not to`` | The same, of a function that promised nothing. It's allowed, and worth knowing. | [2](02-counting-letters.md#a-function-of-its-own-and-what-may-still-go-wrong) |
| `` `calloc` is unsafe, but it isn't in an `unsafe` block, and `new` doesn't say `with unsafe` `` | The call has a duty the checker can't check. Take it on, in an `unsafe` block with its reason, or pass it on. | [10](10-under-the-floor.md#a-call-into-c) |

## What couldn't be proved

| `t` said | It means | Where |
| --- | --- | --- |
| ``can't prove `i < self.len()` for argument `i` of `index_mut` `` | An index that might be out of range. `a[i]` is a call of `index` or `index_mut`, which ask for exactly that. | [2](02-counting-letters.md#twenty-six-counts), [5](05-life-on-a-torus.md#a-board-first-try), [6](06-search-and-sort.md#the-least-of-them) |
| ``can't prove `x < self.width()` for argument `x` of `alive` `` | The same, of a function of your own: its parameter's type has a condition that this argument might not meet. | [5](05-life-on-a-torus.md#round-the-edges) |
| ``can't prove `at < s.len()` for the result of `least` `` | What the function gives back might not be what its result's type says. | [6](06-search-and-sort.md#the-least-of-them), [7](07-proofs-about-numbers.md#a-claim-thats-false) |
| ``can't prove `at < s.len()` for the loop's invariant, as the loop starts`` | The invariant isn't true before the first time round. | [6](06-search-and-sort.md#the-least-of-them) |
| ``a refinement can multiply at most two unknowns: `n * n * (n + 1)` multiplies three`` | The condition is outside what the checker reasons about, so it can't be written at all. | [7](07-proofs-about-numbers.md#what-cant-be-said) |

## Types

| `t` said | It means | Where |
| --- | --- | --- |
| `cannot infer the type of this range's ends; nothing here says what it is` | Integers have no type they are by default. Say one: `0usize..3`. | [1](01-a-table-of-powers.md#the-table-first-try) |
| ``expected `ReadFile`, found `Stdin` `` | A value of one type where another is wanted. | [8](08-a-grep.md#lines-from-anywhere) |
| `` `Stderr` is intrinsic: only its own functions make one or take one apart`` | The type is one of those `main` is handed in its `os`. There's no making another. | [8](08-a-grep.md#what-a-function-can-reach) |

## Owning and lending

| `t` said | It means | Where |
| --- | --- | --- |
| `` `word` doesn't live long enough: it goes away when the function returns, but it's borrowed for longer than that`` | A reference would outlast the variable it refers to. | [3](03-word-frequencies.md#a-word) |
| `` `path` doesn't live long enough: it goes out of scope here while still borrowed`` | The same, of a closure that borrowed a variable and is kept past its end. `move` has the closure own it. | [9](09-many-hands.md#a-thread-for-each) |
| ``cannot borrow `counts` as mutable while `counts` is borrowed`` | Something is being changed while a reference into it is still in use. | [3](03-word-frequencies.md#the-commonest-first-try) |
| ``cannot borrow `n` as mutable more than once at a time`` | Two things both want to change it. Between threads, that's a `Mutex`. | [9](09-many-hands.md#a-count-shared) |
| ``use of moved value `counts` `` | The value was handed to something else, which owns it now. | [3](03-word-frequencies.md#turning-the-map-around) |
| ``this value is never used up, and its type, `JoinHandle<Result<String, Error>>`, isn't `Discard` `` | A value that mustn't be dropped was. Hand it to what takes it: for a thread's handle, `join`. | [9](09-many-hands.md#a-thread-for-each) |

## As the program runs

The first two end the program with status 101, and the third with 1.

| `t` said | It means | Where |
| --- | --- | --- |
| `runtime error: integer overflow` | A result didn't fit its type, in a function that was allowed to stop. | [1](01-a-table-of-powers.md#the-table-first-try), [2](02-counting-letters.md#saying-what-we-know), [4](04-a-calculator.md#a-number-first-try) |
| ``runtime error: panicked: assertion `left == right` failed`` | An `assert_eq` whose two sides differed. Both are printed under it. | [5](05-life-on-a-torus.md#a-generation-and-a-test) |
| `runtime error: cannot flush stdout` | The last of the output couldn't be written as the program ended: a full disk, a reader gone. | [1](01-a-table-of-powers.md#hello), [C](c-commands.md#running) |

## Five more, from programs of your own

The book's programs didn't meet these, and a first program of your own soon does.

**A `String` asked what a `&str` knows.** What reads text is `str`'s: lend the string first,
`text.as_str().trim()`. A `String` handed where a `&str` is wanted is told
``expected `str`, found `String` ``, and wants the same.

```rust,file=shout.t
use alloc::string::String;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut text = String::new();
    stdin.read_to_string(&mut text)?;
    out.line(&text.trim())
}
```

```text
$ t check shout.t
type error: `String` has no method `trim`; what `as_str()` gives has one: `text.as_str().trim()`
 --> shout.t:8:20
  |
8 |     out.line(&text.trim())
  |                    ^^^^
  = help: call `as_str` first
```

**A type of your own, dropped.** A value can be thrown away only if its type says it may be.
The message says how, and [chapter 9](09-many-hands.md#why-a-thread-may-borrow) why it's
asked.

```rust,file=point.t
struct Point { x: i32, y: i32 }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let p = Point { x: 3, y: 4 };
    out.line(&f"{p.x} {p.y}")
}
```

```text
$ t check point.t
type error: `p` is never used up, and its type, `Point`, isn't `Discard`; to let it be thrown away, add `#[derive(Discard)]` to `Point`
 --> point.t:5:9
  |
5 |     let p = Point { x: 3, y: 4 };
  |         ^
note: `p` goes out of scope here
 --> point.t:7:1
  |
7 | }
  | ^
```

**Comparing, in a test.** `assert_eq` prints the two when they differ, so it asks that they
can be shown.

```rust,file=same.t
#[derive(Eq, Discard)]
struct Point { x: i32, y: i32 }

#[test]
fn a_point_is_itself() {
    assert_eq(&Point { x: 3, y: 4 }, &Point { x: 3, y: 4 });
}

fn main() {}
```

```text
$ t check same.t
type error: `assert_eq` needs its `T` to implement `core::fmt::Debug`, and `Point` doesn't; add `#[derive(Debug)]` to `Point`
 --> same.t:6:5
  |
6 |     assert_eq(&Point { x: 3, y: 4 }, &Point { x: 3, y: 4 });
  |     ^^^^^^^^^
```

**A field's promise, at a write.** The condition is the field's own, in the field's own
letter. Here an hour after 23 would be 24: the fix is in the arithmetic, as
`(self.hour + 1) % 24`.

```rust,file=clock.t
#[derive(Discard)]
struct Clock { hour: { h: u32 | h < 24 } }

impl Clock {
    fn tick(&mut self) with {} {
        self.hour = self.hour + 1;
    }
}

fn main() {
    let mut clock = Clock { hour: 23 };
    clock.tick();
}
```

```text
$ t check clock.t
type error: can't prove `h < 24` for what's written through `self.hour`
 --> clock.t:6:21
  |
6 |         self.hour = self.hour + 1;
  |                     ^^^^^^^^^^^^^
  = note: required condition: self.hour <= 22
  = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
  = note: known here: self.hour <= 23; 0 <= self.hour
```

**A `for`'s variable in its invariant.** An invariant is about what lives across the rounds,
and `i` doesn't. Count with a `while`, as
[chapter 7's `root`](07-proofs-about-numbers.md#a-square-root) does.

```rust,file=squares.t
fn square(n: u32) -> { s: u64 | s == n * n } with {} {
    let mut s: u64 = 0;
    for i in 0..n invariant s == i * i {
        s += 2 * i as u64 + 1;
    }
    s
}

fn main() {
    let _ = square(3);
}
```

```text
$ t check squares.t
type error: cannot find value `i` in this invariant
 --> squares.t:3:34
  |
3 |     for i in 0..n invariant s == i * i {
  |                                  ^
```
