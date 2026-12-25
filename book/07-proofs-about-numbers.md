# 7. Proofs about numbers

The story goes that Gauss, at school, was told with the rest of his class to add up the numbers
from 1 to 100, to keep them quiet, and wrote down 5050 at once. He had paired them off, 1 with
100, 2 with 99: fifty pairs of 101. The sum of the numbers up to `n` is `n * (n + 1) / 2`.

This chapter has no program to speak of. Its file is a handful of functions, each a few lines
long, and a `main` that prints what three of them come to:

```text,finished
$ t sums.t
1 + 2 + .. + 100 = 5050, or 5050 by the formula
1 + 3 + .. + 199 = 10000, or 10000 as two triangles
the root of 2000000 is 1414
```

What it's for is in the functions' types. Since chapter 5 a result's type has been able to say
something of the result, and so far those were small things, said for the sake of an index.
Here they're the point. A result type can state a theorem, the body that the checker accepts
is its proof, and a recursion is a proof by induction. It's refinement at its plainest, with
nothing but numbers in sight.

It's also the chapter for where the checker stops. Up to here, every refusal in this book was
of a program that could go wrong. Here are some of programs that couldn't.

## A function that's a theorem

```rust,file=sums.t,part=sum_to
/// The sum of the numbers from 1 to `n`.
fn sum_to(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} {
    if n == 0 { 0 } else { sum_to(n - 1) + n as u64 }
}
```

```rust,file=sums.t,part=main
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&f"1 + 2 + .. + 100 = {sum_to(100)}")
}
```

```text
$ t sums.t
1 + 2 + .. + 100 = 5050
```

The body adds the numbers up the slow way, one at a time. The result's type says what they
come to: Gauss's formula, with the halving moved to the other side, so that it's about whole
numbers. And the checker has accepted that the one is always the other. No test did that. It
holds for every `n` a `u32` can be, four thousand million of them.

A function may call itself. This one says the sum up to `n` is the sum up to `n - 1`, and `n`
more; and up to 0, it's 0.

How the checker got from the body to the formula is how anybody would, by induction. It reads
the two branches of the `if`. If `n` is 0 the result is 0, and twice 0 is 0 times 1. Otherwise
the result is `sum_to(n - 1) + n`, and of `sum_to(n - 1)` the checker knows what it knows of
any call: the signature. Twice that sum is `(n - 1) * n`. So twice the result is `(n - 1) * n +
2 * n`, which is `n * (n + 1)`, and it's done. The call of the function inside itself is the
induction's "suppose it's true of `n - 1`".

A condition isn't computed in a `u32` or a `u64`. Its numbers are the integers of mathematics,
as big as they need to be, and `n * (n + 1)` there can't overflow.

The body's numbers can, and the function says `with {}`. So the checker has also shown that
`sum_to(n - 1) + n as u64` fits a `u64`, and what it had to go on was the theorem: half of `n *
(n + 1)` is far below what a `u64` holds, when `n` is a `u32`. The claim about the answer and
the safety of the arithmetic that gets there are one proof.

## A claim that's false

The sum of the first `n` odd numbers is `n * n`. The Greeks saw it in pebbles: a square of them
grows into the next by an L of an odd number laid round its corner.

```rust,file=sums.t,part=odds
/// The sum of the first `n` odd numbers.
fn odds(n: u32) -> { s: u64 | s == n * n } with {} {
    if n == 0 { 0 } else { odds(n - 1) + 2 * n as u64 + 1 }
}
```

```text
$ t check sums.t
type error: can't prove `s == n * n` for the result of `odds`
 --> sums.t:8:5
  |
8 |     if n == 0 { 0 } else { odds(n - 1) + 2 * n as u64 + 1 }
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  = note: required condition: the value == n * n
  = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
  = note: known here: 0 <= n; n <= 4294967295; 0 <= the value; the value <= 18446744073709551615
```

The theorem is true and the function is wrong. The first odd number is 1, which is `2 * 1 - 1`:
this body adds 3, then 5, and never the 1. The checker can't know which of the two the
programmer meant. It says they don't agree, and it would say the same of a right body under a
wrong formula.

```rust,file=sums.t,part=odds
/// The sum of the first `n` odd numbers.
fn odds(n: u32) -> { s: u64 | s == n * n } with {} {
    if n == 0 { 0 } else { odds(n - 1) + 2 * n as u64 - 1 }
}
```

