# Step 6c: closures as `Fn` traits

Code: `src/check/closures.rs` (closure types, how a closure captures, and
which `Fn` traits it implements), `src/traits.rs` (`ClosureDef`, `FN_TRAITS`
and the built-in impls), `src/borrowck.rs` (`closure`: checking a closure's
body) and `src/borrowck/build.rs` (making a closure, and calling one),
`src/lift.rs` and `src/interp.rs` (`Closure`).

```rust
fn apply<F: Fn(i64) -> i64 + Discard>(f: F, x: i64) -> i64 with F::e { f(x) }

fn count<F: FnMut() + Discard>(mut tick: F) {
    tick();
    tick();
}

fn main(os: std::Os) -> Result<(), std::io::Error> with panic {
    let mut out = os.stdout;
    let k = 10;
    out.line(&apply(|x| x * k, 4))?; // expect: 40
    let mut n: i64 = 0;
    count(|| n = n + 1);
    out.line(&n)?; // expect: 2
    Result::Ok(())
}
```

Until now a closure that captured was a value of a function type, holding
copies of what it captured, and it could only be passed down, never returned
or stored (docs/03-inference.md). That kept its variables safe on the stack,
but it couldn't change them, and it couldn't be stored, even in a struct
that doesn't outlive them. This step does what Rust does instead.

## A closure is a struct

`|x| x * k` is a value made of its code and what it captures, `k`. That's a
struct, with a field for `k`, and a function that takes it:

```text
struct Closure<'a> { k: &'a i64 }
fn call(self: &Closure<'a>, x: i64) -> i64 { x * *self.k }
```

Turning a closure into that is *closure conversion*, and here it's done in
the types. Each closure has a type of its own: a struct of what
it captures, generic over the type parameters in scope where it's written,
with a lifetime for each region in its fields' types and in its signature
(`traits::ClosureDef`; those of a closure it holds too, see *A closure in a
closure*, below). It can't be named, and messages show it as
`{closure}`. Its fields hold a reference to each variable it captures, or
its value, so the borrow checker sees what it borrows, as it does for any
struct: the closure can't outlive `k`.

Calling it is what a trait says. There are three, built in:

- `FnOnce(A) -> R`: calls take the closure, so it can be called once.
- `FnMut(A) -> R`: calls borrow it mutably. `trait FnMut: FnOnce`.
- `Fn(A) -> R`: calls borrow it. `trait Fn: FnMut`.

`F: Fn(i64) -> i64` is a bound, as `T: Show` is, and it's how generic code
takes a closure. What a call takes and gives is an equality bound on an
associated type of `FnOnce` that nothing else can name: `F: Fn(i64) -> i64`
is `F: Fn<(signature) = fn(i64) -> i64 with F::e>`, worked out and checked
as in docs/06b-associated-types.md. `F::e`, what its calls do, is left open:
an effect parameter of its own, which each call of `apply` decides by the
closure it's given (docs/104-open-fn-bounds.md). Inside `apply`, `f(x)` is `F`'s call, with
`F`'s signature.

Functions keep their function types, and implement all three traits, so
`apply(inc, 1)` works too. A closure that captures nothing can be used as
one (see *Closures as functions*, below). A function type holds only those,
which is why `fn(i64) -> i64` can be a field or a result type while a
closure that captures can't be put there:

```rust,error
fn adder(n: i64) -> fn(i64) -> i64 {
    |x| x + n // error: expected `fn(i64) -> i64`, found a closure that captures `n`
}
```

That's what keeps function types sound under the rule trait resolution
relies on: a function value works at every lifetime (`traits::matches`),
which is true when it holds no references. Returning a closure that captures
needs a way to say "some type that implements `Fn`" in a signature, `impl
Fn(i64) -> i64`: that's step 6c.1, docs/06c.1-opaque-types.md.

## Closures as functions

Until 0.52.0, a closure that captured nothing had a function type, not one
of its own. Since then every closure has its own type, and one that captures
nothing is a struct with no fields: `Copy` and `Discard`, implementing `Fn`,
by the rules above. Calling it, or passing it to generic code, calls its
body, as for any closure, with no function pointer in between.

