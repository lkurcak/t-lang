# Changelog

## 0.154.5 (2027-01-02)

`t fmt` leaves a comment where you put it, and refuses no program for one.

### Fixed

- A comment before the `}` of a struct or enum with a refined field came out after
  the `}`, above whatever was next. One at the end of that `}`'s line, or of an
  alias's, `type A = u8; // bytes`, went to a line of its own.
- A comment inside a function's result type, or after the `{` of an empty `mod`,
  had `t fmt` refuse the file, "this is a bug in `t fmt`". A result with a comment
  in it is printed with the parameters one to a line.
- A blank line between two comments was lost where a block or a list had nothing
  else in it. So was one between a comment and a `sealed trait`, a `pub` type or
  trait with a doc comment or an attribute above the comment, or a generic
  parameter that starts with `const`, `effect` or `unsized`.
- A comment after a nested function's `#[blame_caller]` moved above it.
- After `) {` and a comment, a comment on the body's first line was taken as lined
  up with it, and moved to the right with it.

### Changed

- Comments under one after a `{` are the block's own, never lined up with it.

## 0.154.4 (2027-01-01)

`t` leaves nothing behind: no program running, and no new copy of the libraries
each time an editor starts.

### Fixed

- `t run` that was killed, by a `timeout` in a script, say, left the program it had
  started running, with nothing to end it, and its temporary directory. Now `t`
  becomes the program, on Linux and macOS: any signal sent to `t` is sent to it,
  `SIGKILL` too, and the program removes the directory as it starts. What checking
  it took, 100 MB at least, is given back while it runs.
- `t test` that was killed left the test it was waiting for running. On Linux the
  test ends with it; on macOS it still goes on.
- `t lsp` wrote new copies of core, alloc and std at each start and never removed
  them, 780 KB a time. They're in `t`'s cache now (`$T_LANG_CACHE`, or the
  system's), once for each build of `t` whose libraries differ.
- A library's file that an editor opened again after a restart, as from a saved
  session, was checked as a package of yours, and an error shown in it: "only
  `core`, `alloc` and `std` can declare an intrinsic". It's still a library's, and
  so is one that's open from before an upgrade of `t`.

### Changed

- A program stopped by a signal ends `t run` by that signal, where `t` used to end
  with 128 and the signal's number. A shell's `$?` is the same.
- A program whose `unsafe` code, or a C library, uses an address that nothing is at
  says so itself before the signal stops it, built with `t build` too: "runtime
  error: an address that nothing is at was used". `t run` alone said it, of those it
  ran.
- The crate on crates.io holds what builds `t` and what says what it is, not the
  tests, the docs or the backlog: `cargo install t-lang` downloads 1.6 MB, not 3.8.

## 0.154.3 (2026-12-31)

A program in raw mode sees a key however late it looks for one.

### Fixed

- `raw.wait(deadline)` gave `false` without looking for a key when `deadline` was
  past already. A game whose frames took longer than it gave them never saw a key
  again, and in raw mode Ctrl-C is a key too, so only a `kill` from elsewhere
  stopped it. It looks once, whatever the time, and waits for nothing if the
  deadline is past: `raw.wait(clock.now())` asks whether a key's there.
- Helix and Neovim color `f32`, `f64`, `char` and `str` as built-in types, and a
  refinement's `|` as an operator. A function of your own named `swap` or
  `replace` isn't colored as built in.

## 0.154.2 (2026-12-30)

`t check` has an answer for programs that stopped it, or that it never ended on.

### Fixed

- `t check` never ended on a function whose effects have themselves in them, by
  calls of an `impl Fn()` or an `impl Iterator` made of a closure that calls the
  function again. It says so, and which bound would say what they are:
  `impl Fn() with F::e` (`docs/24-visibility.md`). Where a bound does, it checks.
  Nor on some functions that call themselves at bigger and bigger types. And of
  a dozen such calls in one another, `wrap(wrap(wrap(..)))`, it took 30 seconds
  where it takes one.
- A function that calls more than 256 different closures or `impl Fn()`s was told
  that its effects "grow without end".
- These stopped `t check`, with a backtrace: `1 | (2 | 3)` in a pattern, which is
  right, and checks; `match Some { f => .. }`, too; `for x in f {}` and `f?` of a
  closure `f`; `call([|| 1])` and `chain(Some(|| 1))`, where a function or an
  iterator is wanted; `2.0(x)`; `|| &None` and `|| || f(&n)?;`, whose types
  nothing says; `by f(x);` where `f(x)` is found to give nothing back only later;
  and an effect `unless T: Copy` of a closure, in a function with a mistake in it.
- `|| Ok`, a closure that gives a variant, checks. It was told that its type would
  have itself in it.
- A `for` over what a function given a closure returns behind an `impl
  Iterator`, `for x in evens(|x| ..)`, was refused, as it wasn't known that the
  iterator could be thrown away.
- A program nested deep, or a sum of many terms, ended `t` where its main
  thread's stack did: on Windows at 222 terms. `t` runs on a stack of 64 MiB.
- `t build script`, of a source with no `.t`, or with an `-o` that names a source,
  wrote the program over it. It's refused, and so is a directory's name.

### Changed

- `t` allocates with mimalloc. On Linux it takes a quarter less time to check and
  to build, and a big program half as much memory again.

## 0.154.1 (2026-12-29)

A closure can capture a value of any type that `t check` takes.

### Fixed

- A closure that captured what a function gives behind an `impl`, a generic
  iterator's `I::Item`, or an array whose length is a const, checked, and then
  stopped `t build` and `t run`: "no C type for `impl ..`". `let h = halver();
  let twice = move |x| h(h(x));` did, and so did any generic function that puts
  an item it's given in a closure. In a list or a struct, or copied, it stopped
  the interpreter as well. So did a closure used as a function that takes or
  gives a value of such a type. Since 0.60.0 or before.
- A closure whose calls do what calls of an `impl Fn` do, as `|h| h(8)` of one,
  or one that calls the function that returned it, stopped both: "effect ..
  left after monomorphising".
- An `impl` whose associated type is made of itself, as the `Item` of `fn f() ->
  impl Iterator<Item: Discard> { (0..3usize).map(|_i| f().next()) }`, is refused.
  It checked, and stopped `t build`.
- `t check` never ended on a function whose result holds, behind its `impl`,
  what the function gives for a closure written in it: `fn f<G: Fn() +
  Discard>(g: G) -> impl Discard { Some(f(|| {})) }`. It's refused.

## 0.154.0 (2026-12-28)

`&text` is a `&str` where one is wanted (`docs/146-lending-with-ref.md`).

### Added

- A `&String` is used as a `&str` where that's wanted, and a `&List<T>` as a
  `&[T]`, `&mut` too, as a `&[T; N]` has been since 0.88.0: `tally(&text)` for
  `tally(text.as_str())`. It's the same call, so what's known of what it lends,
  and what can't be done while it's lent, are the same. `as_str()` and
  `as_slice()` are still there, for a method, a `match` and a comparison.

### Changed

- A `String`, a `List` or an array given where a reference to what it holds is
  wanted is told to lend it: "expected `&str`, found `String`; a `&` lends one:
  `&s`".

### Fixed

- `&name`, of a `name: &str`, was refused where a `&str` is wanted, and `&b`, of
  a `Box` of an array, where a slice is, though a `&&T` and a `&Box<T>` can be
  used as a `&T`.

## 0.153.0 (2026-12-28)

What's written is given, and what's read is given back
(`docs/145-taking-what-is-written.md`).

### Added

- `Iterator::take`: the first `n` values. The checker knows how many it gives, and
  it never asks for one more.

### Changed

- `put`, `line`, `String::of` and `panic_with` take a value, so it's
  `out.line(f"{n} {p}")`. What lent it, `out.line(&f"..")`, is right still. A
  `String` given and not lent is moved: `line(&name)` keeps `name`.
- `Stdin::read_to_string` and `ReadFile::read_to_string` take nothing and give a
  `String`, as `fs.read_to_string(path)` does. **Breaking**:
  `alloc::io::read_to_string(&mut input, &mut text)` does what they did.

## 0.152.5 (2026-12-28)

What's used as another type is a value of its own, wherever it's looked at.

### Fixed

- `name == n`, of a `&str` and a `&&str`, compared a string with what's at an
  address, read past it, and said `false`: so `names.filter(|n| name == n)`
  found nothing. So did each comparison whose right side has more references or
  boxes than its left, as a `&u8` and a `&Box<u8>`. Both sides are followed to
  the same type now, as an argument is. Since 0.60.0 or before.
- `&m`, of a `&mut` variable `m` given where a `&&T` is wanted, lent `m` and not
  what it points to, so safe code could free that under it, and read it:
  `let r = get(&m); *m = List::new();`. Since 0.35.0 or before.
- `&mut f`, of a function that can't panic, was taken for a `&mut` of one that
  may, and one that does could be written in `f`: a `main` that says `with {}`
  panicked. And `&mut m` for a `&mut &T`, through which a variable that isn't
  `mut` could then be written to. Both are refused, with why. Since 0.35.0 or
  before.
- These stopped `t check`, "relating `str` to `&str`", or the like: a `&&str`
  or a `&Box<T>` that a call gives, where a `&str` or a `&T` is wanted; `&s`
  where that's a `&&str` and a `&&T` is wanted; `let s: &str = m;` of a `&mut
  &str`; and `&f` of a closure `f` where a `&fn()` is wanted.

### Changed

- `if first { &m } else { &z }`, with `m` a `&mut T` where a `&&T` is wanted, is
  refused: `&m` lends a temporary there, which goes away with its branch.

## 0.152.4 (2026-12-27)

`t lsp` keeps up with who types, and outlives a crash.

### Fixed

- `t lsp` checked the program again for each key, each in turn, so in a big
  program it fell behind: after two seconds of typing in t-fmt's `main.t`, the
  errors shown were of text that was gone for 17 to 21 s more, and a hover, or
  formatting as the file is saved, waited as long. It checks what's there once
  a check ends, 1.0 to 1.2 s after the last key.
- A program that crashes the checker ended `t lsp`, and the help for every
  other open file with it. It says so at the top of that program's open files,
  "`t` crashed, which is a bug in `t`", and goes on.
- A change of several files, as a rename's, is checked once they've all
  changed, and not after each, which showed errors of names half renamed.

### Changed

- `t lsp` answers a request about a place in a text that's been typed over
  since, as a hover, with the error `ContentModified`, unless that text has been
  checked. A request for hints gets the newest text's.
- Formatting and the outline, which are of a file's text alone, don't wait for
  a check, so diagnostics may come after their answer.

## 0.152.3 (2026-12-27)

`t` writes its temporary files only in directories it made.

### Fixed

- On a Linux machine with other users, `t run`, `t build` and `t test` took a
  temporary directory that was there already, named by their process's number,
  which any of them could make beforehand. A link in it had `t` write its C
  over any file of yours, and the program it compiled there was theirs to
  replace before it ran. It now makes its own, which only you can write in.

### Changed

- A `TMPDIR` that isn't there is an error, "cannot make `..`", where `t` made
  it.

## 0.152.2 (2026-12-27)

What's true of a value is true of it in a tuple or an array.

### Fixed

- An array of values whose `discard` reads what they borrow could outlive it,
  and `t check` said nothing: dropping the array then read freed memory, in
  safe code. "`x` doesn't live long enough" is said of an array now, as it was
  of a tuple or a struct. Since arrays came (0.35.0).
- A type that holds itself in a tuple or an array, `struct A { x: (u8, A) }` or
  `enum Tree { Leaf, Node([Tree; 2]) }`, is told that it "contains itself".
  It overflowed `t`'s stack, and `t lsp` ended with it. So is one that does by
  what an impl says an associated type is.
- An impl for a tuple or an array with a lifetime in it, `impl<'a> Keep for
  (&'a i64, u8)`, can have that lifetime in an associated type: a call that
  gave one stopped `t` with a panic.
- `(Ticket { n: _ }, 0) | (Ticket { n: _ }, _)` uses the `Ticket` up, as each
  side takes it apart. It was refused, "isn't used up on every path"; and of a
  type with a `discard` of its own, the `discard` ran, which taking a value
  apart skips.

### Changed

- `struct A { x: [Option<A>; 0] }` is refused too, though an array of none has
  no `A` in it: a type may hold itself only through a pointer, whatever the
  array's length.

## 0.152.1 (2026-12-27)

`t` in a git hook leaves the hook's repository alone.

### Fixed

- A git hook, or a `git rebase --exec`, is run with variables that say which
  repository it's in, and `t` handed them on to the `git` it fetches packages
  with. In a linked worktree, fetching a package that wasn't in the cache
  detached the user's `HEAD` at the dependency's commit and filled the index
  with its files, and `t` said only that it couldn't tidy the checkout. The
  commits and the files were left, so `git checkout -f <branch>` put it back.
  In a server's `pre-receive`, nothing could be fetched. Since git dependencies
  came (step 27).

## 0.152.0 (2026-12-25)

An example in a doc comment works, or `t test` says it doesn't.

### Added

- `t test` of a library checks and runs the examples in the doc comments of
  what it exports: each code block, unless its fence says it's something else,
  as ```` ```text ```` does. An example is a program of its own that depends on
  the library, so it has its `use`s, and what works in it works for whoever
  copies it. It's statements, or items and then statements, or has a `main`. One
  whose `main` takes the `Os` is checked and not run, which `t test` says
  (`docs/144-examples.md`).
- core, alloc and std have 90, for what's looked up most: `t doc
  List::push`, `t doc Condvar`, `t doc Fs::read_dir`.

### Changed

- A library's bare ```` ``` ```` blocks, and its ```` ```rust ```` and
  ```` ```t ```` ones, are examples now, so `t test` may fail where it passed.
  What isn't to be checked is ```` ```text ````.
- An example is colored as T where an editor shows it, over a name.

## 0.151.0 (2026-12-25)

A slice is matched by how long it is, and what's in it.

### Added

- Slices have patterns: `[]`, `[a, b]`, and with a `..` for the values the
  others don't name, `[first, ..]` and `["play", .., last]`. `rest @ ..` names
  what's left, a slice: `[x, rest @ ..] => *x as u64 + sum(rest)`. What they
  bind is borrowed, `&` or `&mut` as the slice is, and the parts of a `&mut`
  one can all be written to at once (`docs/143-slice-patterns.md`).
- An arm knows how long its slice is, and what's left of it, so `xs[0]` in the
  arm of `[_, ..]` needs no check, and a function that goes on with `rest`
  `ends by xs.len()`.
- `t` says which slices a `match` misses, `` `[_, _, _, ..]` not covered ``,
  and which arms none gets to.

### Changed

- A pattern in `[..]` of a `List`, a `str` or an array of any length is told
  what lends a slice, `xs.as_slice()`, with a fix.
- `x @ p` is told that only a slice's `..` can have a name, where it was an
  unexpected character.

## 0.150.0 (2026-12-25)

The library says what it has.

### Added

- `t doc <name>` prints what the libraries say of a name, from its doc
  comment: `t doc List::push`, `t doc core::iter`, or `t doc push`, for each
  thing called that. A type has its methods with it and the traits it has, and
  a trait what an impl writes and what has it. A name that isn't there is
  told what is: `HashMap`, `alloc::map::Map`. With no name it prints the
  libraries and their modules (`docs/142-library-pages.md`).
- `t doc shapes/ Side` does the same for the library in a directory, or in a
  file, and for what it depends on.
- `t doc --out <dir>` writes a page of Markdown for each module, where what a
  doc comment names in backticks is a link. `--source <url>` links each thing
  to where it's written.
- T's site has those pages of core, alloc and std:
  `lkurcak.github.io/t-lang/library/core.html`.

## 0.149.0 (2026-12-25)

A thread that waits for another sleeps.

### Added

- `core::sync::Condvar`, where threads wait for what's in a `Mutex` to be as
  they want it. `c.wait(&m, |q| q.pop_front())` calls the closure as `m.lock`
  does, until it gives `Some`, and gives back what's in that. After each
  `None` the thread sleeps, until whoever changes what's there calls
  `c.wake_one()` or `c.wake_all()` (`docs/141-waiting.md`).
- `Atomic<u32>` has `wait(v)`, which sleeps while what's in it is `v` and
  gives back what's there instead, and `wake_one()` and `wake_all()`, for
  whoever changes it.

### Changed

- A thread that waits at a `Mutex` or a `Barrier` sleeps, where it looked
  again and again and kept a core busy: on Linux by a futex, and on macOS by
  condition variables. Programs do the same as before, for less of the
  processor's time. Waking a thread takes some microseconds, so many threads
  that wait for each other every few of those are slower for it: t-life's
  pool on a small board, by up to a half with more than 16.
- `t run --interp` stops with "deadlock" where every thread waits for
  another in any way, a mutex locked in its own closure too, and says where
  each does. It ran for ever, unless they all waited to `join`.

## 0.148.0 (2026-12-25)

Slices and lists sort.

### Added

- `s.sort()` puts a slice's or a list's values in order, least first,
  `s.sort_by(|a, b| b.cmp(a))` in the order a closure says, and
  `s.sort_by_key(|r| r.time)` by a key of each. Values that tie stay in the
  order they were in. None of them allocates: `sort` has no effects and
  `ends`, and the others do what their closure does. They only ever swap
  values, so what's neither `Copy` nor `Discard` can be sorted
  (`docs/140-sorting.md`).
- Comparing two strings, or two slices or lists of what ends, says that it
  `ends`, so that sorting them does.

### Fixed

- An error names a library's type in full where its path starts like that of
  a trait of the prelude: `Ordering` with no `use` was told to be imported by
  `use Ordering;`, as `core::cmp::Ord` is shown as `Ord`.

## 0.147.2 (2026-12-25)

A refused proof says what's wanted and what's known in the program's own
terms, and says when what's wanted is false.

### Changed

- A condition that's false whenever the program gets to it is told so, "this
  is false whenever the program gets here: the value is 30", where every
  refusal said that failing to prove one "does not show that it is false".
  It's what's known that shows it: `n <= 25` after `if n > 30`. And its
  `required condition` is the condition, `i < 26`, where it was `false`.
- `known here` has the bounds of a `for`'s variable: `0 < i; i < n` in
  `for i in 1..n`, where it had only the range of its type. What decides a
  condition that others are known under is taken out of it, a bound beside a
  tighter one is left out, and two that meet are said as `n == m`
  (`src/check/refine/logic/known.rs`).
- It has what was learned of a value that has changed since, said of what's
  there now: after `i = i + 1` in a `while i < n`, `i <= n`, and after a call
  that gives `ok == (old(self.len()) < 8)`, in a loop whose invariant is
  `ring.len() == n - 1`, `the value == (n <= 8)`. What can't be said so is in
  the note at the change: "mutable lending invalidated facts about the
  previous value of `*ring`: ring.items.len() < n".
- A refusal of a value written through a field or a reference, or given
  where a type argument is refined, has the notes the others have: of
  `self.hour = self.hour + 1`, `required condition: self.hour <= 22` and
  `known here: self.hour <= 23`, where the first was `h < 24` and there was
  no second; and `l.push(n)` to a `List<{ x: u8 | x < 9 }>`, which had none.
- Where more is known than a note has room for, it's what's of the condition's
  own values that stays. The range of a value's type is left out where
  tighter bounds are known, as are how `/` rounds by the sign of what it
  divides and another package's fields that it doesn't export.
- A value inside another, an `Option`'s or a list's, is said to be false "of a
  value that may be there: 99", as there may be none.
- A loop that has an `invariant` is told that only that is assumed each time
  round, and that it can say more, where it was told to have one.
- `core::num::greatest::<usize>()` is said so, not
  `2 * core::num::greatest::<isize>() + 1`; `self.width`, not `(*self).width`;
  and a `bool` by its name, `!done`, not `done <= 0`.

### Fixed

- What's divided has its parentheses: `(x + 1) / 2 == x` was said as
  `(x + 1 / 2) == x`. A quotient has them only where it's multiplied.

## 0.147.1 (2026-12-25)

A name that isn't there is told what is.

### Changed

- The error for a name that nothing here has goes on with what was most
  likely meant, where the checker can tell, and with a fix for editors
  where that's one thing to write (`src/check/meant.rs`):
  - a method, field, variant, variable, item, type or trait that's there and
    is spelled nearly so, or in some of the same words: "`Stdin` has no method
    `read_bytes`; it has `read_line`, `read_to_end` and `read_to_string`",
    "`sync` has no item `AtomicUsize`; it has `Atomic`";
  - a method of what a method lends: "`String` has no method `trim`; what
    `as_str()` gives has one: `text.as_str().trim()`", and `l.iter().map(f)`
    for a list's `l.map(f)`;
  - a function that does it: `core::num::wrapping_add(a, b)` for
    `a.wrapping_add(b)`, `core::mem::swap(&mut a, &mut b)` for
    `a.swap(&mut b)`, `core::num::greatest::<u8>()` for `u8::MAX`;
  - what makes one, for Rust's `clone`, `to_string`, `to_owned` and
    `to_vec`: `String::from("a")`, `String::of(&n)`, `List::from_slice(s)`,
    and of a type that's `Copy`, the value itself;
  - where it is, for a path that begins elsewhere, or has Rust's name for
    it: `core::mem` for `std::mem` and for `mem` alone, `alloc::map::Map` for
    `std::collections::HashMap`, and a `use` for a trait, or for an item of
    another of the program's modules, as there was for the libraries' types.
- A value of one type where another is wanted is told of the method that
  lends it as that, or the function that makes one of it: "expected `str`,
  found `String`; `as_str()` lends one: `s.as_str()`", "expected `String`,
  found `&'static str`; `String::from` makes one: `String::from("a")`", and
  `s.as_str() == "a"` for `s == "a"`.
- A path that names a type where a value is wanted, or the other way round,
  says so: "`Square` is a type, not a value", where it said that the module
  has no item `Square`. And one that starts with what's neither a type nor a
  module says that, "unknown type or module `mem`", where it said "type".

What's named is always there and can be named from where the error is: not a
private field, a method that isn't exported to it, or a library that its
`t.toml` doesn't list.

### Fixed

- The type after `as` can be an alias, `type Byte = u8;` and `n as Byte`,
  which was an "unknown type `Byte`"; and one that `as` doesn't convert to is
  told so, where it was unknown too.

## 0.147.0 (2026-12-25)

A call made only for what it proves.

### Added

- `by f(x);`: `f` is checked as in any call, what it ensures and what its
  result's type says is known after it, and it isn't run. So a lemma costs
  nothing: `by even(n);` proves that `n * (n + 1) / 2` leaves nothing over,
  where `even(n);` calls itself `n` times for it. It can have no effects,
  calls only what says it `ends`, and moves or changes nothing that's there
  after it: whatever can't be left out is refused, with why
  (`docs/139-by.md`). `by` is still a name wherever a name can be.

## 0.146.0 (2026-12-24)

A function that says it `ends` is checked to.

### Added

- `ends`, after a function's effects: whatever it's given, it returns,
  panics or aborts. `ends by b` says what's less in each call that leads
  back to it, an integer of its parameters, and `ends by m, n` of several
  that the first that changes is. So `fn gcd(a: u64, b: u64) -> u64 with {}
  ends by b { if b == 0 { a } else { gcd(b, a % b) } }` always gives its
  value back, and `fn f(n: u64) -> { r: u64 | r < n && r > n } with {} ends
  by n { f(n) }`, which "proves" what isn't so by never returning, is
  refused (`docs/138-ends.md`).
- A loop's `ends by hi - lo`, last before its body: what's less each time
  round, checked in any function. In one that ends, a `for` over a range, a
  slice, a list or any other `BoundedIterator` needs none, and every other
  loop has one.
- 392 functions of core and alloc say that they end.

## 0.145.3 (2026-12-24)

A compiled program that runs out of stack stops, and says so.

### Fixed

- A thread that runs out of stack never goes on in the next one's. Below
  each thread's stack was a page where nothing is, 4 KiB, to stop it, and
  a function's frame could be bigger and not be written where it met that
  page: a recursion of functions that are given arrays of 64 KiB passed
  it, and safe code changed the values in another thread's array, or
  crashed, since threads came (0.56.0). Now each page of a frame is
  touched as it's made (`-fstack-clash-protection`, given to the C
  compiler for either target), and 1 MiB below each thread's stack is kept
  empty, for C libraries and compilers that don't (C5 of
  `docs/33-c-backend.md`). gcc as Ubuntu builds it touched them already.

### Changed

- A compiled program that runs out of stack, on any thread, says `runtime
  error: stack overflow` and ends with 1, as when the memory runs out,
  with all it wrote before written out and the terminal put back if it was
  raw. It was killed by a segmentation fault, which said nothing, and what
  it wrote last was lost. Dropping a long list of boxes was enough. A
  segmentation fault that isn't the stack's is a signal still, and `t`
  says what makes one: `unsafe` code, or a C library's.

## 0.145.2 (2026-12-24)

A closure may be given one that's written after it.

### Fixed