(`t check` goes quiet about `odds`, and warns instead that `main` doesn't use it. It will.)

## Using one

A theorem that's proved is a fact about every call of its function, and other functions can
build on it.

```rust,file=sums.t,part=two_triangles
/// A square is two triangles: the sums to `n` and to `n - 1`, together.
fn two_triangles(n: { n: u32 | n > 0 }) -> { s: u64 | s == n * n } with {} {
    sum_to(n) + sum_to(n - 1)
}
```

There's no induction here. The checker has two facts, from the two calls' signatures: twice the
first is `n * (n + 1)`, and twice the second is `(n - 1) * n`. Twice their sum is then twice `n
* n`, by the algebra of school, which it does.

This function and `odds` have the same result type, and the type leaves no choice: there's one
`s` that's `n * n`. So they give the same number for every `n` above 0, though one adds odd
numbers and the other adds every number twice over. Nothing was run to find that out.

## Where the checker stops

Gauss didn't add anything up, and neither should a program. The formula:

```rust,file=sums.t,part=gauss
/// The sum of the numbers from 1 to `n`, by Gauss's formula.
fn gauss(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} { n as u64 * (n as u64 + 1) / 2 }
```

```text
$ t check sums.t
type error: can't prove `2 * s == n * (n + 1)` for the result of `gauss`
  --> sums.t:17:65
   |
17 | fn gauss(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} { n as u64 * (n as u64 + 1) / 2 }
   |                                                                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   = note: required condition: 2 * ((n + n * n) / 2) == n + n * n
   = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
   = note: known here: 0 <= n; n <= 4294967295
```

This time nothing is wrong. The function is right for every `n`, and the checker refuses it.

Read what it wants: twice the half of `n + n * n` should be `n + n * n` again. Division of
whole numbers rounds down, so that's true only of even numbers: twice the half of 7 is 6. And
`n * (n + 1)` *is* always even, as one of two neighbors is. That's the step the checker doesn't
take. It's sure about sums and comparisons, and it knows a fair amount about products. Of a
remainder it knows the bounds, that `x % 8` is below 8, which is all an index round a ring
needs; what it means for one number to divide another, it mostly doesn't. Its second note has been under nearly every refusal since chapter
1, and here's the case it was written for: *this does not show that it is false*.

What it needs can be said, and proved, as a function:

```rust,file=sums.t,part=gauss
/// `n * (n + 1)` is even.
fn even(n: u32) with {} ensures n * (n + 1) % 2 == 0 {
    if n > 0 {
        even(n - 1);
    }
}

/// The sum of the numbers from 1 to `n`, by Gauss's formula.
fn gauss(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} {
    even(n);
    n as u64 * (n as u64 + 1) / 2
}
```

`even` gives back nothing. It's all `ensures`: a function that's only a theorem, a *lemma*.
(`%` is the remainder, and `with` comes before `ensures`.) Its body is the induction again. If
`(n - 1) * n` is even, so is `n * (n + 1)`, as that's `2 * n` more; the checker can take that
step, where it couldn't see the whole staircase at once.

And `gauss` calls it. After `even(n);` the checker knows what `even` ensures, the division
loses nothing, and the formula is proved to be the sum. `sum_to` and `gauss` have one result
type, which again leaves no choice: Gauss's answer is the class's answer, for every `n`.

That's the way through, when the checker stops short of something true: find the fact it's
missing, state it as a function, and prove it there in smaller steps.

It has a price, and you should know it. A call of `even` is a call. It runs, `n` calls deep,
and hands the program nothing; the proof is paid for each time `gauss` is used. The C compiler
that `t` builds with may notice that it does nothing and drop it, and T's own interpreter, `t
--interp`, gives up at ten thousand calls inside each other. T has no way yet to call a
function only for what it proves.

## A square root

```rust,file=sums.t,part=root
/// The square root of `n`, rounded down.
fn root(n: u32) -> { r: u32 | r * r <= n && n < (r + 1) * (r + 1) } with {} {
    let mut r: u32 = 0;
    while (r + 1) * (r + 1) <= n invariant r * r <= n {
        r += 1;
    }
    r
}
```

The type is the definition. The root of `n`, rounded down, is the `r` whose square is at most
`n` while the next number's square is more. There's exactly one such `r`, so this type too
leaves no choice, and whatever body the checker accepts under it computes square roots. This
one counts up from 0 until the next square would be too big.

The loop's invariant is half of the theorem, and the other half is the loop's condition turned
round: after a `while`, the checker knows the invariant, and that the condition was false.
Together they're the result type. An invariant is an induction too, over the times round.

```text
$ t check sums.t
type error: `*` may panic, but `root` doesn't say `with panic`
  --> sums.t:32:11
   |
32 |     while (r + 1) * (r + 1) <= n invariant r * r <= n {
   |           ^^^^^^^^^^^^^^^^^
   = help: say `with panic`
   = help: or drop the `with`: it isn't exported, so it can have its body's effects
   = note: required condition: -1 <= 2 * r + r * r && 2 * r + r * r <= 4294967294
   = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
   = note: known here: r * r <= n; 0 <= n; n <= 4294967295; 0 <= r; r <= 4294967295
note: assignment in this loop may change `r`
  --> sums.t:33:9
   |
33 |         r += 1;
   |         ^^^^^^
note: facts from before this loop are not assumed for every iteration, only its `invariant`, which can say more of what stays true each time round
  --> sums.t:32:5
   |
32 |     while (r + 1) * (r + 1) <= n invariant r * r <= n {
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

Back to refusals that are right. The theorem isn't in doubt here, the multiplication is. The
root of the greatest `u32` is 65535, and to find that it's no more, the loop squares 65536,
which is one more than a `u32` holds. A test would have had to try the top few numbers in four
thousand million to meet it. The condition is computed in the type of its numbers, unlike the
invariant beside it, so the numbers have to be wider:

```rust,file=sums.t,part=root
/// The square root of `n`, rounded down.
fn root(n: u32) -> { r: u32 | r * r <= n && n < (r + 1) * (r + 1) } with {} {
    let mut r: u32 = 0;
    while (r as u64 + 1) * (r as u64 + 1) <= n as u64 invariant r * r <= n {
        r += 1;
    }
    r
}
```

```rust,file=sums.t,part=main
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&f"1 + 2 + .. + 100 = {sum_to(100)}, or {gauss(100)} by the formula")?;
    out.line(&f"1 + 3 + .. + 199 = {odds(100)}, or {two_triangles(100)} as two triangles")?;
    out.line(&f"the root of 2000000 is {root(2000000)}")
}
```

```text
$ t sums.t
1 + 2 + .. + 100 = 5050, or 5050 by the formula
1 + 3 + .. + 199 = 10000, or 10000 as two triangles
the root of 2000000 is 1414
```

Chapter 6's sort was proved never to leave its slice, and had a test for whether it sorts,
because nothing could say "sorted". `root` needs no test of what it computes. Its type says all
of it, and the last exercise replaces its body with a faster one without a moment's doubt about
the answer.

## What can't be said

A condition is made of a few things: numbers, the names in reach, fields, measures like `len()`,
arithmetic, comparisons, `&&` and `||`. That's enough for a square root. It runs out soon after.

```rust,file=cubes.t
/// The sum of the first `n` cubes: the square of the sum to `n`.
fn cubes(n: u32) -> { s: u64 | 4 * s == n * n * (n + 1) * (n + 1) } {
    if n == 0 { 0 } else { cubes(n - 1) + n as u64 * n as u64 * n as u64 }
}

fn main() {}
```

```text
$ t check cubes.t
type error: a refinement can multiply at most two unknowns: `n * n * (n + 1)` multiplies three
 --> cubes.t:2:41
  |
2 | fn cubes(n: u32) -> { s: u64 | 4 * s == n * n * (n + 1) * (n + 1) } {
  |                                         ^^^^^^^^^^^^^^^
```

That's a fence, and it's there on purpose. Arithmetic with sums and one multiplication is
something a checker can decide, mostly, in a time you can foretell. Every product more makes
the search for a proof longer and less sure to end. So the theorem about cubes, which is as
true as Gauss's, can't be written down.

Nor can these:

- "`d` divides `a`": `%` and `/` in a condition are by a constant, as in `even`.
- "For every" and "there is", inside a condition. A function's parameters are a "for every":
  `even` is about every `n`. But "every value of this slice is below 100" has nowhere to go.
- Anything that needs a function of the program's own. A condition can call a measure and
  nothing else, so "the sum of this slice", "a prime" and chapter 6's "sorted" are out of
  reach.

## What isn't checked

One more function, in a file of its own:

```rust,file=absurd.t
/// A number that's both below `n` and above it.
fn absurd(n: u64) -> { r: u64 | r < n && r > n } with {} { absurd(n) }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&absurd(7))
}
```

```text
$ t check absurd.t
```

It checks. There is no such number, and the checker has accepted a function that gives one.

The proof is the same induction as `sum_to`'s: reading the body, the checker takes the call's
signature as true, and the body's result is the call's, so it has the type. But `sum_to` called
itself with `n - 1`, and an induction has to go *down*, to a case that's proved outright. This
one calls itself with the same `n`. It supposes what it's proving.

Nothing false comes out of it, in the end: `absurd` never returns, so the number that can't
exist is never handed to anyone, and `main`'s `line` is never reached. A function's type is a
promise about the result *if there's one*. But it means that a theorem here is only as good as
its recursion. Before believing one, see that each call inside it is of a smaller case, and
that the smallest is proved without a call. `sum_to`, `odds` and `even` go down by one to 0. A
loop is the same: one that never ends proves whatever comes after it. T checks neither, yet.

So this is the size of it. T's types are claims about a program's numbers: this index is in
range, this sum fits, this is the square root. The checker proves them by itself most of the
time, takes a hint when it can't, and has a short reach on purpose. Mathematics at large,
primes and limits and all the rest, is what proof assistants are for, and they ask far more of
whoever writes the proof. Here the proofs are meant to cost about what the program cost.

## The whole file

```rust,file=sums.t
/// The sum of the numbers from 1 to `n`.
fn sum_to(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} {
    if n == 0 { 0 } else { sum_to(n - 1) + n as u64 }
}

/// The sum of the first `n` odd numbers.
fn odds(n: u32) -> { s: u64 | s == n * n } with {} {
    if n == 0 { 0 } else { odds(n - 1) + 2 * n as u64 - 1 }
}

/// A square is two triangles: the sums to `n` and to `n - 1`, together.
fn two_triangles(n: { n: u32 | n > 0 }) -> { s: u64 | s == n * n } with {} {
    sum_to(n) + sum_to(n - 1)
}

/// `n * (n + 1)` is even.
fn even(n: u32) with {} ensures n * (n + 1) % 2 == 0 {
    if n > 0 {
        even(n - 1);
    }
}

/// The sum of the numbers from 1 to `n`, by Gauss's formula.
fn gauss(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} {
    even(n);
    n as u64 * (n as u64 + 1) / 2
}

/// The square root of `n`, rounded down.
fn root(n: u32) -> { r: u32 | r * r <= n && n < (r + 1) * (r + 1) } with {} {
    let mut r: u32 = 0;
    while (r as u64 + 1) * (r as u64 + 1) <= n as u64 invariant r * r <= n {
        r += 1;
    }
    r
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&f"1 + 2 + .. + 100 = {sum_to(100)}, or {gauss(100)} by the formula")?;
    out.line(&f"1 + 3 + .. + 199 = {odds(100)}, or {two_triangles(100)} as two triangles")?;
    out.line(&f"the root of 2000000 is {root(2000000)}")
}
```

## What this chapter used

- Refined results and `ensures`, what a condition can be made of, and what the checker does
  with a proof it can't find: [refinements and
  indexing](../docs/reference.md#refinements-and-indexing), in the reference.
- How it looks for a proof, and its limits in numbers:
  [proof search](../docs/61-proof-search.md).

## Exercises

1. The sum of the first `n` even numbers is `n * (n + 1)`. Write it twice: by a recursion of
   its own, and from `sum_to`, with none.
2. `(a + b) * (a + b)` is `a * a + 2 * a * b + b * b`. Write that as a lemma, `fn
   square_of_sum(a: u32, b: u32) ensures ..`, and find how much body it needs. Then try the
   cube of a sum.
3. Give `odds` a loop in place of its recursion. The invariant has to say the theorem of the
   rounds so far, and one thing more about how far that is. Count with a `while`, as `root`
   does: a `for`'s invariant can't name the loop's own variable.
4. Take the call of `even` out of `gauss`, and give `gauss` the result type `{ s: u64 | s ==
   n * (n + 1) / 2 }`. It checks, with no lemma. Now give `sum_to` that type as well. Which
   of them can `two_triangles` still be proved from, and why not the other?
5. Run `absurd.t`, and be ready with Ctrl-C. Then write a function that's as absurd with a loop
   and no recursion.
6. `root` takes 65,535 times round for the greatest `n`. Write it as chapter 6's search: keep
   `lo` and `hi` with `lo * lo <= n` and `n < hi * hi`, and halve what's between them. Start
   `hi` at 65536, and work in `u64`. The result type doesn't change, so neither does any
   caller, or what they know.
