[← Backlog](../BACKLOG.md)

# t-mnist's IDX reader on a bad file

Found by the review of t-mnist, 19 Dec 2026.

`idx::read` gives an `Error` for a file it can't read, a header that's too short, a wrong magic
number, and a count of labels that isn't the count of images. Two cases go wrong, in T and in the
Rust port's `rust/src/idx.rs` alike:

- **A header whose sizes overflow.** `n * px`, the count times the rows times the columns, isn't
  checked. An images file of 16 bytes that says `0xFFFFFFFF` for each stops the program with
  "integer overflow" at `idx/lib.t:87`, status 101. Rust's release build wraps, and happens to
  say "not as long as it says"; its debug build panics too.
- **Labels of the wrong length are blamed on the images.** `i.len() - 16 != n * px || l.len() - 8
  != n` gives `Error::Bad(ipath, "not as long as it says")` either way. A labels file one byte
  short says `train-images-idx3-ubyte: not as long as it says`.

With `#![warn(implicit_panics)]` in `idx/lib.t`, `t check lib.t` in `idx/` warns four times, at
lines 86 and 87:

- the overflow above;
- `rows as usize * cols as usize`, which can't overflow a 64-bit `usize`;
- `i.len() - 16` and `l.len() - 8`, which can't underflow once `word` has read the header, though
  its `Option` doesn't say so.

No test reads a bad file: `tests/run.sh` reads only MNIST's.

## The fix

- Check each length so that nothing can panic: `checked_mul` of the count by an image's size, or
  the data's length divided by it. Compare each file's length on its own, so the message names the
  file that's wrong. Then `#![warn(implicit_panics)]` in `idx/lib.t` holds it to that. It fails
  nothing until `tests/run.sh` checks `idx/` itself ([what t-mnist's tests miss](t-mnist-tests.md)),
  so do the two together.
- Split the parsing from the reading, as a function of the two files' bytes and paths. Then
  `#[test]`s in `idx/` can give it each bad file, and `tests/run.sh` runs them (`t test
  --deny-warnings idx/lib.t`, as t-metal does for `shell/lib.t`).
- Change Rust's `idx.rs` the same way, with the same messages.

Left as they are: images of another size than 28 by 28 make the trainer panic with "a network for
another width of image", and a label of 10 or more makes `nn` panic with "a label that isn't one
of the outputs". Each message says what's wrong.

## Since: found by the review of 26 Dec 2026

Slice patterns (0.151.0) do most of it. Tried in a copy on 0.152.0, with `parse(i: &[u8], l: &[u8],
ipath: String, lpath: String)` split from `read`:

- `let [m0, m1, m2, m3, n0, .., c3, pixels @ ..] = i else { .. }`, each of the 16 bytes named, takes
  the header apart, and the labels' 8 the same. `word` then takes four bytes and gives a `u32`, with
  no index and no `Option`, and neither length needs a `-`.
- `checked_mul` twice, and each file's length compared on its own.
- `for (v, p) in images.as_mut_slice().iter_mut().zip(pixels.iter())` fills the images.

With `#![warn(implicit_panics)]` it checks with no warnings, and a `#[test]` of nine pairs of files,
good and bad, passes, the two above among them. The trainer gives the same bits.