Where a function type is wanted, such a closure is that function
(*reified*, `Checker::reify`): its body, called with the closure, which
holds nothing. That's wherever the checker knows the type it wants: an
annotation, an argument, a result, a field, and through blocks, `if`,
`match` and array literals to their parts:

```rust
fn apply(f: fn(i64) -> i64 with panic, x: i64) -> i64 with panic { f(x) }
fn inc(x: i64) -> i64 with panic { x + 1 }
fn pick(double: bool) -> fn(i64) -> i64 with panic {
    if double { |x| x * 2 } else { inc }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with panic {
    let mut out = os.stdout;
    let neg = |x: i64| 0 - x;
    out.line(&apply(neg, 4))?; // expect: -4
    out.line(&pick(true)(5))?; // expect: 10
    let fs: [fn(i64) -> i64 with panic; 2] = [|x| x - 1, neg];
    out.line(&((fs[0])(1) + (fs[1])(1)))?; // expect: -1
    Result::Ok(())
}
```

Two closures are two types, even when neither captures, so with no type
wanted they don't mix: `let f = if b { |x: i64| x } else { inc };` is an
error (`` `if` and `else` have different types ``), and so is giving
`let mut f = |x: i64| x;` another closure. Saying
`let f: fn(i64) -> i64 = ...` makes both functions. There's no "least upper
bound" as in Rust, where the first branch's type can decide the second's:
what's wanted decides, or nothing does.

Why it's sound:

- **C1. It holds nothing.** A closure that captures nothing has no fields,
  so no regions in them: it lives as long as anything, as a function does
  (`traits::matches` lets a function value work at every lifetime).
- **C2. Only if it captures nothing.** Whether it does is known from the
  lambda alone, before its types are worked out. What it captures has to
  be somewhere, and a function value is only code, so one that captures is
  an error: `expected fn(i64) -> i64, found a closure that captures n`.
  The function has the closure's effects, and gains more as any function
  does, as a whole value.
- **C3. Its lifetimes are checked as before.** The function's type is the
  closure's signature once its result's lifetimes are worked out. The borrow
  checker checks its body at each lifetime it's generic over, as for every
  closure, and checks that type against the one wanted, as for any function
  value (`err_soundness_closure_reify_lifetime`).
- **C4. One way to run a closure.** Monomorphisation writes the function as
  glue, `{fn}::<C>`, which makes the closure and calls its body by `&`
  (`mono/glue.rs`). So every closure's body takes the closure, and the
  interpreter and the C backend no longer need a case for one that's code
  alone.

## How a closure captures

A variable is captured the least way that does what the body does with it,
worked out once the types of the function it's in are known, so that it's
known what's `Copy` (`Checker::settle_closures`), each closure's after
those of the closures that's asked of (L4, below):

- by `&` if the body only reads it, or copies it,
- by `&mut` if it changes it or borrows it mutably,
- by value if it moves it.

Its lifetimes come later, once every type in the function is known and every
bound on them holds (`Checker::closure_lifetimes`). Working them out reads the
body as the borrow checker does, which takes both for granted: until 0.154.2
they were worked out with its captures, and a function with a mistake in it,
`|| x?` of a `u8`, stopped `t` where it should have said so.

A `&mut` the body changes things through, as in `|| r.push(1)` or `|| *r =
1`, is borrowed *uniquely*: by `&mut`, but without needing `r` to be `mut`,
as a reborrow `&mut *r` anywhere doesn't (`closure_reborrow.t`).

`move |x| ..` captures everything by value. Then the closure owns what it
captured, and can outlive the variables, but not what they borrow. A whole
variable was captured, not the fields the body uses: `|| p.x` borrowed all
of `p`. Since 0.91.0 a closure captures the places its body names, `p.x`
(docs/76-widths-and-captures.md), and since 0.92.0 `self.x` in a method
when it changes it (docs/77-method-captures.md).

Which trait a closure implements follows from what its body does:

- `FnOnce` only, if it moves out of what it owns,
- `FnMut`, if it changes what it captured,
- `Fn` otherwise.

