[← Backlog](../BACKLOG.md)

# Programs that stop `t check`

Found by the review of T of 27 Dec 2026, on 0.152.4, by [mutants made of tokens](mutants-in-process.md).
Each of these is a panic with a backtrace where an error belongs, or, of the first, where nothing does:

| | what `t check` says | since |
|---|---|---|
| `match p { (1 \| (2 \| 3), true) => .. }` | "expanded and made plain", `src/exhaust.rs:825` | 0.74.0 |
| `for x in f {}`, `f?` or `(0..3).chain(f)`, of a closure `f` | "asked before the closure's captures were known", `src/traits.rs:1213` | after 0.85.0, by 0.90.0 |
| `2.0(x)`, a `*` left out | "fresh variables fit anything", `src/check/expr.rs:1539` | 0.139.0 or before |
| `\|\| &None`, never called | "relating `_` to `_`", `src/borrowck/regions.rs:762` | 0.75.0 or before |
| `\|\| \|\| f(&n)?;`, where the `?` has no `Result` to return | "relating `Result<!, ()>` to `<() as core::ops::Try>::Residual`", the same line | after 0.139.0 |

The first is a right program. `t fmt` refuses it too, as "a bug in `t fmt`". The second is what a `()`
left out gives: `for x in items {}`, where `items` is a closure that gives an array.

`t lsp` catches a crash since 0.152.4 and says so at the top of the file, so there it hides every other
error of the program.

## What was tried

[The patch](checker-crashes/crashes.patch) has the first three, with their tests, each of which fails
without it:

- The parser takes alternatives in parentheses among others as more of them: `1 | (2 | 3)` is
  `1 | 2 | 3`. A comment in `src/exhaust.rs` says it does so already. t-fmt's parser prints it so.
- Whether a closure is an `Iterator` doesn't wait for its captures: they only decide whether it's
  `Discard`, `Copy`, `Send`, `Sync` or an `Fn`. So it's asked at once, and what's said is what's said of
  any other type: "`{closure}` can't be iterated: it isn't an iterator, nor `IntoIterator`".
- A literal with a point is no function, as one without isn't already.

The last two are left. The checker works out what closures give back (`settle_closures`, called in
`src/check/unify.rs`) before it says which types nothing decided, or that a bound doesn't hold, and the
first asks the borrow checker, which wants a program with neither mistake. The same order has `|| Ok`,
never called, told that "this closure's type would have itself in it".

It changes what `t` takes and says, so it's a release.
