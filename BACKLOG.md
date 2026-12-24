# Backlog

## Now

## Later

- Once GitHub Actions runs again (it's locked over a bill: forge-config's backlog): release
  0.145.2, which is merged with no tag, on crates.io and Homebrew, see that macOS and Windows pass
  on `main`, then move the ten programs' pins, with `forge bump` and t-aoc26's by hand.
- A chain of closures, each holding a pair of the last (`let p1 = (c0, c0); let c1 = move || {
  let _ = (p1.0)(); (p1.1)() };` and so on), takes `t check` twice as long a link: 27 seconds
  for 16 on 0.145.0. Since 0.145.1 it's refused at ten, for its lifetimes, but only once every
  closure's captures are worked out: 2.5 seconds for 20, and more than five minutes for 30. One
  whose first closure captures nothing has no lifetimes to be refused for: 13 seconds for 16.
- A closure that changes what it captured, called through a `&`, is told it can be called once:
  "this can't be called through a reference: `&{closure}` can be only once", of `let set = &|| { n
  = 2; }; set();`. It's `FnMut`, and wants a `&mut`; what it's told is an `FnOnce`'s (found by a
  mutant of 0.145.2's tests, and older).
- A method that a type hasn't is told nothing more: "`Stdin` has no method `read_bytes`", where an
  unknown function is told its `use`; nor is a module's missing item, "`sync` has no item
  `AtomicUsize`". The book's readers guessed `read_to_end` and `Atomic` from Rust. And a `String`
  asked for `str`'s `trim` or `chars`, or handed where a `&str` is wanted ("expected `str`, found
  `String`"), isn't told `as_str()`: the first refusals of someone new.
