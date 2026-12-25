# Step 140: sorting

Code: `core/slice/sort.t`, and over it `sort`, `sort_by` and `sort_by_key`
of a slice (`core/slice.t`) and of a list (`alloc/list.t`).

The libraries had no sort. So t-fmt had one of its own for the comments
and attributes it moves, t-libs' `regex` one for the ranges of a class, and
t-maze one for a median: insertion sorts all three, fine for a few values
and quadratic. The book's third chapter did without one, and its sixth
wrote one. Now:

```rust
use alloc::list::List;

#[derive(Discard, Copy)]
struct Runner { name: &'static str, minutes: u32 }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut words: List<&str> = "the quick brown fox jumps over the lazy dog".split(" ").collect();
    words.sort();
    out.line(&words.join(" "))?; // expect: brown dog fox jumps lazy over quick the the
    // By a key of each, those that tie in the order they were in.
    words.sort_by_key(|w| w.len());
    out.line(&words.join(" "))?; // expect: dog fox the the lazy over brown jumps quick

    let mut runners = [
        Runner { name: "Ada", minutes: 31 },
        Runner { name: "Kurt", minutes: 28 },
        Runner { name: "Alan", minutes: 31 },
    ];
    // By any order of two: here the slowest first, and then by name.
    runners.as_mut_slice().sort_by(|a, b| (b.minutes, a.name).cmp(&(a.minutes, b.name)));
    for r in runners {
        out.line(r.name)?;
    }
    // expect: Ada
    // expect: Alan
    // expect: Kurt

    // Floats aren't `Ord`, as a NaN is no less and no more than anything:
    // `total_cmp` puts it at an end.
    let mut times = [2.5f64, -1.0, 0.5];
    times.as_mut_slice().sort_by(|a, b| a.total_cmp(b));
    out.line(&f"{times:?}") // expect: [-1.0, 0.5, 2.5]
}
```

## Three ways to say the order

`s.sort()` puts a slice's values in the order that their type has, `Ord`'s,
least first. `s.sort_by(f)` puts them in the order that `f` says of two,
and `s.sort_by_key(f)` by what `f` gives of each. A list has all three, and
is as long after as it was, which its type says: `l.sort(); l[0]` is proved
wherever `l.len() > 0` was known.

All three are *stable*: values that tie stay in the order they were in. So
there's one right answer, and it depends on nothing of how the sort is done.
A sort that isn't gives values that tie in some order, the same each time
until the library has a better sort, and then another. And sorting by one
thing and then by another sorts by both.

`sort` can't panic, allocates nothing, and `ends` where the comparing does,
as it does for all that the libraries order:

```rust
use alloc::list::List;
use alloc::string::String;

/// Puts `s` in order, and counts its values, those that are equal as one.
fn distinct(s: &mut [String]) -> usize with {} ends {
    s.sort();
    let mut n = 0usize;
    for i in 0..s.len() {
        if i == 0 || s[i - 1] != s[i] {
            n += 1;
        }
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut colors: List<String> = "red blue red green blue".split(" ").map(
        |w: &str| String::from(w),
    ).collect();
    out.line(&distinct(colors.as_mut_slice())) // expect: 3
}
```

`sort_by` and `sort_by_key` do what their closures do, and no more, so they
say nothing of ending, as no closure does yet (docs/138-ends.md).

What's sorted can be anything. The values only change places, so they
needn't be `Copy`, nor `Discard`: a list of handles, each of which must be
used up, can be put in order. And what's known of every value still is, as
of the `usize`s in a `&mut [{ i: usize | i < 4 }]`.

Each time two values are compared, the key of each is worked out, and
sorting 1,000 values compares about 14,000 times. And a key can't be lent
from the value: `|r| r.name.as_str()` gives something that lives no longer
than the `&` it's from, which the closure's type can't say.
`sort_by(|a, b| a.name.cmp(&b.name))` can.

## Merging where it is

A merge sort sorts each half and merges the two. What it's known for needing
is somewhere to put the values as it merges them. To do without, `merge`
only ever swaps values, by Pok-Son Kim and Arne Kutzner's *SymMerge*, which
is Go's stable sort too.

Take two runs, each in order, `A` of `m` values and then `B`, `n` values in
all. The first half of the answer is some of `A`'s first values and some of
`B`'s. If it has `c` of `A`'s, then it has `n / 2 - c` of `B`'s, so to know
it is to find `c`, which a binary search does. The rest of `A` and those of
`B` are next to each other. Once they've changed places, each half holds
what it should, as two runs again, each in order:

```text
      A                 B
 1 4 6 7 8 9 | 2 3 5 5 7 9        n = 12, so the first half has 6
 1 4           2 3 5 5            c = 2: these are the first half

 1 4 [6 7 8 9 | 2 3 5 5] 7 9      these two change places
 1 4 [2 3 5 5 | 6 7 8 9] 7 9
 1 4 | 2 3 5 5   6 7 8 9 | 7 9    and each half is two runs to merge
```

