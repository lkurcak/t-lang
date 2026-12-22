# 6. Search and sort

Five runners, and how many minutes each took, in `race.txt`:

```text,file=race.txt
dana 31
ali 28
chen 52
bo 28
eve 17
```

This chapter's program prints them in order of their names, each with their time and the place
they came in:

```text,finished
$ t race.t < race.txt
ali 28 2
bo 28 2
chen 52 5
dana 31 4
eve 17 1
```

It does that with the two oldest tools there are. It sorts, the runners by name and the times
by size. And it searches: a runner's place is one more than the number of times below theirs,
and in a sorted list that number is found in a few steps, however long the list.

Both are loops, and loops are what the chapter is for. A loop's body is written once and runs
many times, and what makes it right is whatever is true *every* time round: its *invariant*.
The checker reads a loop that way too. Some invariants it finds itself, and some it has to be
told, and it checks the ones it's told.

The two functions are also written once for runners, for numbers, and for anything else that
has an order.

## The least of them

The sort here is the plainest one: find the least and put it first, then find the least of the
rest and put it second, and so on. So the first function finds where the least is.

```rust,file=race.t,part=least
/// Where the least of `s` is.
fn least<T: Ord>(s: &[T]) -> { at: usize | at < s.len() } with {} {
    let mut at: usize = 0;
    for i in 1..s.len() {
        if s[i] < s[at] {
            at = i;
        }
    }
    at
}
```

```rust,file=race.t,part=main
fn main() {}
```

`&[T]` is a *slice*: some `T`s in a row, lent, wherever they live. All of an array can be lent
as one, or all of a list, or a part of either. Like them it has a `len()`, and is indexed.

And `T` is whatever type the slice is of. The `<T: Ord>` after the function's name says that
`least` is written for a type it doesn't name, and asks one thing of it: that it's `Ord`, a
type whose values are in an order. That's all `least` needs, as all it does with a `T` is
compare it with another. A function with such a parameter is *generic*. Called with a slice of
`u32`s, its `T` is `u32`, and with a slice of strings it's the string; it's written and checked
once, and what the checker proves of it is proved for every type there will be.

The result is refined, as chapter 5's were: `least` gives a place in `s`. That's what whoever
calls it will need. The checker doesn't agree that it does:

```text
$ t check race.t
type error: can't prove `i < self.len()` for argument `i` of `index`
 --> race.t:5:21
  |
5 |         if s[i] < s[at] {
  |                     ^^
  = note: required condition: at < s.len()
  = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
  = note: known here: 0 <= s.len(); s.len() <= core::num::greatest::<isize>(); 0 <= at; at <= 2 * core::num::greatest::<isize>() + 1; 0 <= i; i <= 2 * core::num::greatest::<isize>() + 1
note: assignment in this loop may change `at`
 --> race.t:6:13
  |
6 |             at = i;
  |             ^^^^^^
note: facts from before this loop are not assumed for every iteration; an `invariant` on the loop can say what stays true each time round
 --> race.t:4:5
  |
4 |     for i in 1..s.len() {
  |     ^^^

type error: can't prove `at < s.len()` for the result of `least`
...
```

There are two refusals, of `s[at]` and of the result, and the notes under both are the same.
They say how the checker reads a loop.

It doesn't run one. It reads the body once, as it would be any time round, the first or the
millionth. So at the top of the body it can know only what's true every time. About `i`, the
loop itself says so: it's in `1..s.len()`. But `at` is changed in the body, by `at = i`, and
that it was 0 before the loop says nothing about what it is the millionth time round. So what
was known of `at` is put aside: *facts from before this loop are not assumed for every
iteration*.

What should be known of `at` is that it's always a place in `s`. That's the loop's invariant,
and the note says where it goes:

```rust,file=race.t,part=least
/// Where the least of `s` is.
fn least<T: Ord>(s: &[T]) -> { at: usize | at < s.len() } with {} {
    let mut at: usize = 0;
    for i in 1..s.len() invariant at < s.len() {
        if s[i] < s[at] {
            at = i;
        }
    }
    at
}
```

