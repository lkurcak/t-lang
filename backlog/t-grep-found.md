[← Backlog](../BACKLOG.md)

# What t-grep found

A step of T's, as step 62 was of t-chess's findings and step 71 of t-metal's: the gaps that
t-grep (`lkurcak/t-grep`) and t-libs' `regex` hit in T, most of them small, from their
`FRICTION.md`s and from timing the grep (`backlog/regex-speed.md`). What's bigger is under Later,
and what's left as it is is below, with why.

## In the step

1. **A slice's length and one more.** `i + 1` of an `i <= hay.len()` may overflow as far as the
   checker knows: it knows a slice's `len()` is at most `usize`'s greatest
   (`s.len() <= 2 * core::num::greatest::<isize>() + 1`, its note says), where Rust's slices are
   at most `isize::MAX` bytes. `regex`'s VM steps on only while `pos < hay.len()` and takes the end
   apart; t-grep's `-w` breaks out of its loop rather than take `m.end + 1`; t-libs' `nn` has "A
   sum in a measure"; and the timing's own scan was refused `i + j` of an `i < s.len()` and a
   `j < lit.len()`, which fit if both lengths are at most `isize`'s greatest. Every slice's and
   list's length is at most that, which the allocator and `RawBuf` hold to; what zero-sized
   values may do is the step's to say.
2. **`first` and `last` say the length.** `s.last()` being `Some` doesn't prove `s.len() > 0`:
   t-grep's `ignore.t` asks `s.len() == 0` first, then takes `tail[0]` of a `split_at`. Their
   results can say `r.is_some() == (self.len() > 0)`, as `pop`'s does.
3. **`to_digit` says what it gives.** `c.to_digit(10)` is an `Option<u32>` with no `d < 10` in
   it, so `n * 10 + d` may overflow; `regex`'s parser has a `digit` of its own,
   `Option<{ d: u32 | d < 16 }>`. It can give `{ d: u32 | d < radix }`.
4. **`Chars::as_str`.** What's left of the string, as Rust's: t-grep's `-j4` wants what's after
   the `j`, and its short options are read as bytes, with `str::get` for the value.
5. **`invariant a, b`.** Two invariants are `invariant a invariant b`; a comma is "expected `{`,
   found `,`", which doesn't say so, where `ensures` takes a comma. Take the comma too.
6. **A note that names another value's drop** (a bug). In t-grep before its `search` function,
   moving `shared` out while `walk` borrowed it noted that `{for}`, the `for h in handles` loop,
   is dropped here, and with `handles.free_with(..)` in its place, that `printer` is: it should
   name `walk`. Cut down to `Walk`, `shared` and a method that takes `shared`, it names
   `walk`, so the step starts from t-grep at 284b613 with `search`'s body put back in `main`.
7. **What an `Error` says** (moved here from Later, which waited for t-grep's messages): its kind
   alone decides it, so one of the operating system's with no kind of its own is `Other`,
   "input/output error". `tgrep x ok/a.txt/z` says `tgrep: ok/a.txt/z: input/output error (os
   error 20)` where ripgrep says "Not a directory (os error 20)", and `read_dir` of a link to
   itself the same of `ELOOP`; a directory's entry that isn't UTF-8 says Rust's "stream did not
   contain valid UTF-8", of a stream, about a name. The system's words, `strerror`'s, or kinds of
   their own (`NotADirectory`, as Rust's), and a word of its own for a name.

8. **A list's refinement once it's empty** (`regex`'s friction log):

   ```rust
   struct T { at: usize, items: List<{ s: usize | s <= at }> }

   fn reset(t: &mut T, at: usize) {
       t.items.clear();
       t.at = at; // error: can't prove `s <= at` for field `items` of `T`
   }
   ```

   `clear` ensures `len() == 0`, but what's proved of a list's values isn't proved again of none.
   So `regex`'s `Threads::clear` takes an `at` no less than it had, and each search makes its
   lists of threads anew, where its `Cache` would keep them: in tgrep, every line a literal of the
   pattern is on, and every line for a pattern with none. On 12 threads, that's what glibc's
   `malloc` locks against: tgrep's alternation in Linux's `drivers/net` spent 6 to 10 s in the
   kernel, where one thread spends 0.05, before `regex` looked for literals first. Once the step
   is in, `regex`'s `Cache` keeps them.

## Under Later

- A drop that uses only what the drops it reaches can reach (`backlog/drop-check.md`).
- Waiting without spinning (`backlog/waiting.md`), which t-life and t-metal want too.
- Slice patterns, a sort, `-w`'s half word boundaries in `regex`, T's C for a Pike VM, at half
  Rust's speed, a byte's place at `memchr`'s, and glibc's `malloc` on many threads.

## Left as it is

- **`b"abc"` is a `&[u8]`, not a `&[u8; 3]`.** Rust's is a reference to an array, so `*b"abc"`
  is an array to change. One test of t-grep's wanted it, and took `List::from_slice`; until a
  second program does.
- **An `ensures` for `Ok` alone.** t-grep's `make_room` makes room or gives an `Err`, and an
  `ensures` must hold on both, so its caller checks the room again, at run time, which costs
  nothing that shows. A refinement of the result, `{ r: Result<..> | r.is_err() || .. }`, says
  it where it can name what it needs.
- **The interpreter, on a regex**: `-c e` of 79 KB takes 45 s, so t-grep's tests run the files
  bigger than its buffer compiled only. It's linear, 0.4 to 0.7 ms a byte past 1.9 s of checking,
  and the interpreter is slow everywhere, as the README says: a `while` loop that looks for a byte
  takes about 3 µs a byte in it, 6,000 times its compiled time, and a Pike VM does a few hundred
  steps of the interpreter's at each byte.
- **A parameter named as a function hides it**, as in Rust: `fn glob(glob: &[u8], ..)` can't
  call itself.
- **Word bytes and cases are ASCII's** in `regex`, and so in `-w` and `-i`: by `regex`'s design,
  which Unicode's tables would change. t-grep's README says where it isn't ripgrep.
- **A name that isn't UTF-8** is an error in its place (D3 of `docs/136-directories.md`), where
  ripgrep searches the file. A path of bytes once someone needs to open one.
- **`u64` has no `saturating_add` method**: it's `core::num::saturating_add(a, b)`, as
  `checked_add` is, which t-grep found. Later has `usize::MAX`, hard to find, the same want.