```rust,error
fn twice<F: Fn() -> i64 + Discard>(f: F) -> i64 with {panic, F::e} { f() + f() }

fn main() {
    let mut n = 0;
    let next = || {
        n = n + 1;
        n
    };
    let _v = twice(next); // error: this closure is only `FnMut`, as it changes `n`
}
```

## Checking a closure's body

The borrow checker checks a closure's body as the function its impl's call
is: it takes the closure by `&` for `Fn`, by `&mut` for `FnMut`, or by value
for `FnOnce`, and what it captured are that parameter's fields. A variable
`k` it borrows is `*(*self).k` in there, and one it owns is `(*self).k`.
So a closure that changes `n` through `&self` would be changing it behind a
`&`, which the borrow checker rejects: a closure's body can't do more than
its kind says, however the kind was worked out.

The lifetime of that `&self` is one that only the call knows. A closure
can't give out anything borrowed through it:

```rust,error
fn main() {
    let mut x: i64 = 0;
    let mut c = || &mut x; // error: this closure returns a reference to what it captured
    let a = c();
    let b = c();
    *a = 1;
    *b = 2;
}
```

Each call would hand out a `&mut x`, and two would be alive at once. Through
a `&`, though, what a reference it holds points to stays put for as long as
that reference says, so `|| &n` can return its `&n` for as long as it
borrows `n` (`closure_return_ref.t`). That's the rule for any reborrow: going
through a `&mut` limits it to that reference's lifetime, and going through a
`&` doesn't (Rust's *supporting prefixes*, `Builder::borrow`).

What the body needs of the closure's lifetimes, and of the lifetimes of the
function it's in, it can't decide, so they go up to that function, as
constraints at the closure, as they did in step 5 for a closure's
signature.

A closure's type is invariant in all its parameters. Its fields could say
how each lifetime varies, but its signature uses them too, the other way
round perhaps: `|| &n` returns what it borrows. A covariant closure type
could be made to promise its result lives for `'static`
(`err_soundness_closure_sig_variance.t`).

## A closure in a closure

A closure's type has a lifetime for each region in its fields' types and in
its signature. A closure's type among those has lifetimes too, and they
count:

```rust,error
use alloc::boxed::Box;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let outer;
    {
        let s = Box::new(41u64);
        let keep = || *s + 1;
        outer = move || keep();
    }
    out.line(&outer())?;
    Ok(())
}
// error: `s` doesn't live long enough
```