An invariant is a claim, and the checker checks it in two places. It must be true as the loop
starts. And if it's true at the top of the body, it must be true again at the end of it. Then
it's true every time round, however many times that is, and after the loop as well, and the
checker uses it in all those places. Here the second check is easy: `at` either stays as it
was or becomes `i`, which is below `s.len()`. It's the first that fails.

(An invariant is about the variables that live across the rounds. A `for`'s own variable, `i`
here, isn't one of them, and its invariant can't name it. Where a claim needs the counter
itself, the loop is a `while` with a counter of its own, as the search below is.)

After a loop, the checker knows two things of what the loop changed: the invariant, and that
the loop's condition is false. So an invariant often wants a half that says how far the loop
has come. For a `while i < n`, that's `i <= n`: with the condition's end, `i >= n`, it makes
`i == n`, and whatever the invariant says of `i` is then true of `n`.

```text
$ t check race.t
type error: can't prove `at < s.len()` for the loop's invariant, as the loop starts
 --> race.t:4:35
  |
4 |     for i in 1..s.len() invariant at < s.len() {
  |                                   ^^^^^^^^^^^^
  = note: required condition: at < s.len()
  = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
  = note: known here: at == 0; 0 <= at; at <= 2 * core::num::greatest::<isize>() + 1; 0 <= s.len(); s.len() <= core::num::greatest::<isize>()
```

`at == 0`, and `0 <= s.len()`. The checker wants 0 to be below the length, and what it knows is
that the length is at least 0. The slice may be empty. Then it has no least, and no place for
one to be, and the function's result type promises a thing that doesn't exist.

Nothing was wrong with the loop. It was the function's promise that was too big, and writing
down what the loop keeps true is what showed it. The sort will want the least of a slice *from
some place on*, and that place is what `least` should ask for:

```rust,file=race.t,part=least
/// Where the least of `s` is, of those from `from` on.
fn least<T: Ord>(
    s: &[T],
    from: { f: usize | f < s.len() },
) -> { at: usize | from <= at && at < s.len() } with {} {
    let mut at = from;
    for i in from + 1..s.len() invariant from <= at && at < s.len() {
        if s[i] < s[at] {
            at = i;
        }
    }
    at
}
```

`from` is a place in `s`, so there's at least one value to be the least. The invariant is true
as the loop starts, as `at` is `from`. And the result says one thing more, that the least from
`from` on isn't before `from`, so the invariant says it too.

## A sort

```rust,file=race.t,part=sort
/// Puts `s` in order, the least first.
fn sort<T: Ord>(s: &mut [T]) with {} {
    for i in 0..s.len() {
        let at = least(s, i);
        s.swap(i, at);
    }
}
```

```rust,file=race.t,part=test_sort
#[test]
fn sort_puts_in_order() {
    let mut times = [31u32, 28, 52, 28, 17];
    sort(&mut times);
    assert_eq(&times, &[17, 28, 28, 31, 52]);
    let mut names = ["dana", "ali", "chen", "bo", "eve"];
    sort(&mut names);
    assert_eq(&names, &["ali", "bo", "chen", "dana", "eve"]);
}
```

```text
$ t test race.t
test sort_puts_in_order ... ok

1 passed; 0 failed
```

