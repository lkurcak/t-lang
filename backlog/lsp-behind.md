[← Backlog](../BACKLOG.md)

# `t lsp` falls behind who types, and one crash ends it

Found by the review of T of 27 Dec 2026, on 0.152.0.

## Behind

The server takes one message at a time (`run`, `src/lsp.rs`) and checks the whole program for each
change, one typed over since too. A change comes with each key. On t-fmt's `main.t`, whose check takes
0.9 s here, with 20 changes in 1.9 s, as in typing a line:

| | last change checked after | versions checked |
|---|---|---|
| today | 17.4 s | 20 |
| with the patch | 1.0 s | 3 |

Until then the errors shown are of text that's gone, and a hover or a completion waits as long. A
small program doesn't show it: it's the check's time times the keys.

[`lsp.patch`](lsp-behind/lsp.patch), tried: `latest` reads on past a change while the next message
is a change of the same file, and only the last is checked. All 66 tests of `tests/lsp.rs` pass. An
editor that asks something after every key, as for completions, still has each checked: a request
between two changes needs the text it was asked of. The next step would be to give up a check that's
been typed over. Add a test: 20 changes at once, and fewer than 20 versions published.

## Ended by one crash

Nothing in `src/lsp.rs` catches a panic, so a program that crashes the checker ends the server, and
with it the help for every other open file. Editors start it again a few times, on the same text,
and stop. Tried with the crash of `by` that's under Later: `t lsp` exits with 101 as the line is
typed. Not tried: a `catch_unwind` round what each message does, which says at the top of the file
that the checker crashed, and goes on. It doesn't catch a stack that overflows.
