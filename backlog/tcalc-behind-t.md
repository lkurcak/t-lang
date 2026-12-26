[← Backlog](../BACKLOG.md)

# tcalc behind T

Found by the review of tcalc, 18 Dec 2026, with t 0.143.0, and looked at again on 26 Dec, with
0.152.0.

## The README

- "`parser.t` | recursive descent into a syntax tree of enums and `Box`es": the nodes have been
  in an `Arena` since 0.36.0 (FRICTION.md's "A box for each node").
- "`cargo install t-lang --version 0.32.0`" installs a `t` that can't run tcalc, which needs
  0.140.0, as the line above it says. crates.io has 0.152.0.
- "The tokenizer and parser say `with panic`": nothing in tcalc says a `with` since 0.37.0, and
  theirs is inferred.

## `CLAUDE.md`

Its "What T is" describes T as it was in October:

- "`t` is an interpreter for now": `t main.t` has compiled through C since 0.60.0, and
  `--interp` interprets.
- "There's no `std` yet": tcalc's `main` takes a `std::Os`.
- The step docs "from `01-stlc.md` to `14-packages.md`": they run to step 144 now, beside
  `docs/reference.md`.
- Its commands leave out `t test`, `t build` and `t run`.
- T is "at `~/repos/tooling/t-lang`": there's no `~/repos/tooling` on the server, and the owner's
  notes put every repo at `~/repos/<repo>`, on the PC too. `tests/t`'s "more than a thousand small
  programs" are 3,366.
- "`git` over ssh doesn't work in Claude's shell, so push and fetch over https with `gh auth
  setup-git`": git goes over https by itself since the owner's settings say so.

The plan's "Expect missing tuples, `Clone`, `?`, hash maps, a test command, a manifest and
dependencies" and "Don't design manifests, dependencies or `t test` here": T has all of them now.
The plan is history, and can say so or go. "What T is" can point at t-lang's README and
`docs/reference.md`, rather than list what goes stale.

## FRICTION.md

- "Written against `t` 0.26.0", at the top: its entries run to 0.140.0.
- "No formatting, and `print_str` prints whole lines" says no fix, where the entries beside it
  do. T has had `core::fmt`, with `Display` and `put`, since 0.31.0 (step 18, whose doc names
  tcalc's own integer to text), and `f".."` since 0.59.0 (step 43.1).
- "Every `String` must be freed by hand — by design" is undone by the entry two above it
  (destructors, 0.33.0), and says the tree holds `Box`es.
- "`Box::new` is `with {alloc, panic}` — by design": the parser has made no `Box` since 0.36.0,
  and `Arena::alloc` says `with alloc` alone. The parser's `panic` is the tokenizer's `expect`,
  which the entry before says.
- "No pattern guards — by design": T has had guards since 0.137.0 (step 129).
- "labelled", where the owner writes American. It's the fourth T repo the reviews found British
  spelling in, after t-maze, t-life and t-nonograms, whose items ask for a forge check already.

## The code that "No formatting" describes

`report` and `push_tok` in `main.t` build each message a `push` at a time, and `answer` writes a
number with `put(..).unwrap()`, of a `Result<(), !>`. Tried in a copy: `Display` for `What`, in
`error.t`, and for `Tok`, in `lexer.t`, each a `match` of ``w.put(&f"unknown variable `{name}`")``
and the like, with `answer` and `report` as `f"{name} = {v}"` and `f"^ {e.what}"`. `tests/run.sh`
passes with the same transcript. `main.t` goes from 195 lines to 149 (the three files from 330 to
315) and imports no variant of `Tok`, and what each error says is beside it, in `error.t`. That's
the entry's fix, and what it cost.

## The evaluator and the tokenizer

Tried on 26 Dec in a copy whose `tests/run.sh` passes with the same transcript: `eval.t` goes from
93 lines to 82, and `lexer.t` from 113 to 91.

- `eval` turns a `None` into an error by hand three times, where `Option` has `ok_or`:
  `checked_neg(eval(e, env)?).ok_or(Error { what: What::Overflow, at: *at })`. `Env::get` is
  `self.vars.get(name).copied()`.
- `eval` matches `op` twice, once for what a `None` would mean. An arm with a guard, `Op::Div |
  Op::Rem if r == 0`, that returns `DivByZero` before the others leaves one `match`, and any other
  `None` is an overflow.
- `Lexer::number` multiplies and adds its digits by hand, 26 lines, where `str`'s `parse` reads an
  `i64`: they're all digits, so its only error is an overflow.
- `skip_spaces`, `number` and `name` each loop over characters of a kind. One `skip_while(wanted:
  fn(char) -> bool)` that gives the text it skipped does for all three, and leaves one `expect` in
  the tokenizer of two, in `skip`. That one stays: the text before a byte is an `Option` still, as
  FRICTION.md's "Positions in a line need `with panic`" says.

## Smaller

- `answer`'s doc says "as `calc` writes it", but `calc` is gone.
- `.gitignore` lists `tests/actual.txt`, which nothing has written since the transcript came
  (tcalc#145), as in t-libs and t-nonograms (their docs items).
