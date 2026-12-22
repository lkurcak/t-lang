# B. What `t` said

Every message in the book, with what it means and the section that meets it. The names in a
message are those of the program it was said to: yours will have others.

## Reading a refusal

A refusal that's about a proof has notes under it, and they're where to look first.
[Chapter 1](01-a-table-of-powers.md#functions-and-what-a-call-may-do) and
[chapter 2](02-counting-letters.md#what-the-checker-said) read one each, slowly.

- `required condition` is what would have to be true, at that line, for the code to be safe.
- `known here` is what the checker knows of the numbers in it, at that line. What's missing
  from it is usually the answer: a bound nobody stated, or a case nobody thought of.
- `the current proof procedure could not establish this condition from the available facts;
  this does not show that it is false` is under every one. Nearly always in this book the
  condition *was* false for some input, and the fix was to the program.
  [Chapter 7](07-proofs-about-numbers.md#where-the-checker-stops) has the one that was true.
- `facts from before this loop are not assumed for every iteration` says the missing fact is
  one a loop has to keep: an `invariant`. [Chapter 6](06-search-and-sort.md#the-least-of-them).

A check goes on past a proof that failed, and stops at the first error of any other kind. So
there may be more to come: fix what's said and ask again.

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
| ``this value is never used up, and its type, `JoinHandle<..>`, isn't `Discard` `` | A value that mustn't be dropped was. Hand it to what takes it: for a thread's handle, `join`. | [9](09-many-hands.md#a-thread-for-each) |

## As the program runs

Each of these ends the program with status 101.

| `t` said | It means | Where |
| --- | --- | --- |
| `runtime error: integer overflow` | A result didn't fit its type, in a function that was allowed to stop. | [1](01-a-table-of-powers.md#the-table-first-try), [2](02-counting-letters.md#saying-what-we-know), [4](04-a-calculator.md#a-number-first-try) |
| ``runtime error: panicked: assertion `left == right` failed`` | An `assert_eq` whose two sides differed. Both are printed under it. | [5](05-life-on-a-torus.md#a-generation-and-a-test) |
