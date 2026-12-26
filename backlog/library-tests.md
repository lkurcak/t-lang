[← Backlog](../BACKLOG.md)

# What the libraries' tests miss

Found by the review of T of 26 Dec 2026, on 0.152.0. Core's, alloc's and std's functions (all but
`core/float/`'s, whose oracle is MPFR) were broken in 2,393 ways, one at a time: a `<` made `<=`, a
number one more, a `false` made `true`, a statement left out. `tests/t`'s programs caught 2,105. Of the
288 left, about half change nothing (a tie, a buffer's first size, a branch never reached), and other
tests catch more than half of the rest: the floats', the maps' and the waiting families, `cli` and
`terminal`.

**46 wrong libraries pass everything**, and so did four wrong `min`s and `max`es. The code is right
today in all of them, by Rust's answers. The worst:

- `'9'.is_ascii_digit()`, `'Z'.is_ascii_uppercase()` and `'z'.to_ascii_uppercase()` can leave the last
  one out, and `is_whitespace` a carriage return. Their tests ask of a character in the middle.
- `char::from_u32` can refuse U+10FFFF and U+D7FF.
- `"1:".parse::<u8>()` can be 20, and `"abc".get(1, 1)` can be `None`.
- `f"{n:x}"` can write a 9 as a backquote.
- Two `Map`s can be equal when one is longer, and two `Deque`s as long when their values differ.
- `CString::new` can take a string whose first byte is 0.
- `pop` of a `String` that's one character of two bytes can lose it and give `None`.
- `is_infinite` can say yes to 1.0.

And nothing at all calls `Heap`'s `is_empty`, `clear`, `into_list` and `Debug`, `Set`'s `is_empty` and
`free_with`, `Deque`'s `is_empty` and `get_mut`, or `char::is_ascii_whitespace`, or shows what's said of
a string that's no `bool` or `char`.

## The floats' arithmetic

`generated_float_arithmetic` (`tests/generated/floats.rs`) says that it tries every operator and method
"over pairs of values that include zeros of both signs, subnormals, infinities and NaNs". It adds
those at the end of a list of 216 and then keeps the first 90. So since step 101 it has tried no NaN,
no infinity, no -0, no negative number, and no sum that rounds.

## To do

`git apply` [tests.patch](library-tests/tests.patch), made on `5ae51a2`. It has:

- `tests/t/library_edges.t`, whose answers were compared with a Rust program's, line for line. It
  catches the 46, and calls all of the above. For each question about a
  character it prints the ranges where it holds, up to U+3100, so one line covers it whole.
- `generated_float_arithmetic` over every pair of 16 values, those it names among them, and then pairs
  of the old ones. T gives Rust's bits for all of them, in 7 s, and it catches the four.

Every test that goes through `tests/t` passes with it.

To do this again after a step that adds to the libraries: `library_files` and `add_library`
(`src/load.rs`) made to read one file from where a variable says, in a scratch clone, so that no
mutant needs a build; and for each, only the programs that reach its function, by the spans in
`lower()`'s `fns`. All 2,393 took six minutes. `tests/generated/maps.rs` has its own copy of
`alloc/map.t`, by `include_str!`.