Two parts that are side by side change places by turning each back to
front, and then the whole.

At the bottom, what's quickest isn't merging. A slice of 16 values or fewer
is sorted by insertion, each value swapped back past those that go after
it. So is a run of 4 or fewer after another run, put in it one at a time.

And two halves are merged only if the first value of the second goes before
the last of the first. So a slice that's in order already takes one look at
each two neighbors, and one that nearly is, not much more.

## Why it's right

The checker proves that every index is in its slice, that nothing
overflows, and that each function ends: `sort` and `merge` by the length of
their slice, which each call halves, and each loop by what's left to do. It
has no `unsafe`. That it *sorts*, T's types can't say yet
(`backlog/claims-in-t.md`), so here's why.

**S1, the values are those it was given.** All that's done to the slice is
`swap`. It holds whatever the order says: one that contradicts itself gives
the values in some order, all of them there.

Say that `x` *goes before* `y` if the order says so or, of two that tie, if
it was before it in the slice. Then no two values tie, there's one right
answer, and it's the stable one.

**S2, `merge` finds the first half.** Let `h` be `n / 2`. The first half
could have `c` values of `A` for any `c` of at least `h - (n - m)`, as `B`
has `n - m`, and 0, and of at most `h` and `m`. Those are `lo` and `hi` as
the search starts, where `sum` is `h + m`. For a `c` less than `hi`, ask if
`B[h - 1 - c]`, which is at `sum - 1 - c` in the slice, goes before `A[c]`.
As `c` grows the first is lesser and the second greater, so the answer is no
up to some `c` and yes from there on. The search finds the first yes, or
`hi` if there's none. Call it `c`.

