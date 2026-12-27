[← Backlog](../BACKLOG.md)

# Walks over a type that forget tuples or arrays

Found by the review of T of 27 Dec 2026, on 0.152.0. Five functions that go through what a type or a
pattern holds end in `_ => false`, or `None`, or nothing, and a kind they don't name is answered for
without a word. One of them lets safe code read freed memory.

| function | forgets | what comes of it |
|---|---|---|
| `reaches_own_discard`, `src/borrowck/moves.rs` | arrays | **a use after free in safe code** |
| `contains`, `src/check/adts.rs` | both | `t` overflows its stack |
| `Checker::holds`, `src/check/traits/termination.rs` | both | the same, by an associated type |
| `regions_at`, `src/traits.rs` | both | `t` panics: "region `Erased` wasn't numbered" |
| `consumes`, `src/borrowck/build.rs` | a tuple's pattern | right code is refused, or a `discard` runs that shouldn't |

## The use after free

```rust
struct Peek<'a> { r: &'a i64, out: &'a mut std::io::Stdout }

impl<'a> Discard for Peek<'a> {
    fn discard(self) {
        let _ = self.out.line(self.r);
    }
}

fn main(os: std::Os) {
    let mut out = os.stdout;
    let _p;
    {
        let x = 5;
        _p = [Peek { r: &x, out: &mut out }];
    }
}
```

`t check` says nothing. Without the `[` and `]` it's `err_soundness_discard_dangling.t`, "`x` doesn't
live long enough". A drop uses what its value borrows if its type may reach a `discard` of its own
(lemma D1 of `docs/20-destructors.md`), and of an array the answer was no. The interpreter says "a
reference to memory that was freed", and with a `List` in place of `x`, AddressSanitizer says
heap-use-after-free of the program compiled. 0.35.0, the first release with arrays, does it too.

Lemma D1's list, below it, of the types that may reach a `discard` names neither tuples nor arrays:
say both there.

## The others

- `struct A { x: (u8, A) }` or `enum Tree { Leaf, Node([Tree; 2]) }`, a first try at a tree: "thread
  'main' has overflowed its stack", with no line, and `t lsp` ends with it. `A { x: A }` is told to
  "hold it through a pointer, like `Box<A>`".
- `impl Tr for u8 { type Out = (u8, Option<S<u8>>); }`, where `S<T>` holds a `T::Out`: the same, once
  the program has an `S<u8>`.
- `impl<'a> Keep for (&'a i64, u8) { type Out = &'a i64; .. }`, or for `[&'a i64; 2]`: any call whose
  result is that `Out` stops `t` with a panic. For `Option<&'a i64>` it's fine.
- `(Ticket { n: _ }, 0) | (Ticket { n: _ }, 1) => {}`, of a `Ticket` that isn't `Discard`: "isn't used
  up on every path", though each side takes it apart. Of a type with a `discard` of its own, in its
  module, the `discard` runs; with a struct in place of the tuple, or without the `|`, it doesn't.

## Tried

[`kinds.patch`](forgotten-kinds/kinds.patch): the five arms, 18 lines, and seven programs for
`tests/t`, each of which fails without its arm. All the tests pass with it, the generated families
too, and t-fmt, t-chess, t-grep, tcalc, t-life, t-maze, t-metal, t-mnist and t-nonograms check as
before. It wants a release of its own.

Then keep it from coming back. In these five, and in `frozen` (`src/types.rs`) and
`drop_changes_seen` (`src/check/refine/targs.rs`), which were read and are right, write out the
kinds that `_` stands for, as `vary` in `src/borrowck/regions.rs` does: a new kind of type is then an
error of rustc's in each. Arrays came in step 22 and tuples in step 58, and both missed some.

Nine other rules were each tried on a value alone, in a tuple, in an array, in an `Option` and in an
array in a tuple, and answered alike: what's thrown away or written over, moves, statics, consts,
`Send`, `==`, and lifetimes, in a `Cell` too. A family that does so for every rule would have found
these: "Where the type is", in `CLAUDE.md`'s "Testing a new rule", names a tuple but no array.