`&mut [T]` is a slice lent to be changed. `s.swap(i, at)` exchanges two of its values, and asks
that both places are in it: `i` is, by the range, and `at` is because `least` said so. (T's
library has no sort of its own yet, so this one isn't only for show.)

This loop has no invariant written. It changes no variable of its own; what it changes is
what's in the slice, and nothing that it needs to know depends on that. A slice is as long
after a `swap` as before, which `swap` says as chapter 5's `set` did.

That's the commonest reason a loop needs nothing said, and there are two more. What a loop's
first line says, the checker knows inside it: that a `for`'s variable is in its range, and
that a `while`'s condition held at the top of the body. And it knows that a `usize` which
goes up by one each time round a `for` over a slice can't overflow, as nothing has more
values than a `usize` counts. Count in a `u32` and it's refused, rightly: a slice can be
longer than that. What it must be told is mostly what ties two changing things together.

Nothing here copies a `T`, or could: `sort` wasn't told that a `T` can be copied. `least`
compares values where they are, and `swap` exchanges them in place. So the one function sorts
numbers, and words, and values that own what can't be copied, as the test's two halves and the
runners below show.

What the checker proved of `sort` is that it never reads or writes outside its slice, and
never stops the program. That it *sorts* is in its name and its test. T has no way yet to say
"in order" in a type; chapter 7 comes back to what can be said.

## A search

A runner's place is one more than the number of runners who were faster. In a sorted list of
times, the times below `x` are all at the front, so their number is also the place where `x`
is, or would go. And it can be found by halving: look at the middle; if that's below `x`, so
is everything before it, and if it isn't, nothing after it is either.

Kernighan and Ritchie's binary search keeps the part of the list not yet ruled out between
`low` and `high`, both inside it. Written out here, counting those below:

```rust,file=race.t,part=below
/// How many of `sorted` are below `x`: the place where `x` is, or would go.
fn below<T: Ord>(sorted: &[T], x: &T) -> usize with {} {
    let mut lo: usize = 0;
    let mut hi = sorted.len() - 1;
    while lo <= hi {
        let mid = (lo + hi) / 2;
        if sorted[mid] < *x {
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    lo
}
```

`x` is lent, as a `T` may be something that can't be copied, and `*x` is the value it refers
to.

```text
$ t check race.t
type error: `-` may panic, but `below` doesn't say `with panic`
  --> race.t:36:18
   |
36 |     let mut hi = sorted.len() - 1;
   |                  ^^^^^^^^^^^^^^^^
   = help: say `with panic`
   = help: or drop the `with`: it isn't exported, so it can have its body's effects
   = note: required condition: 0 < sorted.len() && sorted.len() <= 2 * core::num::greatest::<isize>() + 2
   = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
   = note: known here: 0 <= sorted.len(); sorted.len() <= core::num::greatest::<isize>()
```

The empty list again: it has no last place for `hi` to be. And that isn't the only trouble.
When `x` is below everything in the list, the search closes in on the front, `mid` gets to 0,
and `hi` should become one less. In C, where `high` is an `int`, -1 is a value like another,
and the loop ends on it. A `usize` has nothing below zero, so the program stops there instead.
In a race that's when it comes to the winner.

Both troubles are one: `lo` and `hi` are the first and the last of what's left, and when
nothing is left there is no last. The cure is to let `hi` be the place *after* the last, so
that what's left is from `lo` up to but not including `hi`, as a range is. Then nothing left is
`lo == hi`, and no place is ever below 0. And this time the result says what it is, a number
that's at most the list's length, as whoever wants to put `x` in at its place will need:

```rust,file=race.t,part=below
/// How many of `sorted` are below `x`: the place where `x` is, or would go.
fn below<T: Ord>(sorted: &[T], x: &T) -> { n: usize | n <= sorted.len() } with {} {
    let mut lo: usize = 0;
    let mut hi = sorted.len();
    while lo < hi invariant lo <= hi && hi <= sorted.len() {
        let mid = (lo + hi) / 2;
        if sorted[mid] < *x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}
```

```rust,file=race.t,part=test_below
#[test]
fn below_counts_those_below() {
    let times = [17u32, 28, 28, 31, 52];
    assert_eq(&below(&times, &17), &0);
    assert_eq(&below(&times, &28), &1);
    assert_eq(&below(&times, &30), &3);
    assert_eq(&below(&times, &99), &5);
    assert_eq(&below(&[], &99u32), &0);
}
```

```text
$ t test race.t
test sort_puts_in_order ... ok
test below_counts_those_below ... ok

2 passed; 0 failed
```

The invariant is the sentence before the listing, in the checker's words: `lo` is at most `hi`,
and `hi` at most the length. Read the body against it, as the checker does. Inside the loop
`lo < hi`, so `mid`, their mean, is at least `lo` and below `hi`: it's a place in the list, and
`sorted[mid]` is proved. Setting `lo` to `mid + 1` leaves it at most `hi`. Setting `hi` to
`mid` leaves it at least `lo`. So the invariant is true again at the end of the body, and after
the loop it gives the result its promise: `lo` is at most `hi`, which is at most the length.

There's more to say of this loop than its invariant says. Everything before `lo` is below `x`,
and nothing from `hi` on is: that's why the answer is `lo`, and it needs the list to be
sorted, which no type says. The checker proves what it's told and what it's asked, which here
is that no index is outside the list. The rest is ours, and the test's.

Two things it did without being told are worth a look. `lo + hi` can't overflow: nothing in
memory is longer than half of what a `usize` counts, which the checker knows of every length,
and it's under `known here` above. That sum is a famous bug. It sat in Java's library for nine
years, where the indexes were 32-bit numbers and the arrays had grown past a thousand million
values. And `mid + 1` and `hi = mid` it followed with no help.

One thing nobody checked is that the loop ends. It does, as what's left gets smaller every
time round: `lo` goes up past `mid`, or `hi` comes down to it, and `mid` is below `hi`. Write
`lo = mid` and it's a loop that can go on forever, and every index in it is still proved.

## The race

```rust,file=race.t,part=use
use alloc::list::List;
use alloc::string::String;
```

```rust,file=race.t,part=runner
/// A runner, and the minutes they took.
#[derive(Eq, Ord, Discard)]
struct Runner { name: String, time: u32 }

/// The runner a line names, as `dana 31`.
fn runner(line: &str) -> Option<Runner> {
    let (name, time) = line.split_once(' ')?;
    Some(Runner { name: String::from(name), time: time.parse().ok()? })
}
```

```rust,file=race.t,part=main
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut runners: List<Runner> = List::new();
    let mut times: List<u32> = List::new();
    let mut line = String::new();
    while stdin.read_line(&mut line)? {
        let Some(r) = runner(line.as_str()) else {
            return out.line(&f"race: `{line}` isn't a name and a time");
        };
        times.push(r.time);
        runners.push(r);
    }
    sort(runners.as_mut_slice());
    sort(times.as_mut_slice());
    for r in &runners {
        let place = below(times.as_slice(), &r.time) + 1;
        out.line(&f"{r.name} {r.time} {place}")?;
    }
    Ok(())
}
```

```text
$ t race.t < race.txt
ali 28 2
bo 28 2
chen 52 5
dana 31 4
eve 17 1
```

`sort` asks that its `T` is `Ord`, and `Runner` is a type of the program's own, so it has to
say how runners are ordered. `#[derive(Eq, Ord)]` says it the usual way: by the first field,
and where those are equal by the next. So runners are in order of their names, and two with one
name, of their times. (`Eq` is "can be compared for equality", which `Ord` builds on.)

`split_once(' ')` is the text before the first space and the text after it, in a `Some`, or
`None` if there's no space. `parse()` reads a text as a value of the type that's wanted, here a
`u32` as that's what the field is, and gives a `Result`; `ok()` makes an `Option` of that, for
the `?`. `as_slice()` and `as_mut_slice()` lend a list as a slice.

`sort` is called twice, with a slice of `Runner`s and with a slice of `u32`s, and `below` with
the `u32`s. Ali and Bo, on 28 minutes, each have one runner faster, and both come second.

## The whole program

```rust,file=race.t
use alloc::list::List;
use alloc::string::String;

/// Where the least of `s` is, of those from `from` on.
fn least<T: Ord>(
    s: &[T],
    from: { f: usize | f < s.len() },
) -> { at: usize | from <= at && at < s.len() } with {} {
    let mut at = from;
    for i in from + 1..s.len() invariant from <= at && at < s.len() {
        if s[i] < s[at] {
            at = i;
        }
    }
    at
}

/// Puts `s` in order, the least first.
fn sort<T: Ord>(s: &mut [T]) with {} {
    for i in 0..s.len() {
        let at = least(s, i);
        s.swap(i, at);
    }
}

#[test]
fn sort_puts_in_order() {
    let mut times = [31u32, 28, 52, 28, 17];
    sort(&mut times);
    assert_eq(&times, &[17, 28, 28, 31, 52]);
    let mut names = ["dana", "ali", "chen", "bo", "eve"];
    sort(&mut names);
    assert_eq(&names, &["ali", "bo", "chen", "dana", "eve"]);
}

/// How many of `sorted` are below `x`: the place where `x` is, or would go.
fn below<T: Ord>(sorted: &[T], x: &T) -> { n: usize | n <= sorted.len() } with {} {
    let mut lo: usize = 0;
    let mut hi = sorted.len();
    while lo < hi invariant lo <= hi && hi <= sorted.len() {
        let mid = (lo + hi) / 2;
        if sorted[mid] < *x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

#[test]
fn below_counts_those_below() {
    let times = [17u32, 28, 28, 31, 52];
    assert_eq(&below(&times, &17), &0);
    assert_eq(&below(&times, &28), &1);
    assert_eq(&below(&times, &30), &3);
    assert_eq(&below(&times, &99), &5);
    assert_eq(&below(&[], &99u32), &0);
}

/// A runner, and the minutes they took.
#[derive(Eq, Ord, Discard)]
struct Runner { name: String, time: u32 }

/// The runner a line names, as `dana 31`.
fn runner(line: &str) -> Option<Runner> {
    let (name, time) = line.split_once(' ')?;
    Some(Runner { name: String::from(name), time: time.parse().ok()? })
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut runners: List<Runner> = List::new();
    let mut times: List<u32> = List::new();
    let mut line = String::new();
    while stdin.read_line(&mut line)? {
        let Some(r) = runner(line.as_str()) else {
            return out.line(&f"race: `{line}` isn't a name and a time");
        };
        times.push(r.time);
        runners.push(r);
    }
    sort(runners.as_mut_slice());
    sort(times.as_mut_slice());
    for r in &runners {
        let place = below(times.as_slice(), &r.time) + 1;
        out.line(&f"{r.name} {r.time} {place}")?;
    }
    Ok(())
}
```

## What this chapter used

- `invariant`, and how a loop is checked: [refinements and
  indexing](../docs/reference.md#refinements-and-indexing), in the reference, and
  [loop invariants](../docs/54-loop-invariants.md).
- Generic functions and bounds: [closures and generic
  bounds](../docs/reference.md#closures-and-generic-bounds).
- `Ord`, `Eq` and what's derived: [`core/cmp.t`](../core/cmp.t), and [programs and
  types](../docs/reference.md#programs-and-types).
- Slices and what they can do: [`core/slice.t`](../core/slice.t).

## Exercises

1. Write `greatest`, the place of the greatest of a slice from `from` on, and with it a sort
   that puts the greatest first.
2. Take the `with {}` off the first `below`, the one with `hi = mid - 1`, and run the race with
   it. Who stops the program, and why them?
3. In the second `below`, write `lo = mid` for `lo = mid + 1`. What does the checker say? Run
   the test, and be ready to stop it with Ctrl-C. For which `x` does it still answer?
4. `below` counts the times below `x`. Write `up_to`, which counts those below or equal, and
   use the two to print, beside each runner, how many others they tied with.
5. Sort by insertion instead: for each `i`, move `s[i]` down by swapping it with the value
   before it, for as long as that one is greater. The inner loop counts down, and the checker
   asks for no invariant. What is it that stays true there, that it found for itself?
6. Print the runners in order of their places, the winner first, and by name where they tied.
   `Runner` is ordered by name. What type, ordered another way, could `sort` be handed instead?
