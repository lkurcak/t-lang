# Backlog

## Now

## Later

- [A closure over a value of an `impl` type can't be built](backlog/closures-over-impl.md): `let h =
  halver(); let twice = move |x: i64| h(h(x));` checks and runs in the interpreter, and `t build` stops,
  "no C type for `impl ..`", as `t run` does, since 0.60.0 or before. A patch, with its test.
- [Programs that stop `t check`](backlog/checker-crashes.md), with a backtrace: `1 | (2 | 3)` in a
  pattern, which is right, `for x in f {}` of a closure `f`, `2.0(x)`, `|| &None`, and `|| || f(&n)?;`.
  A patch for the first three, with its tests.
- A `&&&T` isn't used as a `&&T`, "expected `&&str`, found `&&&str`", nor a `&&Box<T>`, where a `&T` is
  got from any of them: `coerce` (`src/check/expr.rs`) stops at the first that's a reference to a
  reference, whatever that's to. It could go on where what's behind them differs. Not tried.
- [`t build` writes the program over its source](backlog/build-over-source.md), and says nothing: of
  `t build script`, with no `.t`, or an `-o` that names a module. A patch has it refuse, with its test.
- [Mutants by tokens, checked in one process](backlog/mutants-in-process.md): 60,000 in 23 seconds, where
  `scripts/mutants.py` checks 2,600 a minute. They found the first two above. Both files are there,
  to go in `scripts/` and `examples/`, and in what each retrospective runs.
- An index that comes out of a list isn't proved, and the message doesn't say where it could be. At
  `tiles[index]` after `while let Some(index) = pending.pop()`, `t check` says `index < tiles.len()` is
  what's needed, but not that `index` is an element of `pending`, a `List<usize>`, whose type can say
  it: `List<{ i: usize | i < tiles.len() }>` checks. The same for `for pick in picks`. t-aoc26 read
  such an index by `.get(index)` 30 times instead. A note, where the value's type is a type argument
  with no refinement. Not tried.
- [Thirty lookups in t-aoc26 that can't fail](backlog/t-aoc26-indices.md): those of days 9 and 10,
  each with an error that would blame the input. FRICTION.md doesn't have them, nor any Day 9. A patch
  has the types say it, with the entry: the same answers on 12,000 random inputs.
- [`t lsp`'s copies of the libraries, new for each server](backlog/library-copies.md): an editor that
  opens `list.t` again after a restart is shown an error in `arena.t`, as the next server takes the
  last one's copies for a package of the user's. And they're never removed: 780 KB a start, 5.1 GB in
  the runner's `/tmp`. In `t`'s cache instead, by their hash: a patch, with its test. It also has
  `t run` leave nothing behind on Ctrl-C.
- [One mistake, two errors, in the editor](backlog/second-errors.md): after a syntax error in an item's
  header, `t lsp` often says "expected `fn`, `const`, .." of the `{` after it, which is right. So for
  one in five of the tokens left out of a header, and one in a hundred with a patch, with its test.
- Light: `cargo install t-lang` downloads the whole repo, 4,337 files, 3,862 of them tests, and the
  backlog. An `include` in `Cargo.toml` of `src`, `core`, `alloc`, `std`, `build.rs`, the grammar's
  `src/parser.c`, `src/tree_sitter` and `queries`, the README, the changelog and the licenses makes it
  166 files, 1.6 MB for 3.8: tried, and it builds, runs a program and installs the grammar. That a
  published crate leaves its tests and backlog out could be a check of forge's.
- Light: [The editors behind T](backlog/editor-colors.md): `f64`, `char` and `str` are colored as a
  user's types, `swap` and `replace` as built in, and a refinement's `|` not at all. A patch, with its
  test. And over half of t-lang.nvim's `parser.lua` is for a `t` older than 0.24.0.
- `t lsp` finishes a check that's been typed over, so what's typed last waits for that one and its own,
  up to 1.8 s in t-fmt's `main.t`. Since 0.152.4 a crash is caught round each check (`caught`,
  `src/lsp.rs`), so one could be given up the same way: before each body, ask whether a change is
  waiting, and unwind if so. Not tried.
- A `match` arm that ends in `}` with no comma, before one whose pattern starts with `(`, `[`, `&` or
  `-`, is a syntax error in the next, "expected `,` or `}`, found `=>`", as the `{}` is read on:
  `{}(1, _)` is a call. Before other patterns it's fine, no doc says so, and `t fmt` adds the commas.
  `match_expr` could end such an arm there, as `block` does a statement, and t-fmt's parser too. Not
  tried.
- [t-chess's computer can't see a mate](backlog/t-chess-computer.md): against moves made at random it
  mates in 77 games of 300, and is drawn in 211 by going back and forth, far ahead. It had a mate in
  one 1,224 times and played 77. A check of four lines in `score` was tried: 258 of 300.
- Light: [What t-chess's tests miss](backlog/t-chess-tests.md): Black's castling, a right to castle
  that's gone, the fifty-move claim, an offer that lapses. Broken in 82 ways, it passes with 51. A
  patch with the tests is there to apply, and with it they catch all that matter. The rules are right
  today: 12,400 random games went as python-chess says.
- Light: [t-chess behind T](backlog/t-chess-behind-t.md): FRICTION.md calls three things gaps that T
  has had since 0.132.0 and 0.137.0, match guards among them. And 31 lines fewer, tried: `through` is
  `safe` written again.
- Light: a line that isn't UTF-8 ends a game of t-chess, which can't be saved: "error: stream did not
  contain valid UTF-8", exit 1. Tried in `main`: an `Err(e) if e.kind() == ErrorKind::InvalidData`
  from `read_line` says "Enter a move like e2e4." and goes on. The question before it, `Mode>`, wants
  the same.
- [A format string's check time](backlog/format-string-time.md) grows as the fifth power of its
  holes: `out.line(&f"{a} | {b} | ..")` with 16 takes `t check` 2.5 s, with 20, 6.8 and with 24, 16,
  as its type is nested as deep as it has pieces. Joining them two by two, a dozen lines in
  `Rewrite::format`, was tried: 0.4 s for 24, and the tests pass.
- Light: [What the libraries' tests miss](backlog/library-tests.md): 46 wrong versions of core and
  alloc pass them all, as one where `'9'` is no digit; and the floats' arithmetic family tries no NaN,
  infinity, -0 or negative number, all cut from its list since step 101. A patch with the tests is
  there to apply, and catches them. The code is right today.
- `out.line(a)` without its `&`, the first slip of anyone who writes T, is told "expected `&_`, found
  `u32`" and no more; of a format string, "found `Cat<&'a u32, Cat<&'static str, ..>>`". "lend it:
  `&a`", with its fix, was tried in `meant_value` (`src/check/meant.rs`), and golden passes: of `a + 1`,
  the fix wants the parentheses the words have. And call a format string's type that.
- `t` runs on the main thread's stack, 8 MiB on Linux and 1 on Windows, where the threads that check
  bodies have 64: with 1 MiB, a sum of 222 terms or 167 `||`s in a row ends it, "has overflowed its
  stack", with no line, and with 8, 1,366 `(`s do, and `t lsp` with it, for every open file. `run`
  on a thread of 64 MiB (`src/main.rs`) was tried under 1: it takes 11,000 `(`s.
- Light: group Later by whose an item is, under `###` headings: T, t-libs, each program. It's 190 items
  in one list, 81 of them the programs' and t-libs', in the order of the reviews that found them, so
  `by`'s crash comes after 36 others, and a session reads all 59 KB to pick one.
- [Two lines that end tcalc's session](backlog/tcalc-ends.md), where the scope says the next goes on:
  one that isn't UTF-8, and one nested too deep, as 11,200 `(`s are ("stack overflow"). A fix for
  each was tried, a few lines in `session` and a count of tokens in the parser.
- Light: [What tcalc's tests miss](backlog/tcalc-tests.md): an unexpected `*` or number's name,
  capitals, a tab, `*` overflowing. Broken in 29 ways, it passes with 21. A patch of 18 lines for its
  transcript is there to apply, and with it they catch 25, without the five `#[test]`s that
  `main.run` repeats.
- [What t-nonograms says that isn't so](backlog/t-nonograms-messages.md): `solve` with no answer from
  where you are says "try `undo`", and has ended the puzzle, so `undo` is refused. "So there are no
  hints" where `hint` gives them, and "something must be guessed" of a board with a mistake on it.
- [t-nonograms' `keys` on a terminal smaller than its board](backlog/t-nonograms-terminal-fit.md): on
  80 by 24, a random puzzle of 15 by 15 or more scrolls its column clues off the top after each key
  (59 of 60), and at 30 by 30 the cursor isn't on the screen.
- Light: [What t-nonograms' tests miss](backlog/t-nonograms-tests.md): most of `keys`' keys, a board
  ten cells wide, a mistake past row 1, a column's hint, the command line. Broken in 54 ways, it
  passes with 49. A patch with the tests is there to apply, and with it they catch 50.
- Light: [t-nonograms behind T](backlog/t-nonograms-behind-t.md), 158 lines fewer, tried in a copy that
  passes its tests: counts kept by hand, lists filled by a loop, and `join`, `max` and `pad` written
  out.
- Light: t-mnist's trainer shows nothing until it ends when its output isn't a terminal, and killed,
  loses it all: `t-mnist resnet | tee log` is silent for two minutes, as T writes to a pipe or a file
  only when its buffer fills. An `out.flush()?` after each epoch's line fixes it, tried. `gpu/main.t`
  wants the same, and t-maze's `maze learn`, for its line every 500 lessons.
- [What t-mnist's tests miss](backlog/t-mnist-tests.md): how a program ends, as a pipe hides its
  status (a `panic` at the end of `main` passes), its defaults, and `idx/`'s warnings. Its eight runs
  go one after another: at once, `tests/run.sh` took 1 min 13 s in place of 2 min 19, tried.
- [What t-metal's tests miss](backlog/t-metal-tests.md): an interrupt that leaves another `ra` in
  what it interrupted, an allocator whose blocks are up to 8 bytes too small, and lines with no
  carriage return all pass. QEMU's `-icount` catches the first, the same way each run, and a test of
  the allocator by itself, there to use, the second.
- [t-metal's stack, with nothing below it to stop it](backlog/t-metal-stack.md): below it is the
  heap, so a recursion too deep changes the heap's values and goes on, or hangs. Since 0.145.3 T
  asks its platforms for a guard there. One of 17 lines, by the CPU's memory protection, was tried:
  it ends with a trap's message and exit 1.
- t-metal's one dependency, t-libs' `hashmap`, pinned 118 commits behind, can go: with
  `alloc::map::Map` every test passes, and `keys` is a `for`, as a `Map` is in order, with no heap
  to sort by. The transcript's `mem` numbers change, the kernel goes from 43 to 53 KB, and the
  README, `CLAUDE.md` and FRICTION.md name `hashmap`.
- Light: F1 to F4, which send `ESC O` and a letter, type that letter at t-metal's shell, and an
  Enter or a Ctrl-C right after Esc is lost. In `Editor::feed`, `O` starts a sequence as `[` does,
  and a byte below 0x20 ends one and is taken as typed: tried, with two lines more in the test
  `edits`.
- [What t-maze's tests miss](backlog/t-maze-tests.md): the game's picture, and where its keys take
  you. Broken in 37 ways, it passes with 25: `b` and `d` swapped, up and down swapped, no way drawn,
  `q` ignored in a search, and `maze learn` ignoring its seed. A script that reads the colors and
  compares them with the maze's text is there to use, and catches the 22 on a terminal.
- Light: [t-maze behind T](backlog/t-maze-behind-t.md), 40 lines fewer, tried in a copy that passes
  its tests: nine `panic`s that can't happen, seven of them known since 18 Dec, two shapes said
  twice, and eight places that count or look up by hand. FRICTION.md says a `for` can't have an
  `invariant`.
- [A `.gitignore` line that hangs t-grep](backlog/t-grep-globs.md): `*a*a*a*a*a*a*a*a*b` beside a
  file named by 60 `a`s takes it over a minute, where git and ripgrep take milliseconds, as `glob`
  tries every place each `*` could end. Going back only to the last `*` and the last `**/` takes 2
  ms, tried in a copy, and agrees with today's on 173 million pairs.
- [What t-grep's tests miss](backlog/t-grep-tests.md): one `.gitignore` under another, whose rules can
  go against each other or outlive their directory; six of the long options, which no run has; and
  the start of a line longer than the buffer. Broken in 69 ways, it passes with 35 that change what
  it prints. A script that compares it with git on random trees is there to use.
- Light: [t-grep's docs behind its code](backlog/t-grep-docs.md): the README's first example, stale for
  the second time, as it searches t-grep's own source; FRICTION.md's queue and globs from before
  t-grep#14 and t-grep#16; and four things "Where it isn't ripgrep" leaves out, UTF-16 among them.
- Light: t-grep behind T, 20 lines fewer, tried in a copy that passes its tests: `args.t`'s `wrong`
  and `text`, one function twice, are `String::of`; `-j4`'s letters are read by an index, which
  `Chars::as_str` does without; `main.t` and `shift` count by hand what a `for` does; and
  `into_printer` binds `jobs` only to drop it.
- [Comments `t fmt` moves, or can't keep](backlog/fmt-comments.md): it moves one before the `}` of a
  struct with a refined field out of the struct, without a word, and one after `type A = u8;` to the
  next line. One in a function's result type, or in an empty `mod`, it refuses as "a bug in
  `t fmt`". Three small fixes, tried in t-lang and in t-fmt, which has the same bugs.
- A lint for a count kept by hand beside a `for`, which `enumerate` would keep: a `let mut i = 0;`,
  an `i = i + 1;` at the end of the body, and no `i` after it. t-fmt has 23, one written on 24 Dec,
  and t-nonograms 5. In a copy of t-fmt, 22 were made `enumerate`s, and it checks and prints the
  same. Rust's clippy has this lint, `explicit_counter_loop`.
- `t fmt` refuses programs that check, as "a different program; this is a bug in `t fmt`": empty
  generics, `fn f<>() {}` or `type A<> = u8;`, a closure's `|(n)|`, and `None()` as a pattern, though it
  formats `Option::None()`. It leaves out the `<>` and the parentheses, but `shape` compares them
  (`Generics::span`, and the `bool` of `PatternKind::Path`). t-fmt leaves them out.
- [`Raw::wait` misses a key once its deadline is past](backlog/raw-wait-past.md): when a frame of
  t-life's takes over 50 ms, no key stops it, not even Ctrl-C, and t-maze's "q: quit" was answered
  after 23 s while its agent learned. One `poll` fixes both, tried in the C.
- `if i < h % n { h / n + 1 }` in `for i in 0..n`, of `usize`s, isn't proved not to overflow ("the
  proof exceeded the solver's checked integer arithmetic range"), and it is in a `while i < n`, or
  of `u32`s. t-life's `pool::run` starts its threads in such a loop.
- [t-life behind T](backlog/t-life-behind-t.md): 14 of its 17 loops that count by hand are `for`s
  now, 28 lines fewer at the same speed, and FRICTION.md names a gap that closed in 0.145.0.
- `core::cmp::min(n, xs.len())` tells the checker no bound, as a refinement can't say `<=` of any
  `Ord`. So t-mnist (twice) and the matmul benchmark each write a `min` of `usize`s, and t-aoc26's
  day 3 spells out the `if`. A `min` and a `max` of `T: Int` in `core::num`, `-> { m: T | m <= a &&
  m <= b && (m == a || m == b) }`, check and run on 0.152.0 as written; then those four use them.
- [t-aoc26's CI, a copy of forge's](backlog/t-aoc26-ci.md): it runs `t test` alone, where every
  other T program's checks warnings and formatting too, and its pin is moved by hand, 17 times from
  19 to 27 Dec. Forge has managed the repo since 24 Dec: with a `t.yml` that calls
  `t-ci.yml`, `forge bump` moves it, once that waits for a private repo's checks.
- [What t-libs' `regex` reads otherwise than Rust's](backlog/t-libs-regex-syntax.md), with no error:
  `\<foo\>` is the chars `<foo>`, so `tgrep '\<foo\>'` misses what ripgrep and GNU grep find, and
  `[a-z&&b]`, `[a-z--b]` and `[ab~~bc]` are other sets. It refuses `a**`, and says Rust's does.
- t-libs' `regex` would take two hours to compile `(?:(?:(?:(?:){1000}){1000}){1000}){1000}` (7 s
  with three counts), and so would tgrep: a copy of nothing adds no instruction, so `LIMIT` never
  stops `repeat` (`regex/compile.t`). Rust's had the same (RUSTSEC-2022-0013). Stopping at the first
  copy that adds none was tried: it takes no time, and 8,000 random cases still match Rust's.
- [What t-libs' `regex`'s tests miss](backlog/t-libs-regex-tests.md): a run cut to 64 chars taken
  for the whole pattern, and one `Cache` used for a pattern in either case, pass every test. Nothing
  runs the differential test but a rule in `CLAUDE.md`; `tests/run.sh` could, where `cargo` is.
- [`Regex::find` makes two DFAs it never uses](backlog/t-libs-regex-methods.md), 8 KB filled in at
  every call: 373 ns to find a word in 31 bytes, and 44 without them. The same change parts `vm.t`
  from `dfa.t`, which import each other, and takes out what they have twice.
- Light: t-libs' `memchr::count` looks for each byte anew, so lines of 32 bytes take it 0.43 ns a
  byte; adding up each word's marks, `(z >> 7) * ONES >> 56`, took 0.14 in a trial, whose result was
  a plain `u64`: that it's at most `hay.len()`, as `count` says, is still to be proved. tgrep numbers
  its lines by it.
- `by` before a call whose type is found to be `!` only later crashes `t check` (0.152.0): with
  `fn give<T>(o: Option<T>) -> T`, `let mut o = None; by give(o); o = Some(panic("x"));`, and
  `by five.join();` of a thread that panics. `Checker::by` asks whether the call returns before its
  type is known, so `unrun_calls` (`src/mir.rs`) finds no end to it: "a call after `by` ends".
- Deep: [Retrospective 31](backlog/retrospective-31.md), of steps 132 to 144: the last was thirteen
  steps ago, and nothing has asked for one since. `book/NEXT.md` waits for it, with eleven entries.
  Speed and 11,030 mutants are measured there already; what brings the next one is to be settled.
- [One `verdict` for the generated families](backlog/families-verdict.md): it's written 35 times in
  15 versions, and some count a program that doesn't parse as refused, or one that stops with an
  error as run. One program in `sources` is refused for its field's type, and so tests nothing.
- [References to what isn't there](backlog/dead-references.md): three design notes, seven lemmas and
  decisions, and four functions that comments name, one of them in a soundness argument. Then a
  test that looks them up; for paths to a repo's own files, it could be a check of forge's.
- The README's roadmap to a page of its own, `docs/roadmap.md`: a row a step, it's 109 of the
  README's 131 KB, which is the site's first page and crates.io's. The README and
  `docs/reference.md` link to it as `#roadmap`, and each step's pull request adds its row there.
- Light: `t doc` lists what's exported by its comment's first sentence, and if the comment starts
  with an example, by the example's fence and code, run into one line (`first_sentence`,
  `src/api.rs`).
- A chain of closures, each holding a pair of the last (`let p1 = (c0, c0); let c1 = move || {
  let _ = (p1.0)(); (p1.1)() };` and so on), takes `t check` twice as long a link: 27 seconds
  for 16 on 0.145.0. Since 0.145.1 it's refused at ten, for its lifetimes, but only once every
  closure's captures are worked out: 2.5 seconds for 20, and more than five minutes for 30. One
  whose first closure captures nothing has no lifetimes to be refused for: 13 seconds for 16.
- A closure that changes what it captured, called through a `&`, is told it can be called once:
  "this can't be called through a reference: `&{closure}` can be only once", of `let set = &|| { n
  = 2; }; set();`. It's `FnMut`, and wants a `&mut`; what it's told is an `FnOnce`'s (found by a
  mutant of 0.145.2's tests, and older).
- `println!("a")`, the first line of most who come from Rust, is told "expected `;` or `}`, found
  `!`", and `println("a")` "unknown variable `println`": neither says `out.line(..)`, on the
  `os.stdout` that `main` is handed. The first is the parser's to say, so t-fmt's too.
- A note names what nobody wrote, and a file a reader hasn't: "`{for}` is dropped here, which may
  call a `discard` that uses what it borrows (see docs/20-destructors.md)", of handles kept in a
  list and joined in a second loop (the book's chapter 9 shows it, and says what it means).
- The terminal tests of t-life, t-maze and t-nonograms (`play` in their `tests/terminal.py`) fail
  now and then on a loaded machine: `before` is read once the program is running, which may have
  changed the terminal by then, and its last output is given 0.2 seconds of wall time, which can
  pass without a read. Two of the 11 programs' runs for 0.147.1 failed so, and passed again.
- No golden test says where an error is: `// error:` in `tests/t` compares its text alone, so a
  deadlock shown at the library's line passed them all (a take-out of 0.149.0's). In 2,390 of the
  2,491 with one error, the comment isn't on the error's line. A file of the places beside a test's,
  rewritten by `BLESS=1` as `.mono` is, would show each that moves.
- `t check a.t b.t` prints the whole of `t --help` and ends with 2, with no line that says
  `check` takes one file.
- A `for`'s variable named in its `invariant` is told "cannot find value `i` in this invariant", and
  not that a name for the iterator says it: `for i in it: 0..n invariant s <= it.start() * 1000`
  (step 84) is proved. The book's chapters 6 and 7 and its appendix B write a `while` with a counter
  of its own instead, which the next edition needn't.
- A write that fails is known only as the program ends: `t hello.t > /dev/full` gives `Ok` from
  every `line`, then "runtime error: cannot flush stdout" and status 1 after `main` gave
  success, so a program's own answer to the `Err` runs only if it calls `flush` (the book's
  chapter 1 and appendix C say so).
- True and not proved, met by the book's chapter 7: `s <= n * n` from `2 * s == n * (n + 1)`;
  `n * n % 4 <= 1`, by cases or by induction; and a result said as `n * (n + 1) / 2`, which its
  callers can't use for want of the product's being even.
- `counts[i] += 1`, a count in an array's slot, is proved at no width, though one in a variable
  of a `for` over `chars()` is, as a `usize`: at `u32` it's a true refusal on a 64-bit machine,
  and at `u64` the checker's limit (the book's chapter 2 counts in `u32`s).
- A `for` over a `Zip` of what isn't `Discard` is told "a `for` throws its iterator away when it
  ends, and `Zip<Iter<&str>, IntoIter<Result<Kept, Error>>>` isn't `Discard`": the type that
  isn't, `Kept`, is three deep in it (the book's chapter 9, exercise 3).
- Small gaps in the library the book met: no `Iterator::take`; no `to_ascii_lowercase` of a
  `str`, which a `char` has; `zip` takes an iterator and not a `List`; and a `let n: Result<u32,
  _> = s.parse()` can't leave the error's type out.
- Deep: [Claims that call T's functions](backlog/claims-in-t.md): `sorted(a)`, a recursive T
  function, in a refinement, which can call only measures. Of functions that say they `end`.
- Deep: [What's in an array, known to the checker](backlog/claims-in-t.md): `a[0] <= a[1]` in a
  refinement, and which values `a.swap(i, j)` or `a[i] = v` moved and which it left.
- Deep: [Claims T can't prove, proved in Lean](backlog/lean-claims.md): how a function says one,
  and its MIR written out as Lean. After the four above, for what they leave out of reach.
- What `by` leaves out (`docs/139-by.md`), each once a proof wants it: a block of proof, `by { .. }`;
  a claim in the middle of a function, `prove p by f(x);`; and a lemma of a type parameter's methods
  called in a function that's generic too, whose callers would be asked that the impls they give end.
- What `ends` leaves out (`docs/138-ends.md`), each once a proof or a program wants it: `Fn` bounds
  and closures that end, so `map`, `fold` and `for_each`; a measure that's how deep a value is, so
  `fn sum(t: &Tree)` with no `#[measure]`; a written `eq` or `discard` that leads back to itself by a
  type in it; and `ends` said of what formats, of floats' math, and of `Map`, `Set` and `Heap`.
- [t-chess's place in T](backlog/t-chess-standing.md), said three ways: its `CLAUDE.md` says it
  isn't updated for a new `t`, where eight pull requests since its port have followed T; t-lang's
  times it "at its commit pinned to that release", with no pin, and lists T's repos without it;
  forge-config's backlog would manage it. Nothing runs its games when T changes.
- [t-grep holds a file's lines until its search ends](backlog/t-grep-whole-file.md), on any
  number of threads: `tgrep fox big.txt | head -1` on 220 MB reads the whole file and holds 212
  MB, where ripgrep and GNU grep stop at once with 10. The file next in the walk's order can be
  written while it's searched, and the order still holds.
- [t-grep's binary files, beside ripgrep's](backlog/t-grep-binary.md): one named on the command
  line prints nothing and ends with 1, where ripgrep and GNU grep say it matches and end with 0.
  A 0 byte past the first 64 KiB hides the lines before it, which ripgrep prints. The README's
  "Where it isn't ripgrep" says neither, and no test has the second.
- t-grep's buffer (`make_room`, `shift`, a line across two reads) never runs in the interpreter,
  which checks what the checker proved as it goes. Only the transcript's runs on `tests/big`
  reach it, and `tests/run.sh` interprets only those on `tests/tree`, as `CLAUDE.md` says the
  others take a minute each. The three take 30 s together on 0.152.0, where all of
  `tests/run.sh` takes 1.7 minutes: run them there too, and correct `CLAUDE.md`.
- [The test suite's speed](backlog/test-speed.md), what's left: #289 waited 4.8 minutes from its
  opening to its merge, where #224 to #227 waited 15.5 to 19.7, and the longest job is Windows's,
  4.0 to 4.1, two-thirds of it the build, the crate compiled, which nothing tried made much
  shorter (Next, in its details). Testing Windows on the pull requests that release alone, as
  macOS is, would leave Linux's longest, 3.6 to 4.2 on the last two runs: worth it only if those
  shrink.
- [A drop that uses only what the drops it reaches can reach](backlog/drop-check.md): a
  `#[derive(Discard)] struct Walk<'a> { s: &'a Shared, l: List<u8> }` keeps `shared` borrowed to
  the end of its scope, as if the list's drop could use it, though it holds no reference: Rust's
  drop check accepts it, and t-grep moved its walk into a function of its own.
- t-grep interpreted costs 0.3 s a thread, 4.7 s on one and 8.0 on twelve for `apple tests/tree`, and
  it wasn't the spinning. 0.13 of it is the thread's 64 KiB buffer, as `List::filled` writes a slot
  at a time, where a copy of as many takes 7 ms (`List::from_slice`): a fill of `Copy` values in one
  step would help every interpreted program that makes a buffer. Find the rest.
- A closure can't write through what a pattern binds of a `&mut` it captured: `let mut set = |k|
  if let Some(a) = x { *a = k; };`, where `x` is a `&mut Option<u8>`, is told that `*x.0` is "behind
  a `&` reference, `x`". What it captures goes by what its body does to `x` itself (found by 0.151.0's
  probes, and older). Rust accepts it.
- A quicker sort, once a program sorts enough for it to matter: `sort`, which allocates nothing,
  takes 5 to 9 times what Rust's does of a thousand random numbers or more. A quicksort, not stable,
  or a merge through a buffer, `with alloc` ("What it doesn't do" in `docs/140-sorting.md`).
- An error quotes a format string as what it's made into, which nobody wrote: `f"{x:020}".to_string()`
  is told "`alloc::string::String::of(&core::fmt::dec(&x, 20usize))` makes one" (`text` in
  `src/check/meant.rs`).
- T's C for a Pike VM, at half Rust's speed: `regex`'s VM ported line for line to Rust takes 11 ns
  a byte, in tgrep 22 to 25 ("Speed" in t-grep's `FRICTION.md`); tgrep searches with `regex`'s
  lazy DFA now, and the VM runs for `Regex`'s own methods and where the DFA gives up.
  `List::push` and `Threads::add`, 28 and 14 million calls for 14 MB, stay calls; `-mllvm
  -inline-threshold=2000` took tgrep from 0.35 s to 0.26. Find what keeps them out of line,
  measured with `bench/float/run.py` too.
- Every local of a C function zeroed where it starts (C2, `function` in `src/cgen.rs`): clang
  keeps the store for a local written only on a branch, so t-libs' `regex` zeroed a 4 KB `Dfa`,
  made only when the regex changed, at every search, and tgrep's pattern of classes over Linux's
  tree took 4.6 s where the search takes 3.5 ("Every local zeroed where its function starts" in
  t-libs' `FRICTION.md`; `Dfa::renew` makes it in a method of its own now). Zero a local where
  it's first written, or not at all where every path to a read writes it, timed with
  `bench/float/run.py` too.
- glibc's `malloc` on many threads, which T's hosted runtime calls: tgrep's alternation in
  Linux's `drivers/net` on 12 threads spent 6 to 10 s in the kernel, its threads asleep in
  futexes, where one thread spends 0.05; with mimalloc preloaded, 0.05 s, and 1.28 s of wall
  time for 2.28. It was `regex` allocating its VM's lists at every search, which tgrep no longer
  reaches, as `regex`'s lazy DFA searches in the VM's place, and which `regex` doesn't since
  0.145.0, keeping them in its `Cache`: see whether a program still pays it.
- A byte's place in a slice at `memchr`'s speed: a `while` loop of T's that looks for a byte takes
  0.47 ns a byte, the same loop in C 0.24, t-libs' `memchr`, eight bytes at a time as a `u64`,
  0.06, and glibc's, with vector instructions, 0.016. On Linux's tree, tgrep's `-c PM_RESUME`
  takes 0.97 s, of which the walk and reading are 0.69.
- Several literals at once in `regex`: tgrep's `-c 'ERR_SYS|PME_TURN_OFF|LINK_REQ_RST|CFG_BME_EVT'`
  takes 1.7 s on Linux's tree on one thread, where ripgrep takes 0.94, as the rarest bytes at one
  place of all four, `_` or `K`, are one byte in 25 of Linux's C, and each found is a look at four
  needles. ripgrep's Teddy looks for a few bytes of each literal at once, with vector
  instructions; two places at once, eight bytes at a time in plain T, was tried and was slower,
  six comparisons a word for a `-i` needle's two sets of two. `-i pm_resume` takes 1.4 times
  ripgrep's time, looked for by `u` or `U`.
- `-w` as ripgrep's: t-libs' `regex` has no half word boundaries (Rust's `\b{start-half}` and
  `\b{end-half}`), so t-grep's `-w` looks at each match's sides, and `-w 'ab|abc'` doesn't match
  `abc`, where ripgrep's does. It searches again from each byte of a line, too: `-w '.*fooba'` on a
  minified line of 140 KB takes 33 s, and ripgrep 3 ms (GNU grep, over a minute). In `regex`, then
  t-grep.
- [t-mnist's IDX reader on a bad file](backlog/t-mnist-idx.md): a header of 16 bytes whose count
  times its rows and columns passes 2^64 stops it with "integer overflow" (`idx/lib.t:87`, status
  101), where every other bad file is an `Error`. Labels of the wrong length are blamed on the
  images file, and no test reads a bad file.
- [Smaller ones in t-mnist](backlog/t-mnist-smaller.md): `CLAUDE.md`'s `backlog/ml-path.md`, gone
  since 5 Dec; FRICTION.md's wait for a manifest of several programs, which came in 0.141.0 and
  doesn't help; `gpu/main.t`'s "no model called" on stdout, and its write errors dropped; `Set`'s
  `side * side`; exit 0 on a command line it can't use, and `EPOCHS` of `1O` taken for five.
- [t-fmt's syntax errors](backlog/t-fmt-errors.md): `tests/run.sh` checks only that t-fmt fails
  where `t fmt` does, and 6 of the 141 errors in t-lang's files give another message or place. Two
  messages of steps 100 and 101 never came over, and two of `ends`'s came over wrong. The README
  says they're t-lang's.
- A repeated `#[test]`, `#[intrinsic]`, `#[measure]`, `#[blame_caller]` or `#[kernel]` is taken as
  one, and `t fmt` drops the second. With a `///` between the two (`/// a`, `#[test]`, `/// b`,
  `#[test]`, `fn f() {}`), `t fmt` refuses: "the output is a different program; this is a bug in
  `t fmt`", and t-fmt prints the `/// b` moved. A syntax error in the parser's `head`, ported.
- [t-fmt behind T](backlog/t-fmt-behind-t.md): 51 of its 76 calls of `text::item` and
  `text::byte`, which panic where the checker couldn't prove an index, check as indexing on
  0.152.0; 31 loops that count by hand can be `for`s, 69 lines fewer; four tuple matches stand in
  for guards; FRICTION.md still says T has no guards.
- [t-aoc26 behind T](backlog/t-aoc26-behind-t.md): FRICTION.md says `i128` waits on the owner,
  who decided it on 12 Dec, and links `tests/examples.tsv`, gone; day 1 ranks by hand what `sort_by`
  and a slice pattern do; days 7 and 12 keep workarounds for `values_mut` and `map_or`, and days 5
  and 6 keep sets as `Map<u64, ()>`. Each was tried in a copy.
- [What t-aoc26's examples never reach](backlog/t-aoc26-untested.md): seven solvers of days 7, 10
  and 12, each wrong by one operator, pass every case, and three small examples and a test catch
  them; day 9's second try at an undecided edge; day 11's count past 10^19; and every day's errors.
  All are right today, against brute force.
- tcalc's evaluator can't panic, and the README says "its type says so", but nothing holds it to
  that: tcalc writes no `with`, so `eval`'s is inferred, and a `checked_add(*n, 0).expect(..)` put
  in it passes `tests/run.sh`. `eval` saying `with {}` checks today, and refuses a `+` added to it.
- [tcalc at the least `i64`, and after a tab](backlog/tcalc-edges.md): `m % -1` of the least says
  overflow where it's 0, the least, which tcalc prints, can't be typed back, and a `^` after a tab
  is in the wrong column. No test has them.
- tcalc's one dependency, t-libs' `hashmap`, pinned 136 commits behind (t-libs#34, 9 Nov), can go:
  `alloc::map::Map` (step 111) is looked up by a `&str` too, and with `use alloc::map::Map;` in
  `eval.t` and no `[dependencies]` in `t.toml`, `tests/run.sh` passes with the same transcript.
  Five other programs try T's packages. The README's paragraph on t-libs goes.
- [tcalc behind T](backlog/tcalc-behind-t.md): the README's `Box`es and `cargo install t-lang
  --version 0.32.0`, `CLAUDE.md`'s "`t` is an interpreter" and "no `std` yet", and four entries
  of FRICTION.md T has overtaken. Its messages are built a `push` at a time, where `Display` and
  `f".."` take `main.t` from 195 lines to 149, and `ok_or`, `parse` and a guard take 33 more off
  `eval.t` and `lexer.t`.
- [t-nonograms' solver, which can freeze the game](backlog/t-nonograms-solver.md): its budget
  counts guesses, and each guess solves every line again. Of sixty random 30x30 puzzles `load`ed,
  three wait 15 to 36 s for "more than one solution" and three 91 to 94 s for "gave up", in
  silence, compiled. Solving only the guessed cell's row and column again took 36 s to 9.8.
- t-nonograms stops on a block within its line's length of the greatest `usize`: `load` of rows
  `18446744073709551615` and columns `1` ends the game, "integer overflow" at `line.t:118`,
  `i + block(clue, j)`, status 101. A block longer than its line can't fit: say so before adding.
- [t-nonograms' docs behind T](backlog/t-nonograms-docs.md): the README says it needs
  `t` 0.140.0, and it needs 0.151.0; it and `CLAUDE.md` say `t main.t` interprets, which it hasn't
  since 0.60.0; FRICTION.md's `into_ok`, and a `for` that told the checker nothing of its range;
  `CLAUDE.md`'s modules, `.gitignore`, a usage message.
- Light: t-nonograms' t-libs, 130 commits behind: `t.toml` pins `4bb7e6d` (t-libs#40, 10 Nov), and
  `grid` and `term` have changed since. On t-libs' `9e20e3c` with t 0.152.0, `tests/run.sh`
  passes with the same transcript, so bump the `rev`.
- [t-metal's timer, which nothing checks](backlog/t-metal-timer.md): `tests/run.sh` blanks every
  `uptime`, so it passes with no interrupt counted, `sleep` giving back at once and `uptime` in
  seconds. The kernel's one unit test checks T's `{:016x}`, not the kernel.
- [t-metal behind T](backlog/t-metal-behind-t.md): FRICTION.md says `trap`'s `Hex`, `into_ok` and
  t-libs' `heap`, all gone, and that T has no match guards. The sieve's two `while`s with invariants
  can be `for`s over `2..=n` and a `step_by`.
- t-metal spins a host core while it waits for a key (`uart::get` polls the UART) or a `sleep`
  (which polls the ticks): 5.0 s of CPU in 5 s idle at the prompt. Tried in a copy, a `wfi` in both
  loops, an import from start.S, takes 0.02 s, and the timer's interrupt wakes it within 10 ms.
- [t-life's terminal test checks the count, not the boards](backlog/t-life-terminal-test.md): it
  names no seed, so nothing compares what the engines draw, and with every engine's `load` broken
  it still passes.
- [t-life on a terminal smaller than its board](backlog/t-life-terminal-fit.md): with a `--size`
  bigger than the terminal, each line wraps and the screen scrolls each frame, as in t-maze.
- [The sizes in t-life's pool, said in its types](backlog/t-life-pool-sizes.md): refined `Mutex`es,
  which FRICTION.md says the pool hasn't adopted, in place of run-time checks that would quietly
  give a wrong board, or a hang.
- [Smaller ones in t-life](backlog/t-life-smaller.md): a `sync` module `CLAUDE.md` names that went
  in 0.90.0, its ThreadSanitizer line, `play`'s doc, the status line's thread count, the bench's
  error on stdout, "neighbour", and exit 0 on a bad command line, which can be 2 since 0.144.0.
- [t-maze's agent, never run in the interpreter](backlog/t-maze-interpreter.md): `learn.t`'s
  test, `tests/run.sh` and FRICTION.md say `t test` interprets a lesson. It has compiled tests
  since step 44, and CI interprets only the transcript, which never reaches the agent.
- [t-maze on a terminal it doesn't fit](backlog/t-maze-terminal.md): narrower than the help line,
  with an odd number of rows, the screen scrolls each frame and the maze's top wall is lost; a
  size bigger than the terminal can't be read. No test plays the size that fills the terminal.
- [t-maze's t-libs, 35 commits behind](backlog/t-maze-t-libs-pin.md), from before the graph moved
  to alloc's heap (t-libs#144). On main, one case of `main.run` needs blessing again. Every T
  repo's pin drifts, as `forge bump` moves only `t`: that's a forge check.
- [Smaller ones in t-maze](backlog/t-maze-smaller.md): the limit on a walk's steps spelled four
  ways, `around` twice, "colour" where the owner writes "color", `main.t`'s doc and its usage
  line without the agent, exit 0 on a bad command line, and a note on ssh in six repos' `CLAUDE.md`
  that's no longer so.
- [t-libs' GPU tests, checked where they can't run](backlog/t-libs-gpu-tests.md): without
  `libcuda`, `tests/run.sh` skips `cuda`'s and `nn_gpu`'s tests whole, so CI never checks them,
  though both check without a GPU. No pull request since t-libs#135 (6 Dec) says they ran, and
  running them needs the PC.
- [Tests of t-libs' `matrix`](backlog/t-libs-matrix-tests.md), the one package without them:
  without a GPU, every test passes with `mul_tn_add` leaving out a batch's rows past a multiple of
  4, a `Linear`'s weights' gradients, and with an `argmax` that always gives 0.
- [t-libs' docs behind its code](backlog/t-libs-docs.md): the README says nothing in `cuda` is
  `unsafe` and a kernel never reaches the host, which t-libs#112 found false; also the grid's
  methods, `nn`'s `Seq<f32, ..>`, and FRICTION.md's formatted `panic` and `for` with an
  `invariant`, both in T already; and four since, in `CLAUDE.md` and `regex`'s.
- [Copies in t-libs' `nn`](backlog/t-libs-copies.md): a row's softmax in both losses, and a
  convolution's weights' gradients in `backward` and `learn`, where the order of every sum is what
  t-mnist and `nn_gpu` follow to the bit.
- [The programs the tests that go through every program miss](backlog/programs-the-tests-miss.md):
  `programs_check_the_same_every_way` reads only `tests/t/*.t`, so no program with a dependency
  is ever checked at once beside in order; two more unit tests skip them too, `t fmt`'s tests
  skip `core/float`, and the grammar's skip `std`.
- [Copies that have drifted](backlog/drifted-copies.md): the built-in effects are spelled out in
  seven places, and `effect global` is taken, then means the built-in; a `t.toml`'s `programs` is
  read twice, so a name listed twice is checked twice and each error said twice.
- [Checks weaker than they say](backlog/weak-checks.md): `bench/float/run.py` compares nbody's
  and spectral's answers to 9 digits, not the bit; an error's fix passes where its error comes
  back moved; `tests/extern.rs` takes more output than said; the docs' fragments are only parsed;
  and the site isn't built for a change to `src/examples.rs`.
- [What nothing reads](backlog/unread-code.md): five of `Info`'s maps, which every thread fills
  and `parallel.rs` takes in and compares, unread since step 32; `exhaust::variant_inhabited`,
  whose doc says the walk uses it; four `pub` methods and a field.
- [Docs behind the code](backlog/stale-docs.md): README's lints (17 of 26), names of consts and what
  the checker trusts, which core's front page has wrong too; four comments in `src`; and of Later,
  MNIST's `panic` and `for`, done already.
- A law's promises once a package: `law_tables` adds each law's `LawPost`s again for every
  package checked, the earlier packages' too, so after the libraries core's `Range::next` has
  its two laws' promises six times, and each package of a program adds them again: what a call
  learns has each `ensures` that many times, and each program's checker copies them. Adding
  only those of a law or an impl of the package's changes what proofs see: compare
  `t build --emit-c` of `tests/t` and T's programs with the release's before it merges.
- One-way guesses that hold and prove nothing: 17 of t-fmt's bodies carry them in walks that
  prove what 0.137.0's did, about 40 ms of its 2 s on one thread (0.139.1). Knowing a guess
  proves nothing takes the walk with it; measure what a cheaper sign would cost first.
- A counted variable's way at an outer loop, the first time round: the first walk's trial pins
  it at each inner loop, so where a failed proof takes both its bounds, that it only goes down
  holds there at each outer loop, and falls a loop a walk in the walks; four loops deep, past
  `GUESS_WALKS` ("What it doesn't do" in `docs/130-one-way.md`). A pin no stronger than a
  count's guesses needs what the iterator had as the loop started, which the first walk doesn't
  read.
- The first walk with guesses tries again each proof the first walk failed: where every proof
  fails for want of what no guess says, it fails them all again, 17 s of the random loops' 49 on
  one thread (0.139.0), proofs that hit the limit of cases or of constraints most. Trying each
  with the guesses before the walk cost as much as the walks it saved (D8 of
  `docs/130-one-way.md`).
- Queues and chains, what step 131 left out (`docs/131-queues-and-chains.md`), each once a
  program needs it: a bounded `chain`, while its two `most()`s fit a `usize`; what a chain gives,
  known as either of its iterators' items, a role of its own; a deque's `iter_mut`, which needs
  `RawBuf` to lend two parts at once; a heap that gives the greatest first, by a `Reverse` in
  core; `empty`, `repeat` and `from_fn`.
- Strides, what step 128 left out (`docs/128-step-by.md`), each once a program needs it: an
  exact `len`, `(a..=b).step_by(s)`, `rev()` of one, and `step_by` of every iterator, which
  needs `nth`, its laws, and what its values are.
- What `collect` puts in a collection known to be refined: `let l: List<{ x: u8 | x < 3 }> =
  it.collect()` isn't proved where each of `it`'s values is below 3, as `C` is made by its
  bound's `empty`, which the walk can't follow; a sink's values are what was pushed ("What it
  doesn't do" in `docs/127-collect.md`).
- Collecting `Result`s, stopping at the first error, as Rust's `Result<Vec<T>, E>:
  FromIterator`: a `FromIterator` method saying it's done, which `collect` asks after each
  `push` (`docs/127-collect.md`).
- `no_polymorphic_recursion`'s `(any impl)` reaches inherent impls' generic methods too
  (`Checker::unknown_uses`), which no unknown impl's dictionary calls: a cycle through one is
  refused that isn't there. Found in step 127, which a generic `from_iter` hit; write the
  program that shows it first.
- [Groups to have their effects inferred by what names mean](backlog/groups.md), not how
  they're spelled: a variable named as a function nested in another function still puts the
  two in one group, where an error loses the note of where an effect comes from and an impl
  found by a function's effects fails. Built, and t-fmt's check takes twice as long with it,
  as true groups wait for what they call: bodies checked ahead of what they call come first.
- A proof that fails past ranges still costs more than with 0.131.0: two enumerated loops in
  a range's loop check in 0.43 s, 0.17 then; of 300 random loops, the slowest 2.3 s. Each failed
  proof splits about 30 disjunctions, a dozen decided by the facts, and runs Fourier–Motzkin at
  each split, on about 200 atoms. A decided disjunction committed once, above its splits, as
  unit propagation does (tried at the root alone on 0.136.1: half the time), or an alternative
  tried by its variables' ranges before Fourier–Motzkin. `!(b == 1)` of a `bool` as one atom
  ran Fourier–Motzkin a tenth less, and was no faster (0.136.2).
- Stopping the bodies the threads are checking once the replay has an error: each finishes the
  one it's on, up to t-fmt's slowest, 0.3 s ("What it doesn't do" in
  `docs/121-errors-at-once.md`). Measure the wait first.
- The library bodies a build reaches, checked at once: one at a time today, about one each
  time lowering stops, t-maze's 244 in 241 stops, 0.43 s of its build. Lowering would look
  past the copy it stopped at, at those queued ("What it doesn't do" in
  `docs/120-reached-bodies.md`).
- The libraries' check kept on disk, once for each `t` binary: every `t check` and build types
  all their bodies, 0.15 s of `t check` of `fn main() {}`. A format for the checker's 130 or
  so fields, and a cache to keep right (D1 of `docs/120-reached-bodies.md`). Each library
  module costs every check, used or not: step 131's deque and heap, 4.6% more lines, took the
  empty check from 147 to 164 ms, spread over typing bodies (6 of 48 ms of CPU), the checker's
  copies, `no_polymorphic_recursion` and impls; and each measure takes about 0.2 ms checked in
  full, however short (the heap's `len`, `self.items.len()`).
- Less memory checking at once: each thread copies the checker, so t-fmt's check takes 411 MB
  at most, from 159 (step 119). Most of what's copied no body writes, and could be shared.
- What's left of checking an empty program (27 ms in the test profile, from 52): the
  checker's copy of the libraries' types of every expression (`Typed`) and type variables,
  `no_polymorphic_recursion` working out the libraries' calls again for each program, and
  the parsed libraries copied when a program is read.
- [Checking time still doubles](backlog/joins-by-reference.md) with each `if let` in a row
  that sets the same variable (fourteen take 15 seconds): where branches meet, name a
  branch's value rather than copy what's known of it (#150; "What it doesn't do" in
  `docs/61-proof-search.md`). Due once a function takes over about 2 seconds to check;
  t-fmt's slowest takes 0.3 s. A generated test's loop with forty `if`s in a row,
  each setting the same variable, took 74 seconds.
- Proofs in a body of lets each of the one before read every fact: 800 such lets take 1.2 s
  to check, 1,600 take 4.5 ("What it doesn't do" in `docs/122-long-bodies.md`). Which facts
  mention each variable, kept by the walk as facts come and go, rather than made for each proof.
- `t test` and `t check` of a directory walk into each directory under it by its name made
  UTF-8 with `U+FFFD` (`walk` in `src/load.rs`): one whose name isn't UTF-8 is reported as
  ``cannot read `a�` ``, a directory that isn't there, and where `a�` is there too, it's walked
  twice and the other not at all. An entry it can't read is passed over without a word. Walk by
  the names the OS gives, and say which isn't UTF-8, as t-grep does.
- `usize::MAX`: today it's `core::num::greatest::<usize>()`, which is hard to find. Make it
  findable, or add associated consts.
- What a `&mut` a call gives points to: `{ r: &mut M | r.rows() == 3 }` can't be proved
  where its function gives back its `&mut` parameter (that lends `*m`, which forgets it), nor
  is it known where it's called. Once a program needs one ("What it doesn't do" in
  `docs/116-reference-results.md`).
- A lint for an assignment into a box a call gives, `make().a = 2` or `*Box::new(1) = 2`:
  what's assigned goes with the box at the end of the statement, as Rust allows too ("What it
  doesn't do" in `docs/115-places-through-calls.md`).
- `t fmt` never breaks a long chain of method calls, nor a long refinement: `Enumerate`'s
  `next` in `core/iter.t` is a line of 120 characters, and t-libs' `nn` has some of 250. A
  refinement that doesn't fit could be `{`, then `r: T |`, the predicate broken at `&&` and
  `||` as an `ensures` is, and `}`. Any change to `t fmt` is ported to t-fmt in the same
  change.
- `enumerate`'s index in code generic in its iterator: `fn f<I: ExactSizeIterator>(it: I)`
  doesn't know it's less than `it.len()`, as the checker reads an iterator's own signatures
  only at a type it knows. Once a program needs it (`docs/117-what-enumerate-counts.md`).
- Kernels, what step 114 left out ("Deliberately missing" in `docs/114-kernels.md`): a launch
  typed by its kernel, which proves its refinements and refuses a wrong argument when it's
  checked (since 0.122.1 `cuda` refuses one when it runs, by what `ptx()` says each parameter
  is); shared memory, barriers and atomics, for a sum or a tiled product; 2-D grids; kernels
  generic in their element type (t-libs' `nn_gpu` is `f32` only). Each once a kernel needs it.
  `nn` on the GPU didn't need shared memory: its slow kernel was one sum in order over a
  batch, and summing each image's apart fixed it. Its kernels, a thread an element, keep the
  GPU busy but use little of it on small layers, which tiles would; LeNet-5 takes 0.68 s an
  epoch (t-libs' `FRICTION.md`, "`nn` on the GPU").
- A C library loaded when it's first called, as `dlopen` does, so one program can use a GPU
  where there is one: `links` links it into every program that depends on the package, so
  t-mnist's trainer on the GPU is a second program (its `FRICTION.md`).
- FFI for graphics and windowing: `#[repr(C)]` structs, `Plain` where every field is and
  nothing pads them (vertices), and C function pointers, called and given (GL's functions are
  looked up at run time; GLFW's callbacks are exports by address). Once a graphical program
  starts ("Deliberately missing" in `docs/112-ffi.md` and `docs/113-plain.md`).
- FFI, the rest steps 112 and 113 left out, once a library needs one: C writing T's memory
  after a call (`Ptr::to_mut`, for CUDA's asynchronous copies), offsets of an address, `bool`
  lent for C to read, `byte_len()` known to be `len()` times `size_of::<T>()`, C's variadic
  functions.
- Builds for the machine they run on: `-march=native` took t-mnist's LeNet from 6.9 s an epoch
  to 5.6 and its MLP from 0.70 to 0.47, the same bits, as nothing fuses or reorders (step 105's
  benchmarks, in `f64`, didn't move). A `t build` option for it, or target features by name.
- [What else MNIST found](backlog/mnist-findings.md): `panic` of a formatted message, `for`
  with an `invariant`, and `String`s beside `&str`s.
- [What the maze agent found](backlog/agent-findings.md): the solver's 400 constraints per
  case with a struct's invariants in scope, `saturating_mul`, an array literal's
  refined elements, and `0..50`'s type.
- An index into a slice in three nested `for` loops, `a[i * n + k]`, isn't proved, though in
  two it is ("the proof exceeded the solver's checked integer arithmetic range"); a function
  whose parameters say the bounds is (`at` in `docs/105-float-speed.md`).
- Sums of what isn't a slice, in `sum`'s order: of an iterator of floats (a stack of partial
  sums, as a binary counter keeps), and of a function's values, `Σ (x_i - m)^2`, without a
  slice of the terms ("What it doesn't do" in `docs/108-sums.md`).
- The interpreter checks every slot of a list's buffer each time it's indexed (`RawBuf::slice`
  looks for one uninitialised), so filling a `List` by `l[i] = v` is quadratic: 4,000 values
  0.3 s, 16,000 4.3 s, where `push` takes 0.8 s for 16,000. Found writing step 108's family.
- A release build that tells the C compiler what the borrow checker proved of aliasing: a
  function's `&mut` slice shares no values with its other arguments, as Rust's `noalias` says,
  so a loop over both needn't be versioned for it. Compilers mostly honor `restrict` only on
  pointer parameters, so a slice's pointer would be passed apart from its length. Measure first
  with `bench/float/run.py`; telling it an index is in range bought nothing (docs/105).
- A call of an open opaque result, `-> impl Fn() -> u8` with no `with`, from a function that
  says its effects: the message says where the result's bound can say them, but offers no edit
  (it would add `with ..` to the bound, in the other function); see "What it doesn't do" in
  `docs/104-open-fn-bounds.md`.
- The math vectors (`scripts/math/vectors.c`) for the double-double paths' tables, `LN1`, `LN2`
  and `SINCOS` as `sincos_core` reads it: since step 106 only an input the quick path can't
  decide reaches them, so an input per interval needs a search for hard ones in each; and a
  second search for any branch of a slow path that none of the hardest reach.
- IEEE 754's other functions in turns, `tan_pi`, `asin_pi`, `acos_pi`, `atan_pi` and
  `atan2_pi`, once a program wants one (D3 of `docs/103-more-math.md`).
- Floats, what step 101 left out (`docs/101-floats.md`): refinements of floats (measures like
  `is_finite` first, so `{ x: f64 | x.is_finite() }`), `%` (exact, as C's `fmod`),
  hex float literals, a wrapper that's `Eq` and `Ord` by `total_cmp`, atomics of floats, and
  faster text (Ryu to write, Eisel-Lemire to read past the fast path: today reading 17 digits
  takes the interpreter about 160 ms). A posit type, if machines get them, would be `Eq` and
  `Ord`, beside `Float` under a shared supertrait.
- `sincos`, in `core/float/fix.t`, works around a bound the logic has had since step 124, that of
  `2 * i * (2 * i + 1)` from `i < 1000`: its `let i: { i: u32 | i >= 1 && i < 1000 } = if ..` can
  go, checked against MPFR as any change to `fix.t` is (`CLAUDE.md`).
- The math functions of `f64`, quicker still: since step 107 they're 1.1 to 5.9 times glibc's.
  `asin` and `acos` take a square root and a division in a row, where Taylor polynomials around
  a table's points, as CORE-MATH's, need neither; `pow` takes `ln_core`, the double-double
  `ln`, where a `ln` within 2^-76 by a bigger table would do; `sinh` and `cosh` read two tables
  ("What it doesn't do" in `docs/107-math-speed-rest.md`).
- Ranges, what step 118 left out (`docs/118-inclusive-ranges.md`): `s.slice(a..=b)`, a
  second method or a trait both ranges have, as Rust's `RangeBounds`; and open ranges, `a..`,
  `..b` and `..=b`, as expressions, which patterns have. Once a program needs one.
- `split` as a bounded iterator: it gives one piece more than it finds separators, two more of
  an empty one, so its bound is what's left plus two, which could pass the greatest `usize` for
  all the checker knows. Owner: a string's length at most the greatest `isize`, Rust's rule
  for every value, as an axiom of `str::len`? (`docs/110-variant-values.md`.) The same for a
  list's would let `nn`'s `Seq` add its layers' weights in a measure, where today it keeps the
  sum in a field, added by `checked_add` (t-libs' `FRICTION.md`).
- `Self::V` in an impl of an enum, called or not, says "`E` has no method `V`": write the
  enum's name. Found in step 110.
- A lint for a closure that only makes a variant, `|e| E::Io(e)`, now that `E::Io` is the
  function (step 110); t-libs, t-fmt and the libraries have some.
- Invariants the checker guesses, of other shapes, once a program needs one ("What it doesn't
  do" in `docs/123-counts-inferred.md` and `docs/130-one-way.md`): a count across nested loops,
  bounded by the sum of the inner iterators' `most()`; a list pushed one value a value,
  `out.len() + it.most() == m₀`; two values a loop changes together, `i + j == n` or `best <
  j`; one-way guesses of a start nothing's known of; and `skip`'s law, what it starts with.
- Where a one-way guess falls, the loop's note could say which and where, as a count's does:
  today it says that facts from before the loop aren't assumed (`docs/130-one-way.md`). The first
  walk knows where each that falls the first time round fell (`Walk::ahead`); the others need the
  walk that refuted them kept.
- Laws for `count`: at most what a bounded iterator has left, and the `len` of an exact one
  (the same section).
- Ranges of other integer types as bounded iterators: of `u8`s, `u16`s, `u32`s, their signed
  types' and `isize`s, and a `RangeInclusive` of 8 or 16 bits, each an impl like
  `Range<usize>`'s, once a program needs one ("What it doesn't do" in
  `docs/124-ranges-bounded.md`).
- A law at one type of another package's generic impl: proved from what the method says, it
  needs no body, so it could be checked in any package that sees both impls (the same section).
- An effect a function has unless a bound holds, `with panic unless T: Small`: a closure in
  its body has its effects whatever the bound, an impl's own method in place of such a default
  is refused the effect rather than checked under the bound, and there's one bound, of a type
  parameter (not `Skip<I>`); see "What it doesn't do" in `docs/92-where-a-bound-holds.md`.
- An invariant where a bound holds (`docs/93-invariants-where.md`): a field's refinement with
  one part that always holds beside one that hangs on a bound, and the same on a variant's
  field or a parameter.
- Second walks only where they're needed: a body that only reads a struct with a conditional
  invariant needn't be walked again under the bound (perf; needs a sound split of reads from
  writes).
- More iterator laws: `zip`'s length (needs `J: ExactSizeIterator` in the law), `&mut I` as
  an `ExactSizeIterator` (measures through `&mut` are refused, `docs/86-trait-contracts.md`),
  laws of derived and built-in `Eq` (derive would write bodies that can be checked), and
  blanket impls of a law's trait, refused today whenever any impl of the other trait unifies.
- Conditions beside an effect parameter or associated effect (`with {e, panic if ..}`,
  refused today; a call would keep the rest of the callee's effects and drop only the
  condition's), and conditions on trait methods, inherited as contracts are.
- A `panic(..)` in a branch the facts rule out still counts as an effect unless the walk
  knows the branch is dead; excusing it needs a proof of `false` per site (measure the cost
  first).
- Closures never meet blanket impls over `Fn` bounds (`impl<F: Fn() -> u8> B for F`), once a
  use appears.
- Two restrictions #148 names: a projection of a type with a concrete head in a trait
  method's signature or a struct field doesn't see that item's bounds (`<W<T> as Go>::e`
  says "`W<T>` doesn't implement `Go`"), and `Self::e` in a `let`'s type in an impl's method
  isn't the impl's own: since 0.139.3, where `Self` is the impl's type there, it says to
  write `<W as Go>::e`, which works, as `<Self as Go>::e` does.
- One copy of the program's impls: the checker's `Projections` keeps its own, kept equal to
  `Traits` by hand and an assertion (and `info.traits` for monomorphisation).
- A lifetime error names a lifetime implied by the one needed, not that one: `exprs(p: &mut
  Parser, close: Tok)` calling `expect(p, close)` says `close` must outlive `Parser`'s first
  lifetime, which follows from outliving its second, the one `expect` asks for.
- Patterns, once a use appears: consts of structs and enums (matching by structure), ranges of
  consts (`LO..=HI`), `x @ Some(_)`, and a name for what's left of an array (see "What it doesn't
  do" in `docs/100-patterns.md` and `docs/143-slice-patterns.md`).
- A `let` with a written type declares what its value's type says, not what's written:
  `let mut b: Box<u8> = f()`, where `f` gives a `Box<{ x: u8 | x < 3 }>`, refuses `*b = 5`,
  though nothing else sees the box (retrospective 23).
- `Box<<D as Two>::Y>` is a syntax error, "expected `;`, found `<<`": a type's `<` followed by a
  qualified path's lexes as a shift, which Rust's parser splits. `Box< <D as Two>::Y>` works
  (retrospective 28).
- A type alias as a path in an expression: `type F = f64;` then `F::from_bits(b)` says an
  alias "can only be used as a type". Natural in float code written for one type.
- An array's length named by a const isn't the same as its value: `let a: [u8; N] = [1, 2,
  3]`, with `const N: usize = 3`, says "expected `[u8; N]`, found `[u8; 3]`", and so does `[1;
  3]`. Found in step 135, whose stack of `DEPTH` is made by `core::array::from_fn`.
- A multiply-then-divide whose quotient fits where the product doesn't, `n * (n + 1) / 2` of a
  `u64` near 2^32.5, as a checked function: t-aoc26's eighth day divides the even factor first.
  `u128` stays out (`docs/11-integers.md`, "Design decisions worth noticing").
- A library of integers as large as they need to be: the owner's idea on deciding `i128`
  (2026-12-12). Not for t-aoc26's eighth and eleventh days alone: if it's built, because it's
  useful generally, or tests and guides the language's design.
- A closure whose body only panics gives `!`, so where nothing says its result it doesn't meet
  `Fn()`: `S { f: || panic("x") }` then `s.go()` says "`S<{closure}>` doesn't implement `Go`"
  (0.111.0 too). Its result could be `()` where a bound wants one, and the message could say.
- `IntoIterator` for t-libs' `Grid` and `HashMap` and std's `Args`, so `for` takes them.
- `Args::as_slice()`, a `&'static [&'static str]`, so that `main` can `match` on a command line,
  `["learn", rest @ ..]`: t-fmt, t-maze and t-mnist read theirs by `get(0)`, `get(1)`. An `Args` has
  nowhere to lend one from: its values are made as they're asked for.
- `Map` and `Set`, once a program needs them: `range`, `retain` and iterators from both ends
  ("What it doesn't do" in `docs/111-maps.md` and `docs/135-map-iter-mut.md`).
- An example of what's refused, or of what panics, in a doc comment: today it's marked `text` and
  nothing checks it. T's own docs have `// error:`, which isn't what `docs/144-examples.md`, D4,
  wants of a comment.
- `t test` of a library checks the whole library again for each of its examples ("What it costs" in
  `docs/144-examples.md`): once would do, for one with many.
- `t doc` doesn't show what an impl's method promises beyond its trait's, and t-libs' libraries
  have no pages on a site ("What it doesn't do" in `docs/142-library-pages.md`).
- Homebrew: `brew upgrade t` says there's no formula named `t`; check the tap's formula name.
- A look at the process for every project, in the owner's `CLAUDE.md`, with forge reporting
  CI times across repos, if t-lang's (each retrospective, in its `CLAUDE.md`) pays.
- Not decided, the owner's ideas for new programs: an embedded database (a B-tree over
  pages), an HTTP server (after an `Os` networking step), a graphical game (after C function
  pointers), compute shaders, a progress-bar library (once a T CLI needs one).
- Writing the compiler in T: not yet. First months without breaking changes to the core,
  checking about 10 times faster (the compiler is about 84,000 lines of Rust), and a seed in
  generated C to bootstrap from; t-fmt was the trial run, and it went well.
- [Traits with type parameters](backlog/trait-params.md), once a library trait can't be written
  without them: the rules they'd need, from the design pass of 12 Nov.

## Done

- What's used as another type is a value of its own wherever it's looked at, three holes in safe code since
  0.60.0 or before (0.152.5): `&m` of a `&mut` lent `m` and not `*m`, `&mut f` could have a function that
  panics written in one that can't, and `name == n`, of a `&str` and a `&&str`, compared a string with an
  address. Programs of the same kinds that stopped `t check` check too.
- A review of t-lang, whose code hadn't changed since the last one, so by programs written at random:
  five findings, first under Later, a hole in safe code before the rest.
- A review of t-aoc26, where only the pin has changed since the last one, so of what those two left
  out: two findings, first under Later, and more in the last ones' `t-aoc26-behind-t.md`.
- A review of t-lang, of the five changes since the last one above all, which hold: four findings, first
  under Later.
- The checker's tests catch all five breakages, of 60, that had it take a wrong program while
  `tests/t` passed: six new programs, and 84 lines that no program reaches are gone.
- `t lsp` checks what's there once a check ends, not each key's text in turn: 1.0 to 1.2 s behind who
  types in t-fmt's `main.t`, where it was 17 to 21. And a crash of the checker is said at the top of
  the program's open files, where it ended the server (0.152.4).
- `t run`, `t build` and `t test` make their temporary directories new, for their user alone: another
  user of the machine could make them first, and have `t` write over any file of yours (0.152.3).
- An array of values whose `discard` reads what they borrow can't outlive it: `t check` took one that
  did since 0.35.0, a use after free in safe code (0.152.2). Four more walks over a type forgot tuples
  or arrays, and a family now asks 28 rules of a value in each thing that can hold it.
- `t` in a git hook no longer moves the hook's repository, and can fetch in a server's `pre-receive`
  (0.152.1). Nor do `cargo test`'s own commits, run from one.
- A review of t-lang, whose code hadn't changed since the last one, so of what its tests can't see: the
  checker broken in 16,599 ways, `t lsp` as one types, `t` in git's hooks. Six findings, first under
  Later.