`keep` is a `Keep<'a>`, of a field `&'a Box<u64>`. `outer` holds it, so
it's an `Outer<'b>` of a field `Keep<'b>`, and making it puts a `Keep<'a>`
there: `'b` is `'a`, as a closure's type is invariant, and `outer` borrows
`s` for as long as it's used.

The checker makes a closure's type before it knows what the closure
captures, with no lifetimes at all, and each gets as many as its closure
has where types leave the checker for the borrow checker
(`Checker::solution`). The types kept in a closure's own definition didn't
go that way: from 0.8.0 to 0.145.0 the `Keep` in `Outer`'s field had none.
Nothing related `outer` to `s`, and the program above read a box that was
freed. `|| keep()`, which borrows `keep`, was held by that borrow; handed
to a generic function, it stopped `t` at the region that was never
numbered, which is how it was found (the book's chapter 9, where each
thread of a grep was lent the closure that says which lines are wanted).

- **L1. A closure's lifetimes are among its holder's.** Each region in a
  closure's fields' types and its signature is a lifetime parameter of its
  own (`Checker::settle_lifetimes`), and a closure's type there is there
  with all that closure's lifetimes, so each of them is one. What a closure
  it holds borrows, it borrows: making it relates each to the one of the
  closure that goes in, as for any field. What one it takes or gives
  borrows is in its signature, as a reference's lifetime is: `|k| k` gives
  the closure it's given, at the lifetimes it has. In its result, where no
  bound says what it gives, they're lifetimes left out, worked out as the
  others are (docs/06e.1-higher-ranked-closures.md): `|x: &Box<u64>| move
  || **x` gives a closure that borrows for as long as its argument does,
  whatever a call picks. And a region of another closure's result still to
  work out, in the type of a value that closure gave, is a region as any
  other is.
- **L2. No closure's type has itself in it.** By L1 its lifetimes would be
  among its own, and those among them, with no end. So a closure's
  lifetimes are worked out after those of every closure in its fields'
  types and its signature, and after those written in its body, which
  working out its result's lowers (`Checker::lifetime_order`). One written in
  another's body is so by where it is, and a variant used as a function is a
  closure at its name: the `Some` of `|| Some` is all of that one's body, at
  the same place, so which is in which is the order they were met in, and
  each is named by its node and not by its place
  (`tests/t/variant_given.t`). Where
  there's no such order, the closure is refused. `let f = |g| n; f(f)` is
  one, and so is a closure that borrows a variable it's later put in. Rust
  refuses them too (E0644), by the occurs check: its closure types have
  their captures' types in them. T's don't, so it looks.

```rust,error
fn main() with {} {
    let mut slot = None;
    let f = || slot.is_none();
    slot = Some(f);
}
// error: this closure's type would have itself in it: it captures `slot`, of type `Option<{closure}>`
```

- **L3. Each closure's lifetimes have names of their own.** The borrow
  checker checks a closure's body with the lifetimes of the function or
  closure it's written in beside its own, and what the body needs of them
  goes up, to where the closure is made, by their places among them
  (`borrowck::closure`). It finds each by its name, and every closure's
  were named `'_k0`, `'_k1` and so on: of a closure written in another,
  what its body needs of its own was asked of the outer one's of the same
  names, and nothing was asked where it's made. So its lifetimes are named
  for it, with where it's written (`closures::own_lifetime`), and one named
  as a lifetime of where it's written stops `t` (`borrowck::closure_body`).

```rust,error
use alloc::boxed::Box;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let (a, b) = (1u8, 2u8);
    let x = || {
        let _ = (a, b);
        let r;
        {
            let n = Box::new(5i64);
            let get = |_y: &u8| &*n;
            r = get(&0);
        }
        *r
    };
    out.line(&x())?;
    Ok(())
}
// error: `n` doesn't live long enough
```

`get`'s result borrows `n` for as long as `get` does, which its body
needs of its two lifetimes; `x` has two of its own, for `a` and `b`. From
0.8.0 to 0.145.0 that was asked of `x`'s, and `r` outlived `n`: outside
`x`, the same lines were refused. It was found by L1's tests: `|k| move ||
k` gives a closure that holds what it's given, and what that one gives was
related to nothing.

- **L4. A closure's captures are worked out after those they're worked out
  from.** How a closure takes a variable depends on what's asked of types:
  a value that's read is copied if its type is `Copy`, and moved if not; a
  pattern that takes one apart moves it unless it may be thrown away, and
  a closure that owns one that may not is `FnOnce` only; a call gets at
  what it calls by its kind. Of a closure's type each of those is what
  that closure captures, and how. So a closure's captures are worked out
  after those of every closure in a type that's asked one of them, and
  after those of the closures written in its body, whose captures are its
  own (`Checker::settle_captures`); otherwise in the order they're
  written. A closure that takes a struct whole, where a field of it was
  named, waits for every closure in the struct's type too: what's asked of
  the closure later is asked of all it holds.

```rust
use alloc::boxed::Box;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let s = Box::new(41u64);
    let id = |k| k;
    let keep = || *s + 1;
    let same = id(keep);
    out.line(&same())?; // expect: 42
    Ok(())
}
```

`id` copies `k` if `keep` is `Copy`, which it is if what it captures is:
`keep`'s captures come first, though it's written second. To 0.145.1 they
came in the order closures are written, and this stopped `t`, "`{closure}:
core::mem::Copy` asked before the closure's captures were known", as did a
`move` closure of a variable later given a closure, `let f = move ||
slot.is_none(); slot = Some(|| 1u8);`.

It's asked of what a body does something with, and not of each variable it
names: `let low = || pair.0;` asks nothing of `pair.1`, which may then be
given a closure that calls `low`. An order by the types of the variables
named would refuse that, which has always checked.

Where there's no such order, a closure's captures would be worked out from
themselves, and it's refused, as is each that waits for it. What's asked
is asked of the type of something the closure then holds, takes or gives,
so its type would have itself in it, and it's told as L2 tells it, of the
fields it would have were the answer no:

```rust,error
fn main() with {} {
    let mut slot = None;
    let f = move || slot.is_none();
    slot = Some(f);
}
// error: this closure's type would have itself in it: it captures `slot`, of type `Option<{closure}>`
```

Whether `f` takes a copy of `slot` is whether `f` is `Copy`. One case is
refused that has an answer: a closure that moves a field out of a struct
with a field it can't see takes the field alone if the struct is
`Discard`, and that may be whether a closure in the struct's type is,
which holds this one (`err_closure_captures_wait.t`). Taking the field
alone is the one answer that fits there, and finding it would be a search
for a fixed point, for a program nobody has written. And a closure with
no order whose type had none in it would be told "this closure's captures
can't be worked out"; no program found is.

Effects aren't looked into: they're no values, and hold no references. And
when it's all worked out, each closure's type kept in a definition is
checked to have as many regions as its closure has lifetimes
(`Checker::has_its_closures_lifetimes`), which stops `t` rather than let
one through without.

A closure that holds two of another has twice its lifetimes, so ten such
steps make 1,024 of one, and what the borrow checker does with a closure's
lifetimes grows faster than their number: `t check` took 0.7 seconds for a
closure of 256, 7 for one of 1,024 and 169 for one of 4,096. So a closure's
type may have a thousand (`closures::MOST_LIFETIMES`), and one with more is
refused before anything is checked against it. (0.145.0 took such a chain
of 16 steps in 27 seconds, with no lifetimes in its closures' types but the
first's one: something else in it doubles too, which the backlog has.)

## Values that must be used up

A closure is `Discard` if everything it captured is, and `Copy` if
everything is `Copy`: a `&mut` isn't, so a closure holding one isn't either.
Closures have no `#[derive]` to write, as their types can't be named, but
nothing here is hidden: their fields are what the function they're in
captured.

