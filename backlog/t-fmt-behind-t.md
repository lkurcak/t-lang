[← Backlog](../BACKLOG.md)

# t-fmt behind T

Found by the review of t-fmt, 18 Dec 2026, with t 0.143.0. The review of 26 Dec tried the indexing
again on 0.152.0, and added the loops.

t-fmt was written against t 0.107.3 (25 and 26 Nov). Since then, t-fmt#2, #8, #41, #42, #44 and
#48 took up what T added for its friction log's entries. Two older workarounds stayed, and so did
a few of the log's lines. Every change below was tried in a copy.

## Indexing the checker proves now

`text::item` and `text::byte` give value `i` of a `List` or a slice, and panic if there's none,
"where the checker can't prove the index is in range". The port calls them 76 times. Tried one at
a time on 0.152.0, 51 check as plain indexing, `&l[i]` and `b[i]`. On 0.143.0, all those outside the
parser checked at once too, and that copy printed the same as t-fmt, byte for byte, on all of
t-lang's files.

| File | Checks as indexing | Doesn't |
| --- | --- | --- |
| `lexer.t` | 25 | 8: lines 299, 349, 374, 501, 529, 545, 611 and 1132 |
| `pretty/doc.t` | all 7 | none |
| `pretty/trivia.t` | 7 | 5: lines 96, 163, 195, 207 and 260 |
| `pretty/exprs.t` | 5 | 3: lines 600 (twice) and 602, a closure's index into `args` and `docs` |
| `pretty.t` | none | 1: line 36, `ROOT` of `program.mods` |
| `parser.t` | 1 | 4: lines 120, 211, 233 and 552 |
| `parser/patterns.t` | 5 | 3: lines 488, 492 and 493, in `snake` |
| `parser/types.t` | 1 | none |
| `parser/exprs.t` | none | 1: line 781 |

The loops, below, first: a `for` over the values needs no index, and takes nine of these calls away.
For each of the 25 the checker doesn't prove, the session decides whether a refinement or a `for`
would prove it, or whether it stays. One that should be proved is a minimal repro for t-fmt's
FRICTION.md. `text::sub`'s 34 calls, which cut a `str` where characters start, weren't tried.

## Loops that count by hand

Tried in a copy on 0.152.0, 31 loops of the printer's are `for`s:

- 22 that keep an `i` beside a `for`: `enumerate`. A lint could find these, an item of its own in
  the backlog.
- 5 that go down a list from its end, four of them in `pretty/doc.t`: `for d in docs.iter().rev()`.
- `chain`'s and `arm_guard`'s `while i < c.conds.len()`, `render`'s indent, and `call_args`'s
  `indexes`, which is `(0..args.len()).collect()`.

Two `if c.conds.len() == 1`s with an `if let` inside are slice patterns, as in t-lang's:
`if let [Cond::Let(l)] = c.conds.as_slice()`. The copy is 69 lines shorter, checks with
`--deny-warnings`, is as `t fmt` leaves it, and prints the same as t-fmt on t-lang's files and
35,000 changed copies of them. The lexer's loops, which move an `i` by more than one, stay.

## What nothing reads

- `written` in `parser/exprs.t` marks each `x[i]` that's assigned to or borrowed `&mut`, in a `bool`
  of `ExprKind::Index` that nothing here reads. `ast.t` says that what only the checker needs is
  left out. Without them, a copy checks and prints the same.
- The doc comment of `let_cond` in `pretty/exprs.t` is above `chain`'s, so `chain` has two and
  `let_cond` none.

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
- **The README's "about 9,600 lines of T from about 8,000 of Rust"** is 10,224 from 9,100 now, and
  the corpus that `CLAUDE.md` and `tests/run.sh` call "about 3000" files is 3,661.