- How a closure captures what it does is worked out after that of each
  closure it's worked out from, wherever each is written. Whether a value
  of a closure's type is copied or moved, whether it may be thrown away and
  how it's called are what that closure captures, and closures were taken
  in the order they're written: `let id = |k| k; let keep = || *s + 1; let
  same = id(keep);` stopped `t` with "`{closure}: core::mem::Copy` asked
  before the closure's captures were known", where the first two lines the
  other way round checked. So did a `move` closure of a variable later
  given another closure, `let f = move || slot.is_none(); slot = Some(||
  1u8);`, and one that takes such a variable apart or moves it. Each checks
  now (L4 of `docs/06c-closures.md`).
- A closure that takes by value a variable it's later put in, `let f =
  move || slot.is_none(); slot = Some(f);`, or that's given itself and does
  something with it, is refused as one that borrows it is, "this closure's
  type would have itself in it", where it stopped `t`.

## 0.145.1 (2026-12-23)

A closure that holds another holds what that one borrows, and one written
in another has lifetimes of its own.

### Fixed

- A closure's type has the lifetimes of each closure in its fields' types
  and in its signature among its own. So `outer = move || keep()` borrows
  what `keep` does, and can't outlive it, and nor can one that holds a
  tuple or a struct with `keep` in it, one that's given it, `|k| k`, or one
  that gives it, `move || keep`. The `keep` in them had no lifetimes, since
  0.8.0: nothing related the closure around to what the one inside
  borrowed, and safe code read a box that was freed, `let outer; { let s =
  Box::new(41u64); let keep = || *s + 1; outer = move || keep(); }
  outer()`. And `run(|| keep())`, of a generic `run` and a `keep` that
  captured a `&str`, stopped `t check` with "region `Erased` wasn't
  numbered": the book's chapter 9 met it, lending each thread of a grep
  the closure that says which lines are wanted (L1 of
  `docs/06c-closures.md`).
- A closure that gives a closure of its argument, `|x: &Box<u64>| move ||
  **x`, gives one that borrows for as long as the argument does, whatever
  each call picks: the lifetimes of a closure's type in a result are
  worked out as a reference's are. What it gave borrowed nothing, and
  outlived the box.
- A closure written in another closure has what its body needs of its
  lifetimes asked where it's made. Every closure's lifetimes were named
  alike, and the borrow checker goes by the names: where both closures had
  some, it asked the outer one's, and nothing where the inner one is made.
  So in `let x = || { .. let r; { let n = Box::new(5); let get = |_y: &u8|
  &*n; r = get(&0); } *r }`, of an `x` that borrows two variables, `r`
  outlived `n`, since 0.8.0, where the same lines outside `x` were refused
  (L3 of `docs/06c-closures.md`).
- A closure that takes in, with `move`, a reference another closure gave,
  `let r = first(&s); let read = move || **r;`, no longer stops `t` with
  "region `Result(..)` wasn't numbered".

### Changed

- A closure whose type would have itself in it is refused: "this
  closure's type would have itself in it: it captures `slot`, of type
  `Option<{closure}>`". `let f = |g| n; f(f)` is one, which was accepted,
  and so is a closure that borrows a variable it's later put in, which was
  refused for the borrow. Its lifetimes would be among its own, with no
  end; Rust refuses them too (L2 of `docs/06c-closures.md`).
- A closure's type may have a thousand lifetimes, one for each in the
  types of what it holds, takes and gives, those of the closures there
  too: a closure that holds two of another has twice as many, and ten such
  steps are refused, "this closure's type would have 1024 lifetimes".
  0.145.0 took such a chain of 16 in 27 seconds, and one of 18 in more
  than two minutes.
- A lifetime in a closure's result that's known only once the function's
  types are, as that of `let f = |_x: &u8| None; let v: Option<&i64> =
  f(&k);`, is worked out as one written there is: here, as nothing flows
  into it, it's the parameter's, so `v` borrows `k`. It was fixed where the
  closure's made, whatever the body gave.

## 0.145.0 (2026-12-20)

Step 137: what t-grep found. See
[docs/137-t-grep-found.md](docs/137-t-grep-found.md).

### Added

- A slice's, a `str`'s, a list's and a `String`'s `len()`, and a list's
  `capacity()`, are at most the greatest `isize`, as every value takes a
  byte: so `i + 1` of an `i <= s.len()` fits, and so does the sum of two
  lengths. A buffer of more than `PTRDIFF_MAX` bytes runs out of memory,
  and `Ptr::slice` of one stops the program. What a measure's result
  says, `{ n: usize | n <= .. }`, is known wherever it's a variable; it
  can't name `self`.
- `first` and `last` give a `Some` exactly when the slice or list isn't
  empty, and `get` and `get_mut` exactly when the index is below its
  length.
- `char::to_digit(radix)` gives a digit less than `radix`.
- `Chars::as_str`, what's left of the string.
- `invariant a, b`, as `invariant a invariant b`, a comma after the last
  too. `t fmt` writes each after its own `invariant`, as before.
- A list or a deque known to be empty has every refinement of its
  values: emptied with `clear`, it can be taken to be of anything again,
  as t-libs' `regex` keeps its lists of threads in its `Cache`.
- `ErrorKind`'s `NotADirectory`, `IsADirectory`, `DirectoryNotEmpty`,
  `ReadOnlyFilesystem`, `FilesystemLoop`, `StorageFull`, `QuotaExceeded`,
  `FileTooLarge`, `ResourceBusy`, `ExecutableFileBusy`, `InvalidFilename`
  and `OutOfMemory`, Rust's, each with its own words, and
  `InvalidInput` from `EINVAL`: `not a directory (os error 20)`, where it
  was `input/output error (os error 20)`.

### Changed

- `ErrorKind::Other` says "other error", not "input/output error", and
  a name in a directory that isn't UTF-8 is `InvalidFilename`, "invalid
  file name", not `InvalidData`. A `match` of every `ErrorKind` needs the
  new kinds, or a `_`.
- A loop or a function that adds lengths may no longer need `with
  panic`: `t check` warns of each that doesn't.

### Fixed

- The note on a value moved out while a drop keeps it borrowed names the
  value whose drop that is, one dropped after the move that may hold the
  reference, where it named the first drop between the borrow and its
  last use: a `for` loop's iterator, or a value with no reference in it.

## 0.144.0 (2026-12-19)

Step 136: directories, metadata and an exit status. See
[docs/136-directories.md](docs/136-directories.md).

### Added

- `fs.read_dir(path)`, what a directory holds, read whole: a `ReadDir`,
  an iterator of `Result<Entry, Error>`, each `Entry` its `name`, a
  `String`, and its `kind`, a `Kind`: `File`, `Dir`, `Symlink` or
  `Other`, the entry's own, so a link is a `Symlink`. The entries come in
  the order of their names' bytes, without `.` and `..`, the same on every
  file system, compiled or interpreted. A name that isn't UTF-8, Linux's
  bytes or Windows' UTF-16 with half a pair, is an `InvalidData` error in
  its place, and the rest come after it.
- `fs.metadata(path)`, a path's `kind` and `len`, following a symbolic
  link, and `fs.symlink_metadata(path)`, not following one.
- `std::ExitCode`, which `main` may give back: the status the program
  ends with, 0 to 255, `ExitCode::new(2)`, `success()` or `failure()`.
  `t run`, compiled or interpreted, `t test`'s transcripts and a built
  program end with it. A grep's 0, 1 and 2 are the first to need it.

## 0.143.0 (2026-12-15)

Step 135: a map's values changed in place. See
[docs/135-map-iter-mut.md](docs/135-map-iter-mut.md).

### Added

- `Map::iter_mut`, each key with its value to change, in the keys' order,
  as `for (k, v) in &mut m` gives, and `Map::values_mut`, each value to
  change: `for v in m.values_mut() { *v = *v / 3; }`. Each is bounded by
  the map's length, so `enumerate` of it can't panic, and the map has as
  many keys after. Safe T, with no `unsafe`: the iterator keeps what's
  left of each node's pairs on its path, not the nodes. t-aoc26's seventh
  day asked for it, to divide every value of a map, and built a second
  map instead.

## 0.142.0 (2026-12-14)

Step 134: `map_or`, `map_or_else`, `is_some_and` and `filter`. See
[docs/134-option-methods.md](docs/134-option-methods.md).

### Added

- `Option`'s `map_or`, `map_or_else`, `is_some_and` and `filter`, as
  Rust's: `best.map_or(d, |p| min(p, d))` is the least of the two, or `d`
  where there's no `best`. Each asks for `Discard` only of what it throws
  away, so `map_or_else` and `is_some_and` are there for an `Option` of
  something linear, and `filter` isn't. Where `is_some_and` says yes, the
  `Option` is known to be a `Some`, so `unwrap` after it can't panic.
  t-aoc26's twelfth day asked for `map_or`.

## 0.141.0 (2026-12-14)

Step 133: several programs. See
[docs/133-several-programs.md](docs/133-several-programs.md).

### Added

- Programs that share modules: a `t.toml` lists the files beside it that
  programs of its package start in, other than `main.t`, as `programs =
  ["part1.t", "part2.t"]`. Each reads its modules' files from its
  directory, as `main.t` does, so `mod inventory;` in both is the one
  `inventory.t`; each has the package's dependencies and libraries, and
  `unused_dependencies` isn't given for such a package, as one program
  alone needn't use each. A file listed is no module's, and a library's
  directory lists none. The language server checks a module's file with
  the listed program that has it.
- `t test` and `t check` of a directory, or with no path of `.`: each
  program and library under it, found by walking it, each `main.t`,
  `lib.t` and file a `t.toml` lists, past directories whose names start
  with `.`. `t test` prints each one's path, then its tests and runs, then
  how many of all passed and failed and which failed. A `t.toml` that
  lists a file that isn't there fails, as a program that doesn't check
  does. t-aoc26's first day asked for both.

## 0.140.0 (2026-12-14)

Step 132: transcripts. See
[docs/132-transcripts.md](docs/132-transcripts.md).

### Added

- A program's transcript: `main.run`, beside `main.t`, holds runs of the
  program, each with what it prints and how it ends, in cram's shape:

  ```text
    $ aoc 1 < example.txt
    186276
    $ aoc 3 < example.txt
    error: expected at most one part argument, 1 or 2
    [1]
  ```

  `t test main.t` runs each, after the tests, compiled or with `--interp`
  interpreted, as `t run` would run it in the program's directory: the
  first word is its name, the others its arguments, quoted or not, and
  `<` a file its input. What it printed is what it wrote and what it
  wrote where errors go, in order, and a last line in brackets says how it
  ended, where it didn't end with status 0 after a line break: `[1]`,
  `[101]`, `[signal 11]`, `[no newline]`. Lines that don't start with two
  spaces are prose. A run's messages name the program's files from its
  directory, so a transcript says the same wherever `t test` runs. Where a
  run printed something else, `t test` shows the diff from the transcript,
  and `t test --bless` writes it there. A filter picks runs by where they
  are and what they run. There's no shell: no pipes, variables or
  redirections but `<`. Six of T's programs had a script for this;
  t-aoc26's first day asked for it.

## 0.139.4 (2026-12-13)

A parameter of a struct or enum that no field mentions holds what it says.

### Fixed

- A lifetime parameter no field mentions borrows for as long as it says,
  as a field `&'a ()` would: `struct Arg<'a> { at: Ptr<u8> }`, made by
  `fn of(x: &'a u32) -> Arg<'a>`, keeps `x` borrowed while it's used. It
  was bivariant, related to nothing, so an `Arg` outlived what its address
  was of, and safe code that called `unsafe` code counting on `'a` read
  what was gone. t-libs' `cuda` holds a `&'a [u8]` it doesn't need for
  this, as it found (its `FRICTION.md`).
- A type parameter no field mentions is held, as a field `T` would be: an
  `Of<&'a u32>` isn't an `Of<&'static u32>`. And what's known of the values
  of such a `T` in one is what's said of them where its type is written: an
  `Of<usize>` isn't an `Of<{ y: usize | y < 3 }>`. A struct that held no
  `T` had no values of it to the refinement walk, which every refinement is
  true of, so an index read through an address of 7 was proved below 3.
  Rust refuses such a parameter and asks for a `PhantomData`; T takes it
  as covariant, Rust's `PhantomData<&'a ()>` and `PhantomData<T>` (V1 of
  `docs/05-ownership.md`).

## 0.139.3 (2026-12-12)

Messages: twelve that said something else than what was wrong, three of
them t-aoc26's, and the two gaps behind two of them.

### Fixed

- `Self` in a method of an impl is the impl's type wherever a type is
  written: a `let`'s type, a cast's, a closure's parameter's, a type
  argument, `size_of::<Self>()`, and `greatest::<Self>()` in its
  signature's refinement. It was only so in the signature's types and in a
  path, `Self::new()`, and each of the others said "unknown type `Self`".
  Where it's no type, a function nested in a method or one of no impl, the
  message says where it is one.
- A struct or enum named in a `where` clause was "unknown type `W`", in
  what the clause bounds and in its bounds' types, `where T::Out:
  Src<Item = W>`: what the names there mean was never worked out. Now a
  bound's type is found, and `where W<T>: Two` says a `where` clause bounds
  a type parameter, `Self`, or an associated type of one.
- `&s[a..b]` of a slice, an array or a list said "expected `usize`, found
  `Range<usize>`". It says `[..]` takes one index, and that the values
  from one to another are `s.slice(a..b)`, or `slice_mut`'s where it's
  written through, with no `&` before it.
- A range of literals that nothing gives a type, `for _ in 0..3`, said to
  write `core::ops::Range::<i64>::new`. It says to write the type after one
  of its ends, `0usize..3`.
- A parameter's refinement that names a parameter after it said "cannot
  find value `width` in this refinement". It says a refinement names only
  the parameters before it, and to put `width` first or say it in
  `width`'s type.
- A `for` whose pattern can fail to match, `for (C::A, x) in a`, said
  "non-exhaustive `match`: `Option::Some((C::B, _))` not covered", of the
  `match` it's made into. It says the pattern in the `for` is refutable,
  and what of the iterator's values it doesn't cover.
- A function that says an effect with a condition, `with panic if n ==
  0`, and calls what an open bound gives was told to say `with {panic if n
  == 0, F::e}`, which is refused, as a condition can't be beside an effect
  parameter. It's told to say `with {panic, F::e}`, and why.
- `t check`, `t run` and `t mono` with no file said "cannot read
  `check`". They print the usage, as `t test` and `t build` do.
- A blanket impl of another package's trait, `impl<T> Ord for T`, said
  "`Ord` and `T` are both `core`'s". It says `T` is any type, so only the
  trait's package can implement it for them all.
- An `old(..)` that reads more than the four levels kept of what a
  parameter held said the condition "could not be represented by the
  supported reasoning". It says what was there at the call isn't kept that
  deep.
- An effect a function has unless bounds hold listed every bound on the
  way, `Enumerate<Enumerate<I>>: BoundedIterator` and `Enumerate<I>:
  BoundedIterator` and `I: BoundedIterator`. It leaves out those the
  others imply: `I: BoundedIterator`.
- A failed proof of a value a loop assigns before it reads it, `j4 = j3`,
  said the assignment invalidated facts about its previous value, of which
  there were none, as the loop's head had forgotten it: since 0.138.2,
  whose first walk of a body reads each of a loop's variables at its head.
  An assignment over a value no fact is of, and the proof isn't of, is
  said as the loop's change, with the loop's note, as before. One over a
  value an invariant or a condition is of says what it said.

## 0.139.2 (2026-12-11)

What fewer facts prove after a walk that knew more. See "What a walk after
another doesn't try" and D9 in [docs/130-one-way.md](docs/130-one-way.md).

### Fixed

- The logic makes at most 64 lemmas of products in a proof, and made them
  product by product: what a guess of a loop said of a factor, a bound of
  three variables, made products whose lemmas took all 64 before a
  constant bound of a product after it, which the walk without the guess
  had room for. Since 0.139.1 that walk doesn't try again what the one
  before failed, so a function was refused that 0.139.0 took. Past 64 the
  logic now makes the lemmas of equations, and of inequalities of one
  variable or none, before those of inequalities of two, and those before
  those of three; a proof whose inequalities are of one variable or none,
  or with 64 lemmas or fewer, has the lemmas it had, in the order it had
  them.
  Of 1,500 random loops of `scripts/guess_loops.py`, 14 are kept that
  0.139.1 refused, the two 0.139.0 took among them, and one has a proof
  not tried that would succeed, where 37 had; with their effects
  inferred, 31 prove 32 operators more and one two fewer, as a guess that
  held falls. The C of T's programs and of `tests/t` is the same.

## 0.139.1 (2026-12-11)

What step 130 still cost. See "What a walk after another doesn't try" and
"A variable a `for` counts with" in [docs/130-one-way.md](docs/130-one-way.md).

### Fixed

- A walk with guesses after another tried again each proof the one before
  had failed, which knew more, and failed it again: where proofs fail for
  want of what no guess says, nearly all of each walk's time. Now it
  doesn't try them. 300 random loops of `scripts/loops.py` check in 87.0
  s, from 103.0 (0.137.0, 87.1), each with the verdict it had; t-fmt's
  check takes 839 ms, from 859 (0.137.0, 802). The note of why such a
  proof failed is what the walk before found, which can differ: that it
  hit a limit of the logic's, where the walk would have found it unproved.
- Since 0.138.0, a variable a `for` counts with was guessed to only go up,
  or down, in a walk after the others, once one had found it went that
  way: a walk more of 88 of the random loops' 300 bodies, which proved
  nothing, and a guess of another value that held only with it had fallen
  by then. Now it's guessed with every other value, and the first walk's
  trial drops the way it doesn't go. A field that only goes up as such a
  variable does, and such a variable four loops deep, are kept, where
  0.139.0 refused both. Where a failed proof takes both of its bounds in
  loops one in another, that it only goes down falls a loop a walk: three
  enumerated loops whose sum can overflow take four walks with guesses
  where they took two, and check in 0.43 s, from 0.50 (0.137.0, 0.44).

## 0.139.0 (2026-12-11)

Step 131: queues, heaps and chains. See
[docs/131-queues-and-chains.md](docs/131-queues-and-chains.md).

### Added

- `alloc::deque::Deque<T>`, a double-ended queue in a buffer used as a
  ring: `push_back`, `push_front`, `pop_front` and `pop_back` in constant
  time, but when it doubles its buffer, as a list does; `d[i]`, `get`,
  `front`, `back`, `as_slices`, `iter()` from either end, `for x in d`,
  `collect`, `truncate`, `clear`, `contains`, `==` and `{:?}`. A
  breadth-first search takes from its front what it puts at its back.
- `alloc::heap::Heap<P, V>`, values each with a priority, given back
  least priority first: `push(p, v)`, `pop()` giving `(p, v)`, `peek()`,
  `from_list` in linear time, `into_sorted`, `collect` of pairs. Only
  priorities are compared, so a value needn't be `Ord`, and values of
  the same priority come out in no particular order. It replaces t-libs'
  `heap::Heap<T>`, which compared whole values and gave them alone.
- `it.chain(other)`: `it`'s values, then `other`'s, of iterators of the
  same items, fused where it switches, and double-ended where both are.
  It's no `BoundedIterator`, as the two may have more values than a
  `usize` counts, and what it gives isn't taken to be what its first
  iterator gives.
- `core::iter::once(v)`, an iterator of `v` alone, exact in its length, so
  `lines().chain(once(""))` is a string's lines with an empty one after.

### Fixed

- A closure kept in a sealed adapter was walked knowing what the
  adapter's iterator gives without asking whether `Iterator`'s methods
  could get an item from elsewhere, which only the walk of an adapter's
  own items asked (since 0.98.0). Core's methods never could, so no
  program reached it; `chain` would have, had it said `with J::e`.

## 0.138.2 (2026-12-10)

One-way guesses that fall the first time round. See "Which guesses fall
the first time round" in [docs/130-one-way.md](docs/130-one-way.md).

### Fixed

- Since 0.138.0, a body whose proof that `s + i` fits failed was walked
  again with the guess that `s` and `i` only go down, which falls at once,
  where each goes up: a walk that proved nothing more, of 15 of t-fmt's
  bodies. Now the first walk tries the guesses a walk with them would
  make, the first time round its loops, from what it read at each head and
  each edge back, and a walk with guesses is made only where one's left,
  or a count may be guessed, without those that fell. t-fmt's check takes
  808 ms, from 833 (0.137.0, 794), and the CPU time it took on 0.137.0;
  three enumerated loops, one in another, whose sum can overflow, take
  1.05 seconds, from 1.72 (0.137.0, 1.01). What's kept is the same, of
  every test program and each of T's:
  a guess that falls the first time round falls in a walk with guesses,
  but where it holds only by what a count's guesses say of a value nothing
  knew of as its loop started.

## 0.138.1 (2026-12-09)

Retrospective 29, of steps 129 and 130. See "How it runs" in
[docs/129-guards.md](docs/129-guards.md).

### Fixed

- A `match` guard could point the reference what's matched is found
  through at another value: `r = b` in a guard of `match *r`, or `s.r =
  b` of `match *s.r`. The arms after it were then tried on that value,
  which the last of them may have no arm for, and the guarded arm bound
  what its pattern names from it once the guard held: an `E::P(x)` arm
  read an `E::Q`'s number as `x`'s reference, and `*x` read whatever
  address it was, in safe code, since 0.137.0. A `match` with guards now
  holds a shallow borrow of each reference or box on the way to what it
  matches, as rustc's fake borrows do, so a guard can read it, and change
  what else is behind it, but not give it a new value.

## 0.138.0 (2026-12-08)

Step 130: what a loop keeps of what it lends. See
[docs/130-one-way.md](docs/130-one-way.md).

### Added

- At the head of a `for`, `while` or `loop`, each integer the loop
  changes that was known as it started, a variable, a field, or a measure
  of what the loop lends `&mut`, `values.len()`, is guessed to only go up,
  `t >= t₀`, and to only go down, `t <= t₀`; those that hold wherever the
  loop goes round are kept as invariants, with none written, as step
  123's counts are. So what was last in a list before a loop that pushes
  to it is still in it (t-aoc26's eighth day), a power of two from 1 is
  never 0, an index counted down from a length is in range, and a binary
  search's `hi` stays at most the length. A place is guessed of only the
  ways a proof the first walk left undone could use, and a variable a
  `for` counts with only where each time round it went that way. The
  interpreter checks each guess kept at the loop's head.

### Changed

- What a guess now keeps of a loop's values is no longer forgotten at
  its head, so a `with panic` a loop needed may no longer be: `t check`
  warns of each that isn't.

## 0.137.0 (2026-12-08)

Step 129: guards on `match` arms, and `&` in patterns. See
[docs/129-guards.md](docs/129-guards.md).

### Added

- A `match` arm can have a guard, `Some(x) if x > 3 => ..`: the arm runs
  where its pattern matches and its guard holds, and where it doesn't,
  the arms after it are tried. A guard is a chain, as an `if`'s
  condition, `if let Some(y) = f(x) && y > 0`, what its `let`s bind there
  in the arm too. It reads what the arm's pattern binds in place, as
  through a `&`: it can't move it, assign it, or borrow it as `&mut`, and
  it can't change the value matched. An arm with a guard covers nothing,
  so the arms without one must cover every value. What a guard proves,
  its arm knows. A measure's arms can't have one.
- `&p` and `&mut p` in a pattern match a reference of their kind in the
  value's type, and `p` what it points to, what `p` binds copied out:
  `Some(&Location::Resolved(point))` of an `Option<&Location>`, `for &(x,
  y) in pairs.iter()`, `|&(x, _)| x`. `&&p` is `&(&p)`.

## 0.136.2 (2026-12-07)

A proof that fails past enumerated ranges. See "What a lemma follows
from" in [docs/61-proof-search.md](docs/61-proof-search.md).

### Fixed

- A proof that fails, where a product's lemmas refute most of its cases,
  looked at every case up to the limit of 512: each lemma said it
  depended on every split above its case, so a case refuted with one
  skipped nothing. Now a lemma says the splits of the atoms it follows
  from. Two nested loops, the inner over `(0..r).enumerate()`, with a sum
  of a product of its index there that can overflow, in a function whose
  effects are inferred, took 2.6 seconds to check, and take 0.24; with a
  second enumerated loop inside, 70 seconds, and 0.43 (0.131.0 took 0.15
  and 0.17). Since 0.132.0.
- How many cases a proof took could change from one run of `t` to the
  next: Fourier–Motzkin kept one of two equal constraints by the order
  the standard library's hash visited them in. It hashes with rustc's
  `FxHasher` now, which takes about half as long: t-fmt's check is a
  sixteenth quicker.

## 0.136.1 (2026-12-07)

Retrospective 28, of steps 125 to 128. Nothing those four rest on broke.
See "Checking past a range" in
[docs/124-ranges-bounded.md](docs/124-ranges-bounded.md).

### Fixed

- A proof that fails past loops over ranges took up to nine times as
  long as it needed: a measure's `if`, as a range's `most()` is, was said
  as two disjunctions, which split into three cases that can hold where
  one disjunction of two cases says the same. Two nested loops, the inner
  over `(0..r).enumerate()`, with a sum of a product of its index there
  that can overflow, in a function whose effects are inferred, took 23
  seconds to check, and take 2.6 (0.131.0 took 0.2). Since 0.132.0. Two
  enumerated loops still take over a minute; what's left is on the
  backlog.

## 0.136.0 (2026-12-07)

Step 128: a range by a step. See [docs/128-step-by.md](docs/128-step-by.md).

### Added

- `(a..b).step_by(s)`: `a`, then `a + s`, `a + 2 * s` and so on, each
  below `b`, a `core::ops::StepBy<T>` of any integer type, adding `s`
  once a value. Where adding would pass the greatest value of its type,
  it stops. The step is of the range's type and is `{ s: T | s > 0 }`: a
  call that can't prove it's more than 0 is refused. A `for` over one
  knows `a <= x` and `x < b`, as over `a..b`, and of `usize`s it's a
  `BoundedIterator`, by what's from its start to its end, so `enumerate`
  and `count` can't panic and a count kept by hand in a `for` over one is
  guessed. `start()`, `end()` and `step()` say what it has left.

### Changed

- What the checker knows of a product follows the case's equations: a
  case the lemmas about products don't refute is tried again with the
  bounds of every name an equation of two names makes equal to a factor.
  A `for` over `0..n`, or over a stride of it, knows its item is below
  the iterator's `end()`, which is `n`, where `while i < n` knew `i < n`:
  so `i + 64` is proved in one, as it was in the other, where `n * n` is
  a length. A case proved before is proved as it was.
- `bench/float/matmul.t`'s tiles, and its Rust and C, step by strides.

## 0.135.0 (2026-12-06)

Step 127: `collect`, and equality bounds between projections. See
[docs/127-collect.md](docs/127-collect.md).

### Added

- `it.collect()`: an iterator's values, in order, in the collection said
  where it goes, `let l: List<u8> = it.collect();` or
  `it.collect::<List<u8>>()`. A `List<T>` is made of `T`s, a `String` of
  `char`s, a `Map<K, V>` of `(K, V)` pairs, a later value of a key
  replacing an earlier one, and a `Set<K>` of `K`s, a value given again
  thrown away.
- `core::iter::FromIterator`, what `collect` makes: its `Item`, what it's
  made of, `empty()`, one with nothing in it, and `push(x)`. A
  program's own collection implements it, and `collect` makes that too.
  It has no method generic in a type of its own, as Rust's `from_iter`
  is, so a `collect` in an impl's generic method isn't a possible
  polymorphic recursion.
- An equality bound can say a projection is a type with projections in
  it: `B: Layer<Num = A::Num>`, in a function's, an impl's, a trait
  method's, a struct's or an enum's bounds, and an opaque type's,
  `-> impl Iterator<Item = I::Item>`. Bounds whose right side, worked
  out with the others and the impls, comes back to their left, as
  `A: Tr<X = B::X>, B: Tr<X = A::X>` or `T: Tr<X = Box<T::X>>`, are
  refused where they're written.

### Changed

- What an adapter gives is still known from what its iterator gives
  now that `Iterator` has a method whose bound says what its items are,
  `collect`'s: an equality with the associated type of a trait whose
  methods only take values of it, as `FromIterator`'s `Item`, gives a
  method no item (lemma I5).

## 0.134.0 (2026-12-06)

Step 126: strings in the libraries. See
[docs/126-strings.md](docs/126-strings.md).

### Added

- `s.split_once(pat)`: what comes before where `pat`, a `char` or a
  `&str`, is first found, and what comes after it, or `None`:
  `"12->5".split_once("->")` is `Some(("12", "5"))`. The two pieces
  together are no longer than `s`, which a function that can't panic can
  count on.
- `s.replace(from, to)`, alloc's: a `String` of `s` with `to` wherever
  `from` is found, front to back, none overlapping, as Rust's:
  `"1212".replace("12", "5")` is `"55"`.
- `x.join(sep)`, alloc's, of a slice, an array or a `List` of anything
  `Display`: each value as `f"{x}"` writes it, with `sep` between each
  two. `["a", "b"].join(", ")` is `"a, b"`, and `[1u8, 2, 3].join(" ")`
  is `"1 2 3"`.

### Changed

- A method a library other than core adds to a type built into the
  language, as alloc's `str::replace`, is found only in a package whose
  `t.toml` lists the library, as a path into it is, and only where
  neither the type's own methods nor a trait in scope has one of its
  name: so listing alloc never changes what a call that checked already
  means. Calling one counts as naming the library, for the warning about
  a library listed and never named, which is now given once the bodies
  are checked. A library can't add a method a type already has.

## 0.133.0 (2026-12-06)

Step 125: keywords that are ordinary words, as names. See
[docs/125-keywords-as-names.md](docs/125-keywords-as-names.md).

### Changed

- T's own keywords, the ones Rust doesn't have, `with`, `ensures`,
  `invariant`, `law`, `effect`, `sealed`, `unsized` and `export`, are
  names wherever a name can be: a function `with`, a method `effect`, a
  variable `sealed`, a field `export`, a type parameter `effect`, a
  module `law`. Each is a keyword only where no name can be, or where the
  token after it says it's no name: `export x: u8` is a visibility and
  `export: u8` a field, `<effect e>` an effect parameter and `<effect:
  Copy>` a type parameter. Rust's keywords stay reserved, and one used as
  a name still says it's a keyword. A rename, or a naming lint's fix, to
  one of the words works, and the tree-sitter grammar reads them as names
  too, so an editor colors a function `with` as a function.

## 0.132.4 (2026-12-06)

A type whose values would take more bytes than a 32-bit machine's
greatest `isize`, 2147483647, is refused on every machine, and a length
that's written must fit in a 32-bit `usize`. See "How big a type can be"
in [docs/22-arrays.md](docs/22-arrays.md).

### Fixed

- `size_of::<[u64; 2305843009213693952]>()` was 0 built, as its 2^64
  bytes wrapped, and the interpreter called it the checker's mistake; a
  build that used a type over C's `ptrdiff_t`, `[u8; 4611686018427387904]`,
  failed in the C compiler, "array is too large" (retrospective 24). Now
  the type is refused, as it's checked where it's concrete as written (`t
  check` too), and as the program is lowered where it's made at a copy's
  types: `[x; 1000000000]` in a generic function is refused at `u64`, and
  not at `u8`.
- A const of such a type was made as its value was worked out: `const A:
  [u8; 3000000000]` aborted the checker, allocating 240 GB. Its type is
  refused first, and what working out a const makes at a copy's types
  before it runs.
- A length or a const parameter's argument over 4294967295, `[(); 4294967296]`
  or `f::<4294967296>()`, was a `usize` no 32-bit machine has, where a
  `usize` literal or a const that big is refused. It's refused as they are.

### Changed

- A type is too big as the C backend lays it out, on a machine whose
  `usize` is 32 bits and on one whose is 64 (`src/size.rs`): an enum's tag,
  a struct's padding and a 32-bit machine's 4-byte words count, so
  `Option<[u8; 2147483647]>` is refused, and `[usize; 268435456]` isn't. It's
  of every type, behind a reference too, and a closure's captures together.
- `tests/t/array_too_big_for_memory.t`, a parameter of `&[u8;
  1000000000000]`, is `big_array_inhabited_once.t`, of two billion.

## 0.132.3 (2026-12-06)

A type with a function in it is known as well where the function's
effects are still being inferred as where they're known. See E1 of "Why
it's sound" in [docs/82-item-invariants.md](docs/82-item-invariants.md).

### Fixed

- A function given as a value forgot what it gives wherever its effects
  were inferred together with its caller's: `for v in l.iter().map(half)`
  knew nothing of `v`, for a `half` that says `-> { r: u8 | r < 128 }`,
  where `half` and the function with the `for` call each other. Or where
  a name said they might, as which functions are inferred together goes
  by the names in their bodies: where `half` had a `let step` and the
  caller a nested `fn step` (retrospective 27, by a test's two names).
  The proof that needed it failed, or `panic` was inferred. Since 0.93.0,
  where a function first kept what it gives as a value.
- The same of an impl's own contract and of its measure, at a type with
  such a function in it: `h.small()` was what the trait says, not `Held<F>`'s
  `{ r: u8 | r < 50 }`, and `t.count()` not its impl's `self.n`.

### Changed

- The refinement walk asks which impl is such a type's at whatever the
  function's effects turn out to be (`Traits::select_ahead`): the impl it
  finds now, if no other impl of the trait could be for a type this one
  becomes; none, if none could be; and else it's not known yet, and
  nothing's taken, as before. An impl for a function's type is found by
  its effects, so an impl whose type says them matches only once they're
  known: three programs that print a value outside what was proved of it,
  if the walk asks as it does of any other type, are tests
  (`err_soundness_effects_to_come_*.t`).

## 0.132.2 (2026-12-06)

The interpreter checks the invariants the checker guesses. See "What the
interpreter checks" in
[docs/123-counts-inferred.md](docs/123-counts-inferred.md).

### Changed

- `t run --interp` checks each invariant the checker guessed for a `for`
  (0.131.0) at the loop's head, each time round, as it checks a written
  `invariant`: the count has moved by no more than what the iterator has
  left at most has gone down, since the loop started. Before, it saw only
  what followed from a guess, an operator proved not to overflow that
  did, so one kept wrongly passed wherever the count still fit its type.
  None was found kept wrongly.
- `t mono` prints them: `starts _2 + _6.most()` where the loop is entered,
  and `guessed _2 + _6.most() <= what it started as` at its head.

## 0.132.1 (2026-12-06)

Retrospective 27, of steps 122 to 124. Nothing those three rest on broke;
what did is older. See I2 of "Why it's sound" in
[docs/82-item-invariants.md](docs/82-item-invariants.md).

### Fixed

- Anything was proved in the body of a `for`, an index past the end or a
  subtraction below 0, in a function that first iterated the same type of
  iterator on a path that's never taken: `if DEBUG { for x in
  v.iter().rev() { .. } }` with `const DEBUG: bool = false`, before the
  `for`. Which way the type's measures move with each `next` was proved
  once in a function, with what that path knew, which proves anything, and
  kept for the others. Since 0.99.0.
- After a nested `fn`, the function around it had the nested one's bounds
  for the rest of its body. So an `F: Fn() -> u64` called there gave a
  `u8`, if the nested function's own `F` did, and a `u64` ran as a `u8`;
  an `I::e` was no effect, if the nested function's bound said so of its
  `I`; and after one with no bounds, `f()` was "`f` is a parameter of type
  `F`, not a function", or a panic of the compiler's. Since 0.8.0 or
  before.
- `t check` ran out of stack on a closure that gives a `&mut` of no place
  where a `&` is wanted: `|| take(&mut n)` for a `take(x: &i64)`, or
  `out.line(&mut (i * 10))` in a closure.
- The interpreter stopped a right program, as the checker's mistake, where
  a refinement or a measure called a trait's measure of an integer or a
  `bool` (`impl Bits for u8`): "a measure of an integer or a `bool`", or
  "`<Bits>::bits` isn't a measure" from a measure of a type with no
  parameters. Built, the programs ran.

## 0.132.0 (2026-12-05)

Step 124: ranges as bounded iterators. See
[docs/124-ranges-bounded.md](docs/124-ranges-bounded.md).

### Added

- A range of `usize`s is an `ExactSizeIterator`: `(a..b).len()` is what
  it has left, `b - a` or 0. So `(a..b).enumerate()` and `count` of one
  can't panic, the index `enumerate` gives is less than the range's
  length, a count kept by hand in a `for` over one is guessed as over a
  slice (step 123), and `rev`, `map` and `zip` of one have a `len`.
- An impl of a trait with laws for one type of a generic impl of the
  method's trait, as `impl BoundedIterator for Once<u8>` beside `impl<T>
  Iterator for Once<T>`, where it was refused: the laws are proved from
  what the method says at that type, not from its body.

### Changed

- `Range`'s `next` and `next_back` say they give a value exactly when the
  range isn't empty.
- A measure's integer `if`, worked out again of the same values, is the
  same value, where each time it was a new one, with two cases for a proof
  to split: `most()` of a range is one, and two nested loops over ranges,
  or a `zip` of two, ran out of cases. A call of a range's `next` doesn't
  learn the laws its signature says already: `t check` of two nested
  loops over ranges takes 217 ms, where it took 312 on 0.131.0.

## 0.131.0 (2026-12-05)

Step 123: counts the checker guesses. See
[docs/123-counts-inferred.md](docs/123-counts-inferred.md).

### Added

- In a `for` over a `BoundedIterator`, a variable of an integer type the
  loop changes by at most one with each value, up or down, is known to be
  bounded by what the iterator had at most as the loop started, with no
  invariant written: the checker guesses `v + it.most() <= v₀ + m₀` and
  `v - it.most() >= v₀ - m₀` of each, keeps those that hold wherever the
  loop goes round, and walks the body again without those that don't, as
  Houdini does. So `height += 1` in `for _line in s.lines()` can't
  overflow (t-aoc26's third day), a count is at most the length after the
  loop, an index kept by hand indexes a slice as long, and a countdown
  from the length never passes 0. A body is walked again only where its
  first walk left a proof undone that names such a variable.
- `BoundedIterator`'s law of `filter`: it starts with what its iterator
  had, as `map`'s, `enumerate`'s and `rev`'s do.

### Changed

- A count that still can't be proved says what was guessed of it: that
  it may go up by more than one with each value, and where, or that what
  the iterator had may not fit its type.
- A `for`'s "the loop's invariant, at the end of its body" points at the
  body's `}`, where it pointed at the `for`.
- A message's notes no longer name the iterator of a `for` that gives it
  no name, `{for}`, which no program can write.

## 0.130.0 (2026-12-05)

Step 122: checking a long body. See
[docs/122-long-bodies.md](docs/122-long-bodies.md).

### Changed

- A body's check grows about as fast as its length, where it grew as its
  square or faster: a `main` of 4,129 lines of `show(&mut out, "..")?;`
  takes 2.1 s and 756 MB, where it took 38 GB and over five minutes
  before it was stopped; an array literal of 8,000 elements 0.30 s, from
  3.6; a body of 800 lets, each of the one before, 1.2 s, from 6.4. `t
  check` of t-fmt takes 0.81 s, from 1.44, and of t-chess 0.25 s, from
  0.41. What's said, and the C a build makes, are the same, to the byte.

## 0.129.1 (2026-12-05)

Retrospective 26, of steps 119 to 121. See
[docs/119-parallel-bodies.md](docs/119-parallel-bodies.md), "Checking at
once".

### Fixed

- A thread that panicked checking a body, which is T's mistake, was given
  another body when one was ready, and checking waited for it for ever:
  `t check` of a program whose first body took longest, with a body that
  panicked on another thread while the rest waited for the first, hung
  where it would have said the panic, and an editor stopped answering.
  Now the panic is said as soon as a thread says it.

## 0.129.0 (2026-12-05)

Step 121: checking at once up to the first error. See
[docs/121-errors-at-once.md](docs/121-errors-at-once.md).

### Changed

- A program with an error is checked at once, as far as checking it one
  body at a time goes, where it was then checked again one body at a
  time: `t check` of t-fmt with a type error in its parser takes 0.9 s,
  from 4.1, and with a proof that fails there, or an error in `main`, 1.4
  s, from 7.9. What's said is the same, which a test checks of every
  program of the tests.

### Fixed

- An editor's hover of a type written in a generic function's signature
  with a projection in it, as `Result<(), W::Error>`, showed nothing of
  it; and in a program with an error, it showed what it was only if the
  error was in that function.

## 0.128.0 (2026-12-04)

Step 120: checking what a build reaches. See
[docs/120-reached-bodies.md](docs/120-reached-bodies.md).

### Changed

- `t run`, `t build` and `t test` check in full only the libraries' bodies
  the program reaches, as lowering comes to them, where they checked every
  body of core, alloc and std: a build of `fn main() {}` takes 0.15 s, from
  0.49, and 66 MB, from 193, and t-chess's 0.47 s, from 0.74. What's built
  is the same, to the C, which a test checks of every program of the tests
  and every example. The libraries' consts are worked out as lowering
  needs them, too.
- An editor checks a program as `t check` does, where it checked the
  libraries' bodies in full the first time.

### Fixed

- A library's const that isn't exported, of an integer type, `char` or
  `bool`, is checked with the types, as the logic reads its value: `t
  check` of a program calling an exported function whose predicate named
  one didn't know its value.

## 0.127.0 (2026-12-04)

Step 119: checking bodies at once. See
[docs/119-parallel-bodies.md](docs/119-parallel-bodies.md).

### Changed

- A package's function bodies are checked at once, on as many threads as
  they're worth, up to 16 or as many as the machine has: `t check` of
  t-fmt takes 1.5 s, from 6.4, and `t run`, `t build` and `t test`, which
  check the libraries' bodies in full, take 0.6 s less, 0.50 s of a build
  of `fn main() {}` against 1.10. What's found is the same as checking them
  one at a time, to the order of warnings and an editor's notes, which a
  test checks of every program of the tests. A program with an error is
  checked one at a time, as before. `T_LANG_THREADS` says how many threads:
  `T_LANG_THREADS=1` checks one body at a time. Each thread has a copy of
  the checker: t-fmt's check takes 411 MB at most, from 159.

### Fixed

- The order a package's bodies were checked in changed from run to run,
  and with it the order of an editor's notes, and which of two failed
  proofs was said first. What each function calls is gone through in the
  order it's written, where it was a hash set's order.

## 0.126.1 (2026-12-04)

Retrospective 25, of steps 115 to 118. See
[docs/116-reference-results.md](docs/116-reference-results.md), lemma R6.

### Fixed

- A soundness hole: a box moved out of a variable into a value being made,
  a tuple, a struct, an array or a call's arguments, was read as the box
  the variable held after, where the variable was given a new one before
  the value was read: `(b, { b = Box::new(M { r: 3 }); 1u8 }).0.r` was
  proved 3 of a box holding 5. The same of a struct holding a box, since
  0.78.0 or before, and, since 0.124.0, of a shared reference copied out,
  or a struct holding one. What's behind such a place is read before the
  variable is written, and is what the value points to from then on.

### Changed

- What's known of what a box holds goes with it when it's moved on from a
  variable, to another, into a struct, or out of a parameter: `let c = b;
  c.rows()` knows what `b.rows()` did, as `b` given straight to a call did.

## 0.126.0 (2026-12-04)

Step 118: inclusive ranges. See
[docs/118-inclusive-ranges.md](docs/118-inclusive-ranges.md).

### Added

- `a..=b`: from `a` to `b`, both included, of any integer type, as an
  expression, which only patterns could write before. It's
  `core::ops::RangeInclusive::new(a, b)`, an iterator from either end
  whose values a `for` knows are at least `a` and at most `b`, through
  adapters too: `for i in 0..=n` needs no `n + 1` proved, and `0..=255u8`
  gives 255 and stops. Found by t-aoc26's third day.
- `core::ops::RangeInclusive<T>`, with `new` and two measures, `start()`
  and `end()`: what it has left is always `start()..=end()`. Having given
  the greatest value of its type, which its start can't go past, it takes
  its end down instead, so it needs no flag. A count kept by hand and what
  it has left, `it.end() - it.start() + 1`, never grow together.

### Fixed

- `least::<T>()` and `greatest::<T>()` of a type parameter in a
  signature's refinement or `ensures` said "unknown type `T`": a
  signature's type parameters are in scope for its predicates now, as a
  loop invariant's were. A call learns it of the type it's called at.
- A type named in a signature's predicate, `greatest::<Byte>()` of an
  alias, said "unknown type `Byte`", and renaming a type parameter left
  it out of a signature's predicates.

## 0.125.0 (2026-12-04)

Step 117: what `enumerate` counts. See
[docs/117-what-enumerate-counts.md](docs/117-what-enumerate-counts.md).

### Added

- `Enumerate::index()`, a measure: the index of the next value it gives.
  `enumerate` says it starts at 0, and `next` that the index it gives is
  `old(self.index())`, which goes up by one with each value it gives.

### Changed

- `enumerate`'s index is known to be less than what its iterator had at
  most when it was made: `for (x, b) in s.iter().enumerate()` knows `x <
  s.len()`, so `s.len() - x` is proved, and `t[x]` of a slice as long.
  After `skip` and `filter` too, and in a `while let`, of a slice's, an
  array's or a list's iterator, `copied`, `rev` or `map` of one, and a
  string's `chars`, `lines` and `split_whitespace`. Found by t-aoc26's
  third day.
- What every value an iterator gives has, its item invariant
  (docs/82-item-invariants.md), is bounded by a sum of two of its
  measures, where each of the protocol's methods keeps it one way, as it
  was by one measure: an iterator of the program's own whose measures are
  bounded only together, as `Enumerate`'s `index()` and `most()` are, gets
  it. What `next` says of what it gives is read for it too.
- `str::chars`, `lines` and `split_whitespace` say they start with as
  many as the string has bytes: `c.most() == self.len()`.
- A count kept by hand in a `for` over a bounded iterator, `height += 1`,
  which can't be proved not to overflow, is told at the `for` that
  `count()` and `enumerate()` are tied to what the iterator has left, and
  the invariant that would say it, `invariant height + it.most() <=
  core::num::greatest::<usize>()`. Found by t-aoc26's third day.

## 0.124.0 (2026-12-04)

Step 116: what a call says of what its reference points to. See
[docs/116-reference-results.md](docs/116-reference-results.md).

### Changed

- What a call's result says of what a shared reference or a box it gives
  points to is known where it's called: `l.weights().rows()`, where
  `weights` gives `{ w: &Matrix | w.rows() == self.inputs() }`, is known
  to be `l.inputs()`, kept in a variable or not, and so is a measure of a
  reference in a struct or an `Option` a call gives, or of a box kept in a
  variable that's `mut`. Each `*` of such a reference was a new value, so
  what the call said was lost. Found by t-libs' `nn_gpu`, which checked
  its layers' shapes again as it ran. A reference in what such a
  reference points to is known the same way, `n.pair().a.rows()`.
- Where branches meet, a shared reference each borrowed of a place points
  to that place's value: after `let w = if c { a } else { b };`, or `w = b`
  in one branch, `w.r` is known where `a.r` and `b.r` are. The join read no
  places, so it said nothing of it.

### Fixed

- A trait imported only so that a refinement can call its measure, `use
  nn::Layer as _;` for `{ l: L | l.inputs() == cpu.inputs() }`, was said
  to be unused, though the refinement is refused without it. Found by
  t-maze's agent.

## 0.123.0 (2026-12-03)

Step 115: a field through a call is a place. See
[docs/115-places-through-calls.md](docs/115-places-through-calls.md).

### Changed

- A field through a reference or a box that any expression gives is a
  place, as a field of a variable that's a reference is: `e.x` is
  `(*e).x`. So `module(prog, i).doc = Some(doc)` and
  `l.get_mut(0).unwrap().n += 1` are accepted, where `module` and
  `get_mut` give a `&mut`; they were refused, "can't assign to this".
  Found writing t-fmt (its `FRICTION.md`).
- A refined field lent `&mut` to a call through a reference a call gave,
  `set(&mut get(&mut p).a, 3)`, or of a temporary, is lent as any `&mut`
  is: accepted where the call's parameter says the field's refinement,
  refused at the call where it doesn't. It was refused unless the
  refinement was carried in the field's type arguments, though `let m =
  get(&mut p); set(&mut m.a, 3)` was accepted.
- Assigning to a field of a value that isn't a reference or a box,
  `make().x = 2`, says it's a temporary's, which is dropped at the end of
  the statement.
- A message about a place in what a call gives names the call: "cannot
  assign to `get(&p).a`: it's behind a `&` reference, `get(&p)`", where
  it said "`a temporary.a`".

### Fixed

- `let r = &mut get(&mut p).a;` borrowed a copy of the field, where
  `get` gives a reference, so a write through `r` was lost; it's the
  field now, and `p` is borrowed while `r` is used. Found in
  retrospective 23.

## 0.122.1 (2026-12-03)

Retrospective 24, of steps 112 to 114. See `docs/114-kernels.md`, lemma
K6 and decision D6.

### Fixed

- A soundness hole in launching kernels: a GPU reaches the host's memory
  where its driver lets it, as NVIDIA's does on Linux with HMM, and t-libs'
  `cuda` checked only how big a launch's arguments were. So safe code gave
  a kernel an address and a length of its own, 16 bytes as a buffer is, and
  wrote a refined value of the program's. `core::gpu::ptx()` now gives a
  `Ptx`: the PTX, `text()`, and what each kernel takes, `params(name)`, a
  `Param` for each parameter, which only the compiler makes; t-libs' `cuda`
  checks each argument against it, and loading PTX written by hand is
  `unsafe` (`Module::load_ptx`).
- A kernel can't take an array of none, `&mut [f32; 0]`, which C gives a
  byte and T none: a launch of one would have written a byte at addresses
  of no buffer's.
- `lines()` keeps a last `\r` with no `\n` after it, as it keeps one
  anywhere else, and as Rust's does: `"x\r".lines()` is `x\r`. Found by
  t-aoc26's day 3.
- Checking `let a = [0u8; 100000000]` took 8 seconds, and an array longer
  than memory panicked: whether an array type has values is asked of its
  element type once, not of each element.

### Changed

- `core::gpu::ptx()` gives a `core::gpu::Ptx`, not a `CStr`: its PTX is
  `ptx().text()`.

## 0.122.0 (2026-12-03)

Step 114: kernels in T, on the GPU, item 8 of the ML path. See
[docs/114-kernels.md](docs/114-kernels.md).

### Added

- `#[kernel]` on a function of a module: one an NVIDIA GPU runs, a thread
  for each index. It takes its index, a `usize`, first; then its thread's
  own element of buffers, `&mut T` and `&T`, whole buffers, `&[T]`, and
  values, `T`, each `T` `Plain`. It takes at least one `&mut T` and no
  refinement, has no type parameters, gives back nothing, and has no
  effects. On the CPU it's an ordinary function.
