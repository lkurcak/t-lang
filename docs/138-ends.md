# Step 138: what ends

Code: `ends` and `ends by` in `Parser::ends_by` (`src/parser.rs`) and
`Ends` (`src/ast.rs`); what a body's walk proves of its loops and calls in
`src/check/refine/going.rs`; what only the whole package says, that what's
called ends too and what goes round goes down, in `src/check/ends.rs`; what
the interpreter checks, `StmtKind::Enters` and `StmtKind::Down`
(`src/mir.rs`) and `Interp::goes_down` (`src/interp.rs`); and the `ends` of
core's and alloc's functions.

Until now this checked, and still does:

```rust
export fn absurd(n: u64) -> { r: u64 | r < n && r > n } with {} { absurd(n) }

fn main() {}
```

It says that some number is less than `n` and more, and it's right about
every number it gives back, as it never gives one. T's effects say that a
function with `with {}` can't panic, not that it gives anything back ("What
isn't an effect yet", docs/07-effects.md). So a function whose type is a
theorom was one only to a reader who saw that it ends, and the first of what
the owner decided on 22 December 2026 needs more: T is to learn to prove a
program's claims by T functions called in claims, and T functions as proofs.
A proof that never ends proves anything.

## Saying it

A function that says it `ends` is checked to:

```rust
fn gcd(a: u64, b: u64) -> u64 with {} ends by b {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Where `x` is in `xs`, which is sorted.
fn find(xs: &[u32], x: u32) -> Option<usize> with {} ends {
    let mut lo = 0;
    let mut hi = xs.len();
    while lo < hi invariant hi <= xs.len() ends by hi - lo {
        let mid = lo + (hi - lo) / 2;
        if xs[mid] == x {
            return Some(mid);
        }
        if xs[mid] < x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&gcd(12, 18))?;                      // expect: 6
    out.line(&find(&[2, 3, 5, 7], 5).is_some())?; // expect: true
    Ok(())
}
```

`ends` comes after a function's effects, before its `where` and `ensures`.
`by` says what gets smaller, *a measure*: an integer, of the function's
parameters, that's less in each call that leads back to the function. One
that nothing it calls leads back to needs none. A loop's comes last before
its body, after its `invariant`s, and says what's less each time round.

A function that doesn't say so isn't asked, as before, and nothing has to:
it's for who wants it (D1). But a loop's `ends by` is checked wherever it's
said, in a function that says it ends or not, as an invariant is.

`ends` says nothing of when, only that it isn't never; and it says it of
every argument the function's types let it be given.

## What gets smaller

A measure is an integer of the refinement logic, as in an `ensures`: names,
fields, lengths and other measures, `+` and `-`. At each call that leads
back, and each time round a loop, two things are proved: that it's less than
it was, and that what it was is 0 or more. So a signed one will do, if it
can't have gone below zero, and there's no need to say so where it's a `u64`.

Several, `ends by m, n`, are compared as words in a dictionary are: the
first that changes is less, and the ones after it may be anything. It's how
Ackermann's function ends, whose second argument grows as it goes:

```rust
fn ack(m: u64, n: u64) -> u64 with panic ends by m, n {
    if m == 0 { n + 1 } else if n == 0 { ack(m - 1, 1) } else { ack(m - 1, ack(m, n - 1)) }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&ack(2, 3)) // expect: 9
}
```

Functions that call each other in turn each say what they end by, and it's
less from one to the next. Where it's the same in one of the calls, a second
number says which goes first:

```rust
fn even(n: u64) -> bool with {} ends by n, 1 { !odd(n) }
fn odd(n: u64) -> bool with {} ends by n, 0 {
    if n == 0 { false } else { even(n - 1) }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&even(10)) // expect: true
}
```

What a parameter was when the function was called is what counts, not what a
`mut` one has been set to since.

## A `for` says nothing, mostly

A `for` over what's known to be finite ends by itself: a range of integers,
one stepped by, a slice, an array, a list, and whatever is made from those,
`rev()`, `enumerate()`, `zip(..)`. What's known is in the types already: a
`BoundedIterator` (step 92) says how many values it has at most, `most()`,
and its law has that go down with each. A range goes down by how far its
start is from its end.

Another iterator may never stop, so its loop has to say what it ends by, of
the iterator, which a `for` can name: `for x in it: walk ends by it.left`.
If its `next` doesn't promise that, by an `ensures`, it can't be proved.

```rust,error
struct Ones {}
impl Iterator for Ones {
    type Item = u8;
    effect e = {};
    fn next(&mut self) -> Option<u8> with {} ends { Some(1) }
}

fn sum(ones: &mut Ones) with {} ends {
    for _one in ones {} // error: `sum` says it `ends`, but this loop may not: say what gets smaller each time round, `ends by ..`, last before its body
}

fn main() {}
```

