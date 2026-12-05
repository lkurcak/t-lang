# T

Like C, but a different letter.

A small systems language with no garbage collector and no runtime, built one
type-theory concept at a time, mainly to learn what those concepts are and why
they matter.

```rust
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line("Hello, T!") // expect: Hello, T!
}
```

[examples/features.t](examples/features.t) shows enums, pattern matching,
generics and closures; [examples/list.t](examples/list.t) shows ownership
and borrowing.

The [language reference](docs/reference.md) brings together the current
rules for types, inference, ownership, effects, visibility, and refinements.
The [numbered design notes](#roadmap) explain how those rules developed.

## Install

```sh
brew install lkurcak/tap/t-lang
```

or

```sh
cargo install t-lang    # either way, installs the `t` command
```

(`cargo install` also needs a C compiler, for the tree-sitter parser `t`
carries; see [Syntax highlighting](#syntax-highlighting). So does running
a program: `t` compiles it through C, with `$CC`, or clang, or `cc`.)

## Usage

```sh
t examples/hello.t          # type-check, compile through C, and run
t --interp examples/hello.t # ...or run in the interpreter (slow; no C compiler needed)
t check examples/hello.t    # type-check only (--deny-warnings: fail on a warning)
t test examples/hello.t     # type-check, then run each #[test] (see docs/31-tests.md)
                            # (compiled; --interp: interpreted)
t mono examples/hello.t     # print the program after monomorphisation
t build examples/hello.t    # compile, through C, to ./hello (see docs/33-c-backend.md)
                            # (--target freestanding: an object for bare metal, docs/39)
                            # (--release, with run and test too: trust what was proved,
                            # faster where a check kept a loop from vectorising, docs/105)
t fmt examples/hello.t      # format the file in place (--check: just print a diff)
t lsp                       # language server (see below)
```

A program of several files starts in `main.t`, and `mod geo;` in it is
the module in `geo.t` beside it (see
[docs/06d.1-files.md](docs/06d.1-files.md)).

From a checkout, use `cargo run -- <args>` instead, and `cargo test` to run
every program in `tests/t/` and the code in the docs (see [Tests](#tests)).

`t fmt` formats T in one style, with no options, at 100 columns, keeping
comments and single blank lines. It refuses to write anything that would
parse to a different program. See [docs/fmt.md](docs/fmt.md) for why there
are no options and how it works.

Warnings don't stop a program, and most come with a fix. Each belongs to a
lint, which the first warning of each names. `#[allow(..)]` before a `fn`,
`struct`, `enum`, field or variant turns the lints it names off in all of
it, a function's body and the functions nested in it included:

```rust
#[allow(non_camel_case_types, dead_code)]
#[derive(Discard)]
enum ffi_result { OK, Retry, Fatal }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let r = ffi_result::OK;
    match r {
        ffi_result::OK => out.line(&0i64)?, // expect: 0
        _ => out.line(&1i64)?,
    }
    Ok(())
}
```

As in Rust, a name that isn't a lint's is a warning (`unknown_lints`), not
an error. The lints are `unused_variables`, `unused_mut`, `dead_code`,
`unreachable_patterns`, `overlapping_ranges`, `mergeable_ranges`,
`unused_doc_comments`, `non_camel_case_types`, `non_snake_case`,
`infinite_types`, `unreachable_code`, `unused_labels`, `unused_imports`,
`empty_ranges`, `unused_effects`, `shadowed_iterators` and `unknown_lints`.

Pipeline: `lexer` → `parser` → `check` (type checker, then `borrowck`, the
borrow checker, which lowers each body to MIR, checks it, and keeps it) →
`lift` (nested functions and types moved to the top level) → `mono`
(monomorphisation: a copy of each generic function's MIR and of each type
per type it's used at) → `interp` (an interpreter of that MIR, which checks
memory as it goes), or `cgen` (C, for `t build`, from the same MIR). So
what runs is what the borrow checker checked (docs/32-mir.md). What's
dropped where is worked out before running, with drop flags where it
depends on the path, and dropping and `==` are MIR functions too
(docs/32.1-drops.md), so the C backend translates the MIR a statement at
a time, and decides nothing of its own (docs/33-c-backend.md).

`t check` stops after semantic checking, including effects, refinements and
borrows. Running a program and `t mono` then lower it for execution. The
[analysis API and LSP snapshots](docs/analysis.md) keep those phases separate.

## Editor support

`t lsp` is a Language Server Protocol server over stdio. It reports errors and
warnings as you type, and offers their fixes as quick fixes (code actions).
Semantic requests share the program's analysis until an open document or a
disk dependency changes; closing an unsaved file restores its disk contents.
Hovering shows types, and the doc comment of a function, struct, enum,
field or variant: a `///` comment just before it, written in Markdown.
Go to definition works for variables, functions, types, fields,
variants and type parameters, and go to type definition jumps from a
variable, field or function to the structs and enums in its type (each of
them, for one like `Option<Point>`). Find references and document
highlights show everywhere something is named, and rename renames it
there, following what each name refers to rather than its spelling: of
two nested `fn helper`s, or a local `struct P` and a top-level one, only
the one you're on. Renaming a variable in a shorthand `P { x }` gives
`P { x: new }`, and renaming the field gives `P { new: x }`. A rename that
would change what any name refers to, such as one that shadows or clashes
with something, is refused with what it would clash with, and comments
are left alone. The outline (document symbols) lists the functions,
structs and enums, with the fields and variants of each type and the
nested functions and local types of each function under them; it comes
from the parse alone, keeping complete declarations around malformed items
while reporting their syntax errors. Formatting and semantic analysis still
require valid syntax. Inlay hints show inferred types and type arguments.
It formats files as `t fmt` does (see below).

Definition and type-definition navigation also open the embedded `core`,
`alloc` and `std` sources, including library methods, types and imports.
Module imports open the module's file. At startup, `t lsp` writes read-only
copies of its embedded sources to a private directory under the system's
temporary directory and returns ordinary `file:` URIs, so no editor extension
or compiler checkout is required. These are the exact sources built into the
running binary, with their original bytes and source positions. Each server
session gets its own directory, including for different builds of the same
compiler version. The copies remain after shutdown until the temporary
directory is cleared, so existing links and buffers can still be read.

Opened library files support further navigation, hovers and outlines using
the embedded sources. They are for browsing: rename, formatting and code
actions do not edit them, and editor changes to them do not affect analysis.
Find references remains scoped to the program's own files.

Names are written as in Rust: structs, enums, variants and type
parameters in `UpperCamelCase`, and functions, parameters, variables and
fields in `snake_case`, with an acronym as one word (`HttpServer`), and
leading underscores and digits allowed (`_unused`, `Vec2`). A name written
otherwise gets a warning where it's declared (`non_camel_case_types` or
`non_snake_case`), whose fix is the rename above, unless the new name
would be a keyword or clash with something.

Acronyms are one word even when the whole name is one: `Io`, `Id`, `Ui`,
not `IO`, `ID`, `UI`. Rust's style guide says the same (`Uuid`,
`TcpStream`), but rustc doesn't enforce it; T does, so that each name has
one right spelling and its case says what it is. `Io` is a type, `io` a
function or variable, and all capitals are kept for globals, should T get
them.

**Neovim (0.11+):** install
[t-lang.nvim](https://github.com/lkurcak/t-lang.nvim), e.g.
`vim.pack.add({ "https://github.com/lkurcak/t-lang.nvim" })`.

**Helix:** merge [editors/helix/languages.toml](editors/helix/languages.toml)
into `~/.config/helix/languages.toml`.

**Anything else with an LSP client:** run `t lsp` for files ending in `.t`.

### Formatting

`t lsp` answers "format document" requests with `t fmt`'s formatting. It
ignores the editor's formatting options, such as tab size: there's one
style, with no options.

**Neovim:** `:lua vim.lsp.buf.format()` formats the current file. To format
on every save:

```lua
vim.api.nvim_create_autocmd("BufWritePre", {
  pattern = "*.t",
  callback = function() vim.lsp.buf.format() end,
})
```

**Helix:** `:format` (`:fmt`) formats the current file.
[editors/helix/languages.toml](editors/helix/languages.toml) sets
`auto-format = true`, so Helix also formats on every save.

### Syntax highlighting

[editors/tree-sitter-t](editors/tree-sitter-t) is a
[tree-sitter](https://tree-sitter.github.io/) grammar for T, with highlight
queries in `queries/highlights.scm` that work in both editors below. `t`
carries the parser, built from it, and its queries: `t tree-sitter` installs
them, so what's highlighted matches what that `t` accepts, and needs no
network or C compiler. Run it again after you upgrade `t`. The generated
parser (`src/parser.c`) is checked in. After changing `grammar.js`, regenerate it with
`tree-sitter generate` in that directory; `cargo test` checks that it parses
every program in `tests/t/` and `examples/`.

**Helix:** with [editors/helix/languages.toml](editors/helix/languages.toml)
merged into your config, install the parser and queries into Helix's
`runtime` directory (`%AppData%\helix\runtime` on Windows):

```sh
t tree-sitter --helix ~/.config/helix/runtime
```

**Neovim (0.11+):** [t-lang.nvim](https://github.com/lkurcak/t-lang.nvim)
installs the parser the first time you open a T file, and again after you
upgrade `t`. Without it, `t` installs the parser it was built with, and its
highlight queries, into your `site` directory:

```sh
t tree-sitter ~/.local/share/nvim/site
```

and turn it on for T files in your config:

```lua
vim.api.nvim_create_autocmd("FileType", {
  pattern = "t",
  callback = function() vim.treesitter.start() end,
})
```

## Tests

`cargo test --lib parser::generated_tests` runs bounded generated tests for
strict parsing, editor recovery, and formatting; they also run with the
normal test suite. Two fixed seeds generate 64 programs at expression depth
at most three. They mutate 16 delimiter positions per program, truncate
four programs at every UTF-8 character boundary, and build 512 short
fragment sequences. Literal and nested-module matrices cover Unicode, escapes,
comments, and recovery around incomplete items. Inputs are capped at 8 KiB.
Failures print the seed/case and exact source to reproduce; no external
fuzz runner or new dependencies are needed.

`cargo test --lib check::refine::logic::generated_tests` checks solver
soundness against exhaustive evaluation over 50 assignments for each of
512 generated questions, with two fixed seeds and both small and large
coefficients. Reversed assumptions and atoms at `i128` limits exercise
conservative failure too; an unproved true condition is allowed.
`cargo test --test generated semantics::` checks integer boundary guards,
all 24 declaration orders of programs combining mutation, borrowing,
closures, refinements, and early returns, and paired valid/invalid closure
lifetime cases. Accepted programs run and match independently calculated
output; invalid programs must fail during type checking. These tests also
run in the normal suite, cap source inputs at 4 KiB, and report the exact
question or program on failure.

Each `tests/t/*.t` file is a program with its expectations in comments:

```rust,fragment
out.line(&(1 + 2))?; // expect: 3
// stderr: error: broken pipe
// stdin: a line of input
// error: expected `i64`, found `bool`
// warning: unreachable pattern
```

`// expect:` lines are what it writes to its output, `// stderr:` lines
what it writes where errors go, and `// stdin:` lines its input. With
`// test: name ... ok` or `// test: name ... FAILED: text` lines, one per
test, its `#[test]`s are run too, as `t test` runs them.

Every warning must be expected, and applying the warnings' fixes must not
change what the program does. A program of several files is a directory,
`tests/t/<name>/main.t` with its modules' files, and its comments are read
from all of them. A `tests/t/<name>.mono` file holds what
`t mono` prints for that test; `BLESS=1 cargo test` rewrites them.

Every one of those programs that runs is also compiled by the C backend
and run, and must do exactly what the interpreter does (`tests/compiled.rs`,
which needs a C compiler); those that need no std, again for the
freestanding target, linked with a platform for the test machine; CI does it again with AddressSanitizer and
UndefinedBehaviorSanitizer (`T_LANG_CFLAGS`).

The T code in this README and in `docs/` is tested too (`tests/docs.rs`).
Every ```` ```rust ```` block must parse and be formatted as `t fmt` would,
and one with a `fn main` must run, with the same comments as above. Words
after `rust` say what else a block is; GitHub reads only the first word, so
they don't show:

| Fence | The block is | Checked |
|---|---|---|
| ```` ```rust ```` | items, or a whole program | it runs if it has a `fn main` |
| ```` ```rust,fragment ```` | statements, as in a function body | as the body of a `fn main`, not run |
| ```` ```rust,error ```` | a program shown for its error | it fails with its `// error:`; an empty `main` is added if it has none |
| ```` ```rust,unformatted ```` | laid out badly on purpose | not for formatting |

They combine, as in ```` ```rust,fragment,unformatted ````. Blocks in other
languages, such as ```` ```text ````, aren't checked.

Code in doc comments (`///`) isn't run yet. Doctests are the natural next
step: the code blocks in a doc comment are Markdown like these, and
`tests/docs.rs` already knows how to check one.

## Design constraints

T should be good enough to write an operating system in, so it has to
compile to bare metal: no garbage collector, and no runtime. Every feature
has to fit that:

- **Every value has a size known at compile time.** Generics are
  monomorphized, so there's no boxing and no type information at run time.
- **Allocation is an effect.** `Box::new(x)` and the allocating operations
  of `List`, `String` and `Arena` say `with alloc`. Ownership and
  destructors free their memory: no garbage collector, no reference
  counting. `Box` is the alloc library's,
  `alloc::boxed::Box`, as in Rust's split between `core`, `alloc` and
  `std`. See
  [docs/05-ownership.md](docs/05-ownership.md). An arena,
  `alloc::arena::Arena`, holds many values that are freed together and
  can point to each other (see [docs/23-arenas.md](docs/23-arenas.md)).
- **Closures are values of their own types**, structs of what they borrow
  or own, called through the `Fn` traits, like Rust's: no closure needs the
  heap. The borrow checker sees what each borrows. See
  [docs/06c-closures.md](docs/06c-closures.md). A function returns one as
  `impl Fn(i64) -> i64`, a type its callers know only by what it can do
  (see [docs/06c.1-opaque-types.md](docs/06c.1-opaque-types.md)).
- **Errors are values, not exceptions.** There's no unwinding. A panic
  aborts, and a function's type says if it may: `fn mean(a: i64, b: i64) ->
  i64 with panic`. Allocating is recorded the same way, `with alloc`.
  Non-exported functions, including `main`, infer their effects when no
  `with` is written; `with {}` explicitly promises none. Exported
  functions and trait methods have only the effects their signatures say.
  See [docs/07-effects.md](docs/07-effects.md) and
  [docs/24-visibility.md](docs/24-visibility.md). Arithmetic
  the checker proves can't overflow, from refinement types like `{ d: i64
  | d > 0 }`, can't panic (see
  [docs/08-refinement-types.md](docs/08-refinement-types.md)). A struct's
  fields can have them too, which every value of it keeps (see
  [docs/08.1-field-refinements.md](docs/08.1-field-refinements.md)). And
  they can name *measures*, methods like `len()`, so `s[i]` is proved in
  range and can't panic either (see
  [docs/21-measures.md](docs/21-measures.md)), for arrays too, `[T; N]`,
  whose length is in their type (see [docs/22-arrays.md](docs/22-arrays.md)).
- **Values must be used up.** One whose type isn't `Discard` can't be
  dropped or overwritten: a resource like a file descriptor can't be
  forgotten. See [docs/06a.1-linear-types.md](docs/06a.1-linear-types.md).
  A type that is says how it's thrown away, field by field with
  `#[derive(Discard)]`, or with a `discard` of its own, as a list frees
  its buffer, which can't fail. See
  [docs/20-destructors.md](docs/20-destructors.md).
- **The core library is written in T.** `Option`, `Result`, `Iterator` and
  the rest are checked like any program; all the checker takes on trust is
  its intrinsics, `swap`, `panic`, `least`, `greatest`, a
  slice's few and a string's length, a float's bits, square root and
  nearest values, and the arithmetic operators. See
  [docs/06e-core.md](docs/06e-core.md).
- **Integers say how big they are.** `i8` to `i64`, `u8` to `u64`, `isize`
  and `usize`, and no `int`: an operator gives the number it does in ℤ, or
  panics, and never wraps; `x as u8` is the same number or a panic. What the
  checker proves of `usize` holds on 32- and 64-bit machines alike. See
  [docs/11-integers.md](docs/11-integers.md).
- **Floats are IEEE 754's, the same everywhere.** `f32` and `f64` round
  each operation once, in the interpreter, at compile time and in C alike,
  and never panic; `==` and `<` are IEEE 754's, so floats are neither
  `Eq` nor `Ord`, and `as` gives the same number or panics. They print the
  fewest digits that read back, by code in T. Their math functions, `exp`,
  `ln`, `pow`, `sin` and the rest, are correctly rounded: the float nearest
  the exact value, for every input, so the same on every machine and of
  any correct implementation; and `mul_add` is rounded once, one
  instruction where the machine has one. `a.sum()` and `a.dot(b)` of a
  slice add in lanes, in a fixed order a machine adds side by side, about
  five times as fast as in order and more precise. See
  [docs/101-floats.md](docs/101-floats.md),
  [docs/102-math.md](docs/102-math.md),
  [docs/103-more-math.md](docs/103-more-math.md),
  [docs/106-math-speed.md](docs/106-math-speed.md),
  [docs/107-math-speed-rest.md](docs/107-math-speed-rest.md) and
  [docs/108-sums.md](docs/108-sums.md).
- **Unsafe code is marked, and small.** What the checker can't check, like
  which slots of a raw buffer hold values, is `unsafe`, an effect only an
  `unsafe` block takes away, so the trust is exactly those blocks. The
  `alloc` library builds on `RawBuf<T>`, the one way to get memory for
  many values. See [docs/09-unsafe.md](docs/09-unsafe.md). Its `List<T>`
  is a safe interface over it, which nothing outside can break (see
  [docs/09.1-list.md](docs/09.1-list.md)), and its values are seen as a
  slice, `&[T]` (see [docs/10-slices.md](docs/10-slices.md)).
- **No ambient authority.** A program reads and writes only through the
  streams `main` is given, `fn main(os: Os)`, which no code can make or
  copy: a function that isn't handed one can't do I/O. Writing gives an
  error as a value, `out.line(&x)?`. See
  [docs/19-std-io.md](docs/19-std-io.md).

Within that, the aim is to push the type system as far as it goes, and keep
it sound: well-typed programs don't go wrong, including the ones that
combine features in ways nobody planned for.

## Roadmap

| Step | Feature | Concept | Notes |
|---|---|---|---|
| 1 ✅ | ints, bools, `let`, functions, `if` | simply typed lambda calculus, soundness | [docs/01-stlc.md](docs/01-stlc.md) |
| 2 ✅ | structs, enums, `match` | algebraic data types, exhaustiveness | [docs/02-adts.md](docs/02-adts.md) |
| 3 ✅ | inference, closures, nested `fn`s and types | unification / bidirectional typing | [docs/03-inference.md](docs/03-inference.md) |
| 4 ✅ | generics | rank-1 (prenex) parametric polymorphism, monomorphization | [docs/04-generics.md](docs/04-generics.md) |
| 5 ✅ | ownership, borrowing, pointers | affine types, regions/lifetimes; types that hold themselves through a pointer | [docs/05-ownership.md](docs/05-ownership.md) |
| 5.1 ✅ | `return`, `break`, `continue`, `loop`, labels | the empty type `!`, divergence | [docs/05.1-control-flow.md](docs/05.1-control-flow.md) |
| 6a ✅ | traits, impls, methods, `Eq` and `Copy` | ad-hoc polymorphism, type classes, coherence, termination of resolution; a call's borrows taken after its arguments | [docs/06-traits.md](docs/06-traits.md) |
| 6a.1 ✅ | values must be used up, unless `Discard`; `replace` | linear types, substructural rules (weakening, contraction) | [docs/06a.1-linear-types.md](docs/06a.1-linear-types.md) |
| 6b ✅ | associated types, projections, equality bounds | type-level functions (open type families), normalisation with lifetimes | [docs/06b-associated-types.md](docs/06b-associated-types.md) |
| 6c ✅ | closures as `Fn` traits | closure conversion, a type per closure, capturing by reference | [docs/06c-closures.md](docs/06c-closures.md) |
| 6c.1 ✅ | returning closures, `-> impl Fn(i64) -> i64` | existential (opaque) types, which lifetimes they capture | [docs/06c.1-opaque-types.md](docs/06c.1-opaque-types.md) |
| 6d ✅ | modules: `mod`, `use`, `pub` | namespaces, abstract types (existential types, representation independence), coherence and orphan rules | [docs/06d-modules.md](docs/06d-modules.md) |
| 6d.1 ✅ | modules in files of their own: `mod m;` | a file is the module's braces; one file per module path | [docs/06d.1-files.md](docs/06d.1-files.md) |
| 6e ✅ | a small `core` library: `Option`, `Result`, `Ord`, `Iterator`, `for`, `a..b`, `where` clauses | a library written in T with one trusted intrinsic, a prelude that can't change a program, orphan rules between packages, `for` as a desugaring | [docs/06e-core.md](docs/06e-core.md) |
| 6e.1 ✅ | closures that take a reference of any lifetime; `Iterator::filter` | higher-ranked closure types: a closure's body checked for every lifetime, with placeholders; its result's lifetimes inferred from its body, then checked; signatures equal up to renaming | [docs/06e.1-higher-ranked-closures.md](docs/06e.1-higher-ranked-closures.md) |
| 7 ✅ | `with panic`, `with alloc`: what a call may do, in its type; `panic()`, `unwrap`, `checked_add` | effect systems, effect polymorphism (effects as a kind, least solutions), associated effects; divergence left for a termination checker | [docs/07-effects.md](docs/07-effects.md) |
| 7.1 ✅ | impl parameters a bound decides, `where` on impls; `Map<I, F>` and `Filter<I, P>` | functional dependencies (a parameter as a function of the type), termination of resolution with bounds on projections (strongly connected components of the trait graph) | [docs/07.1-impl-parameters.md](docs/07.1-impl-parameters.md) |
| 8 ✅ | refinement types, `{ d: i64 \| d > 0 }`, on parameters, results and `let`s; arithmetic proved total | refinement types, verification conditions from facts along each path (static single assignment), linear integer arithmetic decided by Fourier–Motzkin with integer rounding: sound, incomplete | [docs/08-refinement-types.md](docs/08-refinement-types.md) |
| 8.1 ✅ | refinements on struct fields, `hi: { h: i64 \| h >= lo }`; facts through field reads | invariants of a type, kept by every value; facts about places (fields, `*`), forgotten where they may change | [docs/08.1-field-refinements.md](docs/08.1-field-refinements.md) |
| 9 ✅ | `unsafe` blocks, `with unsafe`; an `alloc` library with `RawBuf<T>`, a buffer of slots | unsafe code as an effect, discharged only by a block; a small trusted base, and its obligations checked as the program runs (as Miri does) | [docs/09-unsafe.md](docs/09-unsafe.md) |
| 9.1 ✅ | `alloc::list::List<T>`, a dense, resizable array, and iterating it | a safe interface over unsafe code, kept by a type's invariant (representation invariants, as RustBelt's), which privacy, borrows and linearity protect | [docs/09.1-list.md](docs/09.1-list.md) |
| 10 ✅ | slices, `&[T]` and `&mut [T]`; `List::as_slice`, `iter_mut` | a kind of types that are only ever behind a reference, so no `?Sized`; splitting a unique borrow into disjoint ones (`split_at_mut`), so `iter_mut` is safe code | [docs/10-slices.md](docs/10-slices.md) |
| 11 ✅ | integer types `i8`..`u64`, `isize`, `usize`, no `int`; literals inferred, or `255u8`; `x as u8`; `T: Int` | a family of base types, each an interval of ℤ; literals typed by inference with no default; proofs about a size the machine decides, by a symbolic bound; generic code over a closed (sealed) trait | [docs/11-integers.md](docs/11-integers.md) |
| 12 ✅ | bitwise `&`, `\|`, `^`, `!`, shifts `<<` `>>`; `0xFF`, `0b1010`; `wrapping_add` and friends; `T: Signed`, `T: Unsigned` | bitwise operations on two's complement as operations in ℤ (2-adic integers), so the same rule as arithmetic; precedence as a partial order; non-linear operators known to a linear logic by lemmas | [docs/12-bits.md](docs/12-bits.md) |
| 13 ✅ | strings: `str`, `char`, `"text"`, `'a'`, `b"bytes"`, escapes; `chars`, `from_utf8`; `panic("why")` | a type's invariant (UTF-8) kept by what can make and change its values, as a safety invariant unsafe code relies on; a type with a gap in its range, known to a linear logic by a disjunction | [docs/13-strings.md](docs/13-strings.md) |
| 13.1 ✅ | `alloc::string::String`, an owned, growing string: `push`, `push_str`, `pop`, `truncate`, `from_utf8` | an `unsafe` block whose proof rests on safe code: the invariant's reach is the module that can touch the state, which privacy bounds | [docs/13.1-string.md](docs/13.1-string.md) |
| 14 ✅ | each package checked once, against those it depends on: core, then alloc, then the program | separate compilation: whole-program rules (no cycles, no overlap) split into one per package, so a library that checked stays checked, and an error is the newest package's | [docs/14-packages.md](docs/14-packages.md) |
| 15 ✅ | `e?`: what's in an `Ok` or `Some`, or else return early; `core::ops::Try`, `ControlFlow` | early return as a desugaring through a trait; residuals (`Result<!, E>`, `Option<!>`), uninhabited types keeping kinds of failure apart | [docs/15-try.md](docs/15-try.md) |
| 16 ✅ | running out of memory is part of `alloc`, not `panic`: `Box::new`, `List::push`, `String::push` say `with alloc`; `RawBuf::grow(extra)`, `alloc::raw::out_of_memory` | which effect an abort is: `panic` for bugs, `alloc` for resources, and the library's signatures proved without `panic` | [docs/16-out-of-memory.md](docs/16-out-of-memory.md) |
| 17 ✅ | retrospective 1: effect parameters declared `effect e`; `Discard` and `Copy` only derived; `//!` module docs | kinds given by declaration, not spelling; marker traits whose proofs are closed under their own trait, so no cycle can run through them | [docs/17-retrospective-1.md](docs/17-retrospective-1.md) |
| 17.1 ✅ | `Discard`, `Copy`, `Eq`, `Int`, `Fn`… are core's `#[intrinsic]` traits, in the prelude; `Box` is `alloc::boxed::Box`; `<` is `Ord`'s, for any ordered type | the checker knows items by symbol, never by name; operators as trait methods, with the machine's `<` on integers the only one the refinement logic reads | [docs/17.1-library-items.md](docs/17.1-library-items.md) |
| 18 ✅ | `core::fmt`: `Write`, a sink of text, and `Display`, for integers, `bool`, `char`, strings and a program's own types; `w.put(&x)?`, `String::of(&x)` | effects bounded by an argument's: formatting does only what its sink does, so into a pure sink it's total; numbers in decimal proved not to panic, at every integer type; each sink's errors a type of its own | [docs/18-fmt.md](docs/18-fmt.md) |
| 19 ✅ | `std`: `fn main(os: Os)`, `out.line(&x)?`, `stdin.read_line(&mut line)?`, `main` giving back `Result<(), E>`; the `print` built-ins are gone | capabilities: what a function can do to the world is what it's handed, values no code can forge or copy (uniqueness, as Clean's world), not an effect; errors as values meeting linear types | [docs/19-std-io.md](docs/19-std-io.md) |
| 20 ✅ | destructors: `impl Discard for T { fn discard(self) { .. } }`, called wherever a value is dropped; `List` and `String` are `Discard`, so `?` works while one is alive; `x.discard()` | weakening as a map `A ⊸ 1`, inserted only where it's total; a drop as a use of what's borrowed (drop check); only a type's module may skip its destructor | [docs/20-destructors.md](docs/20-destructors.md) |
| 21 ✅ | measures: `#[measure] fn len(&self) -> usize`, named in refinements, `i: { i: usize \| i < s.len() }`; refinements of any type; `s[i]`, `l[i] = v`, proved in range | measures as functions of a value, uninterpreted outside their module (abstract functions); equality with uninterpreted functions by object identity; a `&mut`'s place forgotten where it's lent, as the borrow checker says no one reads it meanwhile | [docs/21-measures.md](docs/21-measures.md) |
| 22 ✅ | arrays: `[T; N]`, inline; `[a, b, c]`, `[v; n]`, `let [a, b] = arr;`, `a[i]` proved from `N`; `const N: usize` parameters on functions, structs and impls, a `usize` in bodies and refinements; `core::array::from_fn` | type-level naturals as a kind of type parameter, equal only syntactically, so unification stays first-order; a value's length from its type, a constant of the logic or one variable per const parameter | [docs/22-arrays.md](docs/22-arrays.md) |
| 23 ✅ | arenas: `alloc::arena::Arena<T>`, `a.alloc(v)` handing out `&mut T`s that live as long as the arena, so its values can point to each other; dropped all at once; a design note on allocators as values | region-based memory, the regions being lifetimes; fresh `&mut`s from a `&`, so invariance as a `Cell`'s; the drop check looking into an intrinsic type's arguments, Rust's `#[may_dangle]` decided by what a `discard` can reach | [docs/23-arenas.md](docs/23-arenas.md) |
| 24 ✅ | visibility and effect inference: `pub` is seen in the package, `export` by other packages (the interface, reachable from the root); a function that isn't exported and says no `with` has its body's effects, `with {}` says none | two boundaries, module and package, so three levels; effects as the least fixed point over the call graph's strongly connected components, checked callees first; what waits for a recursive group checked at the least solution | [docs/24-visibility.md](docs/24-visibility.md) |
| 25 ✅ | type aliases: `type Nodes<'a> = Arena<Expr<'a>>;`, with lifetime, type and const parameters, at the top of a module or in a block; `pub` and `export` as for any item | transparent synonyms, expanded where types are resolved, so every check sees the program written out; hygienic, names resolved at the alias; acyclic, closed and bound-free, so an alias means one thing, a function of its arguments | [docs/25-type-aliases.md](docs/25-type-aliases.md) |
| 26 ✅ | packages: a `t.toml` beside `main.t` or `lib.t` lists `[dependencies]` by path; a library starts in `lib.t` and checks on its own, with no `main`; the name a dependent gives a package starts its paths | separate compilation with packages someone else wrote: each read once per program, by directory, so a type is one type everywhere; checked in an order where each comes after what it depends on, and, for now, a chain, the shape in which a package checks the same alone as in any program | [docs/26-packages.md](docs/26-packages.md) |
| 27 ✅ | git dependencies: `name = { git = "url", rev = "<full hash>" }` in a `t.toml`, fetched once by `git` into a cache (`$T_LANG_CACHE`, or the system's, in `t-lang`) and shown as `<name@rev>` | content addressing as identity: a full commit hash pins a package's files, so the manifest is its own lock; fetching runs no code (no hooks, no `ext::`, no links out of a checkout), one commit is one package, and two revs of one repository are an error, for now | [docs/27-git-dependencies.md](docs/27-git-dependencies.md) |
| 28 ✅ | `if let`, `else if let`, `while let` and `let .. else`, whose `else` must leave the block; facts about `%` by any divisor: `h % n < n` for `n > 0` | desugaring as the whole semantics: each is the `match` it means, its left-out arm the variants the pattern misses, taken apart so linear values are used up; "must leave" as the type `!`; truncated remainder's bounds, linear and true at every width | [docs/28-if-let.md](docs/28-if-let.md) |
| 29 ✅ | closed and sealed traits: an impl's bound on what isn't part of its type only of `Discard`, `Copy`, `Fn*` or the integer traits; `sealed trait`, implemented only by its package; one `impl<T: Int>` beside others; `core::num::wrap`; packages that don't know each other in one program | locality: every rule decided by a package and its dependencies, so adding a dependency never breaks a program; Paterson conditions extended by proof-closed traits; polymorphic recursion over dictionaries, edges from where a proof picks an impl; negative reasoning from a closed world, one unification deep | [docs/29-closed-and-sealed-traits.md](docs/29-closed-and-sealed-traits.md) |
| 30 ✅ | postconditions: `ensures`, `old(..)`, on what a call leaves behind a `&mut` that can't outlive it; a field a refinement is about lent to such a call, its refinement proved again after; `List`'s `len <= cap()` as a refinement, `push` without its overflow check; `RawBuf`'s bounds as refinements | call-scoped borrows read off lifetimes; invariants broken only while no one can look (no unwinding); prophecies (RustHorn) for intrinsics; why writing through a `&` needs invariance (`Cell`) | [docs/30-postconditions.md](docs/30-postconditions.md) |
| 31 ✅ | tests: `#[test]` functions, each run by `t test` as a program of its own, with no `Os`; `#[test(panics)]`; `assert`, `assert_eq`, `assert_ne` in the prelude, through `panic_with` and a sink that can't fail or allocate; a panic in the built-in libraries shown at the caller; `--deny-warnings` | a test as a program: isolation from no I/O and no globals, not from catching panics; one meaning, no `cfg`; caller location without `#[track_caller]` | [docs/31-tests.md](docs/31-tests.md) |
| 32 ✅ | one MIR: the borrow checker's MIR gets what running needs (constants, operators' nodes, aggregates, match patterns, refinements, `unsafe` spans) and is kept; mono copies MIR; the interpreter runs it; the AST interpreter and `lift`'s body rewriting gone; `t mono` prints MIR | borrow checking the code that runs, not a second lowering that must agree; monomorphisation changes no control flow; generic meaning wins by construction | [docs/32-mir.md](docs/32-mir.md) |
| 32.1 ✅ | drop elaboration: move paths and an init dataflow on the generic MIR after borrow checking; `drop`s where values are definitely there, drop flags where it depends on the path, open drops of what's left; drop and `==` glue as MIR functions from mono; `from_fn` and closure calls no longer drop behind the scenes | flags track exactly what's there, so elaborated drops are the old dynamic ones, in the same order, checked by the interpreter as it runs; decisions only from moves, so the same in every copy | [docs/32.1-drops.md](docs/32.1-drops.md) |
| 33 ✅ | C backend: `t build` compiles, through one C11 file and `$CC`, for 64-bit Linux and macOS; the MIR translated a statement at a time, with a small runtime; panics shown as the interpreter shows them; every program of the tests and docs run both ways and compared, and again under sanitizers | one semantics, translated not reimplemented; C without undefined behaviour by construction (checked arithmetic in wider types, defined shifts, no punning, zeroed locals); proofs never trusted with more than a wrong number; differential testing | [docs/33-c-backend.md](docs/33-c-backend.md) |
| 34 ✅ | `#[blame_caller]`: an abort directly in a function's body, a panic or running out of memory, is shown where it was called, and further out through callers that say it too; a function used as a value is blamed where it became one; core, alloc and std say it, with no privilege of their own; in C a hidden site parameter, no global | blame assignment as a local, opt-in property of a function, not of the package it's in; diagnostics that change no meaning, computed the same way by both backends | [docs/34-blame-caller.md](docs/34-blame-caller.md) |
| 35 ✅ | built-in libraries in the manifest: a `t.toml` lists the libraries a package uses, `libraries = ["alloc", "std"]`, beside core, which every package has; no `t.toml`, all three; an unused entry is a warning | what a package can name as a local, static fact: listing a library only makes erroring paths resolve, and by the orphan rule a program reaches only the libraries some package of it lists, which a target will check | [docs/35-libraries.md](docs/35-libraries.md) |
| 36 ✅ | const items: `const SIZE: usize = 4;`, worked out while compiling by the interpreter, on a 32-bit and a 64-bit machine; plain data; usable as values, lengths and in refinements | a const's initializer may only panic, so the interpreter computes what the program would, and both widths agreeing keeps checking independent of the machine; as a length a const is equal only to itself | [docs/36-consts.md](docs/36-consts.md) |
| 37 ✅ | cells: `core::cell::Cell<T>`, a value changed through a `&`, by `get`/`set`/`replace`; invariant; consts must be frozen (no `Cell` in them) | nothing points into a cell and the logic never reads one, so every `&T` still sees a value that doesn't change, and measures stay functions of values; invariance keeps what's put in living long enough | [docs/37-cell.md](docs/37-cell.md) |
| 38 ✅ | statics, `static COUNT: Atomic<u32> = Atomic::new(0);`, used `with global`; `core::sync::Atomic<T>`, sequentially consistent; `Send` and `Sync`, derived like `Copy` | shared state as a type property (`Sync`) and an effect (`global`); marker traits by structure, but only where derived, never auto traits; a static as a place behind a `&'static`, so the borrow checker keeps it shared | [docs/38-statics.md](docs/38-statics.md) |
| 39 ✅ | the freestanding target: `t build --target freestanding` makes an object with `t_main` for a machine with no C library, needing only five platform functions (write, halt, alloc, realloc, free); a target provides libraries (no std there); the runtime split into a libc-free core and a hosted layer; statics in the program's data | hosted and freestanding C (C11 §4); one runtime over a small platform interface, so the hosted corpus tests what runs on bare metal; what a program may use as a property of its packages, what's there as a property of the build | [docs/39-freestanding.md](docs/39-freestanding.md) |
| 40 ✅ | `extern fn`: imports, `extern fn putchar(c: i32) -> i32;`, whose calls are `unsafe`, and exports, T functions C calls by name; only integers, `bool`, `()` and `!` cross, only in programs; `core::volatile::Volatile<T>` for devices' registers, `unsafe` to place, safe to read and write; the platform's `t_platform_write` (now a byte at a time) and `t_platform_halt` written in T | a foreign function as an obligation of the `unsafe` code that calls it; an export as a T function whose callers prove nothing; only types every bit pattern of which is a value cross; a device register as a cell the machine changes; C names as a whole-program resource, so only programs own them | [docs/40-extern.md](docs/40-extern.md) |
| 41 ✅ | threads: `os.threads.spawn(\|\| ..)` gives a `JoinHandle<'a, R>` that must be joined, so a thread may borrow what outlives the handle; `core::sync::Mutex<T>`, `lock(\|x\| ..)` lends what's in it to one thread at a time, spinning, usable in statics and freestanding; `unsafe impl<T: Send> Sync for Mutex<T> {}`, a promise of `Send`/`Sync` against the fields, only by the type's package; `Cell::as_mut`, unsafe | scoped threads as linear values (sound without `forget` or `Rc`); the right to start threads as a capability; a thread's effects as its starter's; `Send`/`Sync` as promises about a type's invariant, local to its package; a deterministic interleaving interpreter for data-race-free programs | [docs/41-threads.md](docs/41-threads.md) |
| 42 ✅ | string patterns, `"help" \| "h" => ..` on `&str`, needing a `_`, telling the checker the string's `len()` in their arm; a `for` keeps its head's temporaries (`for w in CONST.iter()`, `for x in f().iter()`) for the loop; `use a::{self, B}`; `assert(ok)` ensures `ok` | a pattern as a test of bytes, not a call; facts a match implies kept apart from facts equivalent to it, so a failed match never assumes their negation; `for` as Rust's `match` rewrite, so no new borrow rule | [docs/42-patterns-and-loops.md](docs/42-patterns-and-loops.md) |
| 43 | text and lists in the libraries: `str::split`/`split_whitespace`/`lines`/`trim`/`find`/`strip_prefix` and the like over a sealed `Pattern` (`char` or `&str`), the `Parse` trait and `s.parse::<u8>()`, `char::to_digit`/`is_whitespace`, `Eq`/`Ord`/`first`/`contains` for `List`, `Option<&T>::copied`; an impl knows its own associated types | all safe, total T, no new intrinsic; pieces borrow the string, never the pattern; Rust's rules for `split` and `parse` | [docs/43-text-and-lists.md](docs/43-text-and-lists.md) |
| 43.1 | `core::fmt::Debug` and `#[derive(Debug)]` (Rust's `{:?}`), format strings `f"x = {x}, p = {p.y:?}"` as values that are `Display`, `assert_eq`/`assert_ne` on `Eq + Debug`; derive names are always core's | a format string means calls of three core functions, checked as T: holes are places, borrowed; a derived `fmt` is glue that does only what its sink does | [docs/43.1-formatting.md](docs/43.1-formatting.md) |
| 44 | `t main.t` and `t test` compile through C by default (`--interp` for the interpreter), a panic exits 101; a format string's hole holds any expression; `#[warn(..)]` and `#![allow(..)]`/`#![warn(..)]` at the top of a module, and off-by-default lints `format_hole_expressions`, `format_hole_effects` | compiled and interpreted runs and tests agree (differential tests); a hole is an ordinary argument `&e`; lints never change meaning | [docs/44-runs-and-holes.md](docs/44-runs-and-holes.md) |
| 45 | Variants by their names: in a pattern a name that starts with an uppercase letter is a path, never a variable; `use Shape::{Dot, Empty}`; the prelude brings in `Some`, `None`, `Ok`, `Err`; no variable starts uppercase, no variant lowercase | resolving rewrites a bare variant into the qualified form (nothing after it changes); no capture (no variable is uppercase); no silent binding (an uppercase pattern name must resolve) | [docs/45-variants.md](docs/45-variants.md) |
| 46 | One cell primitive `core::cell::Unsafe<T>` (`as_mut`/`as_ref` unsafe, `get_mut` safe); `Cell`, `Atomic`, `Mutex`, `Volatile`, `Arena` are structs over it, and so can a library's own cell be; `Cell::as_mut` removed; intrinsics named once (`Intrinsic` enum) and matched exhaustively by both backends | invariance, frozenness and not being `Sync` follow from fields (one lemma, U2–U4, replaces K2/Y7/V/R3); each cell's safe API keeps its `unsafe` obligations (U5) | [docs/46-unsafe-cell.md](docs/46-unsafe-cell.md) |
| 47 | Bytes, arguments, environment: `core::io::{Read, Write}` with one `Error` (kinds + OS code), `Bytes` and `List<u8>` in memory, generic `alloc::io::read_line`; `Stdin`/`Stdout`/`Stderr` on them, `is_terminal`, `flush`; `os.args`, `os.env` (`Copy`, `&'static str`); `t run f.t ARGS` | arguments and environment are immutable UTF-8 for the whole run, checked before `main` (A1); `read_line` reads one line and no more from any `Read` (R1); still no ambient authority (C1) | [docs/47-io.md](docs/47-io.md) |
| 48 | Files: `os.fs: Fs` (not `Copy`, `&self`, `Sync`); whole-file `read`, `read_to_string`, `write`, `append`, `remove`, one `Result` each; `fs.open` gives a `ReadFile`, a buffered `Read` like `Stdin` (`read_line`, `read_to_end`, `read_to_string`), closed when dropped; no streaming writes yet | no forged files (F1); each file closed once and never used after (F2), checked by the interpreter's leak oracle; a buffer reached by one thread at a time (F3); writing whole until a linear `WriteFile` is needed | [docs/48-files.md](docs/48-files.md) |
| 49 | Time, entropy, the terminal: `core::time::Duration` (one `u64` of nanoseconds, units bounded by refinements); `os.clock: Clock` (`Copy`): monotonic `now() -> Instant`, `sleep_until(deadline)` (no relative sleep), `unix_time()`; `os.entropy: Entropy` (`Copy`): `fill`, `u64`, each a `Result`; `stdin.raw()` gives a `Raw` guard (keys as pressed, no echo, Ctrl-C a key) with `wait(deadline)`; `stdout.size()` | determinism: every source of nondeterminism is a value from the `Os` (T1); `Copy` sound for what only tells (T2); one raw mode at a time, by `&mut Stdin` (T3); the terminal put back on drop, panic and catchable signals, tested on a pseudo-terminal (T4); instants only grow (T5) | [docs/49-time-entropy-terminal.md](docs/49-time-entropy-terminal.md) |
| 50 | Packages in a repository's subdirectory: `{ git, rev, subdirectory = "hashmap" }`; packages from one repository share its checkout and depend on each other by `path`; checkouts shown as `<repo@rev>` | a subdirectory is inside the checkout by its spelling (names, no `.`/`..`/`\`/`:`), links checked besides (S2); identity is still the directory (S1); one version per repository | [docs/50-git-subdirectories.md](docs/50-git-subdirectories.md) |
| 51 | Products of two unknowns in refinements: `w * h` is a value of the logic, so `cells.len() == width * height` can be a field's refinement and `cells[y * width + x]` is proved in range; division by an unknown gives `q * b` within one `b` of `a`; `checked_mul` written in T (one intrinsic fewer); `List::filled`, `replace`, `set` | lemmas are theorems of ℤ (monotonicity by a bound and a proved sign, squares nonnegative), from each case's comparisons, two levels deep, at most 64 and 3 sign splits: sound, incomplete, terminating; division facts only where the signs are proved | [docs/51-products.md](docs/51-products.md) |
| 52 | Loop frames: a measure of a place a loop only lends to calls that ensure it unchanged stays known at the loop's head (`n == l.len()` across `l.set(i, v)`) | each call's postcondition proved to keep the measure for new values of its other arguments; induction over iterations, the place stable and changed only at such calls | [docs/52-loop-frames.md](docs/52-loop-frames.md) |
| 53 | Refinements in enums' type arguments: `Option<{ d: u8 \| d < 10 }>`, at any depth, in every place a refinement can be; enums' values in the logic (variant and fields); an impl's method of a trait can refine its result and `ensure` more, for calls known to be of that impl; `Range` of integers with `start`/`end` measures, so `for i in 0..s.len()` proves `s[i]`; fixes a hole (since 0.43.0) where a call by path, `List::push(&mut l, x)`, learned its postconditions of the value before the call | a refinement of a type argument is about the variants' whole fields, assumed only under the condition that the value is that variant; an impl found by `select` on a type with no parameters is the one monomorphisation runs (coherence) | [docs/53-refined-type-arguments.md](docs/53-refined-type-arguments.md) |
| 54 | Loop invariants: `while lo < hi invariant lo <= hi && hi <= a.len() { .. }`, also on `loop`, `for` and `while let`, so a binary search proves its indexes; a loop's exits (its condition false, each `break`) are joined after it as branches are, so `break v` values and what held at each `break` are known | Hoare's rule: proved as the loop starts and wherever it goes round again, assumed at the head of what the loop changes; an invariant is never compiled, but the borrow checker sees what it names read at the head and the interpreter checks it there | [docs/54-loop-invariants.md](docs/54-loop-invariants.md) |
| 55 | Free theorems: a generic function's type parameter bounded only by markers, on enum ways in its signature, gives back one of the values of it it was given, so refinements go through `unwrap`, `expect`, `unwrap_or`, `ok`, `ok_or` and functions of the program's own, `?` keeps them both ways, and a function with a refined result can use `?`; `checked_add`/`sub`/`mul`/`neg`/`abs` say what they give; `Option::ok_or` | Reynolds' abstraction theorem: nothing in T makes a value of a type it knows nothing of (no type case, transmute or specialisation; intrinsics only move what they're given), so each result part is an argument's part that's there; the interpreter checks it at every call | [docs/55-free-theorems.md](docs/55-free-theorems.md) |
| 56 | Field paths in predicates (`p.x`, `s.head.len()`), seen as far as the signature; `s.slice(a..b)` and `slice_mut` proved in range; `split_at`, `str::get`, `trim`, `strip_prefix` say how long what they give is; off-by-default lint `implicit_panics`; `use Enum::{self, A}`; a trait method's receiver of unknown type arguments decided by the only impl that could be its | a field is a function of the value, read through `&` as it can't change, through `&mut` only where a measure could be; callers' proofs never name fields they can't see; `split_at` safe T over a total intrinsic, so the trusted code stays as big; equal values have equal measures; every impl for a head is in its trait's or type's package, so the only one stays the only one | [docs/56-field-paths-and-slices.md](docs/56-field-paths-and-slices.md) |
| 57 | Unsized parameters: `unsized D` stands for any type, `str` and slices too, only ever behind a reference or as another `unsized` parameter's argument; `out.line("hello")`; one `Display`/`Debug`/`Ord` impl for `&T` in `core`; impls for possibly unsized types stay the libraries' | kinds ★ ⊆ ★?, checked where types are written; a sized parameter never stands for, nor an impl's matches, an unsized type; the kind is part of the parameter's type, so every check that kept `str` out of values covers it; every MIR value checked to have a size after inference; `&mut str` has no values | [docs/57-unsized-parameters.md](docs/57-unsized-parameters.md) |
| 58 | Tuples: `(A, B)`, `(a, b)`, `t.0`, `(x, y)` patterns, structural equality, every derivable trait element-wise; `#[derive(Ord)]`; closure parameters as patterns; `enumerate` and `zip`; core's pair structs become tuples; writes to parts of refined locals checked | a tuple is a struct core never wrote, its fields exported, deriving everything, so every struct lemma holds of it; one struct per arity, so equal arities and arguments make equal types; a derived `Ord` needs `Eq`; a refined local's refinement re-proved after any write to a part, no part lent `&mut` | [docs/58-tuples.md](docs/58-tuples.md) |
| 59 | Lends past the call: a method whose result can only write values of free type parameters (`&mut T`, `&mut [T]`, `Option<&mut T>`, `IterMut<T>`) can ensure measures free in them, so `l[0] = 3; l[1] = 4;`, `get_mut`, `iter_mut` keep `l.len()`, and refined fields can be lent so; `l[i].push(x)` uses `index_mut`; measures can say which variant (`is_some`), so `pop` says when it's `Some`; `swap` takes proved indices | by parametricity, a generic function hands out `&mut X` only to places of type `X`, and a measure free in `X` can't see them, so what's ensured at return holds when the borrow ends, the caller's next read; a lent field's new value is assumed nothing of until its struct's refinements are proved again (a hole since 0.43.0) | [docs/59-lends.md](docs/59-lends.md) |
| 60 | Refinements in any type argument: `List<{ t: usize \| t < n }>`, tuples' elements, references, boxes, slices, arrays; a call's type parameters are what its arguments have; consumer bounds (`Ord`, `Eq`, `Debug`) and impls generic in all their type's arguments keep refinements; `max`/`min` are functions; a field's type argument's refinement can name the field itself; closures count on the call's other arguments | by parametricity (Reynolds, as a logical predicate), generic code can only keep and give back the values of a type parameter it's given; borrowck's variances make `&mut` and `Cell` exact; each value's objects and each place carry what's said of their positions, checked at every write; a write through a box gives what it's in a new value (a hole before 0.76.0) | [docs/60-refined-type-arguments.md](docs/60-refined-type-arguments.md) |
| 61 | Proofs that don't blow up: the solver says each fact once, folds constant atoms, skips the cases of a split a refutation doesn't use (backjumping), and leaves out a constraint whose numbers don't fit rather than giving up; carried refinements are flattened; work counted in tests, not timed. A reference a pattern takes out of an enum keeps what it points to's refinement; `None` and empty lists have every refinement of their values, through joins; what a refined `&mut` points to, and a refined `let`, can be lent straight to a call-scoped `&mut` and are proved again after; `Iterator::skip`, `saturating_add`/`saturating_sub` | each case carries the splits it depends on, and a refutation that doesn't depend on the last refutes all its cases (Horrocks' dependency-directed backtracking); Fourier–Motzkin with constraints left out refutes only what's refuted; what's said of a value is a conjunction, flattened by associativity and idempotence; a place lent straight to a call-scoped `&mut` can't be read until the call returns, so its refinement is proved then, of what the call ensures, before anything assumes it (step 30's argument) | [docs/61-proof-search.md](docs/61-proof-search.md) |
| 62 | What t-chess found: the solver splits the goal's negation first and then the facts nearest it, so disjunctions a proof doesn't need aren't split; tuple and struct patterns say which variants their parts are; every failed proof is reported, each assumed after; `<` of `char`s is a comparison of their numbers; `t fmt` breaks long `use` lists; `DoubleEndedIterator`, `rev`, `any`, `all`, slices' `copied`, `to_ascii_uppercase`/`lowercase`. A `&mut` match ergonomics binds to a variant's field, an array's element or in an or-pattern, where the value is refined, is refused (a hole since 0.76.0) | the order of splits changes which cases are looked at first, never which there are; a tuple or struct matches exactly when each part does, and an unknown part makes the whole unknown, as the arms after assume its negation; a write through a `&mut` must keep what's declared where it writes, and a variant's field has no place to check it at; core's `Ord` for `char` compares `c as u32`, and only core can implement it | [docs/62-t-chess-findings.md](docs/62-t-chess-findings.md) |
| 63 | What's declared behind every reference (retrospective 6): a reference to an element of a list or an array, a field of one, or what any reference a call gave points to, says what's declared there, so what's written through it, however it's kept or passed on, is checked; a temporary is an anonymous `let`; a type parameter given an `IterMut` whole, or bound to items it could make, can't write past what's declared; iterator adapters carry what a type argument says of their items through their associated `Item`, and writes through them are checked; a closure or function given where the callee passes a `&mut` to what's refined must be a closure written in the call that it doesn't keep. Closes holes since 0.76.0 (and one since 0.43.0) | every way a reference is made says what's declared behind it, with no case left to say nothing; `&mut T`, `IterMut<T>` and `Cell<T>` are invariant in `T`; a projection of a refined type is the impl's associated type of what's at its parameters' positions, whose values come only from what the impl's methods are given (parametricity) unless a bound can make them; a closure returns only references it was given | [docs/63-what-is-declared.md](docs/63-what-is-declared.md) |
| 64 | Types, borrows, then proofs and effects: each function's closures, trait obligations and borrow checker (which builds its MIR) run before its refinements and effects, with effect variables in the MIR's types and closures' signatures until they're settled, so a refinement checker on MIR can run where the AST walk does; a derived `Discard`/`Copy`/`Send`/`Sync` takes its type's equality bounds (`F: Fn() -> i64`) for granted. No program is accepted or refused that wasn't; one with several errors may get a borrow error first | nothing before effects reads them: borrow checking relates no effect sets, closures' captures and kinds are of bodies and `Discard`, and markers' proofs need only the same marker (lemma D1, now with the type's equality bounds implied by well-formedness); filling in the settled effects is idempotent, so the same MIR runs | [docs/64-phase-order.md](docs/64-phase-order.md) |
| 65 | Refinements on MIR, beside the walk over the AST: the same rules over the MIR the borrow checker built, its blocks in reverse postorder, joined where paths meet as branches are, loops at their heads and along their back edges, a `&mut` given straight to a call lent to the call, temporaries as values; `T_LANG_REFINE=mir` or `compare`. The same errors, proofs and consts' values on every program in the tests, the libraries and the programs using `t` | each MIR construct is checked by the function the AST's walk uses for what it was lowered from, so the rules are the same rules; a block's facts hold on every path to it, by induction along reverse postorder, where a join keeps the facts all paths share and that one of them was taken (the AST's `join`); the walk over the AST still decides | [docs/65-refinements-on-mir.md](docs/65-refinements-on-mir.md) |
| 66 | One walk: the refinement checker on MIR is the only one; the walk over the AST, `T_LANG_REFINE` and the comparison are gone. A `&mut` a pattern binds into a variant's field, an array's element or an or-pattern's alternatives is a `&mut` of that place, so what's written through it is checked instead of the binding being refused. Closes a hole since 0.76.0: a field written in a value whose refinement is about the whole of it, somewhere only a type argument reaches (a tuple's element, a list's, an array's, a box's value, a `&mut`'s pointee), wasn't checked against it, nor was a `&mut` of such a field refused | a write through a pattern's `&mut` changes only its place and the values it's in: what's declared below it, the reference says; above a variant's field, a refinement sees only which variant it is (measures); between, a refinement of the whole refuses the binding (lemma V1); a field write checks each value it's in up to a reference, as it will be, the old value with the part replaced (lemma V2) | [docs/66-one-walk.md](docs/66-one-walk.md) |
| 67 | Refinement aliases and variants' fields: `type Square = { s: u8 \| s < 64 };`, `List<Square>`, `type Below<const N: usize> = { i: usize \| i < N };`, each use the refinement written out there, its predicates naming only what's where the alias is declared, checked there; a refinement in an alias's argument goes where its parameter is (it went by where it was written); a variant's field refined, naming the fields before it by their binders (`Utf8({ left: u8 \| left <= 3 }, { c: u32 \| .. left .. })`); a `&mut` to a struct's or variant's field refined alone says its refinement | a use is the program with the alias written out by hand: same predicates, positions, names (lemma A5); every value of an enum has its variant's fields' refinements, as making one proves them and only a `&mut` the reference says it through, or none, reaches a field (lemma E3); a field refined alone is a declared place (lemma F3) | [docs/67-refinement-aliases.md](docs/67-refinement-aliases.md) |
| 68 | Abstraction points, failing closed: six ways to break a refinement or aliasing that were accepted are refused. A `&` anywhere on a place's path makes it read-only (`**a` of `a: &&mut T` was writable, a use-after-free through two `&`s to one `&mut List`); a consumer bound changes what's where its instantiation is invariant (an impl for a `&mut` writes, for a `Cell` sets); an opaque result is checked as given to code generic in it with its bounds; a `&` binding to a `Cell` says what's declared there; places of one type parameter in a struct, variant or array agree; a drop running a `discard` not parametric in what it holds is a call of it. Where the checker can't tell what's declared, it refuses. Generated products of positions, traits and abstraction points (25 of 62 broke a refinement on 0.81.0) | what a `&` reaches is shared (lemma B1); consumers make no values but change what's invariant (A5, restated); one type in two places is what both declare (A8); a drop is a call given the value (A9); the rest of the program is code generic in an opaque result (A10); every declaration is found, or the check refuses (F1, F2) | [docs/68-fail-closed.md](docs/68-fail-closed.md) |
| 68.1 | What an associated effect may be: `I: Iterator<Item = u64, e = {}>`, `e = panic`, `e = {alloc, panic}`, in functions' bounds and opaque results' (`-> impl Iterator<Item = &'a u64, e = {}>`), so a caller of an opaque iterator can say its effects in its `with`; an upper bound, as every effect bound is; impls' bounds on them refused; refinements in opaque bindings deferred | every use shows the bound holds (lemma E1); inside, `I::e` is only itself, replaced by its bound only in the smaller side of a within (E2); an opaque type's the same, outside (E3) | [docs/68.1-effect-bindings.md](docs/68.1-effect-bindings.md) |
| 69 | What a loan forgets: a closure's capture and a pattern's `&mut` binding forget the place where they're made, as an explicit `&mut` does, rather than making it unknown everywhere in the function; what was read before and what's assigned after are known. A loan of a variant's field or an array's element forgets the place it's in. A closure's capture keeps the measures its body's calls keep (closure frames), so t-libs's map can say `grow` keeps `len()` | loans are the only other change (lemma S1); forgetting where a loan starts is forgetting where it ends, by non-lexical lifetimes (S2); a closure's runs start from what its captures say (S3); a part the walk can't name is in one it can (S4); a closure keeps its frame, by induction on its runs (F2) | [docs/69-loans.md](docs/69-loans.md) |
| 70 | An impl's bounds are its trait's: an impl's method could say more than its trait's of an equality (`I: Iterator<Item = u8>`, since 0.7.0), a closure's effects (`F: FnMut() -> u8 with {}`, since 0.8.0) or an associated effect (`e = {}`, since 0.83.0), and a call through the trait never showed it: `char`s read as `u8`s, a panic in a `with {}` method (retrospective 8). Each part of the two signatures is compared, taken apart whole; a const parameter in a type parameter's place is refused as that; the match's pinned scrutinee, thought redundant in step 69, is needed and tested. Generated products of bound kinds, positions and arguments (3 of 64 broke on 0.84.0) | a call through a trait shows only the trait's bounds hold, so the impl's must follow from them (lemma I1); each parameter is given an argument of its kind (I2) | [docs/70-bounds-in-impls.md](docs/70-bounds-in-impls.md) |
| 71 | What t-metal found: an `extern fn` in a module is C's by its own name, not its path (its C didn't compile); a program that writes the platform's `t_platform_write`/`t_platform_halt` is checked and tested the same for either target, and only running or building it for the hosted one fails; an export, which an interrupt may call in the middle of an allocation, can't allocate; `\x00`–`\x7F` in strings and characters; the docs' blocks of items checked | the backend's symbols are the names the checker proved unique (lemma N1); checking depends on the target only through its libraries (T1); an export never enters the allocator, as its effects bound what it does and it owns nothing on the heap to free (E2); an ASCII byte is a whole UTF-8 character (X1) | [docs/71-t-metal-findings.md](docs/71-t-metal-findings.md) |
| 72 | Dividing by a constant: a predicate, a loop invariant and a measure's body can use `/` and `%` by a constant other than 0 (`while shift > 0 invariant shift % 4 == 0`), meaning what they mean in a body, rounding towards zero, by either sign; a quotient is a variable defined by a law, one for each sum and divisor, the same in a body and a predicate, so a body's `n % 2 == 0` now proves a precondition's `v % 2 == 0` | exactly one integer satisfies the law (lemma Q1); a law of a new variable is a conservative extension, so it holds on every path and one variable per quotient is sound (Q2); T's `/`, `%`, the logic's and the interpreter's agree (Q3); predicates stay total (Q4) | [docs/72-division.md](docs/72-division.md) |
| 73 | `for` over collections: `IntoIterator` with a blanket impl for iterators, `for x in &l / &mut l / l` over lists, slices and arrays; negative reasoning, impls apart where one needs what no impl could give, only about the package's own goals; blanket impls at type parameters, projections and opaque types where their bounds hold; references the orphan rule looks through; `&[T; N]` as `&[T]`; `{x:x}` and `{x:08x}`; `\` line continuation; a hole since 0.42.0 fixed (an opaque type's projection through a ruled-out blanket impl) | refuted is false in every program (N1) and at every instance (N2), and no dependency can change it (N3); orphan locality through references (O'); a blanket impl at a parameter is the one monomorphisation finds (R1), a bound in scope first loses nothing (R2); a `for` over an iterator goes through it (F1); a coercion is the call a program could write (C1) | [docs/73-for-over-collections.md](docs/73-for-over-collections.md) |
| 74 | What a generic call gives back: a place lent `&mut` keeps its own refinement (`swap`, `replace`, a `set` of two `{ v: u32 \| v > 0 }`s, a struct's fields that name each other); a closure written in a call gives back what its body knows where it returns, through a generic `R` (`Mutex::lock`, `join`, `unwrap_or_else`), of new values for what each run made; two holes since 0.84.0 fixed (a closure's body saw what it captured by value as it was made though it changed it, or as it was after the call's later arguments); `_` parameters | a place's own refinement is a case of the instantiation (A3 at `[]`); the walk of a closure's body is of every run (S3, restated); a summary holds of each run, of the values it made (C1); a generic call gives back an argument's values or a closure's (C2) | [docs/74-refined-instantiation.md](docs/74-refined-instantiation.md) |
| 75 | Waiting and copying: `core::sync::spin()` public, `os.threads.available()` (`{ n: usize \| n >= 1 }`), a spinning `core::sync::Barrier` in safe T (`wait` true for the last to come), `copy_from_slice`, `List::extend_from_slice` and `List::from_slice` of `Copy` values as one copy of memory, over an unsafe `RawBuf::copy_in`; `slice::empty()` of length 0 | `spin` means nothing (its effect is the machine's); only the count's type is trusted, `n >= 1` is proved; the barrier is safe code over sequentially consistent atomics; copies are in bounds by refinements and apart by the borrows, and of `Copy` values nothing is lost | [docs/75-waiting-and-copying.md](docs/75-waiting-and-copying.md) |
| 76 | Widths, captured fields and `mut`: `{x:<6}`, `{x:*^8?}`, `{x:>w$x}` and zero-padded `{n:05}` in format strings, over `core::fmt::pad`/`Align` (a value written twice, counted first) and `dec`; closures capture the places they name, `p.x` rather than `p` (by `&` through references too, by `&mut` or by value fields of the variable, cut at refinements); `S { a, mut b }` | `pad` is plain T, total, the count stops at the width; a closure's body sees the same places, making it borrows or moves each capture, and no refinement relates a changed capture to what's next to it | [docs/76-widths-and-captures.md](docs/76-widths-and-captures.md) |
| 77 | Captures in methods: a closure changing `self.total` captures `(*self).total`, not `self`, so `for x in &self.items` can run beside it, as in Rust (through a function's `&mut` parameter not declared `mut` and without refinements, to a field); a field no refinement relates to another is captured alone, by `&mut` or by value, and a field with a refinement of its own whole; a borrow error from a capture cut short says why | behind such a parameter is only its type (E1); a write to an apart field keeps only its own refinement (E2); a refined field's refinement is all inside it (E3); so no refinement relates a changed capture to what's next to it (C4 of docs/76), and the refinement checker's backstop checks that | [docs/77-method-captures.md](docs/77-method-captures.md) |
| 78 | Callable values: a closure's value carries what every run of it gives, made before a call, moved, in a field or captured, so `let f = || five(); call(f)` and `f()` give what `call(|| five())` does, with a call's arguments its parameters; a function's value is that function, called through (`p()`) or given for `F` as the closure calling it (`call(five)`) | the walk where a closure's made is of every run, and a value's object never changes (V1); its parameters were any values (V2); a function's value is the same everywhere, its parameters unrefined (V3); `g` given for `F` is `|xs| g(xs)` written in the call (V4) | [docs/78-callable-values.md](docs/78-callable-values.md) |
| 79 | What a capture splits (a soundness fix, since 0.91.0): a closure changing a place below a tuple's element or a generic struct's field captures the element or field whole, as one changing a place in a closure's parameter captures the parameter, so what it writes is checked against the refinement a type argument carries there; a condition with no predicate is said in words | what's declared of a place has six origins, each cut (O); so no refinement relates a changed capture to what's next to it (C4 of docs/76, corrected: a type argument's refinement relates the places inside it); the backstop asks the walk what's declared, not the rules' list (B) | [docs/79-what-a-capture-splits.md](docs/79-what-a-capture-splits.md) |
| 80 | Values that may be dropped when a refinement holds: `impl Discard for { v: T \| p }`, so an empty `List<T>` of values that aren't `Discard` may be dropped, and a `for` over one uses its iterator up when it runs to its end | a drop is a call of that impl's `discard`, whose `self` has the refinement (W1); at every instance, the glue calls an unrefined impl if there is one, which needs nothing, else this one (W2); a `for`'s `None` leaves its iterator empty (W5) | [docs/80-discard-when.md](docs/80-discard-when.md) |
| 81 | Retrospective 12's batch: facts that can't all be true prove anything (an impossible branch can call `absurd(())`), impls for function types apply (effect sets compared as sets), a `&mut` argument's reborrow waits for the other arguments, messages say `Discard` and `*r` | a contradictory group of facts means no run gets there (P3a), and groups apart are tried apart (P3b); matching a set of effects is a function of the type (F2a), and unifying sets never says apart wrongly (F2b); the reborrow is the `&mut *g` written (A4) | [docs/81-contradictions-and-fn-types.md](docs/81-contradictions-and-fn-types.md) |
| 82 | What an iterator gives, through its adapters: `(0..8).rev()` gives values below 8, as `rev`, `skip`, `filter`, `enumerate`, `zip` and a program's own adapters of that shape give what their iterator gives, and `map` what its closure or function gives, whose argument is known to be what the iterator gives; `a..b` gives values at least `a` too, from either end | an iterator's protocol keeps what every value it gives has (I1); its own signatures' measures that move one way bound every state it gets to (I2); code generic in an iterator can't make one (I3), and an adapter gets its items only from what it holds (I4) | [docs/82-item-invariants.md](docs/82-item-invariants.md) |
| 83 | Where values come from: one analysis finds every place a type parameter is in a signature (parameters, result, fields, bounds, equalities, closures' parameters and results, with how), and every rule resting on parametricity asks it, refusing what it doesn't know; an adapter's `DoubleEndedIterator` impl is checked too; a closure kept in an adapter is walked knowing what it's given only if the adapter is sealed; a later argument can't change a reference a waiting borrow goes through | every way generic code gets a value is a place in its signature (P1); each rule refuses places it has no reason for (P2); items come from the protocol alone (I3′), through every impl of it (I4′); a sealed adapter's closure is called by its protocol alone (S); pinned references keep a place where its argument is (A5) | [docs/83-sources.md](docs/83-sources.md) |
| 84 | Counting in loops: `for x in it: e` names the iterator a `for` goes through, for its invariant and body; iterators over slices, arrays and lists say what they have left, `it.len()`, and a range's `next` moves its start by one, so `for x in it: l.iter() invariant n + it.len() <= l.len()` proves a count doesn't overflow; `swap` exchanges what's known of its two places | a named `for` is the `while let` over that variable, checked by the same rules (N1); what an iterator gives is kept as for any variable (N2); every new `ensures` is proved of library code (L1, R1); `swap` exchanges two places the borrow checker keeps apart (M1) | [docs/84-counting.md](docs/84-counting.md) |
| 85 | Values in predicates: `*r` names what a reference or box points to, and `==`/`!=` compare two values of any type whole, as the same value (fields and variants by their parts, references by address, boxes by what they own, a cell's contents not at all); a postcondition's `*a == old(*b)` or `r == old(*dest)` tells callers which value is where, so `swap`, `replace` and `Option::take` say what they do in their signatures and `swap` is no longer a special case; a parameter's refinement of what's behind its `&mut` is checked at the call only; `for x in x: e` warns (`shadowed_iterators`) | a predicate is a function of the value (V1); one object is one value (V2); `==` proves only the same value, and says only what's true of it (V3, V4); a caller writes the place it lent with the value its callee proved is there, forgetting what a `&mut` in it points to (V5); `swap`'s signature is step 84's rule (V6) | [docs/85-values-in-predicates.md](docs/85-values-in-predicates.md) |
| 86 | Trait contracts: a trait's method can ask, refine its result and `ensures`, as a function can, and each impl's method has the trait's contract without writing it, asking less only if the trait's asks enough for it (proved where the impl is), promising more for calls known to be of it; a trait's method can be a `#[measure]`, each impl's being one, unknown in generic code and the impl's at a known type; `io::Read::read` says it reads at most `buf.len()`; a measure can't read through a `&mut` (a hole since measures, 0.34.0) | an impl's body keeps its trait's promises under what it asks, which the trait's asks enough for (B1); a trait's measure is the impl's at each type, a total function of the value (B2); an impl's obligations need only its trait's signature (B3); the interpreter checks each impl's call against its trait's contract (B4); a reference is the same value whatever's written through it, so a measure mustn't read through one that's `&mut` (H1) | [docs/86-trait-contracts.md](docs/86-trait-contracts.md) |
| 87 | What an impl inherits, kept (retrospective 15, holes since 0.101.0): a trait's default measure is final, so no impl gives its own, which generic code's unfolding of the default would have missed; an impl's method can't make `mut` a parameter its trait's promise names, which named the value passed (`let mut k = k;` copies it). Generated: what an impl may write differently from its trait (`mut` parameters, `mut self`, names, overridden defaults) × impls × callers | a default is the measure at every type (B2, restated); a promise names the values passed, as an own signature's does, so B1's predicates mean the same at `T` and at `X` | [docs/86-trait-contracts.md](docs/86-trait-contracts.md#why-its-sound) |
| 88 | Iterator laws: a trait can state a *law*, `law fn next(..) -> .. ensures ..;`, what a supertrait's method (or, with `where Self: P`, another trait's) promises of every type implementing both, checked against each such type's method body under both impls' bounds and learned by every call where the type implements the law's trait; `ExactSizeIterator` with `len` and laws of `next`, `next_back`, `map`, `enumerate` and `rev`, implemented by the slice, array and list iterators and by `Map`, `Rev`, `Enumerate` and `Zip`; `if` in a measure's body | a call learns a law only where the body monomorphisation runs was walked to keep it, at types the pair of impls covers up to renaming (L1, L3); laws assumed in that walk are of calls nearer the leaves (L2); a pair the checker can't see whole is refused (L5); the interpreter checks every law at each impl's call (L6) | [docs/88-iterator-laws.md](docs/88-iterator-laws.md) |
| 89 | Laws only of written bodies (retrospective 16, a hole since 0.102.0): a law can't be of a method of a trait with glue (`Eq`, `Ord`, `Debug`, `Discard`, the other built-in traits), whose derived and built-in impls have no body to check it against; method lookup reads the table built-in impls are proved by; the interpreter checks laws at trait default bodies too. Generated: a law of a glue trait's method × every kind of type with a derived or built-in impl, and the same law of a written impl at each of them | every body monomorphisation runs for a law's method is an impl's own or the trait's default, both walked (L1, restated); glue is made only for `has_glue` traits, asserted where it's made | [docs/88-iterator-laws.md](docs/88-iterator-laws.md#why-its-sound) |
| 90 | Conditional effects: a function can say when it has an effect, `with panic if self.is_none()`, `with {alloc if self.len() == self.capacity(), panic}`, a predicate of its parameters as they're given; a call has it only where its condition isn't ruled out, as an operator panics only where it isn't proved not to; the refinement checker knows an enum's value is never a variant no value can be, so `unwrap` of a `Result<T, !>` can't panic, and `into_ok` is gone; `Option`/`Result` `unwrap`/`expect` and `List::push` say when | at an effect, every function on the stack says it always or with a condition that held at its call (C5): each body's sites are where its conditions hold (C2), each call's condition is the callee's of its arguments (C3); a value of an enum is one of its variants that can hold one, by matching's own function (C4); the interpreter checks each condition at each call (C7) | [docs/90-conditional-effects.md](docs/90-conditional-effects.md) |
| 91 | The order operands are worked out in: left to right, each to its value before the next, so `f(c, { c = 7; 7 })` is given what `c` was, where a `Copy` variable used to be read once the call was made; `f(p.a, eat(p))` is accepted; a comparison's left side is read, or borrowed, where it's written; a borrow passed to a call is still taken at the call; a static's use is a site, so `with global if c` can be said of one | an operand that's a `Copy` place is copied to a temporary where it's written (E1), unless the operands after it are quiet, which assign, move and call nothing, so reading it later is reading it then (E2); the checkers, the interpreter and the C backend read the same instructions, so what's checked is what runs (E3) | [docs/91-evaluation-order.md](docs/91-evaluation-order.md) |
| 92 | What holds where a bound does: a clause of a loop's invariant, `invariant n + it.most() <= greatest::<usize>() where Self: BoundedIterator`, said only by a walk whose bounds prove the bound, and an effect a function has `unless` one, `with {Self::e, panic unless Self: BoundedIterator}`, which a call has only where the bound isn't known to hold; several `invariant`s for a loop, `old(x)` in one, `least`/`greatest` of an integer type in predicates; `BoundedIterator` (`most`: how many values at most) under `ExactSizeIterator`, of slices, lists, `map`, `filter`, `skip`, `rev`, `zip`; `count` of one can't panic | a body that says `a unless B` is walked again under `B`, where no site has `a` (B4); a walk under a bound holds of every copy that meets it (B1), and a bound proved where a call is holds of the copy it runs (B2), so at an effect every function on the stack says it for its copy (B7); a clause is assumed only by the walk that proves it (B3); an impl's own method can't have the effect if its type may meet the bound (B6); the interpreter checks each copy's effects and clauses (B8) | [docs/92-where-a-bound-holds.md](docs/92-where-a-bound-holds.md) |
| 93 | An invariant of a struct where a bound holds: a field's refinement that ends `where I: Trait`, `next: { n: usize \| n + iter.most() <= greatest::<usize>() where I: BoundedIterator }`, which a value has where its types meet the bound; a struct's own bounds hold in its fields' refinements; a field a refinement names can be lent to a trait's method; `Enumerate` says its index and what's left fit a `usize` | a walk has the refinement only where its bounds prove the bound (I1), and there keeps it as any refinement (I2); a body with the struct at types that may meet the bound is walked again under it, whatever it does with it (I3); of types with no parameter in them the bound is decided for good, by the orphan rule (I4); so every value at types that meet it has it (I5); the interpreter checks each copy of the struct (I8) | [docs/93-invariants-where.md](docs/93-invariants-where.md) |
| 94 | Bounds and entry values, asked of everything (retrospective 18; holes since 0.105.0 and since field paths, 0.71.0): an impl's own method in place of a default that says `unless` a bound can't have the effect if any instance of its type may meet the bound, as `W<u8>` of an `impl<T> .. for W<T>`, where only the type itself was asked of; what a function was given, `old(..)`, is known four references, boxes or structs deep and unknown below, where it read what was there later. Generated: an impl's header (a struct, a reference, a tuple, arrays, an option, nested) × how the bound's impl is given × panicking or not; `old(..)` at depths 1 to 7 × how it's reached × postcondition, invariant, result × written over or not | a bound may hold of an impl's type unless it's refuted there, the question coherence asks (B6, restated); an entry value names no place, so it's what was there at the call or unknown (P3, restated) | [docs/92-where-a-bound-holds.md](docs/92-where-a-bound-holds.md#why-its-sound) |
| 95 | An effect under a bound, asked as everywhere else (a hole since 0.105.0): the walk under the bound of an `unless` looked only for the effect written out, so a call whose associated effect a bound says is within `{panic}`, `it.next()` of `I: Iterator<e = {panic}>` or of an opaque iterator, passed in a body that says `with panic unless T: Small`, and panicked in a copy whose `T` is `Small`. Generated: the ways an associated effect can be bounded (a parameter's, one bound by another's, an opaque type's, one bound by a parameter's, a type's own) × free, inherent and default bodies × lying, saying `panic`, saying the associated effect | under the bound, a site has the effect if it isn't within what the function says but it, by the question the walk without the bound asks (B4, restated) | [docs/92-where-a-bound-holds.md](docs/92-where-a-bound-holds.md#why-its-sound) |
| 96 | Associated effects that hang on a bound: an impl's associated effect can have an effect only where a bound of its type parameters doesn't hold, `effect e = {I::e, panic unless I: BoundedIterator}`, so `enumerate` of a bounded iterator can't panic. Decided, it's worked out; undecided, in code generic in an `I` that may or may not meet it, `<Enumerate<I> as Iterator>::e` stays itself, at most its binding with every effect in a set within another, never in the bigger one; inside the impl too. A function saying it is checked again under its bounds, together where projections nest; an impl's method can say `unless`, and has at most its trait's method's effects as each copy has them. Generated: an undecided projection as the bigger set in each place one can be × keeping it or not × called where the bound holds or not; the impl's type × how the bound's impl is given × `with Self::e` or spelled out × keeping it or not | where it's decided, it's decided for every copy (A1); undecided, it's its binding with the atoms whose bounds don't hold, in each copy (A2); not an equality inside the impl (A3); what a function says is checked as each copy has it (A4); an impl's method has at most its trait's as each copy has them (A5) | [docs/96-associated-effects-unless.md](docs/96-associated-effects-unless.md#why-its-sound) |
| 97 | Bounds decided with every impl (retrospective 19; a hole since 0.107.0): an associated effect's bound of a type that derives it, `T: Ord` of a `#[derive(Ord)]` type, was refuted by the checker of the type's package, which decided it without derived impls, and proved by monomorphisation and later packages, so a library's method saying `<W<C> as Go>::e` could panic where a program called it in `with {}`; and a bound the checker's rules decide, `T: Copy`, or one of a closure, stayed undecided of a type with no parameter in it, a crash in monomorphisation, as was one of `[u8; LEN]`, worked out in a copy before `LEN` was its value. Generated: how the bound is given (written, each derived trait, a rule of the checker's, a blanket impl needing a derived trait, nothing) × met or not × said by a function or by another impl's associated effect × lying or not × in one package or a library and a program | a bound is decided by the program's impls, derived ones too, the same wherever it's asked; of a type the same in every copy, not proved is never (A1, restated) | [docs/96-associated-effects-unless.md](docs/96-associated-effects-unless.md#why-its-sound) |
| 98 | Joins that don't double: where branches meet, which one was taken is a variable of its own, `sel == i`, not a copy of everything known in it, which nested joins copied again at each level; what's said of an enum and copied to its fields is read once on the way down, where the next join read it again at each object. Found by `t fmt` written in T (28 seconds for one function, now a quarter of a second). Work counted for three, five and seven nested `if let`s | which branch was taken, named, implies what that branch knew and asserts nothing new (J1); a copy implied by what's conjoined above it leaves the same conjunction (J2) | [docs/61-proof-search.md](docs/61-proof-search.md#why-its-sound) |
| 99 | What a path learns stays on it (a hole since 0.77.0): a refinement proved of a value in one branch was said of the value's object, which every path has, so the other branch, the code after the branches met and later iterations knew it too, and a branch that can't be taken proved anything; what's learned of a value after it's made is now said under a fact of the path that learned it. Generated: how it's learned (a `let`, an argument, an assignment, a struct's field) × where (a branch that makes it hold, one that can't be taken, an arm, an iteration, a closure) × where it's asked again (after, the other branch, later on the same path) | what's learned is said under a fact said where it's learned, known exactly after there on paths through there (K1); what's said where an object's made holds wherever it's reached (K2); T3 restated | [docs/61-proof-search.md](docs/61-proof-search.md#why-its-sound) |
| 100 | Chains, `..` and consts in patterns: the condition of an `if` or a `while` is conditions joined by `&&`, `let`s and `bool`s, `if let Some(x) = a && x > 3 && let Some(y) = f(x) { .. } else { .. }`, each worked out only where the ones before held, what a `let` binds there in the ones after and in the block; `..` among a variant's, a tuple's or an array's values stands for the ones the others don't name, `ExprKind::If(..)`, `(a, .., z)`, `[first, ..]`; a const or a const parameter of an integer type, `bool`, `char` or `&str` in a pattern matches the value equal to it, `Some((_, CMP_PREC))`; a keyword where a name would be says it's a keyword, a parameter called as a function says it's a parameter, and a lifetime of a parameter with several says which. Found by `t fmt` written in T | a chain is the `match`es and `if`s it nests, its `else` written once, after them (L3); `..` is the `_`s it stands for, placed by one function everywhere (P1); a const covers no value, as its value isn't known while bodies are checked (P2), and the arm knows the value is the const's, as the comparison that runs decides (P3) | [docs/100-patterns.md](docs/100-patterns.md) |
| 101 | Floats: `f32` and `f64`, IEEE 754's binary32 and binary64, each operation rounded once and none panicking; literals `2.5`, `1e-3`, `2.5f32`, inferred, with no default; `==` and `<` IEEE 754's, so a float is neither `Eq` nor `Ord`, and `total_cmp` orders them all; `as` between integers and floats the same number or a panic, proved where every value fits; a sealed `Float`, for code over both, with `floor`, `round`, `sqrt`, `min`, `max` and the rest; `Display` and `Parse` in T, on exact big numbers, the shortest digits that read back and the nearest float, and `f"{x:.3}"`; floats in `extern fn`. Not in the refinement logic | a float is its bits, so the same value as another exactly when they are (F1); IEEE 754's operations are total (F2); floats claim no law of `Eq` or `Ord`, and the logic learns nothing of them (F3, F4); `as` is proved only where every integer in range is a float exactly, and checked before C converts (F5); text in a `Big` of 4096 bits, past what any conversion makes (F6); every operation rounded once, in the interpreter, const eval and C (F7) | [docs/101-floats.md](docs/101-floats.md) |
| 102 | Math functions, correctly rounded, of `f32` and `f64`: `exp`, `exp2`, `exp_m1`, `ln`, `log2`, `log10`, `ln_1p`, `pow` (IEEE 754's), `sin`, `cos`, `tan`, `sinh`, `cosh`, `tanh`, written in T, every one `with {}`; a double-double fast path, and where it can't tell which float is nearest, a fixed-point slow path to 288 and 1056 bits; huge arguments of `sin` reduced by the bits of 2/π; checked against MPFR on every `f32` input. A const read by index or field is read where its value is | each fast path's error below the bound it tests with, by a factor of 5, as MPFR measures each (M1, 0.115.1, which fixed `exp_m1`'s series below 2^-7.5); rounding is monotone, so an interval whose ends round alike decides (M2); the slow paths add up their errors (M3); `pow`'s exact and halfway values found exactly first (M4); the same bits everywhere (M6); a const's plain data read in place can't be told from a copy (P1); a refined `let`'s refinement holds where paths meet (J3) | [docs/102-math.md](docs/102-math.md) |
| 103 | More math functions, correctly rounded, of `f32` and `f64`: `asin`, `acos`, `atan`, `atan2` (IEEE 754's values at the axes), `asinh`, `acosh`, `atanh`, `cbrt`, `hypot` (no overflow on the way), and `sin_pi` and `cos_pi`, reduced exactly; on step 102's fast and slow paths, but `cbrt` and `hypot`, whose rounding a comparison of a midpoint's cube or square decides exactly; each slow path and comparison checked against MPFR on its own, in a build that sends every input there | each fast path's error far below the bound it decides with, so that the hardest of random inputs go the slow way and test it (M1); a midpoint of 54 bits cubed or squared fits a `Fix` exactly (R1), and no cube root is halfway between two floats (R2); a tiny exact quotient's angle rounds as the quotient less half a unit (A1); `sin_pi`'s reduction is exact (S1) | [docs/103-more-math.md](docs/103-more-math.md) |
| 104 | `Fn` bounds leave what calls do open: `F: Fn(i64) -> i64` with no `with` says nothing of its calls' effects, named `F::e`, so a helper over closures needs no `effect e`, and one whose effects are inferred has its closure's; `with {}` says none; an opaque result's bound is open too, and a struct's says nothing of effects, its fields can't name `F::e` | each open bound of a function or a method is an effect parameter of its own, so effect inference and checking are as before (O1); `F::e` is decided where it's called, never by what the copy's `F` does (O2); an opaque type's is rigid outside (O3); a type's bound constrains no effects, and its fields can't read one (O4); an impl's method is open where its trait's is (O5); an impl's open bound is a type's, rigid at a type parameter, as an impl is copied for each type (O6, 0.112.1) | [docs/104-open-fn-bounds.md](docs/104-open-fn-bounds.md) |
| 105 | Float speed, measured: n-body, spectral-norm, mandelbrot, a dot product, matrix multiplies naive and in tiles, and the math functions, in T, Rust and C (`bench/float/`), each giving the same answer to the bit; then fixed: programs compiled at `-O3`, with clang when `$CC` doesn't say and there's one, the shim's failures out of the way and its checks cheaper; debug and release builds, `--release` leaving out the checks of what the checker proved, so loops over computed indices vectorise. As fast as Rust but the math functions, T's own | a release build is a debug one without the checks whose conditions negate a proved precondition, so a program the checker is right about does the same either way (R1); the shim's helpers mean what they did (R2); the C has no undefined behaviour and no fused float operations at any level, for any C11 compiler (R3) | [docs/105-float-speed.md](docs/105-float-speed.md) |
| 106 | The math functions, quickly, still correctly rounded: `mul_add` on `Float`, one rounding, the same everywhere, the machine's fused multiply-add where it has one (asked once, before `main`, on x86-64) and else exact in software, in the interpreter too; core's exact products by it where it's the instruction, else Dekker's, the same value either way; before each function's double-double path, a quick one in `f64` that decides all but about one call in a thousand, for `exp`, `exp2`, `ln`, `log2`, `log10`, `sin` and `cos` of `f64` and every function of `f32`, checked against MPFR on every `f32` input, both ways | the software `mul_add` rounds the exact sum, as jamming keeps it off every point rounding decides at (F1); the machine's choice gives the same values, of exact products, so no answer depends on it (F2); each quick path within its stated bound, below the one it tests with (Q1 to Q4), and only gives up otherwise | [docs/106-math-speed.md](docs/106-math-speed.md) |
| 107 | The rest of the math functions of `f64`, quickly, still correctly rounded: a quick path before the double-double one for `tan`, `exp_m1`, `ln_1p`, `pow`, `sinh`, `cosh`, `tanh`, `asin`, `acos`, `atan`, `atan2`, `asinh`, `acosh`, `atanh`, `cbrt` (a new table), `hypot`, `sin_pi` and `cos_pi`, built from step 106's reductions and tables; `atan` and its kin by `atan c + atan((n - c d)/(d + c n))`, which needs no quotient in double-double; `pow`'s exact values looked for only where the quick path can't tell; and `tan` right within 1/128 of a multiple of π, where its double-double path divided by an unnormalized cosine (since 0.110.0) | each quick path within its stated bound, below the one it tests with, and only gives up otherwise (Q5 to Q10); a normalized denominator's quotient is within `dd_div`'s bound, and normalizing by an exact two-sum changes no value (B1) | [docs/107-math-speed-rest.md](docs/107-math-speed-rest.md) |
| 108 | Sums in lanes: `a.sum()` and `a.dot(b)` of a slice of floats, in one order everywhere that a machine adds side by side, without fast-math: 64 bytes of lanes (8 `f64`s, 16 `f32`s), each from `-0.0` and adding every `L`th value in order, joined by halves as a vector register is; blocks of 128 values a lane, a longer slice cut after the greatest block times a power of two below its length and the parts added. In T, in core, vectorised by clang and gcc: a dot product five times as fast, as fast as Rust and C written the same way, debug or release; a value goes through about 150 adds of a billion, not a billion | the same bits in the interpreter and in every build, as it's T over IEEE 754's operators, which a vectoriser that reorders nothing keeps (S1); the cuts end and fall at halves of a block times a power of two, as a binary counter's (S2, S3) | [docs/108-sums.md](docs/108-sums.md) |
| 109 | What a lend keeps, from MNIST: a place lent straight to a call-scoped `&mut X` needs its own refinement only after the call, where it's proved again, so a network's `Seq { a, b: { b: B \| b.inputs() == a.outputs() } }` keeps its fit while it lends `b` to `b.forward`; lends framed by the types they write, so a concrete matrix of `f32`s lends a `&mut [f32]` and says its shape stays, a measure's reads followed through its body; and products equal whose factors equations make equal, at any depth, as monomials | nothing reads the place in between but through the reference, as a value of `X`, of which only the instantiation is known (M1); a `&mut W` points to a place of type `W`, T having no casts (L1′), and what reads no such place, nor one in it, nor a bound type parameter's, can't see what's written (L2′); a variable is the product of its monomial's variables wherever the case's equations hold (N1) | [docs/109-what-a-lend-keeps.md](docs/109-what-a-lend-keeps.md) |
| 110 | What Advent of Code's first day found: a variant with fields, written without them, is the function that makes it, a `fn` type as a function's name is, so `map_err(E::Io)` and `.map(Some)` need no closure and two of them join; refused where a field is refined, as a function with a refined parameter is as a value; a string's `lines`, `chars` and `split_whitespace` are bounded iterators, so `lines().enumerate()` can't panic | it's the closure a program could write, made a function, as a closure that captures nothing can be, so every rule holds of it (K1); each iterator's law is proved of its `next`, by `decode`'s and `split_at`'s results (S1) | [docs/110-variant-values.md](docs/110-variant-values.md) |
| 111 | Ordered maps and sets: `alloc::map::Map<K, V>`, a B-tree, with `insert`, `get`, `get_mut`, `entry(k).or_insert(v)`, `remove`, `pop_first`, `pop_last` and an iterator in order, looked up by `&K` or, of `String` keys, by `&str`; `alloc::set::Set<K>`, a map of `()`s; taking out and looking up say no effects, as no node grows after it's made; `List::insert` and `List::remove`, and `List`'s methods say they keep its capacity; the interpreter measured a postcondition's field of a `&mut` at the call | no `unsafe`, each function proved as any library's (M1); the tree's shape is checked where it's relied on, with a way out that keeps every key, so it's needed for speed, not safety (M2); a postcondition's paths through a `&mut` are found at return (M3) | [docs/111-maps.md](docs/111-maps.md) |
| 112 | Pointers, C strings and C libraries: an import is lent, for the call, references to C's scalars, to `Ptr`s, to arrays and slices of them (lengths tied by its refinements), and C strings; `core::ffi::Ptr<T>`, an address C gives back or keeps, looked behind only in `unsafe` code (`read`, `write`, `slice`), with no arithmetic; `core::ffi::CStr` and `c"vadd"`, and `alloc::ffi::CString`; libraries may import; `links = ["sqlite3"]` in `t.toml`; sqlite, and CUDA's driver API adding vectors on a GPU, from T | a loan to C is held for the call, which C keeps to and returns, so the checker knows after it what it knows after any call that takes a `&mut` (F1); nothing T knows of its values changes but through a `&mut`, as an address is written through only where no value of T's is (F2); a C string's 0 is in its type (F3); each import's C name is its own, so a library's are its own business (F4); the interpreter checks every address's obligations, by place and type (I) | [docs/112-ffi.md](docs/112-ffi.md) |
| 113 | Plain data, lent to C: `core::mem::Plain`, sealed, the integers, the floats and arrays of them, whose every pattern of bytes is a value; an import generic in `Plain` types, lent their values behind references, C's `void *`, so one C function copies any of them; `size_of::<T>()` and a slice's `byte_len()`; t-libs' `cuda`, a GPU's buffers, kernels from PTX (`unsafe` to load since 0.122.1, as a GPU can reach the host's memory), multiplying matrices to the bit of `matrix::mul` | what C writes in a `Plain` value is one of its values, and no other type is `Plain` (P1); a `Plain` bound makes values, so no free theorem is drawn of code under one, and no refined value is lent to it (P2); C is lent a type parameter's values only behind a reference, so every copy of an import calls one C function, writing values of `T` in places of type `T`, which keeps lemma L1′ (G1) | [docs/113-plain.md](docs/113-plain.md) |
| 114 | Kernels in T, on the GPU: `#[kernel] fn k(i: usize, out: &mut f32, x: &f32, b: &[f32], v: f32) with {}`, its index, its own element of each buffer, whole buffers to read and values, each `Plain`; `core::gpu::ptx()`, the PTX of a package's kernels and what each takes, made from the C backend's C by clang's NVPTX target; t-libs' `cuda` launches them, a matrix product giving `matrix::mul`'s bits and T's math functions the CPU's | threads write disjoint places and read none of them, as a kernel's effects are none, so they commute and do what a loop does (K1); what a launch passes proves nothing, so a kernel takes no refinement (K2); no effects, as the GPU has nothing for them (K3); every float operation rounds to nearest on its own, `.rn`, and `fma` is only `mul_add`'s, so a kernel gives the CPU's bits but a NaN's (K4); a GPU can reach the host's memory, so a launch gives a buffer parameter only a buffer of the GPU's, of the element type `ptx()` says (K6) | [docs/114-kernels.md](docs/114-kernels.md) |
| 115 | A field through a reference or a box a call gives is a place, `(*get(q)).x`, as a field of a variable that's one is: `module(prog, i).doc = Some(doc)` is accepted, and `let r = &mut get(q).x` borrows the field, not a copy; a field of a value that isn't one, `make().x = 2`, says why it's refused; a refined field lent through such a reference to a call is a `&mut` like any other, which the call must keep | each such place is lowered to the MIR of `(*get(q)).x`, a place already, so nothing new is checked or run (P1); a borrow through the call's reference keeps its loan, and dropping the reference ends none (P2); a lend the walk can't name is checked at the call, by what the reference says, not proved after (W4) | [docs/115-places-through-calls.md](docs/115-places-through-calls.md) |
| 116 | What a call says of what a shared reference or a box it gives points to is known where it's called: `l.weights().rows()` is what `weights`' refinement says, in a temporary, a variable, a struct's field or an `Option`, and two levels down; after branches that each borrowed a place, `w.r` is that place's; a trait imported only for a refinement's measure is used | what a shared reference points to doesn't change while it lives, and no measure reads into a cell, so it's one value, which every `*` finds (R1); a box's is its own, forgotten where it's written or lent, and a temporary isn't read through after (R2); it's made when it's read, so a type holding a reference to itself ends where the reading does (R3); kept by the reference's object on every path, what its type says said again where that isn't known (R5); a value held outside places that points behind a variable is given what's there before the variable is written, so a box moved out of it and a reference copied from it point where they did (R6, retrospective 25) | [docs/116-reference-results.md](docs/116-reference-results.md) |
| 117 | `enumerate`'s index is less than what its iterator had at most when it was made: `for (x, b) in s.iter().enumerate()` knows `x < s.len()`, so `s.len() - x` and `t[x]` of a slice as long are proved, after `skip` or `filter` and in a `while let` too; `Enumerate::index()`; an iterator's item invariant bounds a sum of two of its measures, so one of the program's own whose measures only bound it together gets it; `chars`, `lines` and `split_whitespace` start with as many as their string has bytes; a count kept by hand in a `for` over a bounded iterator is told what `count()` and `enumerate()` know, and the invariant that says it | a sum of measures is a function of the value, so lemma I2's induction bounds it as it bounds one, each method of the protocol proved to keep it for any state and any value it gives (S1, S2); an adapter's item invariant from its own signatures and from what it's made of both hold, so together they do (S3) | [docs/117-what-enumerate-counts.md](docs/117-what-enumerate-counts.md) |
| 118 | Inclusive ranges: `a..=b` as an expression, from `a` to `b` both included, of any integer type, `core::ops::RangeInclusive`, an iterator from either end; `for x in a..=b` knows `a <= x` and `x <= b`, so `0..=n` needs no `n + 1` proved, and `0..=255u8` gives 255 and stops; what it has left is always `start()..=end()`, with no flag, as at the greatest value it takes its end down; a count and what's left never grow together; `greatest::<T>()` of a type parameter in a signature | sugar for a call named by its symbol (R1); its signatures proved of its bodies, neither of which can overflow (R2); its start only goes up and its end only down, so every value is within the two it started with (R3, lemma I2 of docs/82); a signature's `greatest::<T>()` is decided by a call's type arguments, as `T` is, and unsupported where they don't name it (G1) | [docs/118-inclusive-ranges.md](docs/118-inclusive-ranges.md) |
| 119 | Checking bodies at once: a package's function bodies are checked on as many threads as they're worth, up to 16, in the order they were checked one at a time, by a replay that takes in what each thread found in that order; `t check` of t-fmt 6.4 s → 1.5 s, the libraries' check of every `t run`, `t build` and `t test` 1.10 s → 0.50 s; back to one at a time for a program with an error; `T_LANG_THREADS`; the order of the bodies fixed, as it changed from run to run | what a body's checking reads of the others' is the effects inferred of what it calls, what a measure's, a const's or an opaque type's body learned, and whether a proof failed, all of bodies before it in the order (P1); the rest is its own, by its nodes, closures and symbol, and each body has ids of its own for the nodes it makes up | [docs/119-parallel-bodies.md](docs/119-parallel-bodies.md) |
| 120 | Checking what a build reaches: `t run`, `t build` and `t test` check in full only the libraries' bodies lowering reaches, as it reaches them, where they checked all of core, alloc and std; a build of `fn main() {}` 0.49 s → 0.15 s; the libraries' consts worked out as lowering needs them; an editor checks a program as `t check` does; a library's consts the logic knows checked with the types, as P1 needs | lowering stops before a copy that needs a body only typed or a const not worked out, and goes on from it once they are, so it makes what it makes with every body checked, in the same order (R1); a const it didn't see first starts it over | [docs/120-reached-bodies.md](docs/120-reached-bodies.md) |
| 121 | Checking at once up to the first error: a program with an error is checked at once as far as one at a time goes, where it was checked again one at a time; `t check` of t-fmt with an error in its parser 4.1 s → 0.9 s, with a failed proof or an error in `main` 7.9 s → 1.4 s; an editor's hover of a type written with a projection in a signature, `Result<(), W::Error>`, shows it | the replay stops at the first body that doesn't check and goes on past a failed proof, dropping what a body after it said that a failed proof hides; a thread whose body doesn't check goes on from a fresh copy; saying why a body doesn't check reads why what it calls has its inferred effects, sent to the threads | [docs/121-errors-at-once.md](docs/121-errors-at-once.md) |
| 122 | Checking a long body: a body's check grows about as fast as its length where it grew as its square or faster; a `main` of 4,129 lines of `?` 38 GB and over five minutes → 2.1 s and 0.76 GB, an array literal of 8,000 elements 3.6 s → 0.3 s; `t check` of t-fmt 1.44 s → 0.81 s, its slowest body 0.7 s → 0.3 | what the logic says of a group of facts is of the facts, the kinds of their variables and which products there are, so it's asked once while no product is added; paths share the facts they had where they parted; where each part may have moved is worked out only to say an error, as what's decided doesn't depend on it | [docs/122-long-bodies.md](docs/122-long-bodies.md) |

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option.