Every `Fn` is `FnOnce` too, and a call that takes a closure that only needs
borrowing drops it after. So a closure that owns a value that isn't
`Discard` is `FnOnce` only, and its body must use the value up, whatever it
does with it:

```rust,error
struct Fd { n: i64 }

fn main() {
    let fd = Fd { n: 3 };
    let c = move || fd.n; // error: `fd` is never used up
    let _v = c();
}
```

Then every closure that implements `FnMut` may be dropped. That's a lemma,
not a supertrait: generic code that drops an `F: FnMut` says `F: Discard`,
as `apply` above does, and could stop saying so if `FnMut` ever got
implementations that aren't closures.

## References to closures

`&F` is `Fn` when `F` is, and `&mut F` is `FnMut` when `F` is, so a closure
can be lent to a function and called again after:

```rust
fn apply<F: Fn(i64) -> i64>(f: &F, x: i64) -> i64 with F::e { f(x) }

fn main(os: std::Os) -> Result<(), std::io::Error> with panic {
    let mut out = os.stdout;
    let k = 3;
    let add = |x| x + k;
    out.line(&(apply(&add, 1) + apply(&add, 2)))?; // expect: 9
    Result::Ok(())
}
```

`f(x)` on a `&F` calls `F` through it, as a method call would look through a
reference to its receiver.

## Running it

`lift` writes each call of what isn't a function as a call through a
borrow, as the borrow checker sees it: `inc()` for an `FnMut` `inc` is
`(&mut inc)()`, which, now that `&mut F` is `FnMut`, is a T program too
(`t mono` showed it; since step 32 it's the MIR's call of its receiver,
`(move _3)()` with `_3 = &mut _1`, docs/32-mir.md). The interpreter keeps a closure as its code and its
fields, and in its body, binds each captured variable to where it is: the
variable a field points to, or the field (`Interp::call_closure`). So
reading a dangling one would be caught as any dangling reference is.

Monomorphisation used to check its output again, to find closures escaping
through generic code. Closure types say what they borrow wherever they go,
so there's nothing left to find, and it no longer does. A copy of a generic
function can't go wrong where the function didn't.

### What a copy's closure holds