## What it may call

What ends calls only what ends: functions that say so, of the program, core
or alloc. Of the libraries, those that do say it: core's but for what
formats and the math of floats, and most of alloc's. What waits for another
thread or for the world, `join` or `read`, doesn't, and none of std's says
it. Consts and `#[measure]`s end already: a const's value is worked out
before the program runs, and a measure can't lead back to itself
(docs/21-measures.md).

**No `fn` value, and no closure.** A type `fn(u64) -> u64` doesn't say that
what it's given ends, and through one a function can call itself with nothing
in its text to say so, Landin's knot: `struct R { f: fn(&R) -> i64 }` and `fn
app(r: &R) -> i64 { (r.f)(r) }`. So a function that ends may hold one, and
make one, but not call it, nor what calls it, `map` or `for_each` (D4).

**The impls it's given.** A generic function calls the methods of whatever
its type parameters turn out to be. That's asked of who calls it, who knows:

```rust,error
struct Slow {}
impl Eq for Slow {
    fn eq(&self, _other: &Slow) -> bool {
        loop {}
    }
}

fn same<T: Eq>(a: &T, b: &T) -> bool with {} ends { a == b }

fn ints(a: u32, b: u32) -> bool with {} ends { same(&a, &b) }

fn slow(a: &Slow) -> bool with {} ends {
    same(a, a) // error: `slow` says it `ends`, but compares a `Slow`, whose `eq` doesn't say that it does
}