- *Each of `A[..c]` goes before each of `B[h - c..]`.* If `c` is where the
  search started, one of the two is empty. If not, the answer at `c - 1` was
  no: `B[h - c]` doesn't go before `A[c - 1]`, not even by a tie. So `A[c -
  1]` goes before it, all that's before the one in `A` does too, and before
  all that's after the other in `B`.
- *Each of `B[..h - c]` goes before each of `A[c..]`.* If there was no yes,
  `c` is `h` or `m`, and one of the two is empty. If there was, `B[h - 1 -
  c]` goes before `A[c]`.

So those `h` values go before the other `n - h`. After the trade they're the
first half, `A[..c]` and then `B[..h - c]`, and the second is `A[c..]` and
then `B[h - c..]`. Each of the four is in order. *Hence, by induction on
`n`, `merge` puts the slice in order.*

**S3, ties.** What a tie needs is that the order is only ever asked whether
the later value goes before the earlier one, and that a no leaves them as
they are. It's so in `insert`, in `sort`'s one question, and in `merge`'s,
where `B` is after `A` in the slice.

**S4, how long it takes.** Merging two runs asks `O(m log(n / m))` times, the
fewest that any way of merging can, but for a constant. Each halving moves
at most `n` values, and there are `log n` of them. So sorting asks `O(n log
n)` times, and swaps `O(n (log n)²)` times. It calls itself `log n` deep for
the sort and `log n` more for the merge: fewer than 130 calls, of a slice as
long as can be.

## What it costs

`bench/sort/` sorts the same values with T's `sort`, Rust's two and C's
`qsort`. Here is each in nanoseconds a value, the best of three, a million
values in all, `n` at a time:

| random values | n | T's `sort` | Rust's `sort` | `sort_unstable` | C's `qsort` |
| --- | ---: | ---: | ---: | ---: | ---: |
| `u64` | 10 | 11 | 9 | 8 | 20 |
| | 100 | 34 | 10 | 7 | 35 |
| | 1,000 | 67 | 12 | 10 | 50 |
| | 100,000 | 145 | 19 | 15 | 85 |
| | 1,000,000 | 191 | 21 | 16 | 99 |
| 24 bytes, by a `u64` | 1,000 | 83 | 22 | 20 | 75 |
| | 1,000,000 | 267 | 44 | 33 | 156 |
| `String` | 1,000 | 198 | 65 | 58 | 122 |
| | 1,000,000 | 659 | 265 | 179 | 337 |

So of ten values it's as quick as any. Of random numbers it takes 5 times
what Rust's does at a thousand and 9 at a million, and up to twice `qsort`.
Of strings, where comparing is most of it, it takes 2 to 4 times Rust's.
Rust's writes the values to a buffer and back, or to somewhere on the stack,
with no branch to guess. A slice in order already takes 1 nanosecond a value
of numbers, and Rust's 0.3. One that's back to front takes 25 at a million
where Rust's, which looks for that, takes 0.6 (exercise 5).

`t check` and `t build` read `core/slice/sort.t` with the rest of core: 5 ms
more, of 230 for an empty program.

## How it was tried

`tests/t/sort.t` sorts tagged values, each a key and where it was, of every
length to 40 and some longer, whose keys are random with many ties, random
with few, in order, back to front, two runs, and in order but for the last.
What comes out has to be in order by key and then by tag, in which no two
tie, so one answer passes. The same check, compiled, passed 1.76 million
random lists of up to 400 values and 18 of 65,536 to a million. It sorts
values that can't be dropped and counts them after, and sorts others by an
order that's drawn at random and by two that contradict themselves, after
which each is still there. And it counts how often the order is asked, for
500 values in order and 500 that aren't, so a change to how it's done shows.

24 changes to the code, each alone, all fail it: each question asked the
other way round or with ties let through, in `insert`, `merge`, `Least` and
`By`; a half not sorted, a run not merged, a rotation or a part of one left
out; and each number of what's few one off. The first time, `Least` by `<=`
passed, which made `sort` move values that tie: every tie was in a
`sort_by_key`. So it sorts a type now whose own order ties values that
differ.

## Decisions

All Claude's.

- **D1. One sort, and it's stable.** Rust has two, `sort`, and a
  `sort_unstable` that's quicker and allocates nothing. Which to write is
  one more thing to know, and the wrong one is right until two values tie.
  T's needs no allocation to be stable, so there's less to choose between:
  only time.
- **D2. It allocates nothing, though that makes it slower.** `alloc` is in
  the type of everything that calls what allocates, and a sort is called at
  the bottom of things. In core, a program with no heap can call it too. And
  it's the promise to start with: a quicker sort that keeps it can take this
  one's place with no program changed, and one that allocates can be put
  beside it, but `with {}` can't be promised later of one that allocated.
- **D3. A closure gives an `Ordering`**, as `cmp` does and as in Rust, not a
  `bool`: `|a, b| a.x < b.x` and `|a, b| a.x <= b.x` both look right, and the
  second breaks ties the wrong way.
- **D4. `sort` isn't `sort_by` with a closure in it**, as a function that
  ends can call no closure. Both are the same code over a trait of core's
  own, `Order`, whose one method says which of two goes first. When a bound
  on a closure can say that it ends, the trait can go.
- **D5. Not on arrays**, which have few of a slice's methods, `index`,
  `get`, `slice` and `iter`, and no `swap`: `a.as_mut_slice().sort()`, which
  is what `t` says to write for `a.sort()`.

## What it doesn't do

- **A quicker one.** The prototype's quicksort, which isn't stable, took 108
  nanoseconds a value to sort a million random `u64`s where this then took
  271, and its merge sort through a buffer 78. That one was for `Copy`
  values. For all others it would be `unsafe`, moving values out of the
  slice, and sound: a panic stops the program, so nobody can see the slice
  with values missing. Once a program sorts enough for it to matter.
- **Say in its type that it sorts.** That takes `sorted(s)` in a claim, a
  function of T's, and what a slice holds as something the checker knows:
  the two pieces that are left of `backlog/claims-in-t.md`.
- **A binary search,** of a slice that's in order. The book's sixth chapter
  writes one.
- **Keys kept,** each worked out once, as Rust's `sort_by_cached_key`: a list
  of pairs, each key and its value, sorted by the first, is that.

## Exercises

1. `insert` asks `o.before(&s[j], &s[j - 1])`. What goes wrong if it asks
   `!o.before(&s[j - 1], &s[j])` instead, which is the same of two that
   don't tie? Does it still end?
2. In S2, why must the search ask whether `B`'s value goes before `A`'s,
   rather than whether `A`'s goes before `B`'s?
3. Sort a list of words by length, and those of the same length by the
   alphabet, in two ways: with one sort, and with two.
4. `rotate` turns values back to front. How many swaps does it take to have
   `a` values and `b` values change places? Find a way that swaps parts as
   long as each other, and count its swaps.
5. A slice that's back to front takes `O(n log n)` swaps. Find, before
   sorting, that each value goes before the last, and sort it with `n / 2`.
   Why must it be "goes before", and not "goes before, or ties"?

## Reading

- Pok-Son Kim and Arne Kutzner, *Stable Minimum Storage Merging by
  Symmetric Comparisons* (ESA 2004): SymMerge, and why it asks as few times
  as can be.
- Go's `sort.Stable`, which is this sort, with insertion for blocks of 20.
- Tim Peters, *listsort.txt* (CPython, 2002): the merge sort that finds the
  runs a list already has, which most of today's stable sorts come from.
- Lukas Bergdoll and Orson Peters, *driftsort* (2024): Rust's `sort`, and
  how much of its speed is having no branch to guess wrong.
