[← Backlog](../BACKLOG.md)

# Comments `t fmt` moves, or can't keep

Found by the review of t-fmt, 26 Dec 2026, with t 0.152.0. The bugs are in `src/pretty.rs`, and
t-fmt has them too, ported.

`docs/fmt.md` says a comment in a place the printer never asks about "moves, but it's kept". The
review put one comment between two tokens of a file that's formatted already, 24,000 times over
t-lang's `.t` files. `t fmt` refused 376 of them as "a bug in `t fmt`", and formatting 245 of the
rest twice gave something else than once. No program in `tests/t` has a comment in these places,
so no test sees it.

## A comment in a type moves out of it, in silence

In a struct or enum with a refined field or variant, a comment before the `}` ends up after it,
above whatever comes next:

```text
struct S {                                struct S { lo: u8, hi: { h: u8 | h > 3 } }
    lo: u8,                               // Not kept: the width.
    hi: { h: u8 | h > 3 },          →     fn main() {}
    // Not kept: the width.
}
fn main() {}
```

The printer looks for the type's `}` as the first one after its name, which is the refinement's.
If it's a `///` that's there, `t fmt` refuses the file. And a comment after the `}` or the `;`, on
the same line, goes to a line of its own:

- `struct S { a: { h: u8 | h > 3 }, b: u8 } // about S`;
- every alias's, `type A = u8; // bytes`, as it has no `}` at all.

**The fix:** the tree knows where a type ends (`span`, "from the `struct` to the `}`"). Use it in
the three places that search: `Item::Type` in `items`, `close` in `type_decl`, and `Stmt::Type` in
`block`. In t-fmt, they're `items` and `type_decl` in `pretty/items.t`, and `stmt_span` in
`pretty/exprs.t`.

## A comment in a result's type is refused

```text
fn div(a: u8, b: u8) -> Result<
    u8, // the quotient
    (), // where b is 0
> { .. }
```

"The output has different comments", and in other places in the type, "the output doesn't parse".
`signature` adds the result to the parameters' group and keeps the group's `hard` as it was, so the
group prints flat, with the comment in the middle of the line.

**The fix:** `hard: hard || ret.hard()`. The parameters then break too, one to a line.

## A comment in an empty `mod` is refused

`mod m { // nothing yet`, then `}`: "the output has different comments". `mod_decl` takes the
comment after the `{`, finds nothing left before the `}`, and gives `{}`. t-fmt, which doesn't check
its output, drops the comment without a word.

**The fix:** ask `comments_before(close)` before `trailing(open + 1)`, as `methods` does.

## Tried

All three, in a copy of each repo. The two still print the same. Of the 24,000, none that's a
program is refused, and two change when formatted twice, both with a comment inside
`#[intrinsic]`'s brackets. t-lang's 3,669 files and the other T repos' 127 come out as before, and
`tests/fmt.rs` passes.

## To do

1. The three fixes, in t-lang and, once it's released, in t-fmt.
2. A test in `tests/fmt.rs` that puts a comment between two tokens of each program in `tests/t`, and
   checks it's formatted, and the same the second time.
3. A program in `tests/t` with these comments: t-fmt's `tests/run.sh` compares only t-lang's files.