- A note names what nobody wrote, and a file a reader hasn't: "`{for}` is dropped here, which may
  call a `discard` that uses what it borrows (see docs/20-destructors.md)", of handles kept in a
  list and joined in a second loop (the book's chapter 9 shows it, and says what it means).
- `t check a.t b.t` prints the whole of `t --help` and ends with 2, with no line that says
  `check` takes one file.
- A write through a refined field that isn't proved, `self.hour = self.hour + 1` of an `hour: {
  h: u32 | h < 24 }`, has no `known here`, and its `required condition`, `h < 24`, is the first
  line again, in the field's letter (the book's appendix B shows it).
- `known here` leaves out the invariant of the loop it's in, and the note under it advises an
  `invariant` on a loop that has one: of `while n <= 10 invariant ring.len() == n - 1 {
  sure(ring.push(n)); .. }`, a push too many, the book's first reader was shown `ring.len <= 8`
  and no more.
- A `for`'s variable can't be named in its `invariant`, "cannot find value `i` in this
  invariant", so a claim that needs the count is a `while` with a counter of its own (the book's
  chapters 6 and 7, and its appendix B, say so).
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
- A compiled program that runs out of stack is killed by SIGSEGV with no message: the book's
  calculator on 100,000 nested parentheses, without its `DEEPEST`. The interpreter stops at
  10,000 nested calls and says so.
- A `for` over a `Zip` of what isn't `Discard` is told "a `for` throws its iterator away when it
  ends, and `Zip<Iter<&str>, IntoIter<Result<Kept, Error>>>` isn't `Discard`": the type that
  isn't, `Kept`, is three deep in it (the book's chapter 9, exercise 3).
- Small gaps in the library the book met: no `Iterator::take`; no `to_ascii_lowercase` of a
  `str`, which a `char` has; `zip` takes an iterator and not a `List`; and a `let n: Result<u32,
  _> = s.parse()` can't leave the error's type out.
- A termination check, for a function that asks for it: it says what gets smaller at each call of
  itself and each loop. None is checked today, so `fn f(n: u64) -> { r: u64 | r < n && r > n } {
  f(n) }` checks, and a function is a theorem only if its reader sees that it ends ("What isn't an
  effect yet" in `docs/07-effects.md` has what's hard: Landin's knot, a trait's methods).
- A call made for what it proves, and not run: `let _s = gauss(n);` proves that `n * (n + 1) / 2`
  is the sum, and costs `n` calls. After the termination check: `let _r = f(5);`, of the `f` above,
  proves `a[1000]` in range of any `a`, which is sound only as the call never returns.
- Deep: [Claims that call T's functions](backlog/claims-in-t.md): `sorted(a)`, a recursive T
  function, in a refinement, which can call only measures. After the termination check.
- Deep: [What's in an array, known to the checker](backlog/claims-in-t.md): `a[0] <= a[1]` in a
  refinement, and which values `a.swap(i, j)` or `a[i] = v` moved and which it left.
- Deep: [Claims T can't prove, proved in Lean](backlog/lean-claims.md): how a function says one,
  and its MIR written out as Lean. After the four above, for what they leave out of reach.
- [What t-chess's tests miss](backlog/t-chess-tests.md): its moves match perft's published counts,
  but a `safe` without `apply`, which takes no pawn en passant, passes all 20 tests, as does the
  computer without its promotion and en passant terms. `ai-mate.txt` is a game of two players.
- [t-chess's place in T](backlog/t-chess-standing.md), said three ways: its `CLAUDE.md` says it
  isn't updated for a new `t`, where eight pull requests since its port have followed T; t-lang's
  times it "at its commit pinned to that release", with no pin, and lists T's repos without it;
  forge-config's backlog would manage it. Nothing runs its games when T changes.
- Light: t-chess's docs. The README says it's written for `t` 0.77.0; it needs 0.140.0, for
  `main.run`. It and `main.t`'s doc say only `board::step` makes a square, where `main::square`,
  `show`, `apply` and `castles` make them by arithmetic the checker proves. FRICTION.md says the
  game "answers 200 recorded input scripts", of which 11 were kept. "colour" 5 times in `rules.t`.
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
  others take a minute each. The three take 42 s together on 0.145.0, where all of
  `tests/run.sh` takes 2.4 minutes: run them there too, and correct `CLAUDE.md`.
- Light: t-grep's docs. `CLAUDE.md`'s way to compare with ripgrep lacks `--no-require-git`,
  without which ripgrep reads no `.gitignore` outside a git repository, as in `git archive`'s
  tree. `bench/run.py` points to `backlog/grep.md`, gone since #277. The README's `-c` example
  says `search.t:14`, which is 13 now.
- [The test suite's speed](backlog/test-speed.md), what's left: #289 waited 4.8 minutes from its
  opening to its merge, where #224 to #227 waited 15.5 to 19.7, and the longest job is Windows's,
  4.0 to 4.1, two-thirds of it the build, the crate compiled, which nothing tried made much
  shorter (Next, in its details). Testing Windows on the pull requests that release alone, as
  macOS is, would leave Linux's longest, 3.6 to 4.2 on the last two runs: worth it only if those
  shrink.
- A goal the checker can't prove is printed without the parentheses of what's divided: `(x + 1) /
  2 == x` has the note `required condition: (x + 1 / 2) == x`, which reads as `x + 0`, and its
  "known here" the same.
- A condition that's false outright, `letter(30)` of an `i: { i: u8 | i < 26 }`, has the notes
  `required condition: false` and then that failing to prove it "does not show that it is false".
- [A drop that uses only what the drops it reaches can reach](backlog/drop-check.md): a
  `#[derive(Discard)] struct Walk<'a> { s: &'a Shared, l: List<u8> }` keeps `shared` borrowed to
  the end of its scope, as if the list's drop could use it, though it holds no reference: Rust's
  drop check accepts it, and t-grep moved its walk into a function of its own.
- [Waiting without spinning](backlog/waiting.md): `Mutex`, `Barrier` and t-grep's queue spin.
  Interpreted, t-grep takes 2.1 s on one thread and 7.3 on twelve; t-life's pool takes 75 s of
  CPU in 4.7 on a terminal; compiled, t-grep's twelve threads take 2.6 times one thread's CPU for
  `-c PM_RESUME` on Linux's tree, and 1.5 times ripgrep's time. A wait on an atomic and a wake,
  the system's futexes, under them.
- Slice patterns, `[path] => ..` and `[first, rest @ ..]`: t-grep matches
  `(c.paths.len(), c.paths.first())` instead ("No slice patterns" in its `FRICTION.md`).
- A sort of slices and lists: core and alloc have none, and t-libs' `regex` puts a class's ranges
  in order by an insertion sort of `class.t`'s own.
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
  `abc`, where ripgrep's does. In `regex`, then t-grep.