fn main() {}
```

So `same` ends if the `==` it's given does, and says no more than that. What
runs unwritten counts as well: a drop calls the `discard` of all that's in a
value, a derived `==` compares all of it, and `<` is `Ord`'s method.

A trait can't say that every impl's method ends, though a default's body can
say that it does, and an impl's can, each of itself (D5). And a method that's
given impls of its own, `fn m<U: Tr>(&self, u: U)`, isn't called where it's a
type parameter's, as it can be given itself; lemma E4 has why.

## What it doesn't say

- **That it gives a value back.** A function that ends may panic, or abort
  for want of memory: its effects say which, as ever. `with {}` and `ends`
  together are a *total* function, one that gives a value back for every
  argument.
- **That there's stack for it.** `ends by n` is of a machine whose stack has
  no end. A call a million deep ends, on paper, and runs out here. It's the
  one way that a total function can fail to give its value, and no effect of
  T's says it yet ("What isn't an effect yet", docs/07-effects.md).
- **How long it takes.** Ackermann's function ends.

As a theorem, neither of the last two matters: what the function's type says
is so because it would give the value, not because it did.

## As it runs

The interpreter checks what was proved, as it does refinements. At a loop's
head it keeps what the loop ends by, and compares the next time round. At a
call of a function that says it ends, it looks for the call of the same
function that this one is in, and compares the two; if the function has no
measure, there must be none. What a drop or a derived `==` calls on its way
isn't compared, as what goes down there is the value (lemma E5).

And while a function runs that says it ends and is given no impls, whatever
is called in it has to say so, by whichever way it was reached: a drop, a
comparison, a `?`. Monomorphisation decides what those call, so this asks it,
not the check's own list of what a body can call, which was wrong: `a < b` of
a program's own type is `Ord`'s method, and the first version saw a call in
`==` and none in `<`. Every program of T's tests runs this way, so it's how
the libraries' own `ends` are tried too.

A mistake of the checker's stops the program with `type soundness violated`.
Compiled code has none of it, and costs nothing.

## Why it's sound

*Ends* here is: gives back, panics or aborts, on a machine with stack and
memory enough. The lemmas are of a program that checks.

**E1, the order.** A list of integers is less than another if, at the first
place they differ of those both have, it's less there, and the other has 0
or more there. *No sequence of lists, each less than the one before and none
longer than some k, goes on for ever.* Say one did, and take the first place
that decides infinitely often. After some point no earlier place decides, and
from there each list has that place, as deciding there or after it needs
both to. Each step then leaves it as it was or takes it down from 0 or more,
and the second happens infinitely often, which integers don't allow. That
lists of different lengths are compared by what both have is what makes
`by n` and `by n, 0` in one round safe.

**E2, a loop.** *A loop that says what it ends by goes round finitely
often.* The walk of the body reads the measure at the loop's head, after the
invariant is assumed, so of any time round, and proves at each way back to
the head that what it reads there is less, by E1's order. The way back is a
`continue` as well as the end of the body, and `continue`s of a loop inside.
A path the walk proves is never taken proves it of nothing, soundly. In a
function that ends, a `for` that says nothing is given a measure: `most()`,
which the iterator's law takes down with each `next` that gives a value, or
the range's end less its start. Any other loop there is refused.

**E3, a call.** *A call of a function that ends does, if the impls it's
given do.* Say one didn't. Its loops all end, by E2, and its body is finite,
so it's waiting for a call that hasn't ended. So there's an infinite *chain*
of calls, each made by the one before. Each is of a function that ends, as
nothing else may be called.

Without type parameters it's quick. Each step is an edge of a graph whose
points are the functions that end, which are finitely many. So from some
point on the chain stays among functions that lead back to each other. There
each edge has a proof, from the walk of the caller's body, that what the
function called is given to end by is less than what the caller was given.
E1 says that can't go on. An edge between them with no proof is refused, even
if the walk never reached it.

A package's functions can't lead back to one that uses it, as packages don't
go round, but by what they're given, which is next.

**E4, the impls it's given.** A generic function is handed, with each type,
an impl of each bound: *a tree*, the impl and, under it, those that its own
bounds needed. `Eq` of `W<u8>` is the impl for `W<T>`, over the one for `u8`.
Whoever *names* the types makes the tree: a function's text is finite, so it
makes finitely many. When a method is called through a type parameter, what
runs is the impl's, and it's given only the trees under it. So a tree gets
smaller with each call through it.

Two things would undo that, and both are refused. An associated type's own
bound, `type Out: Tr` in `Tr`, gives a tree that isn't under the one it came
with, and may be the same one: so nothing is called through it, unless the
function says the bound itself, `where T::Out: Tr`, which is then asked of
its caller. And a method with bounds of its own, `fn m<U: Tr>(&self, u: U)`,
is given trees by its caller, its own among them: `u.m(u)`. So it isn't
called through a type parameter.

Now, for a call in the chain, say who's to blame. For one by a function's
name, its caller; and so for a trait's default, whose name a call through a
type parameter gives. For an impl's own method, called through a type
parameter, whoever made the tree. Then:

- *whoever is to blame has an edge to what ran*: for each tree a function
  makes, `impl_ends` adds one to every method of every impl in it that could
  be called through it, whether or not one is. What it doesn't know ends, it
  refuses;
- *each call is to blame for finitely many*: for the one it made by name, and
  for the methods of the impls in its trees, which are finitely many, and
  each of which the chain leaves for the trees under it, once.

So blame makes the infinite chain a tree in which each call has finitely many
under it. Kőnig's lemma gives it an infinite branch: a walk in the finite
graph, each step an edge. As in E3 it ends up going round, where every edge
must have a proof. An edge by a tree has none, as whoever made the tree says
nothing of what the method will be given, so one that goes round is refused.
That's why an impl's method can't go back to itself by way of a generic
function, even where it would end.

A trait's default is the one body that's given the impl it's in, as its
`Self`, so a call of it doesn't make the tree smaller. But each call of a
default is an edge from its caller, which needs a proof if it goes round.

**E5, a type that's in itself.** `struct Rose { kids: List<Rose> }` needs
`Eq` of `List<Rose>`, which needs `Eq` of `Rose`: the tree of E4 has no end.
What does end is the value. A value that's owned is a tree of finite depth,
as nothing can be put into itself, and a derived `==` goes over what's in it.
So of a tree of impls only the part as deep as the value is used, and E4
holds with that, if each time round the value really is one that was in the
last. There are two ways that it isn't, and an impl that leads back to itself
is refused for either, whichever way round it does:

- *through a reference*, as a `Cell` in what it leads to may hold the way
  back. It needn't be one of the types on the way round: `struct R<'a, T> {
  r: &'a T }` with a written `==` of `*self.r` has it inside. So a written
  impl counts as a reference's if the type it's for leads through one to
  something of the impl's type parameters, by the fields it's said to have,
  or has a `Ptr` in it, which `unsafe` code may read as anything. One to
  what's no such thing, a `name: &'a str`, is no way round. This is of all
  but drops: a drop takes apart a value that's owned, whatever it was found
  through, and it's gone after. Each time round goes by a derived `discard`,
  as a type is in itself by its name, and code generic in `T` can make no new
  `T`, so there are only so many to drop;
- *through a written impl that's given more than `Eq`, `Ord` and
  `Discard`*. `impl<T: Eq + Make> Eq for M<T>` may compare a `T::make()`,
  a new one, as deep as it likes. It may be given itself, unchanged, by a
  trait that needs the one it's of (`trait Sub: Size`, `impl<T: Sub> Size for
  T`). With those three alone, code generic in `T` has no `T`s but what it
  was given, and can only move them, which makes none deeper.

This step's first version looked for the first way only, and only on the way
it had come by. The random programs didn't find either hole, as none had a
type in itself. Writing this lemma down did: "the tree is finite" wasn't so.
And its second looked for references among the types alone, so the `R` above
got through, in safe code, and so did a derived `Ord`, as core's of a `&T` is
a written one. The tests varied how a type is in itself, and had each hold
the rest as its own. Reading "a value that's owned" again, with an `Arc` in
mind, found it.

**What's trusted.** An intrinsic that says `ends` is taken at its word:
those that do are the machine's own operations on values, and none waits. An
allocation gives memory or aborts.

## What the libraries say

392 functions of core and alloc say `ends`: all that the check takes, found
by saying it of every one and taking it back where it was refused, until
nothing was. Six loops of `alloc/list.t` say what they end by. `List`'s
`discard`, which dropped its values with a `for_each` of a closure, is one of
them now.

## Decisions

- **D1. It's asked for, function by function**, and what doesn't say it is as
  it was. The owner's decision has code with nothing proved of it stay fine
  to write. To ask it of every function would make a measure the price of a
  `while`.
- **D2. A claim, not an effect.** Koka has `div`, an effect of what may not
  end, and T has effects, so `with {div}` was the first idea. But every
  function of T's that says its effects would have to add it, all but the few
  that can be proved to end; and an effect is inferred from what's called,
  where this takes a proof, which fails where nobody asked. It's the other way
  round, as `ensures` is: said where it's meant, and proved there.
- **D3. The words**: `ends`, and `ends by n - i`, which read as what they say,
  in a function and a loop alike. Dafny and Verus have `decreases`, Lean
  `termination_by`. Both are names still wherever a name can be
  (docs/125-keywords-as-names.md). Renaming them is the lexer's list and two
  lines of the parser, if the owner would have others.
- **D4. Nothing called through a value**, rather than a `fn(u64) with {}
  ends` type. It would be the sound way to have `map`, and is an item of the
  backlog. What the claims need first is functions called by name.
- **D5. A trait doesn't promise that its methods end**, rather than `fn
  next(&mut self) ends;` in one. It would be asked of every impl anyone has
  written. What a caller gives is asked instead.
- **D6. A measure can't be an effect's business**: it's never run, so it's
  written in the refinement logic, not as T code, as an `ensures` is.
- **D7. The error is at the call or the loop.** Where what's called is the
  program's and doesn't say that it ends, the error has the fix that says so
  there, which an editor applies: what that needs in turn is the next error.

## Deliberately missing

- **Guessing.** Nothing is inferred: `ends` with no `by` on a function that
  calls itself is refused rather than tried with each parameter in turn.
- **`Fn` bounds and closures that end**, so `map`, `fold` and `for_each`.
- **Going round by an impl**: a written `discard` or `eq` that leads back to
  itself by a type that's in it, `impl Eq for Tree { .. self.left ==
  other.left .. }`, where a derived one is fine.
- **A measure that's a value's own depth**, as Lean's structural recursion
  has: `fn sum(t: &Tree)` has no integer that goes down, unless `Tree` has a
  `#[measure]` that gives one.
