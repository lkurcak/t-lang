# A. From Rust

T's syntax is Rust's, nearly, and so are its ownership and borrowing, its traits, generics,
closures, `match`, `Option`, `Result` and `?`. If you know Rust, you can read every listing in
this book already. What you can't do yet is predict what `t` will say, and that's in three
places: integers, effects, and proofs. Chapters 1, 2 and 6 are the ones to read; this table is
the rest.

## What's written differently

| In Rust | In T | Where |
| --- | --- | --- |
| `let x = 5;` is an `i32` | An integer's type is said somewhere: `5i64`, or `let x: u8 = 5` | [1](01-a-table-of-powers.md) |
| `a + b` wraps in a release build | It's the right number, or the program stops, in every build | [1](01-a-table-of-powers.md#right-or-stopped) |
| `x as u8` cuts off the high bits | `x as u8` is the same number, or the program stops | [1](01-a-table-of-powers.md) |
| A function that may panic looks like any other | It says `with panic`, or the checker has proved it can't | [1](01-a-table-of-powers.md#functions-and-what-a-call-may-do) |
| `a[i]` panics when `i` is out of range | `a[i]` is refused unless `i` is proved in range; `a.get(i)` is an `Option` | [2](02-counting-letters.md#twenty-six-counts) |
| `debug_assert!(i < n)`, a comment | `{ i: usize \| i < n }`, a type; `ensures`; `invariant` | [2](02-counting-letters.md#saying-what-we-know), [6](06-search-and-sort.md) |
| `println!("{x}")`, from anywhere | `os.stdout.line(f"{x}")`, on an output that was handed over | [1](01-a-table-of-powers.md#hello), [8](08-a-grep.md#what-a-function-can-reach) |
| `fn main()`, `std::env::args()`, `File::open` | `fn main(mut os: std::Os)`, `os.args`, `os.fs.open` | [8](08-a-grep.md) |
| `format!("{x}")` | `f"{x}"`, a value that's written when it's printed; `String::of(f"{x}")` for a `String` | [1](01-a-table-of-powers.md#the-table-first-try), [5](05-life-on-a-torus.md#a-generation-and-a-test) |
| `s.trim()`, of a `String` | `s.as_str().trim()`; where a `&str` is wanted, `&s` is one | [3](03-word-frequencies.md#a-word) |
| `Vec<T>`, `BTreeMap<K, V>` | `List<T>`, `Map<K, V>` | [3](03-word-frequencies.md#counting) |
| Any value can be dropped | Only one whose type is `Discard`: `#[derive(Discard)]` | [4](04-a-calculator.md#errors-as-values), [9](09-many-hands.md#why-a-thread-may-borrow) |
| `impl Drop`, `fn drop(&mut self)` | `impl Discard`, `fn discard(self)` | [10](10-under-the-floor.md#a-type-around-it) |
| `assert_eq!(a, b)`, `panic!("..")` | `assert_eq(a, b)`, `panic("..")`: functions | [5](05-life-on-a-torus.md#a-generation-and-a-test) |
| `cargo test` | `t test`, which also runs the program's transcript, as `main.run` | [5](05-life-on-a-torus.md#the-program), [8](08-a-grep.md#tested-as-its-run) |
| `pub(crate)`, `pub` | `pub`, `export` | [5](05-life-on-a-torus.md), [10](10-under-the-floor.md#promised-to-strangers) |
| `PartialEq`, `Eq`, `PartialOrd`, `Ord` | `Eq`, `Ord` | [6](06-search-and-sort.md#the-race) |
| `thread::scope(\|s\| s.spawn(..))` | `os.threads.spawn(..)`: every thread is scoped, by a handle that must be joined | [9](09-many-hands.md#a-thread-for-each) |
| `Send` and `Sync` are worked out | `#[derive(Send, Sync)]` | [9](09-many-hands.md#what-may-cross) |
| `*m.lock().unwrap() += 1` | `m.lock(\|n\| *n += 1)` | [9](09-many-hands.md#a-count-shared) |
| `unsafe fn f()` | `fn f() with unsafe` | [10](10-under-the-floor.md#a-call-into-c) |
| `extern "C" { fn abs(x: i32) -> i32; }` | `extern fn abs(x: i32) -> i32;` | [10](10-under-the-floor.md#a-call-into-c) |
| `Cargo.toml`, `src/lib.rs`, a crate | `t.toml`, `lib.t`, a package | [10](10-under-the-floor.md#two-packages) |

## What's the same, and not quite

- **Borrowing.** The rules are Rust's, and so is the feel of the messages. A lifetime is
  written `'a`, where one has to be written.
- **Panics.** There's no unwinding: a panic ends the program, with status 101. So there's
  nothing to catch, and no state half-changed for anyone to see afterwards.
- **Effects are inferred, inside a package.** A function with no `with` has its body's
  effects, so most of a program says nothing about them. An exported function, and a trait's
  method, has what it says and no more.
- **Generics.** `fn f<T: Ord>(..)`, `where`, `impl Fn(i64) -> i64` as a result: all there, and
  compiled once for each type they're used at.
- **Tests.** `#[test]` is the same. Each runs as a program of its own.

## What isn't there

No macros: formatting is `f".."`, and the rest are functions. No `dyn Trait`. No `Rc` or
`Arc`: a value has one owner, and what many things share is lent, or lives in an arena
([`alloc/arena.t`](../alloc/arena.t)). No `async`. No `Clone` to derive: what's `Copy` is
copied, and the rest is moved or made again. No registry of packages: a dependency is a path.

## What Rust hasn't

- **Refinements.** A type with a condition, `{ d: i64 | d != 0 }`, on a parameter, a result
  or a field, proved wherever a value is made. Chapters [2](02-counting-letters.md),
  [5](05-life-on-a-torus.md), [6](06-search-and-sort.md) and
  [7](07-proofs-about-numbers.md).
- **`with {}`.** A function that can't panic, can't allocate, and touches nothing it wasn't
  handed, checked. Chapters [1](01-a-table-of-powers.md) and [4](04-a-calculator.md).
- **Values that must be used up.** Rust can warn of a `#[must_use]` value dropped. T refuses.
  Chapter [9](09-many-hands.md).
- **Nothing ambient.** No function prints, reads a file, tells the time or starts a thread
  unless it was handed the thing that does. Chapter [8](08-a-grep.md).