- `core::gpu::ptx()`, the PTX of the kernels of the package that calls it,
  as a `CStr`, which t-libs' `cuda` loads. A build makes it from the C the
  C backend writes, with clang's NVPTX target (`clang` or `$CC`, if it's
  clang); every float operation rounds as on the CPU. The interpreter
  stops at it.
- Building a program that calls `core::gpu::ptx()` needs a clang with the
  NVPTX target, which LLVM's and Linux's builds have and Apple's hasn't:
  its error says so.

## 0.121.0 (2026-12-03)

Step 113: plain data, lent to C, for item 7 of the ML path, CUDA's driver
API, whose copies to and from a GPU are generic in what they copy. See
[docs/113-plain.md](docs/113-plain.md).

### Added

- `core::mem::Plain`, the types whose every pattern of bytes is a value:
  the integers, the floats, and arrays of them. It's built in and sealed:
  nothing else implements it, nor derives it.
- `core::mem::size_of::<T>()`, how many bytes a `Plain` type's value takes,
  and `[T]::byte_len()`, a measure, how many a slice's values take.
- An imported `extern fn` may have type parameters, each `Plain`, whose
  values it's lent behind references or in `Ptr`s, C's `void *`: one C
  function, `memcpy` or `cuMemcpyDtoH`, at any of them.

### Changed

- A function generic in `T: Plain` is walked as one that may make a `T`,
  as one generic in `T: Int` is: a refined value isn't lent to it behind a
  `&mut`, and nothing is known of what it gives back from what it's given.
- An exported `extern fn`'s error for a generic parameter says it's an
  export's rule.

## 0.120.0 (2026-12-03)

Step 112: pointers, C strings and C libraries, item 6 of the ML path,
which CUDA's driver API needs, as do sqlite and every windowing library.
See [docs/112-ffi.md](docs/112-ffi.md).

### Added

- An imported `extern fn` may be lent, for the call, references to
  integers, floats, `bool`s, `Ptr`s and arrays of them (`&mut i32` for C
  to write a result in), slices of them (`&[f32]` for it to read, `&mut
  [u8]` for it to fill; C gets the first's address, and the import's
  refinements tie the length to the slice), and C strings.
- `core::ffi::Ptr<T>`, an address, as C gives back or keeps: `null`,
  `is_null`, `to(&x)` and `to_first(xs)`, which C may only read through,
  and `cast`; in `unsafe` code, `read`, `write`, `slice(n)` and
  `slice_mut(n)`. Any `extern fn` takes and gives back one. It's `Copy`,
  invariant, and neither `Send` nor `Sync`.
- `core::ffi::CStr`, C's string, bytes ending in their one 0, with a
  literal, `c"vadd"`, `from_bytes`, `to_bytes`, `to_bytes_with_nul`,
  `to_str`, `as_ptr`, and, in `unsafe` code, `from_ptr` and
  `from_bytes_unchecked`; and `alloc::ffi::CString`, one made at run time.
- `links = ["sqlite3"]` in a `t.toml`: the C libraries every program built
  with the package is linked with, by name. Search paths are
  `LIBRARY_PATH`'s, or `T_LANG_CFLAGS`'s.
- The interpreter checks each `unsafe` use of a `Ptr`: null, of a value
  that's gone, past what's there, at another type than what's there
  (through a `cast`), or written through.
- tree-sitter highlights `c"..."`.

### Changed

- A library may import an `extern fn`, so a library can wrap a C
  library; only a program exports one. Two `extern fn`s share a C name
  only if they're in different packages.
- An export may take and give back a `Ptr`.
- `extern fn` names aren't linted for their case: they're C's.

## 0.119.1 (2026-12-02)

Retrospective 23's fixes. Two holes, each since 0.78.0 or before, where
a write through a reference was checked against less than what's declared
behind it; and the four things writing `alloc/map.t` was refused, which
are accepted now. See "What's known isn't what's declared" in
[docs/63-what-is-declared.md](docs/63-what-is-declared.md).

### Fixed

- A reference a call gave back, as `give(&mut s.a, v)` of `fn give<'a,
  T>(a: &'a mut T, v: T) -> &'a mut T`, given on in an `Option` or a
  tuple, in a temporary lent to a call, or kept by a closure or behind
  another `&mut`, said nothing of
  what may be written through it, though the call may have written `v`
  there: so a write of 99 to a field declared below 3 was accepted.
- An array's element taken out by a pattern, as `let [r] = arr;`, was a
  value nothing was known of: a reference so taken out could write
  anything behind it. It now has what's said of every element, as `a[0]`
  does.
- Where branches meet, a reference to a value at no place, as `if c {
  &mut s[0].key } else { &mut s[1].right }` or a function giving that back,
  said, behind it, what was there then, so writing anything else through
  it was refused.
- A place one branch read and another didn't, as the right of an `||`
  whose left was true, was forgotten where they met: `if x == 0 ||
  r.len() >= r.capacity() { return; } r.push(v)` was said to maybe
  allocate.
- A result framed by the type it writes (docs/109), whose type has a
  parameter bound only by traits that look at values, as `K: Ord`, can now
  have an `ensures` name what it doesn't write, as a parameter with no
  bound can; and where a bound keeps it from that, the error says which.
- A box's value is its owner's: where `if c { Box::new(1u8) } else {
  Box::new(2u8) }` meet, writing 5 to it is accepted.

### Changed

- `alloc/map.t` is shorter, written as it was first meant to be.

## 0.119.0 (2026-12-02)

Step 111: ordered maps and sets, which Advent of Code's first day had to
do without. See [docs/111-maps.md](docs/111-maps.md).

### Added

- `alloc::map::Map<K, V>`, an ordered map, a B-tree: `new`, `len`,
  `is_empty`, `get`, `get_key_value`, `get_mut`, `contains_key`, `insert`,
  `entry(k).or_insert(v)` and `or_insert_with`, `remove`, `remove_entry`,
  `pop_first`, `pop_last`, `first_key_value`, `last_key_value`, `iter`,
  `keys` and `values` (bounded iterators, in order), `free_with`, `==` and
  `Debug` (`{1: 2, 3: 4}`). A key is looked up by `&k`, or, of a map of
  `String`s, by a `&str`. Looking up and taking out neither allocate nor
  panic, and say no effects; `insert` and `entry` say `with alloc`.
- `alloc::set::Set<K>`, an ordered set: `insert` and `remove` say if they
  changed it, with `contains`, `get`, `take`, `first`, `last`,
  `pop_first`, `pop_last`, `iter`, `free_with`, `==` and `Debug`.
- `List::insert(i, v)` and `List::remove(i)`, which shift what's after
  `i`. What `remove` takes out leaves room, so a `push` after it doesn't
  allocate.

### Changed

- `t check` of a small program is faster: checking the libraries, which
  every run does, looked through every library function's body for the
  functions and types declared in it, at each of the many times it lists
  them. It now knows, as soon as each library is read, which functions
  declare none.
- `List`'s methods that change a list without growing it, `pop`,
  `truncate`, `clear`, `swap`, `set`, `replace` and its slices and
  `get_mut`, say its capacity stays.

### Fixed

- The interpreter checked a postcondition's measure of a field of a
  `&mut` parameter's field, as `x.items.len()` of `x: &mut Node`, against
  the field as it was at the call, and stopped programs that were right.

## 0.118.0 (2026-12-02)

Step 110: what Advent of Code's first day found. A variant with fields,
written without them, is the function that makes it, and a string's lines,
characters and words can be numbered without a `panic`. See
[docs/110-variant-values.md](docs/110-variant-values.md).

### Added

- `E::V`, a variant with fields written without them, is a value of a
  function type, `fn(T1, .., Tn) -> E`, as a function's name is:
  `result.map_err(SolveError::Io)`, `opt.map(Some)`, `let make = if c {
  Op::Add } else { Op::Mul };`. It means the closure `|x| E::V(x)`, made a
  function. A variant whose field has a refinement can't be one, as a
  function with a refined parameter can't, and the message offers the
  closure.
- `Lines`, `Chars` and `SplitWhitespace` are `BoundedIterator`s, so
  `s.lines().enumerate()`, `line.chars().enumerate()` and
  `s.split_whitespace().enumerate()` can't panic.

### Changed

- The docs name the hash map's repository as it is now, t-libs, rather
  than t-hashmap.

## 0.117.0 (2026-11-30)

Step 109: what a lend keeps. What MNIST found a numeric library needs: a
struct whose field's refinement relates two generic layers keeps it while
it lends the field to the layer's own method; a lend is framed by the
types it writes, so a matrix of `f32`s can lend its values and say its
shape stays; and products of equal factors are equal, however long the
chain that says so, and of a factor that's itself a product. See
[docs/109-what-a-lend-keeps.md](docs/109-what-a-lend-keeps.md).

### Changed

- A place lent straight to a call-scoped `&mut X`, `X` a type parameter
  of the callee, needs its own refinement only after the call, where
  it's proved again of what the callee ensures, not of every value the
  callee may leave there: `self.b.forward(h)` of a `Seq { a, b: { b: B |
  b.inputs() == a.outputs() } }` is accepted, and `swap(&mut a, &mut b)`
  of a refined `a` and a plain `b` that keeps it. Errors that came in
  pairs at such a call, "of what `swap` may write behind argument `b`"
  and "for `b` after the call to `swap`", now come as the second alone.
- A lend-framed parameter's result can write values of any type with no
  reference in it whose type parameters are free, not only of a free type
  parameter: `fn as_mut_slice(&mut self) -> &mut [f32] ensures
  self.rows() == old(self.rows())` of a concrete `Matrix`. A
  postcondition names at return what reads no place of a type the result
  writes, nor what's in one; a measure's reads are followed through its
  body.
- "`ensures` can't name `x` at return" names what it can't name, `x.n`
  or `x.len()`, and, of a lend-framed parameter, which type the result
  writes and how that's read.
- The logic makes products equal whose factors its equations make equal,
  through chains of any length, and of factors that are products
  themselves: `rows == n * p` and `pc == p * c` prove `rows * c == n *
  pc`.

### Fixed

- A field of a lend-framed parameter could be named at return whatever
  its type, though since 0.100.0 (step 85) a predicate compares whole
  values: `self.t == old(self.t)`, of a field of the type parameter the
  result writes, was accepted. No body could prove one the result could
  break, as lending a place forgets it; fields now go by the measures'
  rule.

## 0.116.1 (2026-11-30)

What writing a neural-network library in T found (t-libs' `matrix` and
`nn`, for MNIST): two places where an equality bound that says a
projection is another type parameter, `T: Tr<N = F>`, wasn't in force,
and a slow `List::filled`.

### Fixed

- An impl's header was checked with the equality bounds of whatever was
  checked before it, not its own: `impl<F, T: Tr<N = F>> W<F, T>` of a
  `struct W<F, T: Tr<N = F>>` said "`W` needs `T::N` to be `F`, and
  nothing says it is", and a header that didn't say a bound its struct
  needs could have been let through by another's (since 0.88.0).
- A refinement in a signature was read without the function's equality
  bounds, and a struct's fields' with whatever was left from before: so
  `w.size()`, a measure of an `impl<F, T: Tr<N = F>> Sized2 for W<F, T>`,
  said "`size` isn't a measure" in the signature of a function that has
  that bound. Only laws' signatures had them (since 0.102.0).
- `List::filled` pushed each value, checking the capacity and keeping
  the length in memory each time: it now writes them straight into the
  buffer, a loop a C compiler makes a fill. A matrix of zeros a time
  took a third of an MNIST network's training.

## 0.116.0 (2026-11-30)

Step 108: sums in lanes. `a.sum()` and `a.dot(b)` of a slice of floats
add in one fixed order, the same on every machine and in every build,
that a machine adds side by side without fast-math: a dot product of
4,096 `f64`s takes 0.105 seconds 200,000 times, from 0.549 in order, as
fast as Rust and C written the same way. And they're more precise: ten
million `0.1f32`s sum to 1,000,001.0, where in order they give
1,087,937.0. See [docs/108-sums.md](docs/108-sums.md).

### Added

- `sum` and `dot` of `[F]`, for any `F: Float`, and `Float::sum` and
  `Float::dot`, which they call. 64 bytes of lanes, 8 of an `f64` and 16
  of an `f32`, each from `-0.0` and adding every `L`th value in order,
  joined by halves; blocks of 128 values a lane, and a longer slice cut
  after the greatest block times a power of two below its length, the
  parts' sums added. Written in T, in core.
- `bench/float/dot`'s `lanes` run: `a.dot(b)`, and the same order written
  out in Rust and C, which give the same bits. Its values now sum
  differently in another order, so the benchmark checks the order too.

## 0.115.1 (2026-11-30)

Retrospective 22's fixes, of the math functions: `exp_m1` of `f64` was a
bit off on about one input in three million below 2^-7.5, since 0.110.0,
and four other paths said less error than they have, though they decided
right. Found by counting which branches the checks' inputs go through,
and measuring every path's bound against MPFR. See "What the checks
didn't reach" in [docs/102-math.md](docs/102-math.md).

### Fixed

- `exp_m1` of `f64` was a bit off on about one input in three million
  of magnitude below 2^-7.5, as `exp_m1(0.00514738986579096)`, which gave
  0.005160660436836805 (since 0.110.0): its double-double series took
  `x^3/6` in `f64`, 2^-68.9 off, where it tested with 2^-72.
- `pow` of `f64` took the exact product of `y` and `ln x` of every `y`,
  though from 2^996 up, and of a product below 2^-969, the machine's
  fused multiply-add and Dekker's products give different low parts. No
  answer read them, but no value on the way may differ (docs/106).
- What `sincos_core`, `ln1p_small`, `sinh_small`, `cosh_small` and
  `ln_core` say of their error, less than MPFR finds; and lemma M1 of
  docs/102, which says a factor of 5 now, not 8, between a path's error
  and its test.

### Added

- Math vectors: the hardest inputs of `exp_m1` below 2^-7.5, of every
  function near 0 at each magnitude from 2^-40 to 2^-7, of `ln`, `log2`,
  `log10` and `acosh` near 1, of `cbrt` and `hypot` of subnormals, of
  `hypot` past 2^500, and of `exp_m1` from 2^-13.6 to 2^-11; they catch
  `em1_quick` and `ln_1p`'s quick path each missing a term, which step
  107's didn't.
- `scripts/math/coverage.py`, which lists the branches of the math
  functions that random inputs reach and few vectors do;
  `scripts/math/error.py`, a path's greatest error as MPFR finds it, of
  any of core's functions, exported or not; and `check.sh`'s `log`, inputs
  at every magnitude alike. `check.sh` compiles with the C compiler `t
  build` takes, clang if there's one.

## 0.115.0 (2026-11-30)

Step 107: the other eighteen math functions of `f64`, quickly, still
correctly rounded, and `tan` right near multiples of π. Each now takes 1.1
to 5.9 times glibc's time, from 2.1 to 13.5: `asin` 22 ns from 50 (glibc:
3.7), `pow` 29 from 44, `tan` 19 from 42, `asinh` 16 from 56, `exp_m1` 6.7
from 17. Every answer is the same as before, but `tan`'s where it was
wrong. See [docs/107-math-speed-rest.md](docs/107-math-speed-rest.md).

### Added

- A quick path before the double-double one, deciding all but about one
  call in a thousand, for `tan`, `exp_m1`, `ln_1p`, `pow`, `sinh`, `cosh`,
  `tanh`, `asin`, `acos`, `atan`, `atan2`, `asinh`, `acosh`, `atanh`,
  `cbrt`, `hypot`, `sin_pi` and `cos_pi` of `f64`, so every math function
  has one now. Checked against MPFR on millions of inputs of each, with
  and without a fused multiply-add.
- `bench/float/` times every math function of `f64`.
- Math vectors: the hardest inputs of `tan` from 0.004 to 1/128, of
  `exp_m1`, `sinh` and `tanh` from -1 to 1, of `sinh` and `cosh` from 1 to
  37, and of `ln_1p` and `atanh` where they take their series, and an input in each interval of each
  table the new quick paths read.

### Fixed

- `tan` of `f64` was a bit off on about one input in 45,000 within 1/128
  of a multiple of π, as `tan(0.007207239429900758)`, which gave
  0.007207364224163218 (since 0.110.0). Its double-double path divided
  by a cosine whose low part held `b^4/24` there, up to 2^-32.6 of it,
  where the division wants a normalized one.

## 0.114.0 (2026-11-29)

Step 106: the math functions, quickly, still correctly rounded, and
`mul_add`. `exp` takes 4.4 ns, from 19.5 (glibc: 2.8), `ln` 8.7 from 20.3,
`sin` and `cos` 13 from 39, and the `f32` ones 2 to 2.7 times glibc's,
from 8 to 14 times; glibc's aren't correctly rounded. Every answer is the
same as before. See
[docs/106-math-speed.md](docs/106-math-speed.md).

### Added

- `x.mul_add(a, b)`, of `Float`: `x · a + b` rounded once, IEEE 754's
  fused multiply-add, the same on every machine. A compiled program uses
  the machine's instruction where it has one (every 64-bit ARM and
  RISC-V machine, and x86-64 ones since about 2013, asked once before
  `main`), and else works it out exactly, about ten times slower; the
  interpreter and const eval work it out the same way, so they don't hang
  on the C library's `fma`.
- Before each math function's double-double path, a quick one, in `f64`,
  that decides all but about one call in a thousand: of `f64`, `exp`,
  `exp2`, `ln`, `log2`, `log10`, `sin` and `cos`; of `f32`, every one.
  Checked against MPFR on every `f32` input, and on millions of `f64`
  ones, with and without a fused multiply-add.
- `bench/float/` times ten math functions of `f64` and five of `f32`.
  The C library's `f32` ones aren't correctly rounded (glibc's `sinf`
  misses on 1.3% of the inputs there), so `run.py` compares those rows
  within each language.
- Tests: `mul_add` against the machine's own, of sums that cancel,
  subnormals, huge products and products halfway between two floats, in
  the interpreter, compiled and compiled with the shim's software; and a
  math vector in each interval of each table the quick paths read.

### Changed

- Core's exact products are a fused multiply-add where the machine has
  one, and Dekker's 17 operations where not, the same value either way:
  every math function is faster, `asin` of `f64`, which has no quick path
  yet, 71 ns to 50.
- `scripts/math/check.sh` passes `$T_LANG_CFLAGS` to the C compiler, so
  `-DT_FMA_SOFT` checks the way a machine without a fused multiply-add
  goes.

## 0.113.0 (2026-11-29)

Step 105: how fast float code runs, measured against Rust and C on six
benchmarks, `bench/float/`, and what the numbers showed fixed. A program
now runs within 10% of Rust's on each, but the math functions, which are
T's own and five to seven times the C library's. See
[docs/105-float-speed.md](docs/105-float-speed.md).

### Added

- Debug and release builds. `--release`, of `t build`, `t run`, `t test`
  and `t <file>`, leaves out the checks of what the checker proved: that
  an index is in range, and the lengths of a split and of a copy. A
  debug build, the default, still makes them, so a bug of the checker's
  is an internal error; in a release build it's undefined behaviour. A
  program the checker is right about does the same either way. A tiled
  matrix multiply: 1.3 times as fast built `--release` with clang, 3
  times with gcc.
- `bench/float/`: n-body, spectral-norm, mandelbrot, a dot product,
  matrix multiplies naive and in tiles, and `exp`, `ln`, `sin` and
  `tanh`, each in T, Rust and C, and `run.py`, which builds them every
  way, checks each gives the same answer to the bit, and times them.
- Generated tests: `+`, `-` and `*` of every integer type at the edges
  of its range, compiled and interpreted, against `i128`.

### Changed

- With no `$CC`, programs are compiled with clang if there's one on the
  `PATH`, and with `cc` if not. clang builds T's C faster than gcc does
  and makes faster code of it.
- At `-O3`, not `-O2`: spectral-norm 2.4 times as fast with gcc, n-body
  1.45 times with clang. t-fmt's `t build` takes 14.9 seconds with clang
  at `-O3`, against 15.5 with gcc at `-O2` before.
- What stops a compiled program is out of the way (`cold`, never
  inlined), so a function that may panic is still inlined; `+`, `-` and
  `*` are checked by the C compilers' `__builtin_*_overflow`, where a
  signed `*` divided to check; and an integer at most 2^53 either way
  (2^24 for an `f32`) converts to a float in one comparison. Each does
  what it did.
- The C has no `if ((a == b))`, which clang warns of.

## 0.112.1 (2026-11-29)

Retrospective 21's fixes, of two ways a copy of a function could run what
it says it doesn't. Neither changed what a program built with `t build`
does, as the C it's compiled to doesn't look at effects; the interpreter
found each. See "An impl's bounds" in
[docs/104-open-fn-bounds.md](docs/104-open-fn-bounds.md).

### Changed

