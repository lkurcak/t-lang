[← Backlog](../BACKLOG.md)

# t-fmt's syntax errors

Found by the review of t-fmt, 18 Dec 2026, with t 0.143.0. The review of 26 Dec, with 0.152.0,
added what came since, and what 48,000 broken copies of t-lang's files found.

t-fmt's README says its parser has "the same messages and spans as t-lang's", but `tests/run.sh`
doesn't hold it to that. Where `t fmt` fails on a file, the test passes if t-fmt prints anything
that starts with `error `.

The review compared them by hand: `t fmt`'s message and its `--> file:line:column`, against
t-fmt's message and its byte offset turned into a line and column. Of the 130 files of t-lang
0.143.0 that don't parse, 125 agree. Five give a different message. Each comes from a message
that t-lang changed in a step that t-fmt then ported, t-fmt#2 and #3, the day after the port.
Neither pull request brought the new message:

- **A keyword where a name goes.** Since step 100 (0.108.0), where t-lang's `Parser::unexpected`
  wants a name or a pattern and finds a keyword, it says "`match` is a keyword, so it can't be a
  name". t-fmt still says "expected a name, found `match`" (`tests/t/err_keyword_as_fn_name.t`)
  and "expected a pattern, found `type`" (`err_keyword_as_name.t`). t-fmt's FRICTION.md quotes
  the new message, as the fix of its entry.
- **What a hole in a format string can say.** Since step 101 (0.109.0), the message lists floats'
  `:.3`: "`:.3`, for a float with 3 digits after its point", and "`?`, `x` or `.3` after".
  t-fmt's `SPEC_HELP` in `lexer.t` lists neither (`err_fmt_hex_spec.t`, `err_fstring_options.t`,
  `err_fstring_width_and_zeros.t`). It lexes `:.3` itself, as t-lang does.

On 0.152.0, 141 of t-lang's files don't parse, and six differ: those five, and one of `ends`'s,
which t-fmt#65 ported on 24 Dec:

- **`ends` of a trait's method with no body**, `fn f() ends;`: t-lang points at the `ends`, and
  t-fmt at the `;` (`err_ends_trait_method.t`).

Four more are in no file of t-lang's. Reading found the first, and the broken copies, each with a
word or two taken out, put in, swapped or doubled, found the rest. In all the others the errors are
the same, message and place:

- **`fn f(n: u8) ends by n with panic {}`**: t-lang says that the effects come before `ends`. t-fmt
  says so only of `ends` alone, and here "expected `{`, found `with`" (`ends` in `parser/items.t`).
- **A float where it can't be**: t-lang says "found `1.5`", and t-fmt "found a float literal", as
  its token doesn't keep the text (`describe` in `lexer.t`).
- **`-1.5` as a pattern**: t-lang says why a float can't be one, as t-fmt does of `1.5`. Of `-1.5`,
  t-fmt says "expected an integer" (`pat_int` in `parser/patterns.t`).
- **A character that's written escaped**, as `'\u{d7ff}'`: t-fmt's message has the character itself.

## To do

1. Port the messages above.
2. Make `tests/run.sh` compare the error itself: its message, and where it is as a line and
   column. The simplest may be for t-fmt to print the place as `t fmt` does,
   `syntax error: <message>`, then ` --> <path>:<line>:<column>`. The README's
   `error <start>..<end>` would change with it.
3. While there: the test compares two `$(..)`s, which drop the newlines at the end of both, so a
   difference there goes unseen. `cmp` sees it, as in the test's check of t-fmt's own files.
   Compared byte for byte, no file differs today.