- [t-mnist's IDX reader on a bad file](backlog/t-mnist-idx.md): a header of 16 bytes whose count
  times its rows and columns passes 2^64 stops it with "integer overflow" (`idx/lib.t:87`, status
  101), where every other bad file is an `Error`. Labels of the wrong length are blamed on the
  images file, and no test reads a bad file.
- t-mnist's `tests/run.sh` checks `main.t` and `gpu/main.t` with `--deny-warnings`, but a
  dependency's warnings are its own (`tests/t/pkg_dep_warnings`), so `idx/`'s fail nothing: an
  unused import and an unused variable put in `idx/lib.t` pass. `t check --deny-warnings` of the
  directory checks all three, in the same 18 s.
- [Smaller ones in t-mnist](backlog/t-mnist-smaller.md): `CLAUDE.md`'s `backlog/ml-path.md`, gone
  since 5 Dec; FRICTION.md's wait for a manifest of several programs, which came in 0.141.0 and
  doesn't help; `gpu/main.t`'s "no model called" on stdout, and its write errors dropped; `Set`'s
  `side * side`.
- [t-fmt's syntax errors](backlog/t-fmt-errors.md): `tests/run.sh` checks only that t-fmt fails
  where `t fmt` does, and 5 of the 130 errors in t-lang's files give another message: two
  messages of steps 100 and 101 never came over. The README says they're t-lang's.
- A repeated `#[test]`, `#[intrinsic]`, `#[measure]`, `#[blame_caller]` or `#[kernel]` is taken as
  one, and `t fmt` drops the second. With a `///` between the two (`/// a`, `#[test]`, `/// b`,
  `#[test]`, `fn f() {}`), `t fmt` refuses: "the output is a different program; this is a bug in
  `t fmt`", and t-fmt prints the `/// b` moved. A syntax error in the parser's `head`, ported.
- [t-fmt behind T](backlog/t-fmt-behind-t.md): 45 of its 64 calls of `text::item` and
  `text::byte`, which panic where the checker couldn't prove an index, check as indexing on
  0.143.0; four tuple matches stand in for guards; FRICTION.md still says T has no guards.
- t-aoc26's CI runs `t test` alone, where every other T program's `tests/run.sh` runs `t check
  --deny-warnings` and `t fmt --check` too, and 12 of its 18 files aren't as `t fmt` writes them
  (155 lines it makes 341). Formatted, every day checks so and the 49 cases pass: then
  `tests/run.sh` with no case list runs all three, and CI runs it.
- [t-aoc26 behind T](backlog/t-aoc26-behind-t.md): FRICTION.md says `i128` waits on the owner,
  who decided it on 12 Dec, and links `tests/examples.tsv`, gone; days 7 and 12 keep workarounds
  for `values_mut` and `map_or`, and days 5 and 6 keep sets as `Map<u64, ()>`, each tried in a copy.
- [What t-aoc26's examples never reach](backlog/t-aoc26-untested.md): day 9's second try at an
  undecided edge, which a `panic` can take the place of with every case passing; day 11's count
  past 10^19; and every day's errors. Each is right today, against brute force and a count of 2^64.
- tcalc's evaluator can't panic, and the README says "its type says so", but nothing holds it to
  that: tcalc writes no `with`, so `eval`'s is inferred, and a `checked_add(*n, 0).expect(..)` put
  in it passes `tests/run.sh`. `eval` saying `with {}` checks today, and refuses a `+` added to it.
- A line of tcalc's input that isn't UTF-8 ends the session:
  `printf '1+1\n\xff\n2+2\n' | t main.t` says "error: stream did not contain valid UTF-8" and
  exits 1, `2+2` never read, where every other bad line is reported in its place and the next
  goes on. `read_line` has read the whole line when it gives `InvalidData`, so `session` can say
  so and go on.
- [tcalc at the least `i64`, and after a tab](backlog/tcalc-edges.md): `m % -1` of the least says
  overflow where it's 0, the least, which tcalc prints, can't be typed back, and a `^` after a tab
  is in the wrong column. No test has them, where 21 of the 22 lines its `#[test]`s check are in
  `main.run` too.
- tcalc's one dependency, t-libs' `hashmap`, pinned 119 commits behind (t-libs#34, 9 Nov), can go:
  `alloc::map::Map` (step 111) is looked up by a `&str` too, and with `use alloc::map::Map;` in
  `eval.t` and no `[dependencies]` in `t.toml`, `tests/run.sh` passes with the same transcript.
  Five other programs try T's packages. The README's paragraph on t-libs goes.
- [tcalc behind T](backlog/tcalc-behind-t.md): the README's `Box`es and `cargo install t-lang
  --version 0.32.0`, `CLAUDE.md`'s "`t` is an interpreter" and "no `std` yet", and four entries
  of FRICTION.md T has overtaken. Its messages are built a `push` at a time, where `Display` and
  `f".."` take `main.t` from 195 lines to 149.
- [t-nonograms' solver, which can freeze the game](backlog/t-nonograms-solver.md): its budget
  counts guesses, and each guess solves every line again. Of sixty random 30x30 puzzles `load`ed,
  three wait 15 to 36 s for "more than one solution" and three 91 to 94 s for "gave up", in
  silence, compiled. Solving only the guessed cell's row and column again took 36 s to 9.8.
- t-nonograms stops on a block within its line's length of the greatest `usize`: `load` of rows
  `18446744073709551615` and columns `1` ends the game, "integer overflow" at `line.t:118`,
  `i + block(clue, j)`, status 101. A block longer than its line can't fit: say so before adding.
- [t-nonograms' docs behind T](backlog/t-nonograms-docs.md): the README and `CLAUDE.md` say
  `t main.t` interprets, which it hasn't since 0.60.0; FRICTION.md's `into_ok`, and a `for` that
  told the checker nothing of its range; `CLAUDE.md`'s modules, `.gitignore`, a usage message.
- t-nonograms' transcript never gives the game a command line: `nonograms play 3`, the example
  in `main.t`'s doc and FRICTION.md, runs in no test (`main.t:118`). Nor do `undo` with nothing
  to undo, `new 0 3`, `new`'s and `play`'s usage, `hint` with no line to go on, or `solve` in a
  puzzle with more than one solution.
- t-nonograms' t-libs, 113 commits behind: `t.toml` pins `4bb7e6d` (t-libs#40, 10 Nov), and
  `grid` and `term` have changed since. On t-libs' `f782a1d` with t 0.143.0, `tests/run.sh`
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
- t-metal's t-libs, 101 commits behind: `shell/t.toml` pins `b1e77f0` (t-libs#52, t 0.85.0), and
  `hashmap` has changed since (t-libs#68, t-libs#94). On t-libs' `f782a1d` with t 0.143.0,
  `tests/run.sh` passes with the same transcript, so bump the `rev`.
- [t-life's pool keeps its cores busy on a terminal](backlog/t-life-pool-spins.md), paused or
  not: 75 s of CPU in 4.7 s, where `one` takes 0.01 s, as its threads spin at a barrier between
  frames. `spawn`, which took 0.04 s, could be the default on a terminal.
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
  error on stdout, "neighbour", and exit 0 on a bad command line.
- [t-maze's agent, never run in the interpreter](backlog/t-maze-interpreter.md): `learn.t`'s
  test, `tests/run.sh` and FRICTION.md say `t test` interprets a lesson. It has compiled tests
  since step 44, and CI interprets only the transcript, which never reaches the agent.
- [t-maze on a terminal it doesn't fit](backlog/t-maze-terminal.md): narrower than the help line,
  with an odd number of rows, the screen scrolls each frame and the maze's top wall is lost; a
  size bigger than the terminal can't be read. No test plays the size that fills the terminal.
- [t-maze's t-libs, 18 commits behind](backlog/t-maze-t-libs-pin.md), from before the graph moved
  to alloc's heap (t-libs#144). On main, one case of `main.run` needs blessing again. Every T
  repo's pin drifts, as `forge bump` moves only `t`: that's a forge check.
- Seven `panic`s in t-maze's agent that the checker now proves can't happen: five "a network for
  another view" and two "a walk past the last". Without them it checks with `--deny-warnings`.
- [Smaller ones in t-maze](backlog/t-maze-smaller.md): the limit on a walk's steps spelled four
  ways, `around` twice, "colour" where the owner writes "color", and `main.t`'s doc without the
  agent.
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
  `invariant`, both in T already.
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
  back moved; `tests/extern.rs` takes more output than said; the docs' fragments are only parsed.
- [What nothing reads](backlog/unread-code.md): five of `Info`'s maps, which every thread fills
  and `parallel.rs` takes in and compares, unread since step 32; `exhaust::variant_inhabited`,
  whose doc says the walk uses it; four `pub` methods and a field.
- [Docs behind the code](backlog/stale-docs.md): README's lints (17 of 26), keywords, names of
  consts, what the checker trusts and a test command that runs nothing; four comments in `src`;
  and of Later, MNIST's `panic` and `for` and the bound of `2 * i * (2 * i + 1)`, done already.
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
  case with a struct's invariants in scope, `sort`, `saturating_mul`, an array literal's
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
- The logic can't bound `2 * i * (2 * i + 1)` from `i < 1000`, a product of two linear terms
  in one variable, though it bounds `i * i`; and the message's "known here" leaves out the
  range it did know. Found in step 102 (`sincos` in `core/float/fix.t` works around it).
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
  consts (`LO..=HI`), and `..` in slice patterns, which don't exist yet (see "What it doesn't
  do" in `docs/100-patterns.md`).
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
- `Map` and `Set`, once a program needs them: `range`, `retain` and iterators from both ends
  ("What it doesn't do" in `docs/111-maps.md` and `docs/135-map-iter-mut.md`).
- Doctests: the code in doc comments checked and run (`README.md`, Tests, calls them the
  natural next step).
- API docs of core, alloc and std, from their doc comments (a `t doc`), on the site beside the
  book and the reference: what a reader looks up most, and T has none.
- Homebrew: `brew upgrade t` says there's no formula named `t`; check the tap's formula name.
- A push's run on `main` whose macOS job gets no runner in 15 minutes fails, and since #261 no
  pull request waits for it, so nothing re-runs it: ad277e5's `compiled` on macOS was cancelled
  so, where its other macOS job passed. A real failure on macOS hides among those until the next
  release's pull request: re-run them, by hand at each session's start or by something of
  forge's, or say which failed for want of a runner.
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

- 0.145.2: a closure may be given one that's written after it. How each captures what it does is
  worked out after that of the closures it depends on, not in the order they're written: `let id =
  |k| k; let keep = || *s + 1; id(keep)` stopped `t` at "`{closure}: core::mem::Copy` asked before
  the closure's captures were known", on every release tried. Where there's no such order the closure is
  refused, as its type would have itself in it.
- 0.145.1: a closure that holds another holds what that one borrows. Its type has the other's
  lifetimes among its own, in its fields' types and in its signature, where they had none since
  0.8.0: `outer = move || keep()` outlived what `keep` borrowed, and safe code read a box that
  was freed; `run(|| keep())` stopped `t` at "region `Erased` wasn't numbered", as the book's
  chapter 9 found. And a closure written in another has lifetimes named for it: named alike,
  what its body needs of them was asked of the outer one's, a second hole as old. A closure whose
  type would have itself in it is refused, and one of more than a thousand lifetimes.
- T's book, its first edition: a preface, ten chapters, a program each, and four appendices, in
  `book/` and on the site, every listing and session of it run by `tests/docs.rs`. Two readers
  with only the book wrote seven programs from it, and what they tripped on is fixed in it, or
  is at the top of Later where it's `t`'s to fix.
- A review of t-chess, with nothing in particular in mind: three findings, at the top of Later.
- A review of t-grep, with nothing in particular in mind: four findings, at the top of
  Later.
- T's site on GitHub Pages, `lkurcak.github.io/t-lang`: the README, the reference and the design
  notes as an mdBook with no Rust Playground buttons, built by `scripts/site.py`, which lists the
  notes in their steps' order and fails on a link that goes nowhere, and published by a
  `pages.yml` of t-lang's own; the repo's homepage.
- A rename, an editor's or a naming warning's fix's, checks the renamed program as `t check`
  does, not with every library body in full: `t check` of a program with one badly cased name
  0.25 s where it took 1.34, and `lsp`'s tests half as long. And Windows builds none of the
  test binaries it doesn't run, and `programs_check_the_same_every_way` is two jobs: Windows's
  job 4.0 and 4.1 minutes on CI where it took 4.5 to 4.7, the halves 2.4 to 2.8 where it took 4.1
  to 4.3, and its own wait from opening to merge 4.8 minutes.
- The library's unit tests in a Linux job of their own, `test (unit)` (forge#67's `unit-tests:
  linux`), so no platform's test job builds the crate again for them, and the generated families
  in three binaries of a job each: Windows's job 6.0 to 6.5 minutes to 4.2, Ubuntu's 6.2 to 2.6.
  Defender's scanning off and a Dev Drive, tried on Windows's runners, made its build no quicker.
- The interpreter's run-time refinements worked out once, not at every call, its maps and the
  measures' hashed with `Fx`, and `math` checking each program once and keeping the C compiler's
  work: `generated`'s job 2.7 to 3.6 minutes on CI, where `main`'s last five took 4.1 to 6.8.
  And what `compiled`'s cache keeps, copied by `cp`: a copy the test wrote was "Text file busy".
- What the C compiler made of each program of `compiled`, kept between CI's runs (forge#66's
  `test-cache`, and the sanitizers' own): its job 4.2 minutes to 2.4, macOS's 5.4 to 3.5, the
  sanitizers' 4.5 and 5.5 to 2.9 and 3.3.
- Step 137, 0.145.0: what t-grep found. A length is at most the greatest `isize`, so one more
  fits, and what a measure's result says is known; `first` and `last` say the length;
  `to_digit`'s bound; `Chars::as_str`; `invariant a, b`; an `Error`'s kinds, Rust's; a list
  known empty has every refinement, so t-libs' `regex` keeps its lists of threads; and the note
  of a drop names the value that holds the reference.