What a closure captured, takes and gives is worked out where it's written,
so its types may be any that code there has: `I::Item`, of a type parameter
`I`; an opaque type, `impl Fn(i64) -> i64`; or `[u8; N]`, whose length is a
const. In a copy each of those is another type, or a number, as the types of
its variables are, and so a closure's fields are read through the same
(`Cx::closure_fields` and `closure_sig` in `src/mono.rs`), and so are they
where it's asked whether the closure is `Discard` or `Copy`
(`traits::implements_at`).

```rust
fn show<I: Iterator + Discard>(mut it: I) -> bool where I::Item: Ord + Discard {
    match (it.next(), it.next()) {
        (Some(x), Some(y)) => {
            let less = move |z: &I::Item| x < *z;
            less(&y)
        },
        _ => false,
    }
}
```

Until 0.154.1 they weren't, and a function like `show` checked and couldn't
be built. The interpreter ran some, as a value there is the same whatever its
type is said to be, and stopped at others, a drop or a copy of what "isn't
`Discard`". No test had a closure capture such a value. Now a generated
family has: `tests/generated/captured_types.rs`.

## Design decisions worth noticing

- **The `Fn` traits are built in.** T's traits have no type parameters, so
  `Fn(i64) -> i64` can't be a trait applied to `i64`; instead, the signature
  is an equality bound on an associated type only these bounds can name.
  Nothing else can implement them, so there's no coherence question.
- **Capture by the least that works.** As in Rust, so closures borrow by
  default and `move` is the exception.
- **Whole variables, not paths.** Capturing `p.x` rather than `p` would
  accept more programs, and can be done later without breaking any. Done
  in 0.91.0 (docs/76-widths-and-captures.md), but for the order things
  are dropped in, which it changes.
- **Function types stay.** Every closure has a type of its own (since
  0.52.0), and functions keep their function types: a function type is
  still a code address, and a closure capturing nothing still fits in one,
  when one is wanted. Giving each function a type of its own too, as Rust
  does, would let generic code call it directly; it can come later.
- **Invariant closure types.** Simple, and sound whatever the signature
  does; it rejects little in practice, as a closure's type is never written.
- **No supertrait `FnMut: Discard`.** Adding it later breaks nothing, and
  removing it would.

## Deliberately missing (coming later)

| Missing | Why it's missing | Step |
|---|---|---|
| returning closures, `-> impl Fn(i64) -> i64` | existential types, and which lifetimes they capture | 6c.1 |
| a closure's type generic over lifetimes, `\|x: &i64\| -> &i64 { x }` called at two | higher-ranked closure types | 6e.1 |
| `dyn Fn(i64) -> i64` | no trait objects | — |
| `Box<F>` callable | only useful with `dyn` | — |
| capturing fields, `p.x`, not `p` | path rules; relaxes compatibly | 76 |
| the result of `F` as `F::Output` | the bound always says it | — |
| implementing `Fn` for a struct | needs a call method taking any arguments | — |

## Exercises

1. Write the struct and the function that `|y| x + y` turns into, for
   `x: i64` captured by `&`. Then for `move |y| x + y`.
2. Why must a closure that changes a captured `n` be called through `&mut`?
   Write the program that would go wrong if `Fn` closures could change
   what they capture.
3. Make the closure type covariant in the lifetimes of its fields only, and
   run `err_soundness_closure_sig_variance.t`. What happens, and why?
4. `|| &mut x` is rejected, but `|| &x` isn't. Which part of
   `Builder::borrow` makes the difference?
5. A closure owning a linear value is only `FnOnce`. Suppose it were `Fn`
   instead, and never `Discard`. What could a program do with it? What
   couldn't it?
6. Capturing by path: change `uses_in` to capture `p.x` rather than `p`
   for `|| p.x`. Which programs does it accept that weren't? What should
   `|| (*r).x` capture, for `r: &mut P`?
7. Rust's closures are `Copy` when their captures are, as here. Write a
   program where that matters.

## Reading

- *The Rust Reference*, the chapters on closure expressions and closure
  types.
- RFC 114 (unboxed closures), RFC 2132 (`Copy` and `Clone` for closures),
  and RFC 2229 (capturing paths, not variables).
- Andrew Appel, *Compiling with Continuations*, chapter 10: closure
  conversion.
- The rustc dev guide, *Closure capture inference* and *Region inference*
  (closure region requirements).
