[← Backlog](../BACKLOG.md)

# t-fmt behind T

Found by the review of t-fmt, 18 Dec 2026, with t 0.143.0.

t-fmt was written against t 0.107.3 (25 and 26 Nov). Since then, t-fmt#2, #8, #41, #42, #44 and
#48 took up what T added for its friction log's entries. Two older workarounds stayed, and so did
a few of the log's lines. Every change below was tried in a copy.

## Indexing the checker proves now

`text::item` and `text::byte` give value `i` of a `List` or a slice, and panic if there's none,
"where the checker can't prove the index is in range". The port calls them 64 times. Tried one at
a time, 45 check as plain indexing, `&l[i]` and `b[i]`. All 45 at once check too, with `item`
then unused in `lexer.t` and `doc.t`. Built, that copy prints the same as t-fmt does, byte for
byte, on all 3515 of t-lang's files.

| File | Checks as indexing | Doesn't |
| --- | --- | --- |
| `lexer.t` | 25 | 8: lines 296, 346, 371, 497, 525, 541, 607 and 1128 |
| `pretty/doc.t` | all 7 | none |
| `pretty/trivia.t` | 8 | 7: lines 95, 162, 194, 206, 259, 319 and 320 |
| `pretty/exprs.t` | 5 | 3: lines 598 (twice) and 600, a closure's index into `args` and `docs` |
| `pretty.t` | none | 1: line 36, `ROOT` of `program.mods` |

For each of the 19 the checker doesn't prove, the session decides whether a refinement or a `for`
would prove it, or whether it stays. One that should be proved is a minimal repro for t-fmt's
FRICTION.md. `text::sub`'s 34 calls, which cut a `str` where characters start, weren't tried.

## Guards, where the parser matches on tuples

Four `match`es in `parser/items.t` take a tuple, where t-lang's Rust has a guard. They're in
`use_tree`, `(p.peek(), path.is_empty())`, in `function`'s body, `(p.peek(), bodiless,
intrinsic)`, and in `generic_param`, `(p.peek(), word)`, and its bounds, `(p.peek(), lifetime)`.
FRICTION.md calls the bounds' one cryptic, `(Tok::Ident(_), false) | (Tok::Crate, false) |
(Tok::Super, false)`. T has had guards since 0.137.0 (step 129). t-fmt#48 ported them to the
parser and the printer, and used one in the printer, but it left these four as they were. The
`(p.peek(), p.peek2())` matches are what the Rust does too, and stay.

## What FRICTION.md and `main.t` say that's no longer so

- **"No match guards (by design, known)"** has no note that 0.137.0 brought them.
- **The printer's "Generic `list` with two closures"** shows `list<effect e, effect f, ..>`.
  Since 0.112.0 (t-fmt#8), `list` names no effect parameter. The parser's entry on the same
  change has its fix noted; this one doesn't.
- **The parser's "Keywords as names"** names `loop_invariant`, `one_effect` and `sealed_at`, gone
  since 0.133.0 (t-fmt#41). The printer's entry has that fix noted; this one doesn't.
- **"Known (PORTING.md lists them)"** and **"Known from PORTING.md"**: no `PORTING.md` is in
  t-fmt or t-lang, or in their history. It was the porting session's.
- **`main.t`'s `--tokens` and `--parse`** print things "as the oracle prints them: for comparing
  the two". The oracle was the porting session's too. Nothing runs either mode, though both still
  work. Either say what they're for, or drop them, with `dump` and the README's two lines. If
  `t-fmt-errors.md`'s test compares errors, `--parse` may be what it runs.
- **The README's "about 9,600 lines of T"** is 10,084 now.
