[← Backlog](../BACKLOG.md)

# The programs the tests that go through every program miss

Found by the review of 18 Dec 2026. Several tests go through "every program" with a walk of
their own, and some of those walks leave programs out.

## Checking at once, and the libraries left as they were

Three of the library's unit tests read `tests/t` with `read_dir` and keep the paths that end in
`.t`:

- `programs_check_the_same_every_way` (`src/check/parallel.rs`);
- `checking_a_program_leaves_the_libraries_as_they_were` (`src/check.rs`);
- `lowering_what_it_reaches_makes_what_lowering_it_all_makes` (`src/mono.rs`), with `examples`.

A directory has no extension, so these tests skip all 105 programs of several files. That
includes the 84 with a `t.toml`, which are every program of several packages. Golden checks
those one body at a time, too: `threads()` (`src/check/parallel.rs`) gives a package one thread
under 16 KiB of bodies, and the largest of them is about 2 KiB. No test sets `T_LANG_THREADS`.

So no program with a dependency is ever checked at once and compared with checking in order.
`CLAUDE.md`'s "Checking bodies at once" rests on that test. The lowering test's doc says it goes
through "every program of the tests". It wrote out one program with a dependency by hand, as
none of `tests/t`'s reached it.

- `programs_check_the_same_every_way` already reads files with `load::read_file`. Its walk can
  take `tests/t/*/main.t`, and `lib.t` where there's no `main.t`, as
  `tests/shared/programs.rs` does. The lowering test reads files the same way.
- `checking_a_program_leaves_the_libraries_as_they_were` loads with `no_files` and checks one
  package. It needs `read_file`, and a program's packages.

That's about 3% more programs for each test. `programs_check_the_same_every_way` and the
lowering test have CI jobs of their own (`slow-unit-tests`): see what it does to them
("The test suite's speed", under Now).

## Formatting and the grammar

- `tests/fmt.rs`'s `programs(dir)` isn't recursive. `formatting_keeps_the_program_and_is_idempotent`,
  `layout_does_not_depend_on_the_input` and `examples_are_formatted` go through it, so they skip
  `core/float/*.t` and the 186 module files under `tests/t/*/`. `core/float` has 8,270 lines;
  all of `core/*.t` has 5,343. Each of those files is formatted today, but nothing keeps them
  that way. `programs_under`, in the same file, already walks a tree.
- `tests/tree_sitter.rs` says it goes through "the built-in libraries", and lists `core` and
  `alloc`. It was written before `std` existed, so `std`'s 8 files never go through the grammar
  or its highlight query, though `t lsp` opens them for browsing.

## Done when

Each of these walks finds what `tests/shared/programs.rs` finds, or every `.t` file under its
directories, whichever the test is about. Each test, run with its walk the way it was, misses a
program the new walk finds.