- **`ends` of what formats, floats' math, `Map`, `Set` and `Heap`.**

## Exercises

1. What's `ends by` for a loop that takes the smaller of two numbers from the
   greater until they're the same? What must its invariant say?
2. `fn collatz(n: u64) with panic ends by ..`. What would you write?
3. Make `odd` in this note's `even` and `odd` say `ends by n, 1` as well.
   Which call is refused, and why isn't the other?
4. `impl<T: Eq + Make> Eq for M<T>` is refused of a type that's in itself
   even if its body never calls `make`. What would the check have to look at
   to allow it? Is it worth it?
5. In E4, why must the graph have an edge to *every* method of an impl that
   could be called, and not only to those that `same`'s body calls?

## Reading

- Alan Turing, *Checking a Large Routine* (1949): "a quantity which is
  asserted to decrease continually and vanish when the machine stops".
- Robert Floyd, *Assigning Meanings to Programs* (1967), for measures in
  well-founded orders, and lists compared as words are.
- Chin Soon Lee, Neil Jones and Amir Ben-Amram, *The Size-Change Principle
  for Program Termination* (POPL 2001): what goes down round every cycle of
  calls, found rather than said.
- K. Rustan M. Leino, *Dafny: An Automatic Program Verifier for Functional
  Correctness* (LPAR 2010), for `decreases` and what it guesses.
- Conor McBride, *Turing-Completeness Totally Free* (MPC 2015), on what a
  language whose functions all end can still say of those that may not.
- `rustc`'s trait solver, on cycles: a cycle of *auto traits* is taken, as
  `Send` of a list that's in itself is so if nothing says otherwise. Lemma E5
  is when that's right of a method that runs.