- An impl's `Fn` bound with no `with` is a type's: what calls of its
  type do, `F::e`, not an effect parameter of the impl's decided at each
  use. At a closure that's what the closure does; at a type parameter
  `G`, it's what calls of `G` do, which `G`'s bound says only the most
  of: a function that says `with G::e` or `G`'s `with X` can use the
  impl, but a function that may do more than nothing can't be given
  where calls of `G` are what it's typed by. Until now `G`'s bound said
  what they were, and the one copy of the impl's method for the closure
  `G` stood for said less (since 0.112.0 for open bounds, and since
  0.14.0 for an impl's effect parameter decided by an `Fn` bound).
- An impl's effect parameter must be in its type, as in `impl<effect e>
  Name for fn() with e`. One that only an `Fn` bound decided, `impl<effect
  f, F: Fn() with f>`, is refused, and the message says to leave the
  bound's `with` off and say `F::e`. Nothing in core, alloc, std or the
  programs wrote one.
- A message names `<G as FnOnce>::e`, what calls of `G` do, in full, as
  `G::e` written is what `G`'s bound says they may do, and says which.

### Fixed

- A function that says its effects with `F::e`, `<F as FnOnce>::e` or
  `I::Item::e`, or takes a `fn() with F::e`, is copied with what its
  caller decided they are, as it's checked: until now each copy worked
  them out again at its own closure, which may do less (since 0.112.0).

### Added

- Generated tests: a function that says `with F::e` or `with <F as
  FnOnce>::e`, under an open bound and one that says `with Y`, called
  from a function whose bound allows more than its closure does; and an
  impl's open or closed bound used through an inherent method, a trait's
  method and an associated effect, at a closure and at a type parameter
  with each kind of bound, given functions that do nothing or allocate,
  in the program's package and in another's.
- `.mono` files number closures by where they're first named, so a change
  to the libraries no longer changes them all.

## 0.112.0 (2026-11-28)

Step 104: `Fn` bounds leave what calls do open. See
[docs/104-open-fn-bounds.md](docs/104-open-fn-bounds.md).

### Changed

- An `Fn`, `FnMut` or `FnOnce` bound that says no `with` leaves what its
  calls do open, as `I: Iterator` leaves `I::e`: `F::e`, short for `<F as
  FnOnce>::e`. A function whose effects are inferred has it where it calls
  an `F`, with nothing written, so `fn twice<T, F: FnMut() -> T>(mut f: F)`
  does what its closure does; an exported one says `with F::e`. `with {}`
  says the calls do nothing, which is what no `with` used to mean. A
  program that counted on that says `with {}`; one that was refused for
  giving such a bound a closure that may do something is accepted.
- So does an opaque result's bound, `-> impl Fn(i64) -> i64`: a caller sees
  `<impl Fn(i64) -> i64 as FnOnce>::e`, which only a function whose effects
  are inferred can have. `impl Fn(i64) -> i64 with {}` says none.
- A struct's or enum's `Fn` bound with no `with` says nothing of its calls'
  effects, and a field can't name `F::e`.
- An impl's method's `Fn` bound says no `with` exactly where its trait's
  method's does.
- core, alloc and std name no effect parameter only one bound uses:
  `Option::map` is `map<U, F: FnOnce(T) -> U + Discard>(self, f: F) ->
  Option<U> with F::e`, and so on, and the iterator adapters' effects are
  `{I::e, F::e}`. Explicit type arguments of them leave out the `_` that
  was written for the effect parameter.

### Fixed

- A function that called itself, passing its own effect parameter on, was
  refused as polymorphic recursion, `{e}` counted as bigger than `e`.
- A function that isn't exported and says a `with` that misses an effect
  is also offered dropping the `with`, to have its body's effects; a call
  of an opaque result that does what no `with` can name says where its
  bound can say it.

## 0.111.0 (2026-11-28)

Step 103: more math functions. See
[docs/103-more-math.md](docs/103-more-math.md).

### Added

- `asin`, `acos`, `atan`, `atan2`, `asinh`, `acosh`, `atanh`, `cbrt` and
  `hypot`, methods of `Float`, of `f32` and `f64`, correctly rounded as
  0.110.0's are: the float nearest the exact value, for every input.
  `y.atan2(x)` and `x.hypot(y)` take their arguments in Rust's order, and
  their values where one is 0, infinite or a NaN are IEEE 754's (C's).
  `cbrt` and `hypot` are exact wherever their value is a float, as of
  `-27.0` and of `3.0` and `4.0`, and `hypot` doesn't overflow on the way.
- `sin_pi` and `cos_pi`, `sin(πx)` and `cos(πx)` worked out from `x`
  itself, so exact at multiples of 1/2 and as precise of a big `x` as of a
  small one, which `(x * π).sin()` isn't.

### Changed

- `t check` copies and walks less of the libraries for each program:
  checking an empty one takes about half as long as on 0.110.0 (#164).

## 0.110.0 (2026-11-27)

Step 102: math functions. See [docs/102-math.md](docs/102-math.md).

### Added

- `exp`, `exp2`, `exp_m1`, `ln`, `log2`, `log10`, `ln_1p`, `pow`, `sin`,
  `cos`, `tan`, `sinh`, `cosh` and `tanh`, methods of `Float`, of `f32` and
  `f64`: each gives the float nearest the exact value, ties to even, for
  every input, so the same bits on every machine and of any correct
  implementation. `pow` is IEEE 754's (C's): `pow(x, 0)` and `pow(1, y)`
  are 1 even of a NaN. All written in T, `with {}`, proved not to panic,
  and checked against MPFR: on every `f32` input, and millions of `f64`s.
- `scripts/math`: the checks against MPFR, the hardest inputs CI runs
  (`tests/math/vectors.txt`), and the tables, worked out by MPFR.

### Changed

- A const read by index or by field, `TABLE[i]`, `CONST.x`, is read where
  its one value is, rather than built whole at each use: a table of 64
  pairs was a kilobyte written per read.
- `t check` does less with the libraries' code: a library function with
  no type parameters isn't typed, a library's private const isn't checked,
  and the libraries' consts' values aren't worked out, as nothing of
  them reaches a program's check. So the math functions' 2,700 lines add
  ~8 ms to checking an empty program (~133 ms), where they'd have added
  ~85, and ~22 to t-chess; `t run` and `t build`, which check the
  libraries in full, take ~0.25 s longer.
- A program is lowered with only the library functions it reaches, as
  generic ones always were, not every non-generic one (about a third of
  the time, of a small program), and the libraries' consts are worked
  out once in a process, not once a program: the tests, which check and
  run thousands of programs in one, don't get slower with core.

### Fixed

- A `let mut` with a refinement, changed in a loop that `break`s, keeps
  it after the loop: the checker lost it where the `break` and the loop's
  end met, and refused code that counted on it.

## 0.109.1 (2026-11-27)

Retrospective 20's fixes. It found no soundness hole in 0.108.0's patterns
or 0.109.0's floats.

### Fixed

- `t check` is fast again: 0.109.0 made checking `fn main() {}` take
  ~180 ms, from ~100, and every program as much longer, as core's new
  functions that write and read floats had their effects inferred, so
  were checked in full every time. Each library function now says its
  `with`, and a test says so of every one (~117 ms; the rest is typing
  the new code).
- A measure's `match` takes `V(..)`, as it took `V(_, _)`: `..` is the
  `_`s it stands for, so it still says only which variant a value is.
- `x as F`, where `x` is an `f32` and `F: Float`, can't panic, and isn't
  said to: every `f32` is a value of either float type.

### Added

- Generated tests: a float of either type, every bit kept, NaNs' too,
  through each place a value can be (a field, a variant, a type argument,
  a capture, a box, a list, a cell, a const and more), in the interpreter
  and natively; and what a path learns of a value, learned in the arm of
  a const pattern, in an arm with alternatives or with `..`, or in a
  `while`'s chain, and asked on another path.

## 0.109.0 (2026-11-27)

Step 101: floats. See [docs/101-floats.md](docs/101-floats.md).

### Added

- `f32` and `f64`, IEEE 754's binary32 and binary64. `+`, `-`, `*`, `/`
  and unary `-` round the exact result once, to the nearest, ties to even,
  and never panic: too big is an infinity, no answer a NaN. No `%`.
- Float literals: `2.5`, `1e-3`, `6.02e23`, `2.5f32`, `1f64`. Their type
  is inferred, with no default, as an integer literal's is; one that
  rounds to an infinity is an error. `t.0.1`, `1..2` and `1.max(2)` read
  as before.
- `==`, `!=`, `<`, `<=`, `>` and `>=` of floats are IEEE 754's: a NaN is
  equal to nothing, and `0.0 == -0.0`. So a float is neither `Eq` nor
  `Ord`, and a struct holding one can't derive `Eq`; `total_cmp` orders
  every value. A float can't be a pattern.
- `as` between integer and float types gives the same number, or panics:
  it can't where every value of one type is the other's (`i32 as f64`,
  `f32 as f64`), nor where integer refinements prove the integer is a
  float exactly. `F::nearest` and `F::nearest_f64` round.
- `Float`, sealed, in the prelude: code over `F: Float` has operators,
  literals and comparisons, and its methods, `abs`, `copysign`, `floor`,
  `ceil`, `trunc`, `round`, `sqrt`, `min`, `max` (NaN in, NaN out),
  `is_nan`, `is_finite`, `is_infinite`, `is_sign_negative`, `total_cmp`,
  `infinity`, `nan`, `greatest`, `least_positive` and `epsilon`; each type
  has `to_bits` and `from_bits`.
- `Display`, `Debug` and `Parse` of floats, written in T: the fewest
  digits that read back as the value, laid out as Rust's `{:?}` (`0.1`,
  `1e16`, `1.5e-7`, `-0.0`, `inf`, `NaN`); reading gives the float
  nearest the decimal. `f"{x:.3}"` writes the exact value rounded at 3
  digits after the point, ties to even, and takes a width too.
- Floats in `extern fn`, as C's `float` and `double`; a hosted build links
  the C math library.

### Changed

- The C backend compiles with `-ffp-contract=off` and `-fno-math-errno`,
  so each float operation is rounded once, as the interpreter does.
- The messages of `as` and `extern fn` name floats among what they take.

## 0.108.0 (2026-11-26)

Step 100: chains, `..` and consts in patterns, found by `t fmt` written in
T. See [docs/100-patterns.md](docs/100-patterns.md).

### Added

- Let chains: the condition of an `if` or a `while` can be conditions
  joined by `&&`, each a `let` or a `bool`, `if let Some(x) = a && x > 3
  && let Some(y) = f(x) { .. } else { .. }`. Each is worked out only
  where the ones before it held; what a `let` binds is there in the
  conditions after it and in the block, not in the `else`. `||` can't
  join a `let`, and `let .. else` takes no chain.
- `..` among a variant's, a tuple's or an array's values, `ExprKind::If(..)`,
  `(a, .., z)`, `[first, ..]`: the values the others don't name, none or
  more.
- Consts, and const parameters, of an integer type, `bool`, `char` or
  `&str` in patterns: `Some((_, CMP_PREC))` matches where the value is
  the const's. A const covers no value, so a `match` on consts needs a
  `_`; in its arm, the value is known to be the const's.

### Changed

- A keyword where a name would be says it's a keyword: "`sealed` is a
  keyword, so it can't be a name".
- Calling a parameter or a variable says which it is: "`head` is a
  parameter of type `Head`, not a function".
- A lifetime of a parameter whose type has several says which: "the
  lifetime `'1` in the type of `p`, `&mut Parser<'1, '_>`".

### Fixed

- A closure that moved a value out of a tuple or an array it took apart
  in a `match`, `|| match t { (a, _) => take(a) }`, was taken to borrow
  it, so the move was refused ("cannot move out of this value, which is
  behind a reference"). It captures what it moves out of by value now, as
  it did of a variant or a struct.

## 0.107.3 (2026-11-26)

Step 99: what a path learns stays on it. See
[docs/61-proof-search.md](docs/61-proof-search.md#what-a-path-learns-stays-on-it-step-99).

### Fixed

- A refinement of a value's elements proved in one branch was known of the
  value everywhere after: in the other branch, after the branches met,
  and in later iterations of a loop, though it held only where that branch
  was taken. A branch that can't be taken proves anything, so `if n > 5 &&
  n < 3 { let y: [{ v: u8 | v < 3 }; 2] = l; }` made `let z: [{ v: u8 | v
  < 3 }; 2] = l` accepted after it, whatever `l` held (a hole since
  0.77.0). What's learned of a value now holds only where it was learned,
  and after it on the same path.

## 0.107.2 (2026-11-26)

Step 98: joins that don't double. See
[docs/61-proof-search.md](docs/61-proof-search.md#where-branches-meet-once-step-98).

### Fixed

- Checking took time exponential in how deeply `if`s and `match`es that
  set the same variable were nested: 28 seconds for one function of
  `t fmt` written in T, over two minutes for five nested `if let`s each
  setting an `Option` of a pair. Where branches meet, which one was taken
  is now a variable of its own, rather than a copy of everything known in
  it, and what's said of an enum and copied to its fields is read once;
  that function checks in a quarter of a second.

## 0.107.1 (2026-11-25)

Step 97: retrospective 19's fixes. See
[docs/96-associated-effects-unless.md](docs/96-associated-effects-unless.md#why-its-sound).

### Fixed

- An impl's associated effect whose `panic` hangs on a bound a type
  derives, `effect e = panic unless T: Ord` at a `C` with
  `#[derive(Ord)]`, was taken to have `panic` there by the checker of the
  package that has `C`, which didn't see derived impls when it decided
  such a bound, and to have none by monomorphisation and every later
  package, which did. So a library's method that said `<W<C> as Go>::e`
  could panic, and a program calling it in a function that says `with
  {}` ran a `panic` (a hole since 0.107.0). Bounds are now decided with
  every impl, derived ones too, wherever they're asked.
- A bound an associated effect hangs on that the checker's rules decide,
  `T: Copy` of a type that isn't `Copy`, or any bound of a closure's
  type, was left undecided of a type with no parameter in it: refused
  where it held, and a crash in monomorphisation where it didn't. Of
  such a type it's now decided either way.
- Such a bound of an array whose length is a const item, `[u8; LEN]: G`,
  was worked out in a copy before `LEN` was its value, and left
  undecided there: a crash in monomorphisation. Lengths are their values
  first now.

## 0.107.0 (2026-11-23)

Step 96: associated effects that hang on a bound. See
[docs/96-associated-effects-unless.md](docs/96-associated-effects-unless.md).

### Added

- An impl's associated effect can have an effect only where a bound of
  its type parameters doesn't hold: `effect e = {I::e, panic unless I:
  BoundedIterator}`. Of types where the bound is decided, the associated
  effect is worked out with or without it; in code generic in a type
  that may or may not meet it, it stays itself, at most its binding with
  every effect.
- An impl's method of a trait can say `unless`, and has at most what its
  trait's method has there, as each copy has it.
- A function that says such an associated effect, `with Self::e` in the
  impl or `with <Enumerate<I> as Iterator>::e`, is checked again under
  the bounds it hangs on, where it may not have the effect.
- A function's `with` can name an associated effect of any type, `<Down
  as Iterator>::e`, and of a trait from another module, as a bound's
  could.

### Changed

- `core::iter::Enumerate`'s `next` can't panic of a bounded iterator:
  `enumerate` of a slice's, an array's or a list's iterator, a `map` or a
  `filter` of one, has no `panic`.
- A message for a closure given where calls of it must fit an associated
  effect that's only itself says the effect may be missing, not that it
  can't happen.

## 0.106.2 (2026-11-23)

Step 95: an effect under a bound, asked as everywhere else. See
[docs/92-where-a-bound-holds.md](docs/92-where-a-bound-holds.md#why-its-sound).

### Fixed

- A function that says `with panic unless T: Small` is checked again
  with `T: Small`, where nothing in it may panic. That walk looked only
  for `panic` written out, so a call whose associated effect a bound says
  is within `{panic}`, `it.next()` of an `I: Iterator<e = {panic}>` or of
  an opaque iterator, got past it, and panicked in a copy whose `T` is
  `Small`, which says it can't. Now it asks what the walk without the
  bound asks, with such an associated effect taken as its bound (a hole
  since 0.105.0).

## 0.106.1 (2026-11-23)

Step 94: retrospective 18's fixes. See
[docs/92-where-a-bound-holds.md](docs/92-where-a-bound-holds.md#why-its-sound)
and [docs/30-postconditions.md](docs/30-postconditions.md).

### Fixed

- An impl's own method in place of a trait's method that says `with panic
  unless Self: Small` could panic though an instance of the impl's type
  is `Small`: `impl<T> Bump for W<T>` beside `impl Small for W<u8>`, and
  a call of `bump` at `W<u8>` had no `panic`. Only the impl's type itself
  was asked of. Now the method can't have the effect if any instance of
  its type may meet the bound, by the question coherence asks (a hole
  since 0.105.0).
- What a function was given is known four references, boxes or structs
  deep. Deeper, `old(..)` read what was there when it was read, which may
  have been written since: `ensures *****a == old(*****a)` held of a body
  that wrote there, in a postcondition, a result's refinement or a loop's
  invariant. Now it's unknown (a hole since 0.71.0).

### Changed

- `Cargo.toml` no longer says a `rust-version`: `t` is a program, and its
  releases are built with the toolchain CI uses.
- The test suite takes the libraries' checked state from a pool of
  copies, and the compiled and golden tests use mimalloc: 192 s to 80 s
  on 32 threads.

## 0.106.0 (2026-11-22)

Step 93: an invariant where a bound holds. See
[docs/93-invariants-where.md](docs/93-invariants-where.md).

### Added

- A struct's field's refinement that holds only where a bound does:
  `next: { n: usize | n + iter.most() <= greatest::<usize>() where I:
  BoundedIterator }`. A value of the struct has it where its types meet
  the bound; a body that has the struct at types that may is checked
  again with the bound, where it must keep it. The predicate can call the
  bound's trait's measures.
- A struct's own bounds hold in its fields' refinements: of `struct S<I:
  BoundedIterator>`, a field's can say `iter.most()`.
- A field a refinement names can be lent `&mut` straight to a trait's
  method, as to a function, and is proved again when the call returns.
  So can a refined variable.

### Changed

- `core::iter::Enumerate` says that its index and what its iterator has
  left are never more than a `usize` holds, where the iterator is a
  `BoundedIterator`. `enumerate` still says `with panic`.

## 0.105.0 (2026-11-22)

Step 92: what holds where a bound does. See
[docs/92-where-a-bound-holds.md](docs/92-where-a-bound-holds.md).

### Added

- An effect a function has only where a bound doesn't hold: `with panic
  unless T: Trait`, of `panic`, `alloc` or `global`, on a function, an
  inherent method, or a trait's method (of `Self`). A call has it wherever
  the bound isn't known to hold of its type arguments; the body is checked
  again with the bound, where nothing in it may have the effect.
- A clause of a loop's invariant said only where a bound holds:
  `invariant p where T: Trait`. It can call the bound's trait's measures.
- Several `invariant` clauses for one loop.
- `old(x)` in a loop's invariant: what a parameter of the function was
  when it was called.
- `least::<T>()` and `greatest::<T>()` of an integer type in predicates.
- `core::iter::BoundedIterator`, in the prelude: an iterator that says how
  many values it has yet to give at most, its `most`, with a law of
  `next`. Slices', arrays' and lists' iterators are, and `map`,
  `enumerate`, `rev`, `zip`, `skip` and `filter` of ones that are.
  `Skip` of an `ExactSizeIterator` is one.

### Changed

- `Iterator::count` says `with {Self::e, panic unless Self:
  BoundedIterator}`: counting a bounded iterator can't panic.
- `ExactSizeIterator` is under `BoundedIterator`, and its `len` is `most`,
  with a body in the trait: an impl writes `most` in an impl of
  `BoundedIterator`, and an empty impl of `ExactSizeIterator`.
- `Skip`'s `next` doesn't count a `None` from its iterator as skipped.

## 0.104.0 (2026-11-21)

Step 91: the order operands are worked out in. See
[docs/91-evaluation-order.md](docs/91-evaluation-order.md).

### Changed

- Operands are worked out left to right, each to its value before the
  next: what's called, a receiver taken by value, a call's arguments, an
  operator's and a comparison's sides, the fields of a tuple, a struct
  literal, an array and a variant. A variable that's `Copy`, a field of
  one, or what's behind a reference used to be read where it was used,
  after the operands that followed it: `f(c, { c = 7; 7 })` was given 7,
  and `d + bump(&mut d)` what `bump` left in `d`. Now they're what the
  variable was where it's written. A borrow passed to a call is still
  taken when the call is made (`v.push(v.len())`), and `a += b` still
  works `b` out first.
- A comparison's left side that isn't `Copy` is borrowed where it's
  written, so `a == { a.push(1); b }` is refused.
- An argument that reads a variable before a later argument calls a
  closure that changes it is refused, as the closure borrows the
  variable until then: `f(v, inc())`.

### Added

- A static's use is a site the refinement checker sees, so a function
  that says `with global if c` can use one where `c` holds.

### Fixed

- `f(p.a, eat(p))`, a `Copy` field read before a later argument moves
  the whole, was refused as a use of a moved value; and `(*r, r)` and
  `f(*r, r)`, what's behind a `&mut` read before the reference is given
  away, as a use of what's borrowed.

## 0.103.0 (2026-11-21)

Step 90: conditional effects. See
[docs/90-conditional-effects.md](docs/90-conditional-effects.md).

### Added

- A function can say when it has an effect: `with panic if x > limit`,
  `with {alloc if l.len() == l.capacity(), panic}`. The condition is a
  predicate of the parameters as they're given. A call has the effect
  only where its condition isn't ruled out, as an operator panics only
  where it isn't proved not to; the body may have it only where the
  condition held at the call. `panic`, `alloc` and `global` can have one,
  in a function's or an inherent method's own signature, not a trait's,
  and not beside an effect parameter or an associated effect, which may
  be the same effect at a call.
- The refinement checker knows a value of an enum is never a variant
  that can't hold a value, one with a field of type `!` or of an empty
  enum: a `Result<T, !>` is an `Ok`.
- `List::with_capacity(n)` says its capacity is `n`, and `push` that it
  doesn't shrink it.

### Changed

- `Option::unwrap` and `expect` say `with panic if self.is_none()`,
  `Result::unwrap` and `expect` `with panic if self.is_err()`: they can't
  panic where it's known which it is, as of a `Result<T, !>`, after an
  `is_some()`, or of what `pop` gave from a list that isn't empty.
- `List::push` says `with alloc if self.len() == self.capacity()`: it
  allocates only when there's no room.
- The `unwrap_infallible` warning is only of `unwrap_or` and
  `unwrap_or_else` now, and its fix is `unwrap()`.
- The interpreter checks each condition where its function is called,
  and lets only the effects whose conditions held happen in it.

### Removed

- `Result::into_ok`: `unwrap` does what it did, without a panic, of a
  `Result<T, !>`.

## 0.102.1 (2026-11-20)

Step 89: laws only of written bodies (retrospective 16). See
[docs/88-iterator-laws.md](docs/88-iterator-laws.md).

### Fixed

- A law could be of a method of a trait some of whose impls the compiler
  makes, as `Eq`'s `eq` is for a derived `Eq`, an integer, a tuple or an
  array: there was no body to check it against, so it was learned at
  every call and never checked. With `law fn eq(&self, other: &Self) ->
  { b: bool | !b }` in `trait Never: Eq` and `impl Never for X {}`,
  `if same(&x, &x) { arr[7] }` was accepted for a one-value `arr`. A law
  can't be of a method of such a trait now: `Eq`, `Ord`, `Debug`,
  `Discard` and the other built-in traits. (Unsound since 0.102.0.)
- `.eq` wasn't found as a method of a `char`, a `str`, a slice or an
  array, whose `Eq` is built in, and the message said they didn't
  implement it: method lookup kept a list of its own of the types with a
  built-in `Eq`. It reads the table `Eq` bounds are proved by now.

### Changed

- The interpreter checks a law at each call of a copy of a trait's
  default body too, as `map` is of `ExactSizeIterator`'s, not only at an
  impl's method.

## 0.102.0 (2026-11-20)

Step 88: iterator laws. See
[docs/88-iterator-laws.md](docs/88-iterator-laws.md).

### Added

- Laws: a trait can say what a method of one of its supertraits promises
  of every type implementing it, `law fn next(&mut self) -> .. ensures
  ..;`, written as the method is declared. With `where Self: P`, a law of
  trait `P`'s method holds of every type implementing both. Each impl of
  the law's trait is checked to keep it, against the method's body there,
  with both impls' bounds; a method's default body is checked once, for
  every type of the law's trait. Every call of the method whose type
  implements the law's trait learns what it promises.
- `core::iter::ExactSizeIterator`, in the prelude: an iterator's `len`, a
  measure, with laws saying `next` and `next_back` take one off it and
  give `None` only at 0, and that `map`, `enumerate` and `rev` keep it.
  Implemented by the slice, array and list iterators, and by `Map`,
  `Enumerate` and `Zip` of exact iterators and `Rev` of a double-ended
  one: generic code can count with them, and a `for` over an adapter knows
  how many are left.
- A measure's body can say `if c { a } else { b }`.

### Changed

- The `len` of a slice's, an array's or a list's iterator is
  `ExactSizeIterator`'s, and their own `next` no longer says what the
  law does.

### Fixed

- The checker crashed on a predicate calling a method of a value whose
  type has a closure in it, as `invariant it.len() <= 3` of a `for` over
  `a.iter().map(|x: &u8| *x)`: it asked what the closure implements before
  its captures were known. Such a measure is now found by its impl's type,
  and its impl's bounds are checked once the closure is known. (Since
  0.101.0.)

## 0.101.1 (2026-11-19)

Step 87: what an impl inherits, kept (retrospective 15). See
[docs/86-trait-contracts.md](docs/86-trait-contracts.md).

### Fixed

- An impl could give its own body for a measure its trait gives a default,
  and generic code still unfolded the default: with `is_empty` true of a
  value whose `len` is 5, `if t.is_empty() { a[t.len()] }` was accepted
  for `a` of one element. A trait's default measure is final now: no impl
  can give its own, even one saying the same. (Unsound since 0.101.0.)
- An impl's method could make `mut` a parameter its trait's result or
  `ensures` names, and keep the promise of the value it set rather than
  the one passed: `fn f(&self, mut k: usize) -> usize { k = 100; k }`
  for a trait's `-> { n: usize | n <= k }`. It's refused now, as in a
  function's own signature (`mut self` too); the body can copy it,
  `let mut k = k;`. A parameter only what the trait's method asks names
  may still be `mut`. (Unsound since 0.101.0.)

## 0.101.0 (2026-11-19)

Step 86: trait contracts. See
[docs/86-trait-contracts.md](docs/86-trait-contracts.md).

### Added

- A trait's method can refine its parameters and result, and say what it
  `ensures`, as a function can. Each impl's method has its trait's
  contract without writing it: its body is checked to keep the trait's
  promises, and generic code counts on them.
- An impl's method may ask less of a parameter than its trait's does, if
  what the trait's asks is enough for it, which is proved where the impl
  is; and it may promise more, which calls known to be of it learn.
- A trait's method can be a measure, `#[measure] fn len(&self) -> usize;`,
  with a default if it has a body; each impl's must be a measure too.
  Generic code knows it by what the trait says of it; at a known type,
  it's that type's impl's.
- `io::Read::read` says it reads at most `buf.len()` bytes:
  `Result<{ n: usize | n <= buf.len() }, Error>`. The standard input's
  and a file's check what the operating system says, which keeps to it.

### Changed

- `alloc::io::read_to_end` no longer checks `i < chunk.len()` again.
- An impl's measure can't call, of `self`, measures that come back to it
  through its trait's defaults: it would never end.

### Fixed

- A measure could read through a `&mut` field (`self.r.len()` of a
  `r: &'a mut List<u8>`), and outside its module kept its value after a
  write through the field: `m.r.push(1)` left `m.n() == 0` known. A
  measure's body can't read through a `&mut` now, but for a slice's or a
  string's length, which is the reference's own. (Unsound since 0.34.0.)

## 0.100.0 (2026-11-19)

Step 85: values in predicates. See
[docs/85-values-in-predicates.md](docs/85-values-in-predicates.md).

### Added

- `*r` in a predicate names what a reference or a box points to, as a
  field is named: `ensures *r == old(*r) + 1` for an `r: &mut u8`.
- `==` and `!=` in a predicate compare two values of any one type whole:
  equal if they're the same value, as the logic sees values (fields and
  variants by their parts, a reference by where it points, a box by what
  it owns, what's in a cell not at all). It's not the type's `Eq`.
- A postcondition's `*a == old(*b)`, or a result's `r == old(*dest)`,
  tells the caller which value is where after the call, with everything
  known of it.
- `swap` says it exchanges its two values (`ensures *a == old(*b), *b ==
  old(*a)`), `replace` that it gives back what was there and leaves what
  it's given, and `Option::take` that it gives back what was there and
  leaves `None`. So `let old = replace(&mut l, List::new())` knows how long
  `old` is.
- A warning, `shadowed_iterators`, for `for x in x: e`, whose pattern hides
  the name it gives its iterator in the body.

### Changed

- The refinement checker no longer knows `swap` by name: its signature
  says what it does, which the interpreter now checks at every call.
- A variable given an array keeps what's known of the array's values, as
  it does of a struct's: `let a: [{ v: u8 | v < 20 }; 2] = [3, 3]` knows
  they're 3s.

### Fixed

- The interpreter checked a parameter's refinement of what's behind its
  `&mut` (`x: { x: &mut Pair | x.lo == 1 }`) each time the parameter was
  used, and stopped a program that changed it as unsound; it's what holds
  at the call, and is checked there.

## 0.99.0 (2026-11-18)

Step 84: counting in loops. See [docs/84-counting.md](docs/84-counting.md).

### Added

- `for x in it: e` names the iterator a `for` goes through: its invariant
  and its body can use `it`, a `mut` variable like any other, so a body
  can skip a value with `it.next()`.
- Iterators over slices, arrays and lists say what they have left: a
  measure `len()` on `slice::Iter`, `IterMut` and `Copied` and
  `array::IntoIter` (list's `IntoIter` had it), which each value `next` or
  `next_back` gives takes one off, and `iter`, `iter_mut`, `copied` and
  `into_iter` start as long as what they go through. So `for x in it:
  l.iter() invariant n + it.len() <= l.len()` proves a count kept in the
  loop doesn't overflow, and `i + it.len() == a.len()` that an index kept
  beside it is in bounds.
- A range's `next` says it moves `start()` on by one when it gives a
  value, and not at all when it doesn't; `next_back` the same of `end()`.
- The refinement checker knows `swap(a, b)` exchanges what the two places
  hold: what was known of each is known of the other after.

### Changed

- A loop over a list or slice known to be empty is known not to run its
  body, so what it would do there (a `panic`) isn't an effect the function
  has.

## 0.98.0 (2026-11-18)

Step 83: where values come from (retrospective 13). See
[docs/83-sources.md](docs/83-sources.md).

### Fixed

- Rules that rest on parametricity (what a generic call gives back of a
  refined type argument, which closure gives a value, what a closure in a
  call can count on of what it's given, what an iterator made by an
  adapter gives) each listed the parts of a signature that could give a
  value, and each list missed some, so programs that broke a type at run
  time were accepted. Since 0.97.0: a closure that can put an iterator or
  an item back through a `&mut` parameter or a `Cell`; a second closure
  giving an adapter's result type; a closure given to a function that
  makes the one `map` gets; an equality bound saying what an iterator's
  items are (`X: Iterator<Item = usize>`), with a closure given them; an
  adapter's or an iterator's `DoubleEndedIterator` impl with bounds of
  its own (`nine(0..8).rev()` gave 9); a closure kept by the function
  it's given to, or by an adapter whose module can get it out, walked
  knowing what it's given. Since 0.89.0: a closure given to another
  closure that keeps it. Now one analysis finds every place a type
  parameter is in a signature, and every such rule asks it, refusing what
  it doesn't know to be harmless.
- Calling a closure whose parameter is a projection an equality bound
  says (`F: FnMut(X::Item)` with `X::Item = usize`) stopped the borrow
  checker.

### Changed

- A later argument can't give a reference or box that an earlier
  argument's waiting borrow goes through a new value, lend it `&mut` or
  move it: `put(g, { g = b; 1 })` is refused. Which place was borrowed
  depended on when it was found (0.95.0 wrote `a`, 0.96.0 `b`). A `&mut`
  to such a reference in use where the argument is clashes too.
- A closure kept in an adapter a call gives back is walked knowing what
  the iterator gives only if the adapter is sealed: from another module,
  its fields private, and nothing in its module taking one but its
  `Iterator` and `DoubleEndedIterator` impls. `core`'s `Map` and `Filter`
  are.

## 0.97.0 (2026-11-16)

Step 82: what an iterator gives, through its adapters. See
[docs/82-item-invariants.md](docs/82-item-invariants.md).

### Added

- An iterator's adapters give what it gives: `for r in (0..8).rev()`
  knows `r < 8`, and so do `skip`, `filter`, `enumerate` (each value's
  second part), `zip` (both parts), and an adapter a program writes of
  that shape, generic in its iterator and holding it by value.
  `map` gives what its closure or function gives (`l.iter().map(half)`
  keeps `half`'s refined result), and its closure, like `filter`'s and
  `any`'s, knows its argument is one the iterator gives:
  `(0..4).map(|i| a[i])` is accepted.
- What an iterator gives is worked out from its own signatures, for any
  whose impls define `next` and `next_back` alone: the measures they keep
  or move one way bound every state it gets to. A program's own iterator
  with such a `next` gets it too.
- A function generic in an iterator, lent one `&mut` or given one by
  value, leaves or gives back one that gives what it did.

### Changed

- `Range`'s `next` says it gives a value at least where it started, and
  that its start never goes back; `next_back`, a value below the end it
  had, and that its end never grows. So `for r in 3..8` knows `r >= 3`,
  and `while let Some(r) = it.next_back()` knows `r` is in the range.
- An empty list's iterator is known to give nothing, so a `for` over it
  that would `break` is accepted, as its body never runs.

## 0.96.0 (2026-11-15)

Step 81: contradictions, impls on function types, argument reborrows
(retrospective 12's batch). See
[docs/81-contradictions-and-fn-types.md](docs/81-contradictions-and-fn-types.md).

### Added

- What's known on a path that can't all be true proves anything there:
  a branch `if x < 3 { .. }` where `x > 5` is known is one no run takes,
  so a call there of a function whose argument's type has no values
  (`fn absurd(_u: { u: () | false }) -> !`), or an index out of bounds,
  is accepted. Before, a goal saw only the facts sharing variables with
  it, so `false`, `1 != 1` or `a[10]` on such a branch was refused. A
  generic enum's refined `Discard` can now say its other variants can't
  be there.
- Impls for function types apply: `impl Tr for fn(u32) -> u32` is found
  for a `fn(u32) -> u32`, and `impl<effect e> Tr for fn(u32) -> u32 with
  e` for one with any effects. Since 0.14.0 such impls were accepted and
  never found. Two impls for function types that could be one type
  overlap, and are refused as any two that overlap are.

### Changed

- The reborrow of a `&mut` passed as an argument, `put(g, 0, at(g, 1))`
  with `g: &mut Game`, is taken just before the call, after the other
  arguments, as `&mut *g` written is: so that call is accepted. A borrow
  an earlier argument keeps alive is still a clash.
- An impl's type may say a set of effects in full, or as one effect
  parameter alone, not both (`with {panic, e}`): an error.
- Messages say `Discard` of an impl of `Discard` for a refined type, not
  `DiscardWhen`, and `impl<T> Discard for { t: T | true }` gets the
  message an impl of `Discard` for a type parameter gets. A place behind a
  reference is `*r` where it stands alone, not `(*r)`.

## 0.95.0 (2026-11-15)

Step 80: values that may be dropped when a refinement holds. See
[docs/80-discard-when.md](docs/80-discard-when.md).

### Added

- `impl Discard for { v: T | p } { fn discard(self) { .. } }`: a value of
  `T`, which isn't `Discard`, may be dropped where the checker proves `p`
  of it, by that impl's `discard`, which is checked knowing `p` of
  `self`. Where it can't be proved, the drop is an error that says what
  was needed. Only `Discard` can be implemented for a refined type; it's
  never a bound, nor can its `discard` be called by name; a type has one
  at most, beside an impl of `Discard` with bounds, which a drop prefers.
- `alloc` has two: an empty `List<T>` may be dropped, whatever `T` is,
  and so may a list's `IntoIter<T>` that's given all its values. So a
  `for` over a list of values that aren't `Discard` uses its iterator up
  when it runs to its end (`for h in handles { h.join(); }`), and a list
  emptied by `pop`, or known empty any other way, may be dropped. A `for`
  over one that a `break`, `return` or `?` may stop early is an error.
- `alloc::list::IntoIter::len`, a measure: how many values it has left.
  Its `next` says it gives `Some` when that's more than `0`, and leaves it
  one less, or `0`; a list's `into_iter` says it starts as the list's
  `len()`.

### Changed

- The interpreter checks a refined variable's refinement each time it's
  used only while it's whole: not once part of it's been moved out.

## 0.94.2 (2026-11-15)

No change to the language: `t check` is faster, by checking the bodies of
core, alloc and std only as far as checking a program sees them (`t check`
of `fn main() {}`: ~195 ms to ~90 ms; of t-chess, ~430 ms to ~325 ms). It
finds the same errors and warnings in every program. A program whose
const or static calls a library function is checked a little more slowly
than before, as working that out then has the libraries' bodies checked
in full.

### Changed

- `t check` types the libraries' function bodies, but doesn't check their
  borrows, proofs or effects, nor build their MIR, unless a program's
  checking sees more of them than their types: those whose effects are
  inferred, consts and statics, measures, and those returning an opaque
  type are checked in full. What a body's types give, the calls it makes
  at which type arguments (which polymorphic recursion is about) and its
  closures' types, is the same as when it's checked in full. That the
  libraries' bodies check is what the compiler's own tests check, as
  they're part of it. Working out a const that calls a library function
  has them checked in full first, as running a program, `t run`, `t test`,
  `t build`, `t mono` and the language server do.

## 0.94.1 (2026-11-15)

No change to the language: checking is faster, `t check` of `fn main()
{}` (most of which is checking core, alloc and std) by about a third
(~280 ms to ~195 ms), and of t-chess by a fifth (~545 ms to ~435 ms). No
program is accepted or refused that wasn't before.

### Changed

- How each struct and enum varies with its parameters, and what its
  parameters must outlive, is worked out once for as long as no struct or
  enum changes, rather than again for every function body the borrow
  checker checks; and with no bounds in scope, as it's what their
  declarations say (a bound on a projection is normalised where it's
  used, as before). The refinement checker's copy, kept for as many
  structs and enums as there were, missed a closure's lifetimes and
  captures being filled in later; now it's the same one.
- Impls are found by their trait, rather than by looking through every
  impl; and choosing one passes over an impl whose type can't be the one
  asked about, by its shape alone, without renaming it apart to unify.
- The polymorphic-recursion check finds each edge's ends once rather
  than in every round, and functions are looked up by symbol in a map.
- Release builds are one codegen unit with fat LTO, so the checker's hot
  loops are inlined across modules whichever way the code is split:
  without it, this release's other changes made t-chess's own checking
  slower, as the borrow checker's move analysis stopped being inlined.
  Release builds take longer.

## 0.94.0 (2026-11-15)

Step 79: what a capture splits. See
[docs/79-what-a-capture-splits.md](docs/79-what-a-capture-splits.md).

### Fixed

- Soundness, since 0.91.0: a closure changing a place inside a tuple's
  element, or inside a struct's field whose type is a type argument
  (`|| t.0.x = 50`, `|| p.a.x = 50`), captured that place alone, so what
  it wrote wasn't checked against a refinement the element's type
  carried (`t: ({ v: Q | v.x <= v.y }, u32)` from a call, with no
  refinement written at `t`), and a later read of `t.0` assumed one that
  no longer held. The same in a closure's parameter, given what the
  call gives it. Now such a closure captures the element, the field or
  the parameter whole, and what it writes is checked against it.
- The refinement checker's check that a closure's capture is apart from
  what a refinement relates it to asks what's declared of every place
  the capture is in, rather than repeating the capture rules.
- A message about what couldn't be proved showed an empty condition
  where what's declared at a place is which values may be there rather
  than a predicate, or that none may: it says `false`, or which values,
  now.

### Changed

- A `move` closure reading or changing a place below a tuple's element
  or a generic struct's field takes the element or the field, as one
  changing it by `&mut` does.

## 0.93.0 (2026-11-15)

Step 78: callable values. See
[docs/78-callable-values.md](docs/78-callable-values.md).

### Changed

- A closure's value carries what every run of it gives: made before a
  call (`let f = || five(); call(f)`), moved, kept in a field, or
  captured by another closure, it gives what a closure written in the
  call does. Called straight, `f()` or `(|| five())()`, it gives what its
  body returns, with its integer and `bool` parameters the call's
  arguments.
- A function's value is that function: a call through it (`let p = five;
  p()`) has what the function's signature says of its result and of what
  it was lent, and a function given for a generic call's `F`
  (`call(five)`, `app(x, half)`) is as the closure calling it written in
  the call.
- A call through a function's value known to be one function is checked
  as a call of it: lending it a `&mut` to something refined names what
  that function may write, not that "a call through a value" can't be
  given one.

### Fixed

- Soundness, since 0.89.0: a closure written in a generic call was taken
  to be the only one the callee could call, though another of its type,
  made by the same closure expression on a loop's turn before, could be
  given beside it (`h(move || n, kept)` with `kept: Option<F>`). What the
  call gave back was then taken to be what the new closure gives. Now a
  callee's `F` is summarized only if one parameter is `F` and nothing
  else in its signature can give it another.

## 0.92.0 (2026-11-14)

Step 77: captures in methods. See
[docs/77-method-captures.md](docs/77-method-captures.md).

### Changed

- A closure that changes a field through a function's `&mut` parameter,
  `self` too, captures that field, not the parameter: `|x| self.total +=
  x` can be called inside `for x in &self.items`, as in Rust. Only
  parameters not declared `mut` and without refinements in their types;
  a reference in a variable, a closure's parameter or a box is still
  captured whole when the closure changes what it points to.
- A closure that changes or takes a field of a struct whose fields have
  refinements captures just that field if no refinement relates it to
  another; one with a refinement of its own whole. Before, it captured
  the struct.
- A borrow error from a closure's capture wider than the place its body
  names says why: "the closure captures `r`, not just `r.lo`, as a
  refinement of `R` relates `lo` to `hi`".

## 0.91.0 (2026-11-14)

Step 76: widths, captured fields and `mut`. See
[docs/76-widths-and-captures.md](docs/76-widths-and-captures.md).

### Added

- Widths in format strings: `{x:<6}`, `{x:^8}`, `{x:>8}`, with a fill
  before the side (`{x:*>8}`), `?` or `x` after the width (`{x:>8?}`),
  and a width from a `usize` variable (`{x:>w$}`). A width counts
  characters, and says its side: `{x:8}` is refused. Made of
  `core::fmt::pad(value, width, fill, Align::Right)`, which programs can
  call too.
- Zero-padded decimals, `{n:05}`, the sign first: `-0042`
  (`core::fmt::dec`).
- `S { a, mut b }` in a struct pattern, short for `S { a, b: mut b }`.

### Changed

- A closure captures the places its body names, not whole variables:
  `|| p.x` borrows `p.x`, and `|| s.step` for `s: &mut S` borrows
  `(*s).step`, so the rest can be used while the closure lives. By
  `&mut` or by value, a closure captures fields of a variable only, not
  through a reference or box, nor into a refined variable or a struct
  whose fields have refinements. What a `move` closure didn't take of a
  variable is dropped where the variable is, not with the closure.

## 0.90.0 (2026-11-14)

Step 75: waiting and copying. See
[docs/75-waiting-and-copying.md](docs/75-waiting-and-copying.md).

### Added

- `core::sync::spin()`, public: says a thread is waiting for another, in
  a loop that looks again and again.
- `os.threads.available()`: how many threads the machine runs at once,
  for the program, `{ n: usize | n >= 1 }`.
- `core::sync::Barrier`: where a number of threads wait for each other,
  round after round; `wait` is `true` for the last to come. It spins.
- `[T]::copy_from_slice(src)` of `Copy` values, `src` as long, as one copy
  of memory; `List::extend_from_slice(s)` and `List::from_slice(s)`; and
  `RawBuf::copy_in(at, src)` under them, unsafe as `write` is.

### Changed

- `core::slice::empty()` and `empty_mut()` say their length is 0.

## 0.89.0 (2026-11-14)

Step 74: what a generic call gives back. See
[docs/74-refined-instantiation.md](docs/74-refined-instantiation.md).

### Added

- A place lent `&mut` to a generic function keeps its own refinement, not
  only its type arguments': `core::mem::swap`, `replace` and a `set<T:
  Discard>` of two `{ v: u32 | v > 0 }`s, or of a struct's fields whose
  refinements name its other fields, leave values that have it.
- What a closure written in a call gives back comes back through a
  generic `R`: `call(|| five())`, `Mutex::lock`, a thread's `join`,
  `unwrap_or_else`, `Option::map`. It's what the closure's body knows
  where it returns, of new values for what it made each run.

### Fixed

- A closure that changes what it captured by value was checked as if
  each run saw the value it was made with (since 0.84.0): an index proved
  in range on the first run wasn't on the third.
- A closure given straight to a call was checked with what it captured by
  value as it was after the call's later arguments, not as it was made
  (since 0.84.0).
- `_` can name more than one parameter of a function or a closure.

## 0.88.0 (2026-11-13)

Step 73: `for` over collections. See
[docs/73-for-over-collections.md](docs/73-for-over-collections.md).

### Added

- `core::iter::IntoIterator`, in the prelude, with an impl for every
  iterator: a `for` goes through anything that implements it. `for x in
  &l` and `for x in &mut l` for lists, slices and arrays, which give
  references to the values; `for x in l` for a list, whose new
  `alloc::list::IntoIter` takes its values out, and for an array of
  `Copy` values. `for x in &mut l` keeps the list's length.
- A blanket impl applies to a type parameter, a projection or an `impl`
  type where its bounds hold: `I: Iterator` makes `I` an `IntoIterator`,
  `T: Int` makes `T` `Display`. A written bound comes first, as in Rust.
- Impls whose types could be the same are apart where one needs what no
  impl could give there, and only the program itself could: `impl<T:
  Show> Print for T` and `impl Print for i64` stand together if `Show`
  is the program's own and `i64` isn't `Show`.
- `&[T; N]` is coerced to `&[T]` where a slice is wanted: `f(&[1, 2])`,
  `let s: &[u8] = &a;`. What's known of the slice's length is the
  array's.
- `{x:x}` and `{x:08x}` in format strings write an integer in
  hexadecimal; a negative one as its bits. `core::fmt::hex` and
  `core::fmt::Hex`.
- A `\` that ends a line of a string, byte string or format string goes
  on to the next, leaving out the line break and the next line's leading
  blanks.

### Changed

- The orphan rule looks through references: `&Bag` and `&mut Bag` are
  the package's own if `Bag` is.
- `for` over what isn't iterable says so: "`i64` can't be iterated: it
  isn't an iterator, nor `IntoIterator`".

### Fixed

- Soundness: the associated type of an `impl Trait` value could be taken
  from a blanket impl that a sealed bound ruled out for its hidden type,
  while the hidden type's own impl ran: a value of one type checked as
  another (from 0.42.0).

## 0.87.0 (2026-11-12)

Step 72: dividing by a constant. See
[docs/72-division.md](docs/72-division.md).

### Added

- `/` and `%` by a constant other than 0 in refinements, `ensures`, loop
  invariants and measures' bodies: `while shift > 0 invariant shift % 4
  == 0`. They mean what they do in a body: `/` rounds towards zero, `%`
  has the sign of what's divided, by a negative constant too. The
  divisor is a constant of literals; dividing by zero, by a name or by a
  const item is refused.

### Changed

- The checker knows a body's `x % k`, by a constant, exactly: it's `x`
  less `k` times `x / k`. It knew only that it was less than `k` from 0,
  so `if n % 2 == 0 { needs_even(n) }` wasn't proved.
- A proof's failure names a quotient by what it divides: `(x / 4)`.

## 0.86.0 (2026-11-12)

Step 71: what t-metal found. See
[docs/71-t-metal-findings.md](docs/71-t-metal-findings.md). t-metal, a
kernel for a RISC-V board, was the first program for the freestanding
target; five of its findings are fixed.

### Fixed

- An `extern fn` in a module made C that didn't compile: its C name and
  its symbol were its path, `uart::put`. Each is its own name now,
  wherever it's declared, as the checker always took it to be; a
  platform's function in a module is the platform's.
- A program that writes `t_platform_write` or `t_platform_halt` in T
  couldn't be checked or tested for the hosted target, where `t check`,
  `t test` and the language server check. It's checked the same for
  either target now; running it hosted, or building it for the hosted
  target, says it's for the freestanding one. Its tests run hosted, as
  every test does, and call its exports as T functions.
- Code blocks of items with no `fn main` in the docs are type-checked;
  five didn't check.

### Changed

- An exported `extern fn` can't allocate: its effects, said or inferred,
  are at most `global` and `panic`. C may call it from an interrupt, in
  the middle of an allocation, and the allocator can't be started again
  before it ends.
- `\x00` to `\x7F` are escapes in strings and characters, as in byte
  literals: `"\x1b[0m"`, `'\x08'`. Past `\x7F`, `\x` is still for bytes
  alone, and the error says to write the character as `\u{..}`.
- docs/40-extern.md says an import that reads or writes C's state says
  `with global`.
- Renaming an `extern fn` in an editor is refused: its name is its C
  name, so renaming it would make it another C function, or a platform's
  function an ordinary export.
- Tests: `tests/generated_exports.rs` builds an export or the platform's
  write, × an effect, × each way a body can get it, and checks each is
  refused exactly when it should be, the same for both targets.

## 0.85.0 (2026-11-12)

Step 70: an impl's bounds are its trait's. See
[docs/70-bounds-in-impls.md](docs/70-bounds-in-impls.md). Retrospective 8
found an impl's method could say more of its type parameters than its
trait's method; it's refused now.

### Fixed

- **Bounds of an impl's method** (since 0.7.0): an impl's method could
  say what an associated type is, `I: Iterator<Item = u8>`, where its
  trait's method didn't, and its body counted on it, but a call through
  the trait never showed it: given `Chars`, it read each `char` as a
  `u8`. So could a closure's effects, `F: FnMut() -> u8 with {}` where
  the trait's said `with g` (since 0.8.0), and a bound on an associated
  effect, `I: Iterator<e = {}>` (since 0.83.0): a method saying `with {}`
  could panic. An impl's method's bounds are its trait's now, each part,
  up to names.
- An impl's method with a const parameter where its trait's has a type
  parameter, or the other way round, is refused for that, not for the
  types its parameters make, with the trait's renamed to the impl's
  ("should be `[N; T]`").
- Renaming a type parameter in an editor missed it in a path through it,
  `X::f(..)`, which then named nothing.
- `t fmt` wrote a comma before the `;` of a trait's method whose `where`
  clause went on lines of its own.

### Changed

- Tests: `tests/generated_bounds.rs` builds the products of bound kinds
  (trait, equality, associated effect, closure's effects), positions (a
  function's, a trait's method's, an impl's method's stronger or weaker,
  an impl's `where`, an opaque result's, a function pointer, a closure)
  and arguments that break or meet them, and runs each it accepts; 3 of
  64 broke on 0.84.0.
- A test of a `match` on an element behind a reference (`let Some(p) =
  parent[v] else ..`), whose bindings need what's declared there: the
  value kept for them, which step 69 thought unneeded, is.

## 0.84.0 (2026-11-12)

Step 69: what a loan forgets. See [docs/69-loans.md](docs/69-loans.md).

### Changed

- A place a closure captures `&mut`, or a pattern binds something in by
  `&mut`, is forgotten where the capture or binding is made, as a place lent
  by an explicit `&mut` always was, rather than being a new value at every
  read anywhere in the function. The borrow checker lets nothing read or
  write it while the loan lives, so what's read of it before, and assigned
  to it after, are known: `let y = x;` before a closure that changes `x`
  keeps what's known of `y`, and `x = 5;` after the closure's last call is
  known. A closure borrowing a variable by `&` sees what's known of it where
  it's made. A loan of a variant's field or an array's element, which the
  checker doesn't follow as places, forgets the place it's in.
- A closure's capture keeps the measures its body keeps of what it captured
  (its frame, inferred as a loop's is, from what the calls it lends it to
  ensure, closures inside it included), in loops too: a closure whose only
  change to `self` is a call keeping `len()` keeps `len()`.
- So a `with panic` that was needed may now be warned of as unused.

## 0.83.0 (2026-11-12)

Step 68.1: what an associated effect may be. See
[docs/68.1-effect-bindings.md](docs/68.1-effect-bindings.md).

### Added

- A bound can say what an associated effect may be at most: `I:
  Iterator<Item = u64, e = {}>`, `e = panic`, `e = {alloc, panic}`, `e =
  g` for an effect parameter, in a function's bounds and in an opaque
  result's, `-> impl Iterator<Item = &'a u64, e = {}>`. It's an upper bound,
  as every effect bound is: `Range`, whose `next` does nothing, meets `e =
  {alloc}`. Each call, and each function returning an opaque type, shows it
  holds; inside, `I::e` stays only itself, and is replaced by its bound only
  where effects must be within others. A caller of a function returning
  `impl Iterator<.., e = {}>` can now say its effects in its `with`, which it
  couldn't name before.

### Not done

- An impl's bound on an associated effect is refused (which impl applies
  would depend on effects).
- Refinements in an opaque result's bindings, planned with this step, are
  left out: they'd be of the opaque type, which the refinement checker
  can't follow into generic code (see the doc).

## 0.82.0 (2026-11-12)

Step 68: abstraction points, failing closed. See
[docs/68-fail-closed.md](docs/68-fail-closed.md). Retrospective 7 found
three ways to break a refinement that were accepted, planning this step
three more; each is fixed, and programs that relied on one are refused.

### Fixed

- **Writes through a shared `&mut`** (borrow checker, since step 5): a
  place was writable, or could be lent `&mut`, if the last reference on
  its path was a `&mut`, whatever was before it. So `**a`, of an `a:
  &&mut T`, `*h.r`, of an `h: &H` whose `r` is a `&mut`, and
  `a.push(..)`, of an `a: &&mut List<T>`, were accepted: two `&`s to one
  `&mut` were two writers, and a `push` through one could leave the
  other's element dangling. A `&` anywhere on the path refuses now.
- **Consumers and `&mut` instantiations** (since 0.76.0): a call bounded
  by a consumer trait (methods take `Self` and give none back) kept its
  argument's refinements, but an impl of one for a `&mut` writes through
  it, and one for a `Cell` sets it. A consumer bound now changes what's
  where the instantiation is invariant, in impls' bounds too.
- **Opaque results** (since 0.76.0): `-> impl Iterator<Item = &'a mut
  usize>` over a refined list's `iter_mut` let the caller write anything
  into it. A result with opaque types in it is checked as given to code
  generic in each, with its bounds.
- **`&` bindings to `Cell`s** (since 0.76.0): `match &o { Some(c) =>
  c.set(..) }`, of an `Option<Cell<{ .. }>>`, and array, or-pattern and
  `Err` bindings like it, said nothing of what's declared there.
- **Two places of one type parameter** (since 0.76.0): a struct, a
  variant or an array of `&mut`s (or `&Cell`s) to places with different
  refinements, given to generic code that swaps them. The places must
  agree on what's declared where the parameter is invariant.
- **Drops** (since 0.76.0): dropping a value runs its type's own
  `discard`, which the refinement checker didn't see; one for `W<'a,
  usize>` could write through a `&mut` to a refined place. Each drop that
  runs a `discard` not parametric in what it holds is checked as a call
  of it, and a `Discard` bound counts where it can write.

### Changed

- Where the refinement checker can't tell what's declared (a position it
  can't follow, an opaque type whose hidden type isn't known, a type too
  deep), it refuses rather than taking nothing to be declared. A
  reference to a known place also says what that place declares.
- Tests: `tests/generated_soundness.rs` builds the products of positions
  (behind `&mut`, in `Cell`), traits (marker, consumer, maker, equality
  bound) and abstraction points (generic function, opaque result, impl),
  with patterns, aggregates and drops, and runs each it accepts; 25 of 62
  broke a refinement on 0.81.0. The golden tests name a program the
  interpreter finds unsound, instead of stopping.

## 0.81.0 (2026-11-11)

Step 67: refinement aliases and variants' fields. See
[docs/67-refinement-aliases.md](docs/67-refinement-aliases.md).

### Added

- Refinement aliases: a type alias can stand for a refined type or have
  one in it, `type Square = { s: u8 | s < 64 };`, `type Moves =
  List<Square>;`, and name its const parameters in its predicates, `type
  Below<const N: usize> = { i: usize | i < N };`. A use is the refinement
  written out there, so it can be only where a refinement can be. Its
  predicates name only their binders, its const parameters and consts as
  they are where it's declared, and are checked there, for any
  arguments.
- A variant's field can be refined, `Digit({ d: u8 | d < 10 })`, and its
  predicate can name the fields before it by their binders: `Range({ lo:
  u8 | lo < 100 }, { hi: u8 | hi >= lo })`. Making the variant proves
  them, a `match` knows them, and the interpreter checks them when one is
  made and read.

### Changed

- A `&mut` to a field whose refinement is about it alone (it names no
  other field, and no other field's names it), a struct's or a
  variant's, is allowed anywhere: it says the refinement, so what's
  written through it must have it, where 0.80 refused `&mut s.a` but
  straight to a call. Programs refused for that are refused now for what
  they write.
- The message for a refinement where none can be says where one can:
  "a refinement can only be in the type of a function's parameter or
  result, a `let` or a field".

### Fixed

- A refinement in a type alias's argument was read at the position it was
  written at, not where its parameter is in what the alias stands for:
  with `type R<T> = Result<u8, T>`, `R<{ v: u8 | v < 3 }>` refined the
  `Ok`, everywhere alike, and `type Pair<T> = (T, T)` refused one. It goes
  where the parameter is now.

## 0.80.0 (2026-11-11)

Step 66: one walk. The refinement checker on MIR is the only one. See
[docs/66-one-walk.md](docs/66-one-walk.md).

### Changed

- The walk over each body's MIR checks refinements; the walk over its AST
  is gone, and so are `T_LANG_REFINE` and the comparison of the two. An
  explanation of a failed proof can list terms in another order than
  0.79 did.
- A `&mut` a pattern binds into a variant's field, an array's element or
  what an or-pattern's alternatives bind (`match o { Some(a) => *a = 5 }`
  for an `o: &mut Option<{ s: u8 | s < 64 }>`) is a `&mut` of that place:
  what's written through it must have what's declared there, where 0.78
  refused the binding. It's still refused where a `&mut` of that place
  would be, and where a struct field's own refinement says something of
  the variant's field it's in.
- A message about `x[i]` says `x[i]`, not `*x.index(i)`.

### Fixed

- A soundness hole since 0.76.0: a field written in a value whose
  refinement is about the whole of it, where only a type argument reaches
  it, wasn't checked against that refinement: `t.1.a = 100` of a `(u8, {
  s: S | s.a < s.b })`, `l[0].a = 100` of a list of them, `arr[0].a`, `b.a`
  of a `Box` of one, and since 0.77.0, `(*o).a = 100` of an `o: &mut { s:
  S | s.a < s.b }`, directly or through a reborrow, a closure or `+=`. Now
  each write keeps what's declared of each value it's in, up to what a
  reference points to; and such a field can't be borrowed `&mut` (`&mut
  (*o).a`, `o.x.bump()`), nor bound by `&mut` by a pattern.

## 0.79.2 (2026-11-11)

Step 65: refinements on MIR, beside the walk over the AST. No program is
accepted or refused that wasn't before: the walk over the AST is still the
one that counts. See
[docs/65-refinements-on-mir.md](docs/65-refinements-on-mir.md).

### Added

- A refinement checker on MIR: the same rules, proved by the same
  procedure, over the MIR the borrow checker built rather than the AST.
  `T_LANG_REFINE=mir` makes it the one that counts, and
  `T_LANG_REFINE=compare` runs both on every body and reports where they
  differ (exit status 3). Both are for developing `t`, and go in step 66,
  when the one on MIR becomes the only one.
- `tests/refine_mir.rs`: every program in `tests/t` and `examples`, and the
  libraries, checked with both, which must find the same errors (messages,
  places and notes), prove the same operators and work out the same
  consts' values.

## 0.79.1 (2026-11-10)

Step 64: types, borrows, then proofs and effects. No program is accepted
or refused that wasn't before. See
[docs/64-phase-order.md](docs/64-phase-order.md).

### Changed

- Each function's closures, its trait obligations and the borrow checker,
  which builds its MIR, run before its refinements and effects are
  checked, rather than after, so that a refinement checker on MIR can run
  where the one on the AST does (step 65). The effects in the MIR's types
  and in closures' signatures are filled in once they're settled.
- A program with several errors may get another of them first: borrow
  errors now come before refinement and effect errors.
- A derived `Discard`, `Copy`, `Send` or `Sync` takes its type's equality
  bounds for granted, as they hold wherever the type is made: `struct H<F:
  Fn() -> i64>` is `Discard` if its `F` is, whatever the closure's effects
  turn out to be (lemma D1 of docs/17-retrospective-1.md, which missed
  them).

## 0.79.0 (2026-11-10)

Step 63: what's declared behind every reference, from retrospective 6.
See [docs/63-what-is-declared.md](docs/63-what-is-declared.md).

### Fixed

- Soundness holes since 0.76.0, where a write could go past what a type
  argument says of a list's, an array's or a tuple's values, with nothing
  checking it:
  - a reference to an element, `let r = &mut l[0]; *r = 99;` of a `List<{
    t: usize | t < 5 }>`, kept, passed on (`let q: &mut usize = r`),
    returned, or given to a function that takes a `&mut usize`, to a
    generic one (`core::mem::swap(&mut x, &mut a[0])`), or inside an
    `Option` or a tuple;
  - a field of an element, `lp[0].1 = 99`, and a tuple's element bound by
    a pattern where the tuple's type refines it;
  - what `iter_mut`'s adapters give, `l.iter_mut().skip(1)`, `rev`,
    `enumerate`, `zip` and `map`;
  - an iterator given whole to a generic function whose bound says what
    its items are (`I: Iterator<Item = &'a mut usize>`), or two iterators
    of differently refined lists given as one type parameter;
  - a closure made before a call, or a function, given to `fold`, `any` or
    a function of one's own that calls it with a `&mut` to each element;
    and `map`'s closure, which `map` keeps;
  - a `&` to an element that's a `Cell`;
  - a method that takes `&mut self` called on an element, `a[0].poke()`.
- A soundness hole since 0.43.0: a refined field of a temporary lent
  `&mut` to a call (`bad(&mut make().f)`) wasn't proved again after it,
  as there's no place to; it's refused.
- A place lent to a call and proved again after it, a tuple's element
  whose refinement is the tuple type's, was assumed to have it while it
  was proved, through the tuple it's in.

### Added

- Iterator adapters carry what a type argument says of their items: `for
  i in l.iter().rev()`, `skip`, `enumerate`, `zip` and `copied` of a
  `List<{ t: usize | t < 8 }>` give values known to be below 8.
- `tests/generated_semantics.rs`: a generated family of 320 writes
  through references to refined values.

### Changed

- A closure the callee keeps (`map`'s), a closure made before the call,
  and a function, can't be given where the callee will give it a `&mut`
  to what's refined: write the closure in the call, to something that
  doesn't keep it.
- Two iterators of lists whose types say different things of their
  elements can't be given as one type parameter: `IterMut<'_, T>` is
  invariant in `T`, as `&mut T` is.

## 0.78.0 (2026-11-10)

Step 62: what the t-chess port found. See
[docs/62-t-chess-findings.md](docs/62-t-chess-findings.md).

### Fixed

- A soundness hole since 0.76.0: a variant's field bound by `&mut`
  through match ergonomics (`match o { Some(a) => *a = 99, .. }` of an `o:
  &mut Option<{ s: u8 | s < 64 }>`, or through a field of a refined `let`,
  or a `&mut` a call gave) could be written through with nothing checking
  the refinement; so could what an or-pattern or an array pattern binds by
  `&mut`, and a tuple's field through a call's `&mut`. Such a binding is
  refused where anything is said of the value it's in; a `&mut` binding of
  a tuple's or struct's field at a place is checked as `let r = &mut p`
  is.
- A goal that facts without disjunctions prove could need more than the
  solver's 512 cases: three `if a == c || b == c { .. }` statements and a
  branch lending to a call made `to + 16` of a `to <= 63` fail after
  seconds. The goal's negation is now split first, then the facts nearest
  it.
- A tuple or struct pattern said nothing of which variants its parts are,
  so `let (Some(x), Some(y)) = (square(a), square(b)) else { .. }` forgot
  what `square`'s result type says of `x` and `y`. Through `match &t`
  too.
- `t fmt` wrote a `use` list on one line however long: one that doesn't
  fit breaks a name to a line.
- docs/reference.md said refinements can't be type arguments of structs,
  boxes, references or lists, which they can since 0.76.0.

### Changed

- Every proof that fails is reported, not only the first: checking goes
  on as if it had held. `Error` has the errors after it in `more`, which
  `t` prints and the language server shows; a test's `// error:` lines
  are one per error, in order.
- `<`, `<=`, `>` and `>=` of `char`s are comparisons of their numbers,
  which the checker knows: `c < 'a'` says `(c as u32) < 97`.

### Added

- `DoubleEndedIterator` (`next_back`), in the prelude, for ranges, slices'
  `iter` and `iter_mut`, and what `map`, `rev` and `copied` make of them;
  `Iterator::rev`, `Iterator::any` and `Iterator::all`.
- `copied` of a slice's iterator: `a.iter().copied()`.
- `char::to_ascii_uppercase` and `char::to_ascii_lowercase`.

## 0.77.0 (2026-11-09)

Step 61: proofs that don't blow up, and what step 60 missed, from the
t-maze game. See [docs/61-proof-search.md](docs/61-proof-search.md).

### Fixed

- Checking took time exponential in the number of disjunctions known,
  even ones a proof didn't need: a struct with fields refined by a product
  and a loop that could `break` took 5, 21 and 94 seconds for one, two and
  three such fields. The solver now says each fact once, folds atoms
  without variables (`0 == 0`) into `true` or `false`, and skips the cases
  of a split that a refutation found without it (backjumping): a quarter
  of a second, whatever the number.
- A list of an enum of refined pairs needed more than the solver's 512
  cases, or two minutes: now a fraction of a second.
- What's carried of a value's type arguments (step 60) grew with each read
  and call, to hundreds of thousands of nodes in a loop of `f"..."`
  writes: it's flattened, and each thing said once.
- A product of two unknowns known in scope (`n == width * height`) made
  unrelated proofs fail with "the proof exceeded the solver's checked
  integer arithmetic range": a constraint whose numbers don't fit is left
  out of the proof now, not the end of it.
- A reference a pattern takes out of an enum (`Some(f)` of an
  `Option<&{ f: Found | f.squares == n }>`) forgot the refinement of what
  it points to when a field was read through it.
- `None`, and an empty list, have no values: joined with a refined one,
  the result has its refinements (`if b { Some(l) } else { None }`), and a
  `let` declaring a refinement of an empty list's elements knows it of them
  after.
- `t fmt --check | head`, and every command of `t` that writes to standard
  output, no longer panics when what reads it stops.

### Added

- What a refined `&mut` points to (`l: &mut { l: List<u8> | l.len() == n
  }`) can be lent straight to a call-scoped `&mut` (`l.set(i, x)`,
  `l[i] = x`, `l.swap(i, j)`): the refinement is proved again after, from
  what the call ensures, as a field's has been since 0.43.0.
- A refined `let` can be lent straight to a call-scoped `&mut` too, proved
  again after the call; other `&mut` borrows of one are still rejected.
- `Iterator::skip(n)`.
- `core::num::saturating_add` and `saturating_sub`.
- `t_lang::check::work`: how much proving has been done on a thread,
  counted; `tests/proof_work.rs` bounds it for the programs that once blew
  up.

### Changed

- `t run --interp` checks a refined variable's whole refinement each time
  it's used, not only what's carried in it.

## 0.76.0 (2026-11-09)

Step 60: refinements in any type argument. See
[docs/60-refined-type-arguments.md](docs/60-refined-type-arguments.md).

### Added

- A refinement can be any type argument, at any depth: a struct's
  (`List<{ t: usize | t < n }>`), a tuple's element (`(u64, { v: usize | v
  < n })`), what a reference or a box points to, a slice's or an array's
  elements. Each call of a generic function works out what its type
  parameters are from its arguments, by parametricity: what `push` takes
  must have the refinement, and what `index`, `pop`, `get`, `first` and the
  iterator give has it.
- A type parameter bounded only by markers and *consumer* traits (whose
  methods take `Self` only as `self`, `&self` or `&Self` and give none
  back: `Eq`, `Ord`, `Debug`, `Display`, a program's own) can be a refined
  type; so can one bounded by a trait whose impl for the type is generic
  in all its type arguments (`Iter<'_, T>: Iterator`). Free theorems
  (step 55) count consumer bounds as markers.
- A field's type argument's refinement can name the fields before it and
  the field itself (`nodes: List<Node<{ t: usize | t < nodes.len() }>>`),
  proved again whenever they change.
- A closure literal given to a generic function counts on what the call's
  other arguments say of its parameters, when its type is in no other
  parameter nor the result (`fold`, not `map`).
- A call of a trait's method inside generic code is known to be of the
  impl `select` finds when its `Self` type has type parameters only inside
  it (`Iter<'_, (usize, E)>`): a `for` loop in an `impl<E>` gets what the
  list holds.
- `Box::new(x)` is known to hold `x`.
- `t run --interp` checks each refinement of a type argument of every
  value at its position (`Measures::reach`).

### Changed

- `Ord`'s `max` and `min` are functions, `core::cmp::max` and
  `core::cmp::min`: `a.max(b)` is `max(a, b)`.
- A `&mut` to a place whose type has refinements of type arguments must be
  given where the type says exactly them (`&mut` and `Cell` are invariant):
  not to a `fn(&mut List<usize>)`, nor a call through a function value or
  a closure.
- A refinement that couldn't be a type argument before is no longer an
  error: `err_enum_arg_*` tests became `refined_args_structs.t`.

### Fixed

- A write through a box didn't give the box, and the struct it's in, a new
  value, so what a measure of that struct had been was kept after (every
  release before this one).

## 0.75.0 (2026-11-09)

Step 59: lends past the call. See [docs/59-lends.md](docs/59-lends.md).

### Added

- A `&mut` parameter whose borrow only the result keeps, when the result
  can write nothing but values of free type parameters (`&mut T`, `&mut
  [T]`, `Option<&mut T>`, structs of those such as `IterMut<T>`), can be
  named at return in `ensures` by measures free in those parameters and
  by fields; the caller learns it when the borrow ends. `List`'s
  `index_mut`, `get_mut`, `as_mut_slice`, `slice_mut` and `iter_mut`
  ensure the length stays, so `l[0] = 3; l[1] = 4;` proves, and a refined
  field can be written as `self.cells[i] = v`.
- A measure can be a `match` that says which variant `self` (or a field
  of it) is. `Option::is_some`/`is_none` and `Result::is_ok`/`is_err` are
  measures; `List::pop` says `r.is_some() == (old(self.len()) > 0)`.

### Changed

- A method that takes `&mut self` called on `x[i]` (or a field of it)
  uses `index_mut`: `l[i].push(x)` works.
- `swap` of a slice or a list takes indices proved less than `len()`, as
  `s[i]` does, and gives `()`; the checking one that gave a `bool` is
  gone.

### Fixed

- Soundness: a field a refinement is about, lent to a call that ensured
  anything, had the struct's refinements assumed of its new value while
  they were being proved again, so a call could break them unnoticed
  (since 0.43.0). They're proved first now.
- `t run --interp`: dropping the rest of a partly moved struct checked a
  refinement about the moved field, and stopped with a false "type
  soundness violated".

## 0.74.0 (2026-11-09)

Step 58: tuples. See [docs/58-tuples.md](docs/58-tuples.md).

### Added

- Tuples: types `(A, B, ..)`, values `(a, b)`, fields `t.0`, `t.1`, and
  patterns `(x, y)` in every pattern position. A tuple has two or more
  values; `()` is the one with none, and `(x,)` is an error with a fix.
  Types are equal when their values' types are, in order. A tuple is
  `Copy`, `Discard`, `Eq`, `Ord` (field by field), `Debug` (`(1, 'a')`),
  `Send` and `Sync` when all its values are, and plain data in a `const`
  when they are. Predicates name its fields: `{ p: (u8, u8) | p.0 < p.1 }`.
- `#[derive(Ord)]` for structs (field by field, in order) and enums (by
  variant, then fields); it needs an `Eq`, derived or written.
- A closure's parameter can be an irrefutable pattern: `|(i, x)| ..`,
  `|Point { x, y }| ..`.
- `Iterator::enumerate` (`(index, value)`, counting past the greatest
  `usize` panics) and `Iterator::zip` (needs the first iterator's values
  to be `Discard`).

### Changed

- `split_at` and `split_at_mut` of a slice and `split_at` of a `str` give
  a tuple of the halves, refined by `s.0.len() == mid && s.1.len() + mid
  == self.len()`; `core::slice::Split`, `core::slice::SplitMut` and
  `core::str::StrSplit` are gone.
- `Env::vars` gives each variable as a `(name, value)` tuple;
  `std::env::Var` is gone.
- `(T)` in a type only groups, as `(e)` does in an expression.

### Fixed

- Soundness: a write to a field (or through a box) of a refined `let mut`
  wasn't checked against its refinement, and a field of one could be
  lent `&mut`, so later code could trust a refinement that no longer
  held (since 0.34.0, refinements of any type). Each such write now
  proves the refinement again, and no part of a refined variable can be
  lent `&mut`.

## 0.73.0 (2026-11-09)

Step 57: unsized parameters. See
[docs/57-unsized-parameters.md](docs/57-unsized-parameters.md).

### Added

- `unsized D`: a type parameter that may stand for any type, `str` and
  slices too, in the `<..>` of a function, method, impl, struct, enum or
  type alias. Like `str`, it's only ever behind a reference (`&D`,
  `&mut D`), the type argument of another `unsized` parameter, what a
  projection is of, or before a bound's `:`; never a value. `unsized` is a
  keyword.
- `out.line("hello")`: `put` and `line` of `Stdout`, `Stderr`,
  `fmt::Write` and `io::Write`, `String::of`, `panic_with`, `assert_eq`,
  `assert_ne`, `fmt::display` and `fmt::debug` take an `unsized`
  parameter, so a `&str` or a `&[T]` is passed as itself.

### Changed

- `core` has one impl each of `Display`, `Debug` and `Ord` for `&'a T`
  (and of `Display` and `Debug` for `&'a mut T`) with `T` `unsized`,
  covering `&str`, `&[T]` and `&mut [T]`; their own six impls are gone.
- A method that takes `self` by value can't be called on what a
  reference to `str`, a slice or an `unsized` parameter points to: that
  would be a value with no size. (Before, only bounds that `str` and
  slices never meet kept it from being called.)
- A type parameter that isn't `unsized` "can't stand for" `str` says so:
  the error says it isn't `unsized`.
- An impl's method must declare each type parameter `unsized` exactly
  where the trait's method does.

## 0.72.0 (2026-11-09)

Step 56: field paths and proved sub-slices. See
[docs/56-field-paths-and-slices.md](docs/56-field-paths-and-slices.md).

### Added

- A refinement's predicate, an `ensures` and a loop's invariant can name
  a field of a struct, at any depth, through `&`, `&mut` and boxes:
  `v == p.x`, `s.head.len() == mid`. A field behind a `&mut` follows the
  rules a measure of what's behind one does. A field named in a
  signature's refinement must be seen at least as far as the function
  (an impl's method of a trait: exported), and a struct's field's
  refinement as far as that field.
- `s.slice(a..b)` and `slice_mut`, of slices, arrays and lists: the
  values from `a` up to `b`, for a range proved in it, as long as it is.
- `split_at` and `split_at_mut`, of slices and strings, say how long the
  halves are; `str::get(lo, hi)` how long what it gives is; `trim`,
  `trim_start`, `trim_end`, `strip_prefix` and `strip_suffix` that it's no
  longer than the string. A string literal's length is known.
- The lint `implicit_panics`, off unless asked for: a warning for each
  operator whose check wasn't proved to pass, with what the proof was
  missing in its notes. With `#![warn(implicit_panics)]` and
  `--deny-warnings`, a program is checked to have none.
- `use shapes::Shape::{self, Dot}`: `self` in a group under an enum names
  the enum.
- A method of a trait called on a struct or enum whose type isn't known
  whole yet is of the one impl of the trait that could be for it, which
  says the rest: `let mut l = List::new(); l.write_all(b"hi")?;` makes a
  `List<u8>`.
- Warnings can have notes.

### Changed

- `split_at` and `split_at_mut` of slices are safe T over a private
  intrinsic, `cut`, which takes an index proved in range: the trusted
  code is the same size.
- Where branches meet, and where a free theorem says a result is one of
  its arguments, equal values have equal measures: a slice's length is
  carried over.
- After a call lent a call-scoped `&mut` to a slice, what it ensures of
  the slice's length is learned of the slice.
- `t run --interp` finds a postcondition's fields and measures that
  aren't behind a `&mut` at the call, before an owned box it names is
  dropped at return.

### Fixed

- `C.len()` in a predicate, of a const `C`, crashed the checker; it's an
  error now.

## 0.71.0 (2026-11-08)

Step 55: free theorems. See
[docs/55-free-theorems.md](docs/55-free-theorems.md).

### Added

- Refinements go through generic functions: at a call, each value of a
  *free* type parameter in the result (one only `Copy`, `Discard`, `Send`
  or `Sync` bound, in no other bound, and only whole or as an enum's
  variant's field in the signature) is one of the values of it in the
  arguments, of the variants they're of. So `small(n).unwrap()` keeps
  `small`'s refinement, and `o` is known to have been a `Some` after;
  `unwrap_or(d)` is it or `d`; `ok`, `err`, `into_ok`, `ok_or`, and a
  program's own generic functions the same.
- `?` keeps what's known of what's in the `Some` or `Ok`, and of the
  `Err`'s error it returns; a function whose result is a refined `Option`
  or `Result` can use `?` (before, its early return couldn't be proved to
  have the refinement).
- `Option::ok_or`.
- `checked_add`, `checked_sub`, `checked_mul`, `checked_neg` and
  `checked_abs` say what's in their `Some`: `Option<{ v: T | v == a + b
  }>`.
- `t run --interp` checks each call of a function with a free type
  parameter: what it gives of it must be one of its arguments' values.
- Tests: a generated family of call forms that must keep a refinement or
  must not, and lending forms through `unwrap`, `ok_or` and generic
  functions.

## 0.70.0 (2026-11-08)

Step 54: loop invariants. See
[docs/54-loop-invariants.md](docs/54-loop-invariants.md).

### Added

- `invariant p` on a loop, between its head and its body: `while lo < hi
  invariant lo <= hi && hi <= a.len() { .. }`, and on `loop`, `for` and
  `while let`. `p` is a predicate in the language of refinements of the
  variables in scope at the loop, `mut` ones too (not a `for`'s or `while
  let`'s pattern's). It must hold as the loop starts, at the end of the
  body and at each `continue` for the loop; at the head it's assumed of
  what the loop changes. It's never compiled; `t run --interp` checks it
  at each head.
- After a loop, what held at one of its exits is known: its condition
  false at the head, or any `break` for it, joined as branches are. A
  `loop`'s value is one of what its `break`s give.
- The note for a fact a loop forgot says an `invariant` can keep it.
- Tests: a generated family of 26 ways of lending a list, straight, in a
  branch and in a loop, each of which must forget its length
  (retrospective 5, K4).

### Changed

- `invariant` is a keyword.
- `List::filled` says how long its list stays with an invariant, not
  with a struct whose refinement held through the loop.
- A loop that has a `break` no longer forgets, after it, what it changed:
  some programs that needed `with panic` or a check after a loop don't.

## 0.69.0 (2026-11-08)

Step 53: refinements in type arguments. See
[docs/53-refined-type-arguments.md](docs/53-refined-type-arguments.md).

### Added

- A type argument of an enum can be a refinement, at any depth, wherever
  a refinement can be: `fn digit(c: u8) -> Option<{ d: u8 | d < 10 }>`,
  `Result<{ v: u8 | v < 10 }, E>`, a struct's field `at: Option<{ i:
  usize | i < len }>`. Each field of a variant whose type is that
  parameter has it, if the value is that variant.
- The checker knows which variant an enum's value is, and its fields:
  `let o = Some(3); match o { Some(i) => t[i], .. }` is proved.
- An impl's method of a trait can refine its result and `ensures` more
  than the trait; a call whose `Self` type the checker knows (no type
  parameters in it) learns it. Its parameters still can't be refined.
- `for x in a..b` knows `x < b`: `Range::next` gives `Option<{ v: T | v <
  self.end() }>` and keeps the end. `Range::start`/`end` are measures,
  `Range::new` says what they are. A measure can give a `T: Int`.
- A call by path, `List::set(&mut l, i, v)`, keeps in a loop's frame what
  it ensures, as `l.set(i, v)` does.

### Changed

- `Range` is of integers only: `Range::new`, `start` and `end` need `T:
  Int`, so `'a'..'z'` is an error.

### Fixed

- A soundness hole since 0.43.0: a call by path that lends a `&mut`,
  `List::push(&mut l, x)`, or any call given a `&mut` that isn't a place,
  `f({ &mut l })`, learned what the callee ensures of the value after the
  call as if of the value before, `l.len() == l.len() + 1`, from which
  anything followed.

## 0.68.0 (2026-11-07)

Step 52: loop frames. See [docs/52-loop-frames.md](docs/52-loop-frames.md).

### Added

- A loop keeps what it knew of a measure of a place it only lends to
  calls whose postconditions say the measure stays: `let n = l.len();
  while i < n { l.set(i, v); .. }` proves `i < l.len()`, and a nested
  loop that writes a grid keeps the outer loop's `y < g.height()`.

## 0.67.0 (2026-11-07)

Step 51: products of two unknowns. See
[docs/51-products.md](docs/51-products.md).

### Added

- Refinements can multiply two unknowns: `{ c: List<T> | c.len() == width
  * height }`. The checker knows of a product what bounds on one factor
  and the sign of the other say (`y < h` and `w >= 0` give `y * w <= h * w
  - w`), so `cells[y * width + x]` is proved in range, and `x * x` fits for
  a bounded `x`. A product of three unknowns is still an error in a
  refinement, and unproved in code.
- Dividing by an unknown says what the quotient is, where the signs are
  known: for `a >= 0` and `b > 0`, `a / b * b` is at most `a` and more
  than `a - b`. So `a <= greatest / b` proves `a * b` fits.
- `List::filled(n, v)`, a list of `n` copies of a `Copy` value, `n` long.
- `List::replace(i, v)` and `List::set(i, v)`: write at an index lending
  the list only for the call, with `ensures self.len() == old(self.len())`,
  so a list that's a refined field can be written.

### Changed

- `core::num::checked_mul` is written in T; it's no longer an intrinsic.
- A struct's refinements hold of a field's new value after a loop that
  lends the field: they were forgotten with what was known of the field.
- The message for a condition the logic can't represent says it has
  "linear arithmetic, and products of two unknowns".

## 0.66.0 (2026-11-07)

Step 50: packages in a repository's subdirectory. See
[docs/50-git-subdirectories.md](docs/50-git-subdirectories.md).

### Added

- A git dependency can name the directory its package is in:
  `{ git = "..", rev = "..", subdirectory = "hashmap" }`. A subdirectory
  is names separated by `/`, without `.`, `..`, `\` or `:`. Packages from
  one repository at one rev share its checkout, and depend on each other
  by `path`.

### Changed

- Messages show a checkout's files by the repository's name, as its URL
  ends (`<t-libs@92e5388>/hashmap/lib.t`), not by the first package's.
- The message for an unknown key in a dependency mentions `subdirectory`.

## 0.65.0 (2026-11-07)

Step 49: time, entropy and the terminal. See
[docs/49-time-entropy-terminal.md](docs/49-time-entropy-terminal.md).

### Added

- `core::time::Duration`: a span of time, a whole number of nanoseconds.
  `from_secs`/`from_millis`/`from_micros` take at most `MAX_SECS`/
  `MAX_MILLIS`/`MAX_MICROS`, which the checker proves; `as_*`,
  `subsec_nanos`, `checked_`/`saturating_` `add` and `sub`, `Eq`, `Ord`.
- `std::time`: `Os` has `clock: Clock` (`Copy`). `now()` gives an
  `Instant` by the monotonic clock (`since`, `checked_since`, `add`,
  `checked_add`, `Eq`, `Ord`); `sleep_until(deadline)` waits until a
  moment (there's no relative sleep); `unix_time()` is the time of day.
- `std::entropy`: `Os` has `entropy: Entropy` (`Copy`), with `fill(buf)`
  and `u64()`, each a `Result`.
- `Stdin::raw()` gives a `Raw`: the terminal in raw mode while it lives
  (keys as they're pressed, not shown, Ctrl-C a key; output as before).
  It's a `Read`, with `wait(deadline)` for a key or a deadline. Dropping
  it puts the terminal back, and so does a panic or a signal that stops
  the program.
- `Stdout::size()`: the terminal's columns and rows.
- `ENOTTY` is `ErrorKind::Unsupported`.

### Internal

- `libc` is a dependency on Unix, for the interpreter's raw mode, and
  `getrandom` everywhere, for its entropy.
- `tests/terminal.rs` runs programs on a pseudo-terminal, compiled and
  interpreted, and checks the terminal is put back after each way they
  stop. The interpreter fails a program that ends in raw mode.

## 0.64.0 (2026-11-07)

Step 48: files. See [docs/48-files.md](docs/48-files.md).

### Added

- `std::fs`: `Os` has `fs: Fs`, the right to reach files (not `Copy`;
  methods on `&self`; `Sync`). Whole files: `read`, `read_to_string`,
  `write`, `append` and `remove`, each one call giving back one `Result`.
  `open` gives a `ReadFile`: a buffered `core::io::Read`, as `Stdin` is,
  with `read_line`, `read_to_end` and `read_to_string`, closed when it's
  dropped.
- `Stdin::read_to_end` and `read_to_string`.
- `core::io::ErrorKind::InvalidInput`: a path with a `\0` in it.
- Tests: `// file: path=line` lines give a test program files to start
  with; a compiled one runs in a new directory holding them, with at most
  256 files open at once.

### Fixed

- `t mono` and the backends no longer keep copies of the libraries'
  generic trait impls, such as `<List::<u8> as Discard>::discard`, that
  nothing uses.

### Internal

- The interpreter's `Terminal` opens, reads, closes, writes and removes
  files: in memory for tests, the file system's for `t run`. A program
  that ends with a file still open fails its run ("file leak"), as one
  that leaks a box does.

## 0.63.0 (2026-11-07)

Step 47: bytes, arguments and the environment. See
[docs/47-io.md](docs/47-io.md).

### Added

- `core::io`: byte traits `Read` (`read`, `read_exact`) and `Write`
  (`write_all`, `flush`, and text with `put`/`line`), each with an effect
  `e`, failing with one `Error` (kind and the operating system's number,
  shown as `not found (os error 2)`); kinds `NotFound`,
  `PermissionDenied`, `AlreadyExists`, `UnexpectedEnd` and `Unsupported`
  are new. `core::io::Bytes` reads bytes in memory.
- `List<u8>` is an `io::Write`; `alloc::io::{read_line, read_to_end,
  read_to_string}` read from any `Read`.
- `Stdin` is a `Read`, buffered; `Stdout` and `Stderr` are `io::Write`s
  too, with `flush()`; each stream has `is_terminal()`.
- `Os` has `args: std::env::Args` (`program()`, `len()`, `get(i)`,
  `index(i)`, `iter()`) and `env: std::env::Env` (`get(name)`, `vars()`):
  `Copy`, giving `&'static str`. An argument or variable that isn't
  UTF-8 stops a program that takes the `Os`, before `main`.
- `t run <file.t> [args...]` and `t <file.t> [args...]` pass the words
  after the file to the program (all of them after `--`).
- Tests: `// arg:` and `// env:` lines give a test program its arguments
  and environment.

### Changed

- `std::io::Error` and `ErrorKind` are `core::io`'s, re-exported; `Error`
  is `Copy` and `Eq`.
- A compiled program's C `main` takes `argc` and `argv`; standard input is
  read with `read(2)` through the runtime's own buffer.

### Internal

- The interpreter's `Terminal` reads and writes buffers, flushes, says
  whether a stream is a terminal, and gives the arguments and
  environment; `run_files` takes an `interp::Captured`.

## 0.62.0 (2026-11-07)

Step 46: one cell primitive, and the intrinsics by name. See
[docs/46-unsafe-cell.md](docs/46-unsafe-cell.md).

### Added

- `core::cell::Unsafe<T>`: the one type whose contents may change while a
  `&` to it lives. `new`, `into_inner`, `get_mut` are safe; `as_mut(&self)
  -> &mut T` and `as_ref(&self) -> &T` are `unsafe`. It's invariant in
  `T`, not frozen, `Send` if `T` is, never `Sync` or `Copy`, and a type
  with one in it gets all of that from its fields: a library can write
  its own cell, lock or once-cell.
- An `unsafe impl Send`/`Sync` may need, besides `Send` and `Sync`, what
  the type itself declares of the parameter (`T: Atom` for `Atomic<T>`).

### Changed

- `Cell`, `Atomic`, `Mutex`, `Volatile` and `Arena` are structs over
  `Unsafe`; the compiler no longer knows them by name. `Atomic<T>` is
  `Sync` by an `unsafe impl` for `T: Send`. `Arena` keeps its values in
  a private intrinsic `Slots<T>`.
- A type whose intrinsic parts hold an `Unsafe` (a `List<Cell<i32>>`) is
  no longer counted as frozen; the const error says `Unsafe`.

### Removed

- `Cell::as_mut`: use `Unsafe::as_mut` (as `Mutex` does).

### Internal

- `src/intrinsic.rs`: the `Intrinsic` and `IntrinsicType` enums replace
  the lists of strings; the checker resolves each declaration once, mono
  hands it on with each copy, and the interpreter and C backend match on
  it exhaustively.
- The desugar provenance tables (`?`, format strings, `if let`) check
  that no two rewrites share a place.

## 0.61.0 (2026-11-06)

Step 45: variants by their names. See
[docs/45-variants.md](docs/45-variants.md).

### Changed

- In a pattern, a name that starts with an uppercase letter is a path,
  never a new variable: `None`, `Some(x)`, `Dot(p)`. One that names
  nothing in scope is an error, with a fix that writes its enum if one in
  scope has a variant of that name.
- A variable's name can't start with an uppercase letter: in a `let`, a
  pattern, a parameter of a function or closure, or the shorthand
  `P { x }`. A variant's name must start with one, and so must the name a
  `use .. as` gives a variant. (Before, both were naming lints.)
- A const or static named in a pattern is an error, as before, now
  whatever its case.
- `dead_code` no longer skips a variant whose name starts with `_`, which
  can't be one now: `#[allow(dead_code)]` on the variant does that.
- The libraries, examples and tests say `Some`, `None`, `Ok` and `Err`.

### Added

- Variants can be brought in by `use`: `use Shape::{Dot, Empty};`,
  `use lights::Light::Red as Stop;`, `pub use`/`export use` as far as the
  enum is seen. Then `Dot(3)` in an expression and `Dot(p)` in a pattern
  name `Shape::Dot`. A variant has no type arguments of its own:
  `None::<i64>` is an error that says `Option::<i64>::None`.
- The prelude brings in `Some`, `None`, `Ok` and `Err` (plain
  `export use`s in `core/prelude.t`).
- Editors: hover, go to definition and rename through imported variants;
  tree-sitter parses `Some(x)` patterns and colors a bare uppercase name
  as a constructor.

### Fixed

- Checking a package with a `use a::{self}` could index its unused-import
  warnings by the wrong list (`imports_from`).

## 0.60.0 (2026-11-05)

Step 44: compiled runs, expressions in holes, `#[warn]`. See
[docs/44-runs-and-holes.md](docs/44-runs-and-holes.md).

### Changed

- `t main.t`, `t run` and `t test` compile the program through C, as
  `t build` does (`-O2`, `$CC` or `cc`), and run it: about a thousand
  times faster than the interpreter. `--interp` runs it in the
  interpreter, as before. `t test` runs each test as a process of its
  own. With no C compiler, they fail and say so.
- A panic ends a program with status 101, compiled or interpreted;
  running out of memory, an `Err` from `main` and failing to flush end
  with 1, as before.
- A format string's hole holds any expression, `f"{y + 1} {v.len()}"`:
  it means `display(&e)`, an argument like any, its effects and borrows
  checked as any. It ends at the first `}` or `:` outside brackets of its
  own (not a `::`); it can't hold a `"` or a comment.
- "has no method `m` in scope" names every trait that has `m`, with an
  import for each.

### Added

- `#[warn(..)]`, wherever `#[allow(..)]` goes, and `#![allow(..)]` and
  `#![warn(..)]` at the top of a module (after its `//!`): of all of it,
  and of the whole program at the top of the crate root. The innermost
  attribute that names a lint decides; of two on one thing, the last.
- Lints that are off unless `#[warn(..)]` turns them on:
  `format_hole_expressions` (a hole that holds more than a name or a
  field of one) and `format_hole_effects` (something in a hole that may
  panic, allocate or have another effect).
- Tree-sitter knows expressions in holes and `#![..]`; `t fmt` keeps
  `#![..]` at the top of a module.

### Fixed

- The C backend could write the struct of an array of `&str`s or of
  slices before the struct of `&str` it holds, which C rejects; tcalc's
  tests, compiled, found it.

### Removed

- A stray `a.out` in the repository.

## 0.59.0 (2026-11-05)

Step 43.1: `Debug` and format strings. See
[docs/43.1-formatting.md](docs/43.1-formatting.md).

### Added

- `core::fmt::Debug`, Rust's `{:?}`: strings and characters quoted and
  escaped, slices, arrays and lists in brackets, references and boxes as
  what they point to. Implemented for the integers, `bool`, `char`,
  `str`, `()`, references, slices, arrays, `Option`, `Result`,
  `Ordering`, `Range`, `ControlFlow`, the parse errors, `List`, `String`,
  `Box`, and `std::io::Error` and `ErrorKind`.
- `#[derive(Debug)]`: `Point { x: 1, y: -2 }`, `Some(3)`, needing only what
  the fields need, as other derives do.
- Format strings: `f"x = {x}, p = {p.y:?}"` is a value that's `Display`,
  writing `x` by its `Display` and `p.y` by its `Debug`. A hole names a
  variable or a field of one; `{{` and `}}` are braces. It needs no
  import, and goes wherever a `Display` does: `out.line(&f"..")?`,
  `String::of(&f"..")`, `panic_with(&f"..")`. Tree-sitter, `t fmt` and
  the LSP (hover, definitions, renames in holes) know it.
- `Debug::fmt(s, w)` and other paths to a trait's method accept a `str`
  or slice `Self`, as method calls do.

### Changed

- `assert_eq` and `assert_ne` need `T: Eq + Debug`, not `Display`, and
  say both sides by their `Debug`: `left: "abc"`.
- A bare name in `#[derive(..)]` is always core's trait of that name,
  whatever's in scope; deriving needs no import. A path is resolved as
  before.
- Of several bounds that don't hold, the error reported is the one
  nearest the cause: one that fails itself, rather than by what it
  needs.

## 0.58.0 (2026-11-05)

Step 43: text and lists in the libraries. See
[docs/43-text-and-lists.md](docs/43-text-and-lists.md).

### Added

- `str`: `split`, `split_whitespace`, `lines`, `trim`, `trim_start`,
  `trim_end`, `starts_with`, `ends_with`, `strip_prefix`,
  `strip_suffix`, `find`, `contains` and `parse`. What they look for is a
  `core::str::Pattern`, a sealed trait implemented for `char` and `&str`;
  `split` follows Rust's rules, empty pieces and the empty pattern
  included.
- `core::str::Parse`, Rust's `FromStr`: `s.parse::<T>()` or `T::parse(s)`,
  for every integer type (`core::num::ParseIntError`: `Empty`,
  `InvalidDigit`, `PosOverflow`, `NegOverflow`), `bool`
  (`ParseBoolError`) and `char` (`ParseCharError`), each error with
  `Display`.
- `char::is_whitespace` (Unicode `White_Space`) and `char::to_digit`,
  whose radix is proved to be from 2 to 36.
- `List`: `first`, `last`, `contains`, and `Eq` and `Ord` as its slice's.
  Slices: `contains`, and `Ord`, for `[T]` and `&[T]`.
- `Option<&T>::copied`.

### Fixed

- Inside an impl of a trait, the trait's associated types of the impl's
  own type are what the impl says, also when that type is a type
  parameter: `impl<T: Int> Tr for T { type A = u8; fn f() -> u8 }`
  matches `fn f() -> Self::A`.
- A method's type arguments can name the program's own types:
  `s.parse::<Point>()` no longer says "unknown type `Point`".

## 0.57.0 (2026-11-05)

Step 42: string patterns, `for` over temporaries, `{self}`. See
[docs/42-patterns-and-loops.md](docs/42-patterns-and-loops.md).

### Added

- String literal patterns: `"help" | "h" => ..` matches a `&str` (or,
  through references, a `&&str`) with the same bytes, in any pattern,
  `if let` and `let .. else` included. A `match` on strings needs a `_`;
  the same string twice is an unreachable pattern. In its arm, matching
  tells the checker the string's `len()`. Byte string patterns are still
  an error.
- `use a::{self, B}`: `self` in a group brings in the module `a` (and
  only it, not a function of the same name); `{self as x}` renames it.
- `assert(ok)` ensures `ok`: after it returns, the checker knows `ok`
  holds.

### Changed

- A `for`'s head keeps what it makes until the statement with the `for`
  ends, so `for w in CONST.iter()` and `for x in f().iter()` work: `for`
  now means `match it { mut iter => loop { .. } }`.

### Fixed

- `use crate::a;` in the module that has `a` says `a` is already a name
  there, not that the imports go round in a circle.

## 0.56.0 (2026-11-04)

Step 41: threads, `Mutex` and `unsafe impl`. See
[docs/41-threads.md](docs/41-threads.md).

### Added

- `std::thread`: `Threads`, the right to start threads, in the new field
  `Os::threads`; `Threads::spawn(&self, f) -> JoinHandle<'a, R>` with
  `F: FnOnce() -> R with e + Send + 'a`, `R: Send + 'a`, and the effects
  `{alloc, e}`; `JoinHandle::join(self) -> R`. A `JoinHandle` isn't
  `Discard`: it must be joined, so a thread may borrow what outlives its
  handle. Failing to start a thread stops the program, as running out of
  memory does.
- `core::sync::Mutex<T>`: `new`, `lock(&self, f)` (calls `f` with a
  `&mut T` while no other thread has the mutex, spinning meanwhile),
  `get_mut`, `into_inner`. `Sync` if `T: Send`; invariant, not frozen;
  usable in statics and on the freestanding target. No poisoning: a panic
  stops the program.
- `unsafe impl<..> Send|Sync for Type<..> {}`: a promise against what the
  fields say, only of `Send` or `Sync`, only in the package that declares
  the type, only for the type with any parameters, with bounds of `Send`
  or `Sync` only, never beside a derive of the same trait.
- `Cell::as_mut(&self) -> &mut T`, `unsafe`: for writing locks.
- The interpreter runs threads one at a time, handing over at atomic
  operations, spins and joins, in a fixed order; it stops with
  "deadlock" when every thread waits to join another.
- Compiled, threads are POSIX threads (`-pthread`), each with an 8 MiB
  stack; one thread at a time writes a panic's message.

### Changed

- A derived `Sync` can need `Send` of a type parameter (as a struct holding
  a `Mutex<T>` does), and a derived `Send` `Sync`.
- A static's plain data may hold mutexes.

## 0.55.0 (2026-11-04)

Step 40: `extern fn` and volatile memory. See
[docs/40-extern.md](docs/40-extern.md).

### Added

- `extern fn name(params) -> R;`, an import: a C function, called by its
  name. A call has the effects it declares and `unsafe`. Its result can't
  be a refinement. The interpreter stops at a call of one; `t build`
  compiles it.
- `extern fn name(params) -> R { .. }`, an export: a T function, also a C
  function by its name, which C can call. It can't say `with unsafe`, its
  parameters can't be refinements, and it's never reported as unused.
- Only integers, `bool`, and as a result `()` and `!`, cross; no generics,
  lifetimes or effect parameters. Only a program (not a library) can have
  an `extern fn`, each C name once; `main` and names starting with `t_`
  are the runtime's. Symbols are given by `__asm__` labels, so C keywords
  and the C library's headers don't clash.
- `core::volatile::Volatile<T>`, for `T: Atom`: `Volatile::at(address)`
  (`unsafe`) gives a `&'static Volatile<T>`, whose `read` and `write` are
  C volatile accesses. Invariant, not frozen, not `Copy`, `Send` or
  `Sync`. The interpreter stops at `Volatile::at`.
- On the freestanding target, a program can write the platform's
  `t_platform_write` and `t_platform_halt` in T, as exports of exactly the
  runtime's types, with at most the effect `global`.

### Changed

- `t_platform_write` takes one byte, `void t_platform_write(uint8_t
  byte)`, rather than a pointer and a length.
- `extern` is a keyword.

## 0.54.0 (2026-11-03)

Step 39: the freestanding target. See
[docs/39-freestanding.md](docs/39-freestanding.md).

### Added

- `t build --target freestanding`: an object (named after the file, with
  `.o`) for a machine with no C library, exporting `void t_main(void)`,
  which runs `main` and returns. It needs only the platform's functions,
  `t_platform_write`, `t_platform_halt`, and for `alloc`
  `t_platform_alloc`, `t_platform_realloc` and `t_platform_free`, plus
  `memcpy`/`memmove`/`memset`/`memcmp`. `--target hosted` is the default.
- A target provides libraries: hosted core, alloc and std; freestanding
  core and alloc. A package with no `t.toml` has its target's libraries.
  Listing `std` (in any package's `t.toml`) or naming `std::` on the
  freestanding target is an error, and so is a `main` giving back a
  `Result` there.

### Changed

- The C runtime needs no C library: `cgen/shim.h` uses only C11's
  freestanding headers, writes panic messages (numbers included) through
  `t_platform_write`, and takes memory from `t_platform_alloc` and the
  rest, given each block's size and alignment. The hosted target provides
  them over the C library (`cgen/hosted.h`).
- Statics are C constant initializers, in the program's data, on both
  targets, rather than set by C's `main`.

### Fixed

- The checker crashed on a path its package can't start (a library it
  doesn't list) in a program that uses a const as an array length.

## 0.53.0 (2026-11-03)

Step 38: statics, atomics, `Send` and `Sync`. See
[docs/38-statics.md](docs/38-statics.md).

### Added

- `static NAME: T = value;`: one place for the whole run, which every
  function can reach. Its type is plain data with atomics in it, not
  frozen (else it's a const, which a fix makes it), `Sync` and `Discard`;
  its value is worked out while compiling, as a const's is. A use of its
  name is the place, behind a `&'static`: there's no `&mut` to a static,
  no moving out of one and no assigning to one.
- The effect `global`: each use of a static has it. Inferred where effects
  are, written by exported functions; const and static initializers can't
  have it.
- `core::sync::Atomic<T>` for `T: Atom` (the integers and `bool`, sealed):
  `new`, `load`, `store`, `swap`, `compare_swap`, `compare_exchange`,
  `fetch_and`/`fetch_or`/`fetch_xor`, and for integers `fetch_add` and
  `fetch_sub` (wrapping), `into_inner`, `get_mut`. All sequentially
  consistent. Invariant, not frozen, never `Copy`.
- `core::sync::Send` and `core::sync::Sync`, in the prelude: like `Copy`
  and `Discard`, only derived (`#[derive(Send, Sync)]`, with `where` bounds
  as for `Discard`) or built in. `&T` is `Send` and `Sync` if `T` is
  `Sync`, `&mut T` is `Send` if `T` is `Send`; boxes, arrays and slices as
  what they hold; closures as what they capture. The libraries' types
  derive them; `Cell` and `Arena` are `Send` but never `Sync`.

### Changed

- Breaking: `static` is a keyword.
- A const can't hold an `Atomic` either (it must be frozen).
- `t fmt` puts each trait of a `#[derive(..)]` that doesn't fit on a line
  on a line of its own.

## 0.52.0 (2026-11-03)

H5 of retrospective 3: every closure has a type of its own. See
[docs/06c-closures.md](docs/06c-closures.md#closures-as-functions).

### Changed

- A closure that captures nothing has a type of its own too, rather than a
  function type: calling it, or passing it to generic code, calls its body
  directly. Where a function type is wanted (an annotation, an argument, a
  result, a field), it's used as that function. `if`/`else` and array
  literals now pass the type wanted on to their parts, as blocks and
  `match` did.
- Breaking: two closures that capture nothing no longer share a type.
  `let mut f = |x: i64| x; f = |x: i64| x + 1;`, `[|x: i64| x, |x: i64| -x]`
  and `if b { |x: i64| x } else { inc }` with no type wanted are errors;
  say `fn(i64) -> i64` where they're made.

### Internal

- Closure-to-function is a cast in MIR that monomorphisation turns into
  `{fn}::<C>` glue; every closure body takes its closure, so the
  interpreter, the C backend and the borrow checker lose their cases for a
  closure of a function type. `Checker::decided` is gone.

## 0.51.0 (2026-11-03)

Step 37: cells. See [docs/37-cell.md](docs/37-cell.md).

### Added

- `core::cell::Cell<T>`: a value that can be changed through a shared
  reference. `new`, `get` (`T: Copy`), `set` (`T: Discard`; puts the new
  value in, then drops the old), `replace`, `into_inner`, `get_mut`.
  It's invariant in `T`, `Discard` if `T` is, and never `Copy`. Nothing
  gives a reference into a cell from a `&Cell<T>`, and no measure or
  refinement can read what's in one.

### Changed

- A const's type must be frozen: no `Cell` in it, but behind a
  reference.

## 0.50.0 (2026-11-02)

Step 36: consts. See [docs/36-consts.md](docs/36-consts.md).

### Added

- Const items, `const SIZE: usize = 4;`, in modules, `pub` or `export`
  like any item. The initializer runs while compiling, on a 64-bit and a
  32-bit machine, which must agree; a panic, or more than a million
  steps, is an error there. Its effects can only be `panic`: no `alloc`,
  no `unsafe`. A use is the value, of the const's type, with no effects.
- A const's type is plain data: integers, `bool`, `char`, `()`, `&str`,
  `&[u8]`, and arrays, structs and enums of those. It needn't be `Copy`.
- A const as an array's length or a const argument: `[u8; SIZE]`,
  `[0; SIZE]`, `Ring<u8, SIZE>`, `zeros::<SIZE>()`. As a length it's
  equal only to itself, and for coherence it could be any length.
- Consts in refinements, `{ i: usize | i < SIZE }`; the logic knows a
  const's value when it can tell it from the initializer, and otherwise
  what its type says.
- Errors: a const that depends on itself; a const named by a pattern
  (reserved for consts in patterns); a const in a block or an impl.
- `t fmt`, tree-sitter, hover (`const SIZE: usize`) and document symbols
  know consts.

### Changed

- The interpreter takes the width of `usize` as a parameter (`t run` is
  still a 64-bit machine).

## 0.49.0 (2026-11-02)

Step 35: the libraries a package uses. See
[docs/35-libraries.md](docs/35-libraries.md).

### Added

- `libraries = ["alloc", "std"]` in a `t.toml` lists the built-in
  libraries a package uses, beside core, which every package has.
- Warning `unused_dependencies`: a library or package that a `t.toml`
  lists and nothing in the package names.
- Errors: a path starting with a library the package's `t.toml` doesn't
  list (with a fix that lists it); `core`, an unknown library, or one
  twice in `libraries`.

### Changed

- A package with a `t.toml` has only the libraries it lists: with no
  `libraries`, core alone. Add `libraries = ["alloc", "std"]` (or less)
  to an existing `t.toml`. A package with no `t.toml` has all three, as
  before.

### Fixed

- `t fmt` refused files with one effect in braces, `with {panic}` or
  `effect e = {panic};`: it printed them without the braces, and then took
  that for a different program. They're the same program, so it now
  prints `with panic` and formats the file.

## 0.48.0 (2026-11-02)

Step 34: blaming the caller. See
[docs/34-blame-caller.md](docs/34-blame-caller.md).

### Added

- `#[blame_caller]` on a function with a body: an abort directly in it (a
  panic, an overflow, running out of memory, or a call of another such
  function) is shown where it was called. A test's helper, or a library's
  check of its arguments, can now point at its caller.
- A function that blames its caller, or an intrinsic, used as a value is
  blamed where it became a value: `x.map(Option::unwrap)` shows the
  `Option::unwrap`, not core's `map`.
- Errors: `#[blame_caller]` on `main`, on a test, on an intrinsic, on a
  trait's method without a body, on what isn't a function, or on a
  function that can't abort.

### Changed

- core, alloc and std have no privilege any more: a panic in them was
  shown at the innermost call outside them, and now their functions that
  can abort say `#[blame_caller]`, which shows the same places.
- Compiled programs pass a call's site to a function that blames its
  caller, as a hidden parameter; the global `t_site` and its save and
  restore around every call are gone.

## 0.47.0 (2026-11-01)

Step 33: a C backend. See [docs/33-c-backend.md](docs/33-c-backend.md).

### Added

- `t build <file.t>` compiles a program, through C, to a native program
  named after the file (`-o` names it; `--emit-c` prints the C instead).
  It uses the C compiler `$CC`, or `cc`, and adds `$T_LANG_CFLAGS` to its
  flags. For 64-bit Linux and macOS, for now.
- The C translates the MIR the interpreter runs, statement by statement,
  with no undefined behaviour whatever the program does. A compiled
  program writes what the interpreted one does, panics and where they're
  shown included, and ends the same way; it leaves out the interpreter's
  checks of what the checker proved, and of `unsafe` blocks' obligations.
- Every program of the tests, examples and docs that runs is compiled and
  run too, and compared with the interpreter (`tests/compiled.rs`, which
  needs a C compiler), and again in CI with AddressSanitizer and
  UndefinedBehaviorSanitizer.

## 0.46.0 (2026-11-01)

Step 32.1: drops worked out before running. See
[docs/32.1-drops.md](docs/32.1-drops.md).

### Changed

- What each `dead`, assignment and pattern drops is worked out once, on
  each body's MIR after borrow checking, with drop flags where it depends
  on the path, and written into the MIR as `drop` and `free`. Programs
  behave as before.
- Dropping a value and `==` of a built-in or derived `Eq` are MIR
  functions monomorphisation writes, *glue*, which `t mono` prints after
  the functions. `==` of what isn't a number, `bool`, character or `()`
  is a call.
- `core::array::from_fn` is T code over an intrinsic that borrows the
  closure; calling a `Fn` closure by value is a shim in MIR.
- The interpreter checks drop elaboration as it runs: a `drop` of what
  isn't all there, or a `dead`, assignment or pattern leaving behind what
  needed dropping, is a bug it reports.

## 0.45.0 (2026-11-01)

Step 32: one MIR, checked and run. See [docs/32-mir.md](docs/32-mir.md).

### Changed

- Programs run on the MIR the borrow checker built and checked, copied
  for each list of type arguments, instead of on the AST: what runs is
  what was checked, the order things happen in and where each value goes
  away included. Programs behave as before.
- `t mono` prints each function's signature and then its MIR: its locals
  and basic blocks, with `move`, `copy`, `dead` (a local going out of
  scope) and the like; the closures made in a function come after it.
  Copies are named with their function types' effects as inferred.
- The interpreter checks the lowering too: a function returning with a
  local still alive, or a pattern leaving a value it took apart that
  isn't `Discard` at the type it turned out to be, is a bug it reports.

### Fixed

- A `let` whose refinement names a variable it shadows, `let x: { v: i64
  | v > x } = 7;`, was checked against itself as it ran, and reported as a
  soundness bug; the `x` it names is the one before it.

### Removed

- The AST interpreter, and `lift`'s rewriting of bodies (`ExprKind::Move`,
  `PatternKind::Move`, `Info::moves`): lifting is of declarations only.

## 0.44.0 (2026-10-31)

Step 31: tests. See [docs/31-tests.md](docs/31-tests.md).

### Added

- `#[test]` on a function of a module, and `t test <file.t> [filter]`,
  which checks the program or library and runs each of its own tests, in
  order, as a program of its own: from nothing, with no input or output.
  A test takes nothing, has no generic parameters, isn't `pub` or
  `export`, can't say `with unsafe`, and gives back `()` or a `Result<(),
  E>`, as `main` does. It passes unless it panics, runs out of memory or
  stack, or gives back an `Err`.
- `#[test(panics)]`: passes only by panicking. One whose effects have no
  `panic` is an error.
- `assert`, `assert_eq` and `assert_ne`, in the prelude; the last two say
  both values by their `Display`. `core::panic::panic_with(&why)` panics
  saying any `Display`, written into a sink that can't fail or allocate.
- `--deny-warnings` after `t check` or `t test`: any warning fails.
- Tests are live code: what only tests use isn't dead.

### Changed

- A panic inside core, alloc or std, such as `unwrap`'s, is shown at the
  innermost call outside them, under `t` as under `t test`.
- `unknown attribute` names `test` among the attributes there are.

## 0.43.0 (2026-10-31)

Step 30: postconditions, and invariants across `&mut`. See
[docs/30-postconditions.md](docs/30-postconditions.md).

### Added

- `ensures p, q` after a function's signature: what it leaves behind its
  `&mut` parameters, whose names there mean their values at return, and
  `old(e)` the value at the call. It's proved at every return, and the
  caller knows it of what it lent. Only of a *call-scoped* `&mut`: one
  whose lifetime is in no other part of the signature (an elided one is),
  so nothing the callee makes of it outlives the call.
- A field a refinement is about can be lent `&mut` straight to a call
  that can't keep it; when the call returns, the struct's refinements
  about that field are proved again.
- `List`'s `len <= buf.cap()` is a refinement of its fields. `push`,
  `pop`, `swap`, `truncate` and `clear` say what they do to `len()`, and
  `List::new` and `with_capacity` that it's 0.
- `RawBuf`: `new` and `empty` say what `cap()` is, `grow`, `write`, `read`
  and `slice_mut` what they leave it as, and `write`, `read`, `slice` and
  `slice_mut` need their index below `cap()` as a refinement.
- tree-sitter and `t fmt` know `ensures`.

### Changed

- A result's refinement is a postcondition: a `&mut` parameter in it means
  its value at return. Write `old(..)` for its value at the call, as
  `List::as_mut_slice` does. Naming a `&mut` parameter that isn't
  call-scoped without `old` is an error.
- `ensures` is a keyword.
- `List::push` no longer checks for a length that can't count one more:
  `len < cap()` there, which the checker proves.
- After an `if` or `match`, a place each branch left differently keeps
  the measures every branch knew of it, case by case.

### Fixed

- A write to a place *inside* a field a refinement is about, `s.a.b = 0`
  or `&mut s.a.b` where a refinement names `s.a`'s measures, wasn't
  checked against that refinement (since 0.34.0). It's proved again after
  an assignment, and borrowing it `&mut` is as for the field.

## 0.42.0 (2026-10-31)

Step 29: closed and sealed traits. See
[docs/29-closed-and-sealed-traits.md](docs/29-closed-and-sealed-traits.md).

### Added

- `sealed trait S { .. }`: only `S`'s own package can implement it. The
  overlap check then knows what has no impl of `S` never will: `impl<T:
  S> Tr for T` doesn't overlap `impl Tr for char` if no impl of `S` is
  for `char`. Selecting impls and working out projections agree. Adding an
  impl of a sealed trait is a breaking change.
- `Int`, `Signed` and `Unsigned` are `sealed`, so one `impl<T: Int>` can
  sit beside impls for other types.
- `core::num::wrap::<T, U>(x)`: `x` modulo 2^w for a `w`-bit `U`, for any
  two integer types: `wrap::<i8, u64>(-1)` is `u64`'s greatest.
- Packages that don't depend on each other can be used in one program.
- tree-sitter and `t fmt` know `sealed`.

### Changed

- A trait impl's bound on what isn't a type parameter of its type, like
  `where I::Item: B` or one on a parameter a bound decides, can only be
  of a closed trait: `Discard`, `Copy`, `Fn`, `FnMut`, `FnOnce`, `Int`,
  `Signed` or `Unsigned`. Of another, make the item type a parameter of
  the type (`struct W<I, T> { iter: I, item: fn() -> T }`). This replaces
  the graph of every package's traits that step 7.1 checked, and with it
  the chain rule of step 26.
- The check against polymorphic recursion follows where a proof picks an
  impl, not every impl a call on a type parameter could run: it's
  decided by a package and its dependencies, and accepts more (a call on
  a type parameter no longer reaches impls its type can't be). A generic
  method's own type argument passed, bigger, to another trait's generic
  method on a type parameter is rejected, as some package's impl could
  pass it back.
- core's ten `Ord` and ten `Display` impls for the integer types are one
  `impl<T: Int>` each.

### Fixed

- A `discard` of its own that made a bigger value of its type was
  accepted, and monomorphising never ended: implicit `discard` calls are
  now in the check against polymorphic recursion.

### Removed

- The chain rule: "`a` and `b` don't depend on one another, which
  packages of one program must, for now".

## 0.41.0 (2026-10-31)

Step 28: `if let`, `let .. else` and `%`. See
[docs/28-if-let.md](docs/28-if-let.md).

### Added

- `if let p = e { .. } else { .. }`, `else if let`, and `'a: while let p =
  e { .. }`.
- `let p = e else { .. };`: what `p` binds is there for the rest of the
  block; the `else` must not finish (`return`, `break`, `continue`, or a
  call returning `!`).
- Each is rewritten as the `match` it means. The arm left out matches the
  variants the pattern misses, with `_` fields, so a linear value is used
  up in the `else`: `if let Option::Some(fd) = o` works for a linear `fd`,
  and what the `else` can't name must be `Discard`.
- A pattern that always matches gets an `unreachable_patterns` warning
  ("this pattern always matches, so the `else` never runs: use `let`").
- The checker knows what `a % b` gives for any `b`, not only a constant:
  less than `|b|` from 0, no further from 0 than `a`, and of `a`'s sign. So
  `h % n < n` is proved for `n > 0`.
- `t fmt`, tree-sitter (`let_condition`, a `let_declaration`'s
  `alternative`) and the editor support the new forms.

### Changed

- An `&&` or `||` at the top of what an `if let`, `while let` or `let ..
  else` matches is a syntax error, kept for let chains; what's before a
  `let .. else`'s `else` can't end in `}`; a `let .. else` can't have a
  type.
- A `break` with a value in a `for` now says "a `for` loop can end without
  a `break`, and then it has no value to give", as a `while` does.

## 0.40.0 (2026-10-31)

Step 27: git dependencies. See
[docs/27-git-dependencies.md](docs/27-git-dependencies.md).

### Added

- Git dependencies: `hashmap = { git = "https://..", rev = "<full hash>" }`
  in a `t.toml`. The `rev` is a commit's full hash (40 or 64 lowercase hex
  digits), so the manifest pins the package's files and there's no
  lockfile; `branch` and `tag` are errors for now. The repository's root
  is the package, its first file `lib.t`.
- A commit is checked out once, by the `git` command (so the user's
  credentials and keys work), into `$T_LANG_CACHE`, or else the system's
  cache directory, in `t-lang` (`~/.cache/t-lang`,
  `~/Library/Caches/t-lang`, `%LOCALAPPDATA%\t-lang\cache`), and never
  fetched again. `t check`, `t run` and the editor all fetch what's
  missing.
- Fetching runs nothing: only `https://`, `http://`, `ssh://`, `git://`,
  `file://` and `user@host:path` URLs (not `ext::`, nor anything starting
  with `-`), no hooks, no links in a checkout, no `.git` kept.
- A checkout's files are shown as `<name@rev>/lib.t` in messages; going to
  one of its items in an editor opens the checkout.
- One commit is one package, however many depend on it. Two revs of one
  repository are an error, for now, and a package from git depends by
  `path` only on packages in its own repository.

### Changed

- A dependency's unknown key is now reported as "a dependency has only a
  `path`, or a `git` and a `rev`, not a `..`".

## 0.39.0 (2026-10-30)

Step 26: packages. See [docs/26-packages.md](docs/26-packages.md).

### Added

- Packages: a `t.toml` beside a package's first file lists the packages it
  depends on, `[dependencies] counter = { path = "../counter" }`, and
  nothing else yet. A dependency is a directory whose first file is
  `lib.t`; the name its dependent gives it starts paths in every module,
  as `core` does, and its exported items are what's seen. A package is
  read once per program, whoever depends on it, and has one name there.
  What a package depends on isn't its dependents' to see; `export use`
  passes it on. Packages can't depend on each other, and, for now, those
  of one program must form a chain, each depending on the one before
  (two that don't know each other could each keep the rules that span
  packages and break them together).
- Libraries: `t check lib.t` checks a package on its own, with no
  `main`; what it exports is what's live, for dead code. Running one says
  there's nothing to run.
- A dependency's warnings aren't its dependents': its own check shows
  them. Its errors are, in its files.
- Editors: a file of a library is checked with the nearest `lib.t` above
  it, as one of a program is with its `main.t`; going to a dependency's
  item opens its file; an error in a `t.toml` is shown there.
- Editors: go to definition and type definition open the embedded `core`,
  `alloc` and `std` sources through ordinary file URIs, including when the
  compiler is installed without a checkout. Each server exports exact,
  read-only source copies; navigation and hovers work within them, while
  rename, formatting and code actions remain limited to program sources.

### Changed

- A module in a file of its own can't be called `lib`, as it can't be
  called `main`.

## 0.38.0 (2026-10-30)

Step 25: type aliases. See [docs/25-type-aliases.md](docs/25-type-aliases.md).

### Added

- Type aliases: `type Nodes<'a> = Arena<Expr<'a>>;`, at the top of a
  module or in a block, with lifetime, type and const parameters. A use
  means what the alias stands for, with its names resolved where it's
  declared. An alias can't contain itself, names every lifetime in it,
  uses every parameter, has no bounds, and is seen no further than what
  it stands for. It's for types only: a struct literal, pattern or path
  names the struct or enum, which the error says.
- `dead_code` warns of a type alias nothing names.
- Editors: hover shows what an alias stands for at each use; go to
  definition, rename and document symbols know aliases; tree-sitter
  parses `type` items.
- Refinement errors explain themselves: a failed proof, or a `panic`
  that couldn't be removed, says the condition needed and the facts known
  there, with notes at the assignment, mutable lending or loop that made
  an earlier fact be forgotten. In the LSP too.
- `docs/reference.md`: a language reference, by topic rather than by
  step.
- Generated tests: parser, editor recovery and formatter properties;
  solver answers against finite models; and programs checked against
  their computed output.

### Changed

- The LSP reuses a program's analysis across requests while its files
  are unchanged, and recovers document symbols around syntax errors.
- The library separates checking from lowering: `check_source` and
  `check_files` return a checked program, which is lowered to run it.
- The README and `examples/hello.t` start from a minimal greeting; the
  old example is `examples/features.t`.
- CI checks pull request titles are conventional commits.

### Fixed

- Nested closures returning a borrow panicked in the borrow checker.
- A failed final flush of stdout was ignored, so output could be lost
  with a successful exit; it's now a runtime error at `main`.
- The refinement solver panicked (or wrapped, in release builds) on a
  coefficient of `i128::MIN`; such a proof is now left unproved.
- `t fmt` could panic on a file ending in `/// NodeId(`, and its safety
  check took different string literals that looked like node ids as
  equal.
- Closing an unsaved file in an editor left errors it caused in other
  files.

## 0.37.0 (2026-10-29)

Step 24: visibility and effect inference. See
[docs/24-visibility.md](docs/24-visibility.md).

### Added

- `export`: what other packages may use, the package's interface. Every
  exported item must be reachable from the package's root through
  exported modules and `export use`s; what an exported item's signature
  names must be exported too.
- Effect inference: a function, inherent method or nested function that
  isn't exported and says no `with` has the effects its body has, `main`
  too. A recursive group gets the least effects that hold for all of it.
  An error at an exported function says, in notes, why what it calls has
  the effect. `unsafe` is never inferred.
- `with {}` says a function has no effects, where they'd be inferred.

### Changed

- `pub` is seen in its package only. The libraries `export` what they
  had `pub`, but for `std::rt`, which only the runtime uses.
- Written derive bounds are needed only for an exported struct with
  fields that aren't, rather than for a `pub` one with private fields.
- `unused_effects` warns of a `pub` function too: only an exported one
  may say an effect it doesn't have, to keep the right to have it later.
- A field's refinement can name only fields exactly as visible as it,
  of the three levels.
- Exported items are never dead code.
- Bodies are checked callees first, so the first error reported may be
  in a function after the one it used to be in.

### Fixed

- `t fmt` breaks a function's parameters, one to a line, before its return
  type: no more `-> Result<` with the type's arguments on lines of their
  own.
- `std/` is checked to be formatted, as `core/` and `alloc/` are.

## 0.36.0 (2026-10-29)

Step 23: arenas. See [docs/23-arenas.md](docs/23-arenas.md).

### Added

- `alloc::arena::Arena<T>`: values on the heap that live as long as the
  arena and are dropped with it, first put in first. `a.alloc(v)` moves
  `v` in and gives a `&mut` to it, from a `&a`, so many at once, and
  values in an arena can point to each other. It's `Discard` if `T` is,
  and invariant in `T`.

### Fixed

- The drop check now looks into an intrinsic type's arguments: dropping
  one reaches a `discard` of what it holds.

## 0.35.0 (2026-10-25)

Step 22: arrays. See [docs/22-arrays.md](docs/22-arrays.md).

### Added

- Arrays, `[T; N]`: exactly `N` values of type `T`, inline, a value of
  their own. `[a, b, c]` lists them; `[v; n]` is `n` copies of a `Copy`
  `v`; `let [a, b] = arr;` and `match` take one apart, by an array
  pattern of exactly its length, moving its values out.
- Const parameters, `const N: usize`, on functions, structs, enums and
  impls: a length the caller picks, worked out from the arguments or
  written as a literal, `Ring<i64, 8>`, `zeros::<3>()`. In the body and in
  refinements it's a `usize`.
- `core::array`: `len` (a measure, `N`), `is_empty`, `index` and
  `index_mut` (so `a[i]` is proved in range), `get`, `get_mut`,
  `as_slice`, `as_mut_slice`, `iter`, `iter_mut`, and `from_fn`, which
  makes each value from its index.
- An array is `Discard`, `Copy` or `Eq` exactly when its values are, and
  drops them front to back.
- The `non_upper_case_globals` lint, for const parameters: `N`, `CAP`.

### Changed

- Moving out of what a call's reference points to, as `s[i]` of a value
  that isn't `Copy`, says "this value" rather than "`*a temporary`".

## 0.34.0 (2026-10-25)

Step 21: measures. See [docs/21-measures.md](docs/21-measures.md).

### Added

- Measures: a method marked `#[measure]`, of `&self` only, giving an
  integer or a `bool`, with no effects, whose body is a term of the logic
  (`self`'s fields, other measures, literals and arithmetic) or which is
  an intrinsic. A refinement can call one: `i: { i: usize | i < s.len() }`.
  In its module it's its body; elsewhere, unless its body reads no
  fields, it's only what's been learned of it.
- Refinements of any type, which say something of it through its
  measures: `{ s: &[T] | s.len() > 0 }`.
- `x[i]` is `*x.index(i)`, and `*x.index_mut(i)` where it's assigned or
  borrowed `&mut`. `[T]::index` and `index_mut` take `i < self.len()`, so
  they can't panic; `List` has them too.
- Measures in the libraries: `len` and `is_empty` of slices, strings,
  `List` and `String`, `List::capacity`, `RawBuf::cap`. `as_slice`,
  `as_mut_slice`, `as_str`, `as_bytes`, `RawBuf::slice` and
  `from_utf8_unchecked` say how long what they give is.
- The interpreter checks the refinements of intrinsics, and measures in
  any refinement.

### Changed

- A place lent `&mut` is forgotten where it's lent, not treated as
  changing anywhere in the body when the borrow could outlive a call.
- A result's refinement can name what's behind a `&mut` parameter, and
  means it as it was at the call.
- `RawBuf::slice` and `slice_mut` take `hi >= lo`.
- What's assigned is read before a call in the place assigned to, as
  `index_mut` in `s[0] = s[1]`, borrows anything.
- A parameter a refinement names isn't an unused variable.
- `t fmt` keeps a refined result on one line, breaking the parameters
  first, and keeps the blank line before a method with an attribute.

## 0.33.0 (2026-10-24)

Step 20: destructors. See [docs/20-destructors.md](docs/20-destructors.md).

### Added

- `Discard` has a method, `discard(self)`, called wherever a value is
  dropped. A struct or enum may write its own, in an impl in its module,
  needing only `Discard` of its parameters; not for a `Copy` type. It has
  no effects, so it's called on every path, the early ones of `?` too.
- `x.discard()` drops `x` now, for any `Discard` type.
- `List<T>` is `Discard` when `T` is: dropping it drops its values and
  frees its buffer. `String` is `Discard`. So a function holding one can
  use `?`.
- The drop check: dropping a value whose type may reach a `discard` of its
  own uses it, so what it borrows must still be there.

### Changed

- Outside its module, a value whose type has a `discard` of its own can't
  be taken apart, by a pattern or by moving a field out; in its module, a
  by-value pattern uses it up, without calling `discard`.
- tree-sitter 0.27 (was 0.26), for the parser `t tree-sitter` builds.

### Removed

- `List::free` and `String::free`: a list or string is freed when it's
  dropped, or by `x.discard()`. `List::free_with` stays, for values that
  aren't `Discard`.

## 0.32.0 (2026-10-24)

Step 19: std I/O. See [docs/19-std-io.md](docs/19-std-io.md).

### Added

- The `std` library, beside `core` and `alloc`, loaded for every program
  and not in the prelude.
- `fn main(os: std::Os)`: `Os` holds the program's streams, `stdin`,
  `stdout` and `stderr`, intrinsic values no code can make or copy, so a
  function does I/O only through a stream it's handed.
- `Stdout` and `Stderr` are `core::fmt::Write` sinks whose `Error` is
  `std::io::Error`, with `put` and `line` of their own;
  `Stdin::read_line(&mut line)`, `Ok(false)` at the end of input.
- `Write::line(&x)`: `x`, then a line break, for every sink.
- `main` can give back `Result<(), E>`, with `E: Display + Discard`: an
  `Err` is written to stderr, `error: ...`, and the program fails.
- Warning `unused_results`: a statement that throws away a `Result`
  whose error type isn't `!`. The fix is `let _ =`.
- Tests: `// stdin:` lines give a program input, and `// stderr:` lines
  say what it writes where errors go.

### Changed

- `t run` writes a program's output as it runs, not after, and before
  each read of input, so a prompt is seen. Warnings come first.
- The import fix for an unknown type also finds a library's root items:
  `use std::Os;`.

### Removed

- The `print`, `print_bool` and `print_str` built-ins, and printing what
  `main` gives back: a `main` gives back `()` or a `Result<(), E>`.

## 0.31.0 (2026-10-24)

Step 18: `core::fmt`. See [docs/18-fmt.md](docs/18-fmt.md).

### Added

- `core::fmt::Write`, a sink of text: `write_str`, `write_char`, and
  `put(&x)`, which writes anything `Display`. Each sink says how writing
  to it fails, `type Error`, and what it does, `effect e`.
- `core::fmt::Display`, whose `fmt` does only what the sink does: for
  the integer types, in decimal, `bool`, `char`, `str`, `&str`, and
  references to what has it; in alloc, `String` and `Box`.
- `String` is a sink (`type Error = !`, `effect e = alloc`), and
  `String::of(&x)` makes a string of anything `Display`.
- `Result<T, !>::into_ok`: what's in a result that can't be an `Err`,
  with no `panic`.
- Warning `unwrap_infallible`: `unwrap`, `expect`, `unwrap_or` or
  `unwrap_or_else` of a `Result` whose error type is `!`. The fix is
  `into_ok()`.

### Fixed

- A box is alloc's, for the orphan rule: alloc can implement core's
  traits for `Box`, and a program can't, as for any other of alloc's
  types. Before, a box counted as core's.
- An effect a trait impl's method can't have no longer suggests saying
  it, which its trait wouldn't allow; a note says why instead.

### Changed

- Closures' symbols, as `t mono` shows them, have other numbers.

## 0.30.0 (2026-10-24)

Step 17.1: built-ins are library items. See
[docs/17.1-library-items.md](docs/17.1-library-items.md).

### Changed

- `Discard`, `Copy` (`core::mem`), `Eq` (`core::cmp`), `Int`, `Signed`,
  `Unsigned` (`core::num`), `Fn`, `FnMut` and `FnOnce` (`core::ops`) are
  core's traits, declared `#[intrinsic]`, and in scope through the
  prelude. A program may declare a trait by any of their names: it's
  another trait, with none of what core's has.
- `Box` is `alloc::boxed::Box`, and a program that uses it says `use
  alloc::boxed::Box;`. A program may declare its own `Box`.
- `<`, `<=`, `>` and `>=` are `Ord`'s `lt`, `le`, `gt` and `ge`, as `==`
  is `Eq`'s: they compare anything `Ord`, looking at their operands
  without moving them. Of an integer type they're the machine's, as
  before. `Int` needs `Ord`.
- `#[derive(..)]` names its traits as paths do, in scope or by a path,
  and only core's `Discard`, `Copy` and `Eq`. `#[derive(Eq)]` where a
  program's own `Eq` is in scope is an error.
- Messages name the prelude's traits by their names (`Iterator`, not
  `core::iter::Iterator`), unless a program has another trait of that
  name.
- Closures' symbols, as `t mono` shows them, have other numbers, and `t
  mono` writes a box's type and `Box::new` by their paths.

### Added

- `impl Ord for char`, by code point; `Ord` for `&T` when `T: Ord`, and
  for `&str`.
- An unknown type that exactly one module of core or alloc has, like
  `Box`, `List` or `String`, gets a fix that imports it.
- `#[intrinsic]` on a trait, in core and alloc only. When core is
  checked, each built-in impl of an intrinsic trait must have that
  trait's supertraits.
- Hovering a trait shows its doc comment, and hovering `Box::new`'s
  `Box` shows `Box`'s.
- tree-sitter parses paths in `#[derive(..)]`.

## 0.29.0 (2026-10-24)

Step 17: what the first retrospective changed. See
[docs/17-retrospective-1.md](docs/17-retrospective-1.md).

### Changed

- An effect parameter is declared with `effect`: `fn apply<effect e, F:
  Fn() with e>(f: F) with e`. Case no longer decides it, so `fn id<t>(x:
  t) -> t` is a type parameter, with a naming warning, and a `with e`
  naming a type parameter is an error whose message says to declare it
  `effect e`. `panic` and `alloc` can't be effect parameters' names.
- An associated effect's name needn't be lowercase either.
- `Discard` and `Copy` can only be derived: `impl Discard for P {}` and
  `impl Copy for P {}` are errors, whose fix derives them instead. A
  derived one's `where` can only need the same trait.
- A `///` doc comment before `mod` is an error: a module's doc comment
  goes inside it, as `//!`. For an inline module, the fix moves it there.
- Core's `Iterator::map`, `filter` and `fold` call their effect
  parameters `fx` and `px`, not `f` and `p`, the names of their values.
- Closures' symbols, as `t mono` shows them, have other numbers.

### Added

- `//!` doc comments, at the start of a file or of `mod m {`, document
  the module. Hovering a module's name shows them, where it's declared,
  in a `use` and at the start of a path; core's and alloc's files have
  them. Anywhere else, `//!` gets the `unused_doc_comments` warning. `t
  fmt` prints them first in the module, then a blank line; tree-sitter
  highlights them.
- Hovering an effect parameter says it's one; renaming one to `panic` or
  `alloc` is refused.

### Fixed

- The kinds of associated items are checked: an associated type can't
  be used as effects (`with Self::Item`), an associated effect can't be
  a type, and an impl can't give an associated effect with `type e =
  ..;`. Before, these were accepted, with messages like "may have the
  effects `i64`".
- An impl's method must have type and effect parameters of the kinds the
  trait's method has.

## 0.28.0 (2026-10-24)

Step 16: running out of memory is `alloc`. See
[docs/16-out-of-memory.md](docs/16-out-of-memory.md).

### Changed

- Running out of memory is part of the `alloc` effect, not `panic`, which
  now means a bug. `Box::new`, `RawBuf::new`, `RawBuf::grow`,
  `List::with_capacity`, `List::push`, `String::with_capacity`,
  `String::from`, `String::push` and `String::push_str` say `with alloc`,
  not `with {alloc, panic}`. A program that said `panic` only for them
  gets an `unused_effects` warning, whose fix takes it out.
- `RawBuf::grow` takes how many slots to add, not the new size, so it
  can't shrink the buffer and doesn't panic. More slots than a `usize`
  can count is running out of memory.
- Closures' symbols, as `t mono` shows them, have other numbers.

### Added

- `alloc::raw::out_of_memory()`, which aborts as running out of memory
  does, `with alloc`: for a collection that can't count one more value.
## 0.27.0 (2026-10-24)

Step 15: `?`. See [docs/15-try.md](docs/15-try.md).

### Added

- `e?`: the value in an `Ok` or a `Some`, or else return the `Err` or the
  `None` from the function (or closure) it's in. It's rewritten into a
  `match` on `core::ops::Try::branch(e)`, so it has no rules of its own.
- `core::ops::Try`, with `Output`, `Residual`, `branch` and
  `from_residual`, for `Option` and `Result`, and which a program can
  implement for its own types; and `core::ops::ControlFlow<B, C>`.
- A `?` returns early only into a type with the same residual: an
  `Option`'s into an `Option`, a `Result`'s into a `Result` with the same
  error type. Errors aren't converted.
- Errors about a `?` say so: what it's applied to, or what the function
  returns, isn't `Try`; their residuals differ; a value that must be used
  up goes out of scope where the `?` may return. Tree-sitter, highlighting
  and `t fmt` know `?`.

### Fixed

- An impl's method with more effects than its trait's no longer offers a
  fix that edits the trait, when the trait is a library's.

### Changed

- Closures' symbols, as `t mono` shows them, have other numbers, as the
  core library has more in it.

## 0.26.0 (2026-10-24)

Step 14: checking packages separately. See
[docs/14-packages.md](docs/14-packages.md).

### Changed

- The core and alloc libraries are checked once, each against those
  before it (core alone, then alloc), and every program's checking starts
  from what that left: only the program's own code is checked for it.
  After the first program in a process, checking `fn main() {}` takes
  about 4 ms rather than 29 ms; the test suite takes half as long.
- An error that only a program's code together with a library's makes
  is reported in the program: an impl whose bounds let a library impl's
  loop (as `impl<T: Iterator + Discard> Discard for W<T>` did with core's
  `Filter`, whose error used to point into `<core>/iter.t`), and
  polymorphic recursion through library functions.
- Closures' symbols, as `t mono` shows them, have other numbers, as the
  libraries are read before the program.

## 0.25.0 (2026-10-23)

Step 13.1: owned strings. See [docs/13.1-string.md](docs/13.1-string.md).

### Added

- `alloc::string::String`, an owned string that grows: UTF-8 bytes in a
  `List<u8>`. `new`, `with_capacity`, `from(&str)`, `push(char)`,
  `push_str`, `pop`, `truncate` (which says `false`, and cuts nothing, if
  no character starts there), `clear`, `as_str`, `as_bytes`, `len`,
  `is_empty`, `capacity`, `from_utf8(List<u8>)` (which gives the list back
  if it isn't UTF-8), `into_bytes` and `free`; `==` and `Ord`. It isn't
  `Discard`. It's safe code in T but for one `unsafe` block, in `as_str`,
  which counts on the invariant the rest keep.

## 0.24.0 (2026-10-23)

Installing T's tree-sitter parser for syntax highlighting, from `t` itself.

### Added

- `t tree-sitter <dir>` installs T's tree-sitter parser and highlight
  queries into `<dir>/parser` and `<dir>/queries/t`, as Neovim looks for
  them, and `t tree-sitter --helix <dir>` into `<dir>/grammars` and
  `<dir>/queries/t`, as Helix does. The parser is built into `t`, so they
  match what it accepts, and installing them needs no C compiler or network.
  Files already up to date are left alone, so it's cheap to run every time.

### Changed

- Building `t` (so `cargo install t-lang`) needs a C compiler, for that
  parser.
- [editors/helix/languages.toml](editors/helix/languages.toml) has no
  `[[grammar]]` entry any more: install the parser with `t tree-sitter
  --helix` instead of `hx --grammar fetch` and `build`.

## 0.23.0 (2026-10-23)

Step 13: strings. See [docs/13-strings.md](docs/13-strings.md).

### Added

- `str`, a string: bytes that are UTF-8, only ever behind a shared
  reference, `&str`, never `&mut str`, nor what a type parameter stands
  for. `core::str` has `len`, `is_empty`, `as_bytes`, `is_char_boundary`,
  `split_at` and `get` (which cut only where a character starts),
  `chars`, and `from_utf8`, all safe code in T over two trusted
  operations: `as_bytes`, and `from_utf8_unchecked`, which is `unsafe`,
  its obligation checked as the program runs. `==` compares bytes; `Ord`
  orders them.
- `char`, a Unicode scalar value. `c as u32` never panics; `n as char`
  panics unless `n` is a scalar value, or is proved one. `char::from_u32`,
  `len_utf8`, `encode_utf8` and `is_ascii*`, in T. Character patterns and
  ranges, exhaustive over the scalar values. The refinement logic knows a
  character's number is a scalar value.
- Literals `"text"` (`&'static str`), `'a'` (`char`), `b"bytes"`
  (`&'static [u8]`) and `b'a'` (`u8`, in patterns too). Escapes `\n \r
  \t \\ \0 \' \"`; `\u{..}`, a character, only in text, and `\x..`, a
  byte, only in byte literals. `t fmt` keeps them as written.
- `==` on slices whose values are `Eq`, value by value.
- `Option::expect` and `Result::expect`.
- `print_str`, until there's I/O.
- tree-sitter: the new literals.

### Changed

- `panic` takes a message, `panic("why")`, which the panic shows.
  `panic()` is gone. `unwrap` says what it was of.
- `as` converts between integer types and `char`.

## 0.22.0 (2026-10-23)

Step 12: bits. See [docs/12-bits.md](docs/12-bits.md).

### Added

- `&`, `|` and `^` on integers: both sides and the result of one integer
  type, bit by bit on two's complement. They never panic: the result
  always fits. Not on `bool`, which has `&&`, `||` and `!=`.
- `!x` of an integer flips its bits: the type's least plus its greatest,
  minus `x`, so `!0u8` is 255 and `!0i8` is -1. Which `!` it is depends
  only on the operand's type; if that's never decided, it's "cannot
  infer".
- `x << n` is `x` times 2^n, and panics unless it fits (or is proved to);
  `x >> n` is `x` divided by 2^n, rounding down, and never panics, for any
  `n`. The same for signed and unsigned types. `n` is a `u32`.
- `&=`, `|=`, `^=`, `<<=` and `>>=`.
- Literals `0xFF`, `0b1010_0000` and `0o17`, with `_` and suffixes, in
  expressions and patterns. `t fmt` keeps a literal as it's written.
- `core::num::wrapping_add`, `wrapping_sub` and `wrapping_neg`, written in
  T for every `T: Int` and proved not to panic, and the intrinsic
  `wrapping_mul`: arithmetic modulo 2^w.
- `Signed` and `Unsigned`, built-in sealed traits with `Int` as their
  supertrait. A `T: Unsigned`'s least value is 0, and its literals may be
  0 to 255; a `T: Signed`'s least is -1 minus its greatest, and its
  literals may be -128 to 127. `core::num::abs`, `checked_abs` and
  `wrapping_abs` for `T: Signed`.
- The refinement logic knows `!x`, and `x << k` and `x >> k` for a
  constant `k`, exactly, and facts about `&`, `|`, `^` and `>>` by a
  variable: enough to prove masking and packing bytes, as UTF-8 does,
  can't panic. It knows that the greatest value of every `T: Int` is at
  least -1 minus its least.
- tree-sitter: the new operators and literals.

### Changed

- Mixing two of `&`, `|`, `^`, `<<` and `>>`, or one of them with
  arithmetic, needs parentheses: `(a & b) | c`, `(a + b) << 2`. They bind
  more tightly than comparisons, so `a & b == 0` is `(a & b) == 0`.
- `!` takes an integer as well as a `bool`, so its operand's type is no
  longer taken to be `bool` before anything says so.
- `!` of what never finishes, `!panic()`, is an error, as `-panic()`
  already was: an operator's operand must be of a type it works on, and
  `!` isn't one.

### Fixed

- The language server on Windows: it read a file's URI, `file:///C:/..`
  or `file:///c%3A/..`, as the path `/C:/..`, so it found no `main.t`
  above a module's file, and made URIs of Windows paths that editors
  didn't recognise. Open files are now looked up by path, and answered
  about by the URI the editor gave.
- The language server no longer stops at a message it can't read, such as
  one with a malformed URI: a request gets an error, and anything else is
  skipped.

## 0.21.0 (2026-10-22)

Step 11: integer types. See [docs/11-integers.md](docs/11-integers.md).

### Added

- Ten integer types: `i8`, `i16`, `i32`, `i64`, `isize`, `u8`, `u16`,
  `u32`, `u64` and `usize`. Each is the integers from its least to its
  greatest; `+`, `-`, `*`, `/`, `%` and unary `-` take two of one type and
  give it, and panic if the result doesn't fit (unless proved not to),
  never wrapping. Unary `-` works on unsigned types too, and fits only at 0.
- Integer literals get their type from how they're used, with no default:
  `let x = 5;` alone is "cannot infer". A suffix says it in place: `255u8`,
  `1_000_i64`. `-128` is one literal, so it fits in an `i8`. A literal must
  fit in its type: of a `usize` or `isize`, on a 32-bit machine; of a type
  parameter, in every integer type, 0 to 127.
- `x as T`: the same number as an integer type `T`. It panics if it doesn't
  fit, unless the checker proves it does, as it does for every widening
  conversion. It never truncates. A type's name follows `as`, so `x as u8 <
  y` is a comparison.
- `Int`, a built-in trait that only the integer types implement, and no
  impl can be written of: `T: Int` lets generic code use the operators,
  comparisons and literals from 0 to 127. `trait Int: Copy + Eq`.
- `core::num::least::<T>()` and `greatest::<T>()`, intrinsics whose values
  the checker knows.
- The refinement logic knows each type's range. `usize`'s greatest is a
  variable between the greatest 32- and 64-bit numbers, so what's proved
  holds on both: `u32 as usize` can't panic, `u64 as usize` may. A type
  parameter `T: Int`'s range is two such variables, at most 0 and at least
  127.
- A `match` on an integer covers its type: `0..=255` covers a `u8`, and an
  open end runs to its type's end.

### Changed

- `int` is gone. `i64` is what it was.
- Lengths and indices are `usize`: `[T]::len`, `get`, `get_mut`,
  `split_at`, `split_at_mut` and `swap`, `List::len`, `capacity`, `get`,
  `get_mut`, `swap`, `truncate` and `with_capacity`, `RawBuf::new`, `cap`,
  `grow`, `write`, `read`, `slice` and `slice_mut`, and `Iterator::count`.
- `checked_add`, `checked_sub`, `checked_mul`, `checked_div`, `checked_rem`
  and `checked_neg` are generic, `T: Int`; `Range<T>` is an iterator for
  every `T: Int`; `Ord` is implemented for every integer type.
- `print` takes any integer type, `print<T: Int>`, so `print(5)` alone is
  "cannot infer": `print(5i64)`.
- Messages show an integer type not known yet as `{integer}`.

## 0.20.0 (2026-10-22)

Step 10: slices. See [docs/10-slices.md](docs/10-slices.md).

### Added

- Slices: `&[T]` and `&mut [T]`, references to some number of `T`s one
  after another, with the length in the reference. `[T]` is a type only
  right after `&` or `&mut`: never a value, a field, a type argument or
  what's in a `Box`, and `*s` only a place, to borrow or call a method
  of. A type parameter never stands for a slice, so `impl<T> Tr for &T`
  isn't an impl for `&[int]`. `&[T]` is `Copy`, covariant in `T`; `&mut
  [T]` is reborrowed, invariant in `T`.
- `core::slice`: `len`, `is_empty`, `get` and `get_mut` (which return
  `None` for an index out of range), `first`, `last`, `split_at` and
  `split_at_mut` (which give a `Split` or `SplitMut` of two slices),
  `swap`, `iter` and `iter_mut`, and `slice::empty()` and `empty_mut()`.
  None is unsafe, and none panics. The intrinsics are `len`, `get`,
  `get_mut`, `split_at`, `split_at_mut` and the empty slices; the rest,
  `iter_mut` included, is safe code over them.
- `RawBuf::slice(lo, hi)` and `slice_mut(lo, hi)`, unsafe: the values in
  slots `lo..hi`, as a slice. The interpreter checks the obligation, `lo
  <= hi <= cap()` and every slot initialised.
- `List::as_slice`, `as_mut_slice` and `iter_mut`.
- `s[i]` is a syntax error that says to use `get`: indexing waits for
  refinements that can prove it in range.

### Changed

- `List::get`, `get_mut`, `iter` and `swap` are the slice's: `List::iter`
  gives a `core::slice::Iter`, and `alloc::list::Iter` is gone.
  `List::swap` takes `int`s, and says `false` for a negative one.
- `RawBuf::get` and `get_mut` are gone: `slice(i, i + 1)` does what they
  did.

## 0.19.0 (2026-10-22)

Step 9.1: lists. See [docs/09.1-list.md](docs/09.1-list.md).

### Added

- `alloc::list::List<T>`: a dense, resizable array, written in T on
  `RawBuf<T>`, with `new`, `with_capacity`, `len`, `is_empty`,
  `capacity`, `push`, `pop`, `get` and `get_mut` (which return `None` for
  an index out of range), `swap`, `iter`, and, when its values are
  `Discard`, `truncate` and `clear`. It's linear: it's used up by `free`,
  when its values are `Discard`, or by `free_with(f)`, which gives each to
  `f`. Only `push` and `with_capacity` may allocate or panic.
- `alloc::list::Iter<'a, T>`, what `List::iter` gives: a `Discard`
  iterator of `&T`s, front to back.
- `RawBuf::empty()`: a buffer of no slots, which allocates nothing, so it
  has no effects.

### Fixed

- A trait can have the name of a type in another module: `trait Range {}`
  in a program was an error, as `core` has a `Range`.

## 0.18.0 (2026-10-22)

Step 9: unsafe code and raw memory. See
[docs/09-unsafe.md](docs/09-unsafe.md).

### Added

- `unsafe` is an effect: `with unsafe` says a function has obligations
  its caller must keep, which the checker doesn't check. An `unsafe { .. }`
  block keeps those of the operations written in it, so it doesn't have
  the effect; not those of an effect parameter, nor of a closure made in
  it and called later. `main` can't say `with unsafe`.
- The `alloc` library, a package beside `core`, with `alloc::raw::RawBuf<T>`:
  an intrinsic, linear buffer of slots on the heap. `new`, `cap` and
  `grow` are safe; `write`, `read`, `get`, `get_mut` and `free` are
  unsafe, each with its obligation written down. An index's type is
  `{ i: int | i >= 0 }`, so only `i < cap()` is an obligation.
- The interpreter checks every obligation of `RawBuf`'s operations, and
  stops with "unsafe code broke its obligation", naming the operation and
  slot, and the `unsafe` block that said it was kept.
- Lints: `missing_safety_comments`, for an `unsafe` block without a
  `// SAFETY:` comment just above it, and `unused_unsafe`, for a block
  with nothing unsafe in it.
- `#[intrinsic]` on a fieldless struct, and on a method of an impl that
  isn't a trait's, in the built-in libraries.

### Changed

- The orphan rule is per package: an impl must be in the package of its
  trait or of its type's head, whichever library that is.
- `unsafe` is a keyword.

### Fixed

- `main` can't return a value that isn't `Discard`: it was thrown away at
  the end, and so leaked.

## 0.17.0 (2026-10-22)

Step 8.1: refinements on struct fields. See
[docs/08.1-field-refinements.md](docs/08.1-field-refinements.md).

### Added

- A struct's `int` and `bool` fields can have refinements, which can name
  the fields before them of the same visibility:
  `struct Span { lo: int, hi: { h: int | h >= lo } }`. Every value of the
  struct keeps them: literals and assignments to a field are checked, and
  a field a refinement is about can't be borrowed `&mut`.
- The checker knows facts about places, not just variables: `p.x`,
  `self.start`, `*r`. What a literal gives each field is known, through
  copies and patterns. Reading a field knows its struct's refinements.
- A place lent `&mut` to a call that can't keep the reference is
  forgotten after the call, rather than unknown in the whole body.
- The interpreter checks a struct's refinements at every literal,
  assignment to a field and read of one.

### Changed

- `Range::next` uses `self.start` and `self.end` as they are.
- More arithmetic is proved total, through fields, so a function or
  `main` that said `with panic` only for it gets an `unused_effects`
  warning.

## 0.16.0 (2026-10-22)

Step 8: refinement types. See
[docs/08-refinement-types.md](docs/08-refinement-types.md).

### Added

- Refinement types, `{ d: int | d > 0 }`: an `int` or `bool` with a
  predicate in linear integer arithmetic, as the whole type of a
  parameter, a result or a `let`. Arguments, results, refined `let`s and
  assignments to them are checked against them, from what's known along
  each path: refined parameters and results, conditions, `match`
  patterns, `let`s and assignments.
- An operator the checker proves can't overflow or divide by zero has no
  `panic`: `1 + 2`, `x / 2`, `x + 1` for `x < 100`.
- A `let mut` with a refinement keeps it, at every assignment: that's how
  a loop says its invariant.
- The interpreter checks every refinement at run time, and that no
  operator the checker proved panics.
- tree-sitter, `t fmt` and the LSP (hover, rename, go to definition)
  know refinements.

### Changed

- **Breaking:** `checked_add`, `checked_sub` and `checked_div` are written
  in T, proved total, rather than intrinsics; the checker trusts `swap`,
  `panic` and `checked_mul`. `Range::next` uses `+`.
- Step 7's special cases, `-5` and `/` by a non-zero literal being total,
  are now what the checker proves, along with much more: a function or
  `main` that said `with panic` only for such arithmetic gets an
  `unused_effects` warning.

### Fixed

- **Breaking:** `+=` and the other compound assignments can overflow, so
  they may panic, as their operators do. Step 7 missed them, and a
  function without `with panic` could overflow there.

## 0.15.1 (2026-10-21)

No change to the language or the tools: the type checker's two largest
files are split into modules.

### Changed

- `src/check.rs` is split into `check/expr.rs`, `patterns.rs`, `paths.rs`,
  `opaque.rs` and `adts.rs`, and `src/check/traits.rs` into
  `check/traits/`. The docs' "Code:" lines point at the new files.

## 0.15.0 (2026-10-21)

Step 7.1: impl parameters decided by bounds, and `where` on impls. See
[docs/07.1-impl-parameters.md](docs/07.1-impl-parameters.md).

### Added

- An impl's type parameter needn't be in its type if an equality bound on
  one that is decides it: `impl<U, F: Fn() -> U> Get for Thunk<F>`, or
  `impl<T, I: Iterator<Item = T>> ..`. It's what the bound says, at the
  type the impl is used at.
- `where` clauses on impls, `impl<I: Iterator> Iterator for Second<I> where
  I::Item: Discard`, and bounds on associated types in an impl's `<..>`,
  `impl<T: Tr<Out: Show>>`. A bound on what isn't part of the impl's type
  can't be of a trait that leads back to the impl's, so proving what
  implements what still ends.
- `examples/` are run by the tests, and say what they print.

### Changed

- **Breaking:** `core::iter::Map<I, F, U>` is `Map<I, F>`, and
  `core::iter::Filter<I, P, T>` is `Filter<I, P>`.
- A struct or enum with an effect parameter is an error that says so.
- The error for an impl's effect parameter that nothing decides says it's
  an effect parameter, and how to decide it.
- `t fmt` breaks a long impl header in its `<..>`, keeping a short type
  after `for` on one line, rather than in the type.

## 0.14.0 (2026-10-21)

Step 7: effects. See [docs/07-effects.md](docs/07-effects.md).

### Added

- A function's type says what a call may do besides give its result: its
  effects. `with panic` says it may abort the program, and `with alloc`
  that it may allocate; `with {alloc, panic}` says both. A function
  without a `with` can do neither, which is checked: nothing in it, and
  nothing it calls, can. A `main` without one is a program that can't
  panic.
- What panics: `+`, `-`, `*` and unary `-` on overflow, `/` and `%` by
  zero (but not `-5`, or `/` and `%` by a literal other than `0`, which
  can't), `Box::new`, which also allocates, and the new `panic()`, of
  type `fn() -> ! with panic`.
- Effect parameters, lowercase among the type parameters, for code
  generic in what it's given: `fn twice<e, F: Fn(int) -> int with e>(f: F,
  x: int) -> int with e`. Each call's is worked out as the least that
  will do, the effects of what's passed.
- A closure's effects are worked out from its body. A bound like `F:
  Fn(int) -> int with panic` says the most a closure may do.
- Associated effects: `effect e;` in a trait, which each impl says, as it
  says an associated type. `Iterator` has one, `e`, which its `next`
  has: iterating over a range can't panic, and `map` and `filter` have
  the effects of what they iterate and what they call.
- In the core library: `Option::unwrap` and `Result::unwrap`, which panic,
  and `checked_add`, `checked_sub`, `checked_mul`, `checked_div`,
  `checked_rem` and `checked_neg`, which can't, in the prelude.
- A warning, `unused_effects`, for an effect a private function says but
  can't have, with a fix that takes it out. Not for a `pub` function,
  which may keep the right to have it later, nor a trait's methods or
  their impls'.
- The interpreter checks, at each panic and allocation, that every
  function being run says it may: a "type soundness violated" error if
  not, as for leaks.

### Changed

- Breaking: every function that may panic or allocate must say so, `main`
  too, and every `Fn` bound or function type that doesn't say `with`
  holds only of what can't. A type parameter named in lowercase is now
  an effect parameter.
- An impl of a trait with an effect parameter that isn't in its type is
  allowed if an `Fn` bound decides it, as `impl<f, F: Fn() with f> Tr for
  W<F>`.
- A function's `with` and `where` go on lines of their own together when
  its signature doesn't fit on one.

- Internal: every expression, pattern, name, type and closure in the AST
  has an id of its own (`ast::NodeId`), and what the checker learns about
  a node is filed by that, not by its span or its address in memory. Nodes
  made up by rewriting `for` loops and ranges no longer need spans nothing
  else has, and a closure's result lifetimes still to work out are a
  region of their own, `Region::Result`, rather than a name. Programs mean
  what they did.

### Fixed

- Generic code runs as it was checked, whatever its type parameters turn
  out to be. A field of a type parameter not known to be `Copy` that a
  method moved out of, as in `app(self.p)`, used up `self` when checked,
  but was copied when run at a `Copy` type, such as `int` or a closure that
  only borrows, and then `self`, if it isn't `Discard`, was thrown away: a
  leak, which the interpreter stopped at. Now what the borrow checker
  moved is moved at every type, and a pattern uses up, at every type, what
  it took apart that wasn't known to be `Discard`.
- On Windows, the file of a module in a directory, as `a/b.t` for `mod b;`
  in `a.t`, is shown with Windows' separators, `a\b.t`, rather than a mix.

## 0.13.0 (2026-10-20)

Step 6e.1: higher-ranked closures. See
[docs/06e.1-higher-ranked-closures.md](docs/06e.1-higher-ranked-closures.md).

### Added

- A closure's type can be generic over lifetimes, as a function type is:
  over those a bound like `F: Fn(&int) -> bool` says, where one is wanted,
  or else over the lifetimes left out in its parameters' annotations.
  `let id = |x: &int| x;` can be called with references that live for
  different lengths of time, and a closure made before an impl's bound is
  asked meets it.
- A closure's result's lifetimes, written or not, are worked out from its
  body, unless a bound says them: the lifetime of the one parameter it
  returns a reference from, or else one fixed where it's made, such as of
  what it captured. `|x: &int| x` returns a reference as long-lived as `x`;
  `|_x: &int| -> &int { &n }` one as long-lived as its borrow of `n`. A
  result that could borrow from either of two parameters is an error.
- `Iterator::filter`, and `core::iter::Filter`. It throws away what the
  predicate doesn't keep, so it asks for `Self::Item: Discard`.

### Changed

- Errors in a closure about lifetimes a call picks say which parameter's,
  and where it went: into what the closure captured, or its result.
- What a type with a closure in it implements, where the closure's result's
  lifetimes are worked out, is decided at the end of the function, after
  its captures and calls.

## 0.12.0 (2026-10-20)

Step 6e: a small core library. See [docs/06e-core.md](docs/06e-core.md).

### Added

- The core library, `core/`, written in T and built into the compiler: every
  program has it. `core::option::Option` and `core::result::Result`, with
  `is_some`, `as_ref`, `take`, `map`, `and_then`, `or_else`, `unwrap_or`,
  `unwrap_or_else`, `ok` and the like;
  `core::cmp::Ord` and `Ordering`, for `int` and `bool`; `core::iter::Iterator`
  with `map`, `fold` and `count`; `core::ops::Range`; and `core::mem::swap`
  and `replace`. A method that would throw a value away asks for `Discard`
  on the method, so an `Option` of a linear value has the rest.
- The prelude: `Option`, `Result`, `Ord` and `Iterator` are in scope in every
  module, after what the module declares and imports itself, so a program's
  own `Option` still wins.
- Paths can start with `core` anywhere. No module can be called `core`.
- `for p in it { .. }` over any `Iterator`, with labels, `break` and
  `continue`. It means a `loop` that calls `next`, so its iterator must be
  `Discard` (iterate a linear one through `&mut it`), and each item must be
  used up by the body. A `break` in it can't give a value.
- `a..b`: a `core::ops::Range`, from `a` up to `b`, empty if `a` isn't before
  `b`. `Range<int>` is an iterator, which never overflows. Its fields are
  private. The `empty_ranges` lint warns about one like `5..0`.
- `where` clauses after a function's signature, which can bound `Self` and
  associated types (`where Self: Discard, Self::Item: Eq`). An impl's
  method has its trait's exactly.
- `#[intrinsic]`: a function the core library declares with no body, which
  the compiler provides. The only one is `core::mem::swap`.
- The orphan rule between packages: an impl must be in the package of its
  trait or of its type's head, and the built-in traits and types are the
  core library's.
- The formatter, the tree-sitter grammar and the language server know `for`,
  ranges, `where` clauses and `#[intrinsic]`. Hovering a core library item
  shows its documentation; it has no definition to go to, and can't be
  renamed.

### Changed

- `replace` and `swap` aren't built in any more: they're
  `core::mem::replace` and `core::mem::swap`, and need a `use` or the path.
  Using one without either says where it is, with a fix that imports it.
- `in` is a keyword.
- An `impl` bound like `P: FnMut(I::Item) -> U` can name associated types of
  the impl's other parameters.

### Fixed

- A method called by path, `Tr::m(x)`, has its trait proved once its
  arguments say what `Self` is, rather than failing later on a projection.

## 0.11.0 (2026-10-19)

Step 6d.1: modules in files of their own. See
[docs/06d.1-files.md](docs/06d.1-files.md).

### Added

- `mod m;`: a module whose items are in a file of its own. It means just
  what `mod m { .. }` would with the file's items in the braces.
- The file of module `a::b` is `a/b.t`, from the directory of `main.t`,
  whether `b` is `mod b;` in `a.t` or in an inline `mod a { .. }`.
- Only a program that starts in `main.t` has modules in files, and none of
  them can be called `main`, so a file's program is the nearest `main.t`
  above it that has it. A missing file, and a file read twice through a
  link, are errors.
- Errors and warnings say which file they're in; fixes edit each file they
  touch; an `#[allow(..)]` on `mod m;` covers `m.t` and the files of the
  modules in it.
- `t run`, `t check` and `t mono` read a program's files. `t fmt` formats
  `mod m;`, and formats each file it's given on its own.
- The language server checks a file as part of its program, using the
  editor's text for open files. Diagnostics go to the file they're in, and
  going to a definition, references and renames cross files; going to the
  definition of `m` in `mod m;` opens `m.t`.
- The tree-sitter grammar knows `mod m;`.

## 0.10.0 (2026-10-19)

Step 6d: modules. See [docs/06d-modules.md](docs/06d-modules.md).

### Added

- `mod m { .. }`: a module, a namespace of its own, holding items as the
  file does. Each module has a namespace of types (structs, enums, traits
  and modules) and one of functions. Nothing of the modules around it is
  in scope in it.
- Paths to items: `a::b::f`, and from `crate::`, `super::` and `self::`, in
  expressions, types, patterns and bounds.
- `use a::b;`, `use a::b as c;`, `use a::{b, c};` and `pub use`, in a
  module. Two names for the same thing in a namespace of a module, and
  `use`s that go round in a circle, are errors.
- `pub` on items, fields and the methods of inherent impls: an item is
  visible in its module and the modules in it, and, if it's `pub`,
  wherever its module is. An enum's variants are public wherever it is.
- A struct with fields that can't be seen is abstract: it can't be made
  there, nor, unless it's `Discard`, taken apart, by moving a field out or
  by a pattern that matches it by value.
- A public item can't name a private type or trait in its signature, nor a
  public field in its type.
- `x.m()` only finds the methods of traits in scope where it's written,
  with a fix that imports the one that has it.
- `#[derive(Discard where T: Discard)]`: a public struct with private
  fields says what each derive needs, which must be enough for its fields.
- An inherent impl must be in its type's module, and `main` at the crate
  root.
- The `unused_imports` lint, with a fix that removes the `use`.
- The tree-sitter grammar, the formatter and the language server know
  modules, paths, `use` and `pub`; renaming follows names through paths and
  `use`s, and the outline nests modules.

### Changed

- `pub`, `mod`, `use`, `crate`, `super` and `where` are keywords.

## 0.9.0 (2026-10-19)

Step 6c.1: returning closures, opaque types. See
[docs/06c.1-opaque-types.md](docs/06c.1-opaque-types.md).

### Added

- `impl Fn(int) -> int + Discard`, anywhere in the return type of a
  function, nested function or method of an inherent impl: an opaque type,
  standing for the one type the function's body returns there. Any bounds
  can follow `impl`, like `impl Iter<Item = int>`. Callers know only what
  they say, `Discard` and `Copy` included, and the impls that apply to any
  type that does; each `impl` written is a type of its own.
- An opaque type may borrow for any lifetime of its function, elided ones
  too, and hold any of its type parameters, and is invariant in them. The
  borrow checker makes each region of the type behind it one of those
  lifetimes, or `'static` (member constraints), and checks its bounds with
  their lifetimes.
- A type behind an opaque type that holds that opaque type, through others
  or not, is an error.
- The tree-sitter grammar, the formatter and the language server know
  `impl` types.

### Changed

- `t mono` writes the type behind each opaque type, as `{closure#12}` for a
  closure's.

## 0.8.0 (2026-10-19)

Step 6c: closures as `Fn` traits. See
[docs/06c-closures.md](docs/06c-closures.md).

### Added

- Each closure that captures has a type of its own, `{closure}`: a struct of
  what it captures, generic over the type parameters in scope, and invariant
  in its lifetimes.
- The built-in traits `Fn`, `FnMut` and `FnOnce` (`Fn: FnMut: FnOnce`), as
  bounds like `F: Fn(int) -> int`, with the signature higher-ranked over any
  lifetime it leaves out. Functions implement all three; `&F` is `Fn` when
  `F` is, and `&mut F` is `FnMut` when `F` is. Nothing else can implement
  them.
- Closures capture each variable by `&`, by `&mut` or by value, the least
  that does what the body does with it; `move |x| ..` captures everything
  by value. A `&mut` the body changes things through is borrowed uniquely,
  which doesn't need it to be `mut`. A closure is `FnOnce` only if it
  moves out of what it owns, or owns something that isn't `Discard` (which
  its body must then use up), `FnMut` if it changes what it captured, and
  `Fn` otherwise.
- A closure is `Discard` and `Copy` if what it captured is.
- `move` is a keyword.
- The tree-sitter grammar and the formatter know `move` and `Fn` bounds.

### Changed

- Closures that capture can be stored, and passed to generic code, as long
  as they don't outlive what they borrow: the downward-only rule is gone.
  They can't be returned from a function yet, as their types can't be
  written (step 6c.1).
- A function type holds only functions and closures that capture nothing,
  so a function that takes a closure that captures is generic over it.
- Captured variables are borrowed, not copied: a closure sees changes made
  after it's made, and can change them, and what it borrows can't be
  changed or moved while it may still be called.
- A borrow through a `&` may last as long as that reference says, whatever
  happens to the way it was reached (Rust's supporting prefixes).
- `t mono` writes calls of closures with the borrow they take,
  `(&mut f)(1)`.

### Removed

- Monomorphisation no longer checks the program it makes again, and the
  checker's mode for doing so is gone: no error depends on a copy of a
  generic function any more.

### Fixed

- An equality bound naming a lifetime, like `T: Tr<Out = &'a int>`,
  crashed the borrow checker, and its regions weren't related where the
  function was called, which allowed a use after free.

## 0.7.0 (2026-10-18)

Step 6b: associated types. See
[docs/06b-associated-types.md](docs/06b-associated-types.md).

### Added

- Associated types: `type Item;` or `type Item: Discard + Show;` in a trait,
  `type Item = int;` in each impl of it. An impl must say every one, and
  only those; what the trait's bounds say of it is checked at each impl.
  There are no defaults.
- Projections: `<T as Tr>::Item`, and `T::Item` or `Self::Item` for a type
  parameter or `Self`, when exactly one of its traits has an `Item`. On a
  known type, a projection is what the impl says, with the type's lifetimes
  where the impl's header has its own; on a type parameter it's a type of its
  own, equal only to itself.
- Equality bounds, `T: Tr<Item = int>`, on functions, impls and structs, and
  bounds on projections, `T: Tr<Item: Discard>`, on functions. Each use
  shows they hold.
- `type` and `as` are keywords.
- The naming lint covers associated types, which are named like types.
- The tree-sitter grammar and the formatter know associated types,
  projections and the new bounds.

### Changed

- What an impl says an associated type is can only mention the impl's
  parameters that are in its type outside function types, and `'static`,
  and leaves no lifetime out. A projection in it must be on a smaller type
  than the impl's, or, in a blanket impl, on its parameter, with no cycle
  between traits.
- An impl can't be for a projection.
- A struct or enum with a field of a projection's type is invariant in the
  parameters the projection mentions.
- A rigid projection outlives what its type does, or what the signature
  says it does (`T: 'r` gives `T::Item: 'r`).
- Inference works a projection out once its type is known, and never infers
  the type from what the projection is.
- Polymorphic recursion through a projection is rejected, in functions, in
  method calls on a projection, and in the types impls' associated types
  mention; so are types that hold themselves through one.

## 0.6.0 (2026-10-18)

Step 6a.1: linear types. See
[docs/06a.1-linear-types.md](docs/06a.1-linear-types.md).

### Added

- A built-in trait `Discard`: values of its types may be thrown away.
  `#[derive(Discard)]` and `impl Discard for P {}` say a struct or enum is,
  and need every field to be; a derived impl needs of the type parameters
  only what the fields do. `int`, `bool`, `()`, `!`, functions and
  references always are, and `Box<T>` is when `T` is.
- `replace(&mut x, v)`, built in: puts `v` in `x` and gives back what was
  there, for any type.
- `swap(&mut a, &mut b)`, built in: exchanges two values, for any type.

### Changed

- Values are linear: one whose type isn't `Discard` must be used up, moved
  or taken apart by a pattern, on every path that goes on. Letting it go
  out of scope, ignoring it as a result, binding it to `_`, or giving its
  place a new value (`x = v`, `*r = v`) is an error that says how to fix
  it. Paths that never go on, after a call that returns `!`, are exempt.
- Matching a value that isn't `Discard` by value against a struct or
  variant pattern uses it up, in every arm; the parts the pattern doesn't
  bind must be `Discard`.
- `trait Copy: Discard`: `#[derive(Copy)]` needs `#[derive(Discard)]` too,
  and the error's fix adds it.
- A `T` isn't `Discard` unless a bound says so: generic code that drops a
  `T` needs `T: Discard`, or `T: Copy`.
- An unused variable whose type isn't `Discard` is warned about with "use
  it up" rather than a fix to rename it `_x`, which wouldn't help.
- Every struct and enum in the tests, docs and examples is
  `#[derive(Discard)]` now.
- The interpreter moves every value whose type isn't `Copy`, not only
  those holding a box, and stops with "type soundness violated" where a
  value that isn't `Discard` is thrown away, but on the way out of a panic.

A soundness pass over traits, linear types, the call rule and `swap`, each
attempt a test (`tests/t/*soundness_*.t`).

### Fixed

- A borrow passed to a call worked out what it borrows from (`make()` in
  `&*make()`) after the other arguments in the interpreter, but in order in
  the borrow checker, which so checked a different program: one where an
  argument after it could move what it then used.
- A coerced `&mut x` argument, used as a `&T`, was related to its
  parameter's type part by part, skipping the parts that didn't line up,
  so a reference out of it could outlive what it pointed to. Coerced
  arguments are now borrows taken after the arguments, as `lift` writes
  them (`&**r`), and relating two types that aren't the same up to regions
  is an internal error.
- `==` on a type with an impl of `Eq` of its own compared field by field,
  unless something else called that `eq` by name. And `==` was invisible
  to the polymorphic recursion check, so an `eq` comparing at a bigger type
  each time made monomorphisation go on forever; it now sees `==` as the
  call of `eq` it is, through references, boxes and derived impls.
- A derived impl's bounds came out as the derived trait even where a
  field's impl needed another (`Q<T>: Eq` needing `T: Show`), so a
  `#[derive(Discard)]` type could be thrown away holding a value that
  isn't, and a derived `Eq` crashed monomorphisation.
- "moved here, in an earlier time round the loop" was said of a move
  written after a borrow that waits for the arguments, with no loop.

Step 6a: traits. See [docs/06-traits.md](docs/06-traits.md).

### Added

- `trait` declarations, with methods, default methods and supertraits
  (`trait Ord: Eq`), and `impl Trait for Type`, generic ones too
  (`impl<T: Show> Show for Option<T>`), for any type.
- Bounds on type parameters of functions, structs, enums and impls:
  `T: Show`, `T: Show + Eq + 'a`. Every use must show they hold; none are
  implied.
- Inherent impls, `impl Point { .. }`, for structs and enums, with methods
  that take `self`, `mut self`, `&self` or `&mut self`, and ones that take
  none. `Self` is the impl's type in it.
- Method calls `x.m(..)`, and `x.m::<int>(..)` for a method's own type
  parameters. They look through references and boxes to what `x` is, and
  take `&` or `&mut` of that if the method's receiver wants it. Inherent
  methods come before traits'; two traits with a method of the name are
  ambiguous.
- Paths to methods: `Point::new(1, 2)`, `Show::show(&x)`, `T::m(..)`, and
  `Point::len` without `(..)` as a function value.
- A call takes its borrows of places (`&v`, `&mut v`, and a method
  receiver's) after its other arguments, so `v.push(v.len())` and
  `f(&mut v, v.len())` work, and so does `v.push({ v.clear(); 1 })`.
- `Eq` is a trait, behind `==` and `!=`, and `#[derive(Eq)]` compares field
  by field. An impl of `Eq` can compare as it likes, and a derived one uses
  it for that field.
- `Copy` is a trait; `#[derive(Copy)]` is an impl of it, and so is
  `impl Copy for P {}`. `T: Copy` lets generic code copy a `T`. A derived
  impl needs of the type parameters only what the fields do.
- Coherence: no two impls of a trait for types that could be the same. And
  resolution always ends: impls need things of smaller types, or, for
  blanket impls like `impl<T: A> B for T`, of other traits with no way back.
- A trait impl holds at every lifetime: each lifetime and type parameter in
  its type appears once, with no `'static` and no lifetime bounds, since
  resolution doesn't look at lifetimes.
- The polymorphic recursion check follows calls of traits' methods to the
  impls they may run.
- Lint warnings for methods: `dead_code` for inherent methods nothing uses,
  and the naming lints for traits and methods. No `unused_variables` for an
  unused `self`.
- `t lsp`: hover, go to definition, references and rename for traits and
  methods (renaming a trait's method renames its impls'), and traits and
  impls with their methods in the outline.
- The tree-sitter grammar knows traits, impls, receivers and method calls.

### Changed

- `==` on a struct or enum needs it to implement `Eq`: add
  `#[derive(Eq)]`. `==` on a `T` needs a bound `T: Eq`.
- `s.f(x)` is a call of method `f`. To call a function held in field `f`,
  write `(s.f)(x)`; the error says so.
- `trait`, `impl` and `for` are keywords, and `self` can only be a method's
  receiver.

## 0.5.1 (2026-10-17)

Step 5.1: control flow, and the type with no values. See
[docs/05.1-control-flow.md](docs/05.1-control-flow.md).

### Added

- `return e`, and `return` for `return ()`, from a function or closure. A
  closure's result type is worked out from its `return`s as well as its
  body.
- `loop { .. }`, which runs until a `break`. `break e` gives it the value
  of `e`, and `break` gives it `()`; with no `break` that gets out, it never
  ends.
- `break` and `continue`, in a `loop` or `while`. A `while` loop's `break`
  can't have a value, since the loop can also end without one. Neither can
  get out of a closure.
- `!`, the type with no values, said *never*. `return`, `break` and
  `continue` are of type `!`, as is a `loop` that never ends and a `match`
  with no arms, and a `!` can be used as any type, as it never gives a
  value: `None => return -1` fits as an arm of an `int` `match`. It can be
  written, as in `fn forever() -> ! { loop {} }`, and anywhere else a type
  can: an `Option<!>` is never `Some`, so a `match` needn't cover it.
- A block that never gets to its end, say as it ends with a `return`, is a
  `!`, so a function can end with `return x;`.
- A warning, `unreachable_code`, for code after something that never
  finishes, like a `return`, as rustc gives.
- The borrow checker follows jumps: a `return`, `break` or `continue` ends
  the scopes it leaves, so a box moved just before a `break` is fine. Dead
  code isn't borrow checked.
- The interpreter frees what a jump leaves, the parts of an expression it
  had worked out included, as in `f(Box::new(1), return 2)`.
- Labels on loops: `'outer: loop { .. }` and `'outer: while c { .. }`,
  and `break 'outer`, `break 'outer x` and `continue 'outer` to leave or
  go round a loop around the innermost. A loop can't have the label of
  one around it. See
  [docs/05.1-control-flow.md](docs/05.1-control-flow.md#labels).
- A warning, `unused_labels`, for a label no `break` or `continue` names.
  Its fix removes it.
- Syntax highlighting for all of the above.

### Changed

- `return`, `break`, `continue` and `loop` are keywords.
- `let x = match n {};` makes `x` a `!`, rather than being an error for
  not saying what type it is.

## 0.5.0 (2026-10-16)

Step 5: ownership, borrowing and pointers. See
[docs/05-ownership.md](docs/05-ownership.md).

### Added

- References: `&x` and `&mut x`, of types `&T` and `&mut T`, and `*r` for
  what `r` points to. A field of a reference is a field of what it points
  to (`r.x`), and a `&mut T` can be used as a `&T`, and a `&Box<T>` or
  `&&T` as a `&T` (deref coercion).
- Lifetimes: `&'a T`, `fn f<'a>(..)`, `struct S<'a>`, bounds like
  `'b: 'a` and `T: 'a`, and Rust's lifetime elision for signatures. A
  struct or enum can hold a reference, so a type can hold itself through
  one. A lifetime left out in a function type is one each call picks:
  `fn(&int) -> int` takes references of any lifetime.
- `Box<T>`, a value on the heap: `Box::new(x)` allocates, `*b` is what it
  holds, and it's freed when its owner goes away. A type can hold itself
  through a box: `enum List { Nil, Cons(int, Box<List>) }`.
- Mutation: `let mut`, `mut` parameters and pattern bindings, assignment to
  variables, fields and `*r`, and `+=`, `-=`, `*=`, `/=` and `%=`.
- `while` loops.
- A reference or box to something with no values, like `&Never`, has
  none either, and nor does a type that must hold itself forever, like
  `struct Stream { next: Box<Stream> }`: a `match` needn't cover them.
  Rust asks for those arms, since unsafe code there may make a `&Never`.
- A warning, `infinite_types`, for a struct or enum that holds itself with
  no way to stop, like `struct Stream { next: Box<Stream> }`, or two that
  hold each other: it has no values.
- `let x;`: a variable declared with no value, given one later by
  assignment. It can't be used before then, and it can be assigned once
  without being `mut`.
- Moves: using a value whose type isn't `Copy` moves it, and it can't be
  used again until it gets a new value. `int`, `bool`, `()`, functions and
  shared references are `Copy`, and so are structs and enums with
  `#[derive(Copy)]`, if their fields are. `#[derive(..)]` is the second
  attribute; `Copy` is all it derives.
- The borrow checker (`src/borrowck`), as in rustc since 2018: non-lexical
  lifetimes, worked out on a lowered form of each function (MIR). It
  rejects using a value after it's moved, moving out from behind a
  reference, changing what isn't `mut` or is behind a `&`, using or
  changing something in a way that clashes with a borrow of it, references
  that outlive what they point to, and functions that need more of their
  lifetimes or type parameters than their signatures say.
- Matching on a reference looks through it, and binds variables by
  reference (match ergonomics).
- A warning, `unused_mut`, for a variable declared `mut` that's never
  changed. Its fix removes the `mut`.
- The interpreter keeps memory the way a compiled program would, and
  checks for dangling references, uses after moves, double frees and leaks
  as it runs.
- Errors can have notes, pointing at other places that explain them:
  "`x` is borrowed here".
- Syntax highlighting for all of the above.

### Changed

- `Box` is a built-in type, so a struct, enum or type parameter can't be
  called that.
- Closures can only capture values that are `Copy` and hold no
  references, since what they capture is copied into them, and can't
  change what they capture. Assigning a closure that captures, or a
  function read through a reference, is an error, as returning and storing
  one are.
- A struct or enum that contains itself suggests holding itself through a
  pointer, like `Box<List>`, instead.

## 0.4.5 (2026-10-15)

### Added

- `t --help` (or `-h`) prints what each command does, on stdout, and `t
  --version` (or `-V`) prints the version. Both used to print the usage as
  if they were a mistake, and exit with 2.

## 0.4.4 (2026-10-15)

### Added

- `#[allow(..)]` turns lints off: before a `fn`, `struct`, `enum`, field or
  variant, top-level or nested, it turns off the lints it names in all of
  it, as in Rust. It goes before or after the doc comment; `t fmt` puts it
  after. A name that isn't a lint's is a new warning, `unknown_lints`, with
  a fix when it's close to one (`dead_cod` → `dead_code`). `#[allow]` is the
  only attribute; any other is a syntax error, as is one before anything
  else, like a `let`.
- `t check` and `t run` name a lint the first time it warns, with how to
  turn it off: "= note: `#[allow(dead_code)]` turns this off". `t lsp`
  already gave the lint as each warning's code.
- Syntax highlighting for attributes.

### Changed

- Syntax highlighting: the `x` of a shorthand `P { x }`, in a struct
  literal or pattern, is highlighted as the variable it is rather than as
  a field, as `t lsp` takes it for hover and rename.

## 0.4.3 (2026-10-15)

### Added

- Naming lints, as in Rust: `non_camel_case_types` for a struct, enum,
  variant or type parameter whose name isn't in `UpperCamelCase`, and
  `non_snake_case` for a function, parameter, variable or field whose name
  isn't in `snake_case`. Leading underscores don't count and digits are
  fine (`_unused`, `Vec2`, `x1`), and an acronym is one word, so
  `HTTPServer` should be `HttpServer`, and `IO` should be `Io`: stricter
  than rustc, as Rust's style guide asks, so all capitals are left for
  globals. Each is reported once, where the name is declared, as rustc
  words it: "type `my_point` should have an upper camel case name:
  `MyPoint`". The fix renames it everywhere, as `t lsp`'s rename does, so
  it's offered only when the program checks and the new name isn't a
  keyword and clashes with nothing. The test programs that broke the rules
  are renamed.

- Nested functions: a `fn` can be declared as a statement in any block. It
  means exactly what it would at the top level; only its name is scoped, to
  the whole block, so it can be used before it's declared, be recursive, and
  call the other functions of its block. It can be generic and have a doc
  comment, and it shadows any outer function of the same name. It can't
  capture: using a local of a function it's in is an error, "can't capture
  `x` in a nested `fn`; use a closure", whose fix makes it a closure when
  that works. See docs/03-inference.md.
- Local types: a `struct` or `enum` can be declared in a block too, by the
  same rules. Its name is in scope in the whole block and shadows any outer
  type of the same name, and its values can leave the block by inference.
  It can't use the type parameters of the function it's in. When two
  different types of the same name meet in a type error, the message says
  so, and where each is declared.
- The checker resolves each use of a function or type to its definition,
  through the scopes it's in, rather than by name. Once checked, nested
  functions and local types are moved to the top level under names of
  their own (`main::helper`, `main::Point`), which `t mono` shows, so
  monomorphisation and the interpreter never see one. Messages, printed
  values, `t lsp`'s hover and go to definition show and find them as
  written, even when several share a name.
- "Never used" warnings for nested functions that nothing in their block
  uses, and the dead-code warnings for structs, enums and variants cover
  local ones.
- `t lsp` finds references, highlights every place something is named
  (its declaration as written, its uses as read), and renames: variables
  and parameters (of closures and patterns too, every alternative of an
  or-pattern), functions, structs, enums, variants, fields and type
  parameters, top-level or local. All of these follow what each name
  refers to, not how it's spelled, through the same query
  (`Info::occurrences`). Renaming either side of a shorthand `P { x }`
  spells out the other. A rename is refused if the new name isn't an
  identifier, is a keyword, or is `int` or `bool` for a type, and if it
  would change what any name refers to: the renamed program is checked
  again, and the message says what it would clash with. Built-ins and
  `main` can't be renamed, and a file that doesn't check can't be renamed
  in.
- `t lsp` goes to type definitions, from a variable, parameter, field or
  function to each struct and enum in its type, and gives an outline of
  the file (document symbols): functions, structs and enums, with fields
  and variants under their type and nested functions and local types
  under their function, each with its signature. The outline comes from
  the parse alone, so it's there while the file has a type error.
- In a shorthand `P { x }`, hover, go to definition and the rest take
  `x` to be the variable rather than the field, as renaming does. The use
  of a function with type arguments, like `id::<int>`, is just `id` to
  them.
- `t fmt` formats nested functions and local types like top-level ones,
  with their doc comments, and keeps blank lines around them as around any
  statement. The tree-sitter grammar parses them.

## 0.4.2 (2026-10-15)

### Added

- Doc comments: `///` before a `fn`, `struct`, `enum`, struct field or enum
  variant documents it, in Markdown. `t lsp` shows it on hover, after the
  signature, on the declaration and on every use. Doc comments are part of
  the AST, so `t fmt` prints them from there and its check that the output
  is the same program covers them. `////` is a plain comment, as in Rust.
- A warning, `unused_doc_comments`, for a `///` that documents nothing, such
  as one before a statement. Its fix makes it a plain `//` comment.
- The tree-sitter grammar tells doc comments from plain comments, and the
  highlight queries capture them as `@comment.documentation`.
- `cargo test` checks the T code in the README and `docs/`: every
  ```` ```rust ```` block must parse and be formatted, and a whole program
  must run and print what its `// expect:` comments say, as in `tests/t`.
  Fragments and deliberate errors are marked in the fence
  (```` ```rust,fragment ````, ```` ```rust,error ````,
  ```` ```rust,unformatted ````); see the README's Tests section.

### Fixed

- Docs whose code no longer worked: step 3 opened with an `adder` that
  returns a closure capturing `n`, an error since 0.4.0, and step 4's
  opening program left a variable unused. Several examples weren't
  formatted, and some mixed items with statements, which doesn't parse.

## 0.4.1 (2026-10-15)

### Added

- `t fmt <file>`, a formatter with one style and no options: 100 columns,
  four-space indentation, a line broken only where it doesn't fit (with
  Wadler's "prettier printer" algorithm). It keeps comments, and single
  blank lines between items, statements and arms, and lines up comments at
  the ends of consecutive lines. `t fmt --check` prints a diff and fails if
  a file isn't formatted. It parses its own output before writing, and
  refuses if that's a different program. See [docs/fmt.md](docs/fmt.md).
- `t lsp` formats documents, so editors can format on request or on save.
  See the README for Neovim and Helix; the Helix config formats on save.

### Changed

- `t mono` prints in `t fmt`'s style: short declarations and blocks that
  are one expression go on one line, and long lines break.
- Building T needs Rust 1.99 or later, up from 1.88. T is an application, so
  it tracks the Rust it's built with rather than holding to an old one.

### Fixed

- `t mono` printed a range pattern like `0..1` as `0`, and `(a < b) < c`
  without its parentheses, which doesn't parse.

## 0.4.0 (2026-10-15)

Step 4: generics. See [docs/04-generics.md](docs/04-generics.md).

### Added

- Generic functions, structs and enums: `fn id<T>(x: T) -> T`,
  `struct Pair<A, B> { .. }`, `enum Option<T> { Some(T), None }`, and
  types like `Option<int>`. Type arguments are inferred at each use, or
  written out with a turbofish: `id::<int>(1)`, `Option::<int>::None`, with
  `_` for parts to infer (`second::<bool, _>(..)`). Inside
  a generic body a type parameter is opaque, and `==` on one is an error
  until traits. Closures and `let`s stay monomorphic.
- Monomorphisation, as a pass between checking and running: each generic
  function and type is copied once per list of type arguments it's used
  with. `t mono <file>` prints the result. Polymorphic recursion that would
  need infinitely many copies is an error. Each copy is checked again, so
  using a generic that returns or stores its argument at a function type
  (`id(|x| x + n)`) is rejected like the non-generic version would be.
- `t lsp` answers hover, go to definition and inlay hints (inferred types,
  and the type arguments of generic uses).
- A tree-sitter grammar with highlight queries, in `editors/tree-sitter-t`,
  and setup notes for syntax highlighting in Helix and Neovim.

### Changed

- Closures that capture variables are downward-only: they can be called and
  passed to functions, but not returned or stored in a struct or enum, since
  the variables they capture live on the stack. `fn adder(n: int) ->
  fn(int) -> int { |x| x + n }` is now an error, and so is returning a
  function-typed parameter. Closures that capture nothing, and top-level
  functions, go anywhere as before. This keeps closures compilable without a
  heap or a garbage collector.
- The roadmap is reordered around compiling to bare metal: generics, then
  ownership (with types that hold themselves through pointers, in place of
  a separate recursive-types step), traits, effects, and refinement types.

## 0.3.0 (2026-10-14)

Step 3: type inference and closures. See
[docs/03-inference.md](docs/03-inference.md).

### Added

- Closures: `|x| x + 1`, `|x: int, y| -> int { x * y }`, and `|| 1` with no
  parameters. They can use the locals around them, be passed, returned and
  stored in structs, and have the same `fn(..) -> ..` types as top-level
  functions.
- Type inference inside function bodies. A closure parameter's type comes
  from its annotation, from the type expected where the closure is written
  (`apply(|p| p.x, ..)`), or else from how it's used, by unification. A
  variable whose type is never worked out is an error asking for an
  annotation, as is one that would need an infinite type (`|f| f(f)`).
- `let x = match n {};` with no arms and no annotation takes the type `x` is
  used at, instead of being an error.

## 0.2.3 (2026-10-14)

### Added

- A warning for code that can never run (`dead_code`): functions `main`
  doesn't reach, even if they call each other, structs `main` never builds,
  enums it never mentions, and variants it never constructs. Names starting
  with `_` are exempt. Editors fade it out.

## 0.2.2 (2026-10-14)

### Added

- Warnings. Unlike errors they don't stop the program; `t` prints them to
  stderr and runs it anyway.
- Fixes for warnings and some errors, shown as `help:` lines and offered by
  `t lsp` as quick fixes (code actions): remove an unreachable arm or
  alternative, narrow or merge a range, add the missing `;` after an `if` or
  `match` statement (or wrap it in parentheses), and use `|` instead of `||`
  between pattern alternatives.
- `t lsp` reports every warning, not just the first problem. Each warning has
  a code naming its kind (`unreachable_patterns`, `overlapping_ranges`,
  `mergeable_ranges`), and unreachable patterns are tagged as unnecessary, so
  editors fade them out.
- A warning for variables nothing reads (`unused_variables`), with a fix
  that renames `x` to `_x`, everywhere an or-pattern binds it, and
  `P { x }` to `P { x: _x }`. Names starting with `_` are exempt.

### Changed

- Unreachable arms and alternatives, ranges that can be narrowed, and ranges
  that can be merged are warnings instead of errors, and every one is
  reported instead of just the first.

## 0.2.1 (2026-10-14)

### Added

- Range patterns on ints: `1..10` (excluding 10), `1..=9`, `10..`, `..0` and
  `..=-1`. Exhaustiveness checking understands them, so
  `match n { ..0 => a, 0.. => b }` needs no `_`, and an empty range like
  `5..5` is an error.
- An error for a range whose end the patterns before it already match, with
  the narrower range to write instead: after `0..=5`, the arm `5..=10` should
  be `6..=10`. A range that surrounds an earlier one is fine
  (`5..10 => a, 0..20 => b`).
- An error for or-pattern alternatives that touch end to end, like
  `0..10 | 10..20`, suggesting the one range `0..20`. `0 | 1 | 2` is fine.

### Changed

- A non-exhaustive `match` on ints names the first range left out
  (``non-exhaustive `match`: `..=-1` not covered``) instead of `_`.

## 0.2.0 (2026-10-14)

Step 2: algebraic data types. See [docs/02-adts.md](docs/02-adts.md).

### Added

- `struct` and `enum` declarations, struct literals (with `Point { x, y }`
  shorthand), field access `p.x`, and variant constructors `Shape::Rect(2, 3)`.
- `match` with nested patterns: `_`, variables, int/bool/`()` literals,
  variants, struct patterns with `..`, and or-patterns `a | b`.
- Patterns in `let`, which must be irrefutable: `let Point { x, y } = p;`.
- Exhaustiveness checking with a counterexample
  (``non-exhaustive `match`: `Shape::Rect(_, _)` not covered``), and errors
  for unreachable arms and or-pattern alternatives.
- The empty type: `enum Never {}`, where `match n {}` needs no arms. Variants
  that hold an empty type need no arm either.
- `==` and `!=` on structs and enums that contain no functions.

### Changed

- An `if`, `match` or block at the start of a statement ends the statement,
  and without a `;` it must have type `()`, as in Rust. Before,
  `if c { 10 } else { 20 }` followed by `- x` on the next line was a
  subtraction.
- The interpreter's stack is larger, so deep recursion in debug builds hits
  the 10,000-call limit instead of overflowing the native stack.

### Not yet

- Recursive types (step 5) and generic types (step 4) are rejected.
- Range patterns are deferred.

## 0.1.0 (2026-10-13)

Step 1: the simply typed lambda calculus. See [docs/01-stlc.md](docs/01-stlc.md).

- Ints, bools, `()`, first-class top-level functions, `let`, `if`/`else` and
  recursion, with a type checker and a tree-walking interpreter.
- `print` and `print_bool` builtins.
- `t lsp`, a language server that reports errors as you type.
