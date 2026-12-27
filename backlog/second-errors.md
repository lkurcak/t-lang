[← Backlog](../BACKLOG.md)

# One mistake, two errors, in the editor

Found by the review of T of 27 Dec 2026, on 0.152.4.

`t check` stops at the first syntax error. `t lsp` goes on to the next item, to say what's wrong there
too (`recover_item`, `src/parser.rs`). It takes the first `}` that closes for the end of the item with
the mistake, and in a header that can be the end of a refinement or of a set of effects. Then the rest
of the item is another error, at code that's right:

```text
fn f(n: u64) ends with {} {}
                  ^ a function's effects, `with ..`, come before its `ends`
                          ^ expected `fn`, `const`, `static`, `struct`, `enum`, `type`, `trait` or
                            `impl`, found `{`
```

A `;` ends an item the same way, so a body whose `{` is missing gives such an error for each of its
statements after an `if` or a `match`.

One token in five was left out of a third of `tests/t`'s programs that check, one at a time:

| | not a program any more | more than one error |
|---|---|---|
| any token | 14,185 | 1,394 |
| of those, one in an item's header | 3,972 | 745 |
| with the patch, any token | 14,185 | 104 |
| with the patch, in a header | 3,972 | 52 |

## What was tried

[The patch](second-errors/recover.patch) goes on past a `}` or a `;` to where an item can start, `const`
and `static` too, which it didn't know. The outline keeps as much as before: 112,098 items over all
those programs, where it was 112,178. Its test has five such mistakes, each before an item with a
mistake of its own that's still said, and fails without the fix.

Of the 104 left, 40 are a method's `self` where the `{` of its `impl` is missing.

It changes what `t lsp` shows, so it's a release. t-fmt's parser has no recovery, so there's nothing to
port.
