[← Backlog](../BACKLOG.md)

# A lazy DFA for `regex`

t-libs' `regex` looks for literals first now, eight bytes at a time with t-libs' new `memchr`, and
t-grep searches a buffer at a time, running the Pike VM only on a line `Regex::candidate` points
to (t-libs#156, t-grep#2; Done). For a pattern with a literal, tgrep on one thread takes less than ripgrep's
time on t-lang's tree and 1.1 to 1.8 times it on Linux's, where it took 6 to 115 times. A pattern
with none still steps the VM through each byte a match can start at, 22 to 25 ns a byte: 87 s on
Linux's tree, where ripgrep takes 3.4.

## Where it is

`tgrep` built by `t` 0.144.0 with `--release` (clang 18), ripgrep 14.1.0, GNU grep 3.11, on the
Threadripper PRO 3975WX, the files in memory: seconds, best of 3 (5 on t-lang's tree), by t-grep's
`bench/run.py`, all three searching every file. The rest of the patterns are in t-grep's README,
and what they took before, in the version of this file at 90229b2.

| pattern, one thread | tgrep | ripgrep | GNU grep |
|---|---:|---:|---:|
| t-lang's tree, `-c Checker` | 0.032 | 0.036 | 0.040 |
| t-lang's tree, `-c -v e` | 0.049 | 0.077 | 0.046 |
| t-lang's tree, `-c '[A-Za-z0-9_]{5}\s+[A-Za-z0-9_]{5}\s+[A-Za-z0-9_]{5}'` | 0.65 | 0.060 | 0.070 |
| Linux's, `-c PM_RESUME` | 0.97 | 0.85 | 1.14 |
| Linux's, `-c -i pm_resume` | 1.34 | 0.94 | 1.47 |
| Linux's, `-c 'ERR_SYS\|PME_TURN_OFF\|LINK_REQ_RST\|CFG_BME_EVT'` | 1.72 | 0.94 | 1.96 |
| Linux's, `-c '[A-Za-z0-9_]{5}\s+[A-Za-z0-9_]{5}\s+[A-Za-z0-9_]{5}'` | 87.2 | 3.43 | 4.57 |

In the pattern of classes, ripgrep's `\s` is Unicode's, and a no-break space makes its count differ
in some files: tgrep's counts are GNU grep's. `-l '^'`, the walk and each file's first read, takes
tgrep 0.69 s on Linux's tree, ripgrep 1.63 and GNU grep 0.72.

## What to do

1. A lazy DFA in `regex`, as `regex-automata`'s `hybrid`: a state is a set of the NFA's
   instructions, made the first time a search reaches it, with 256 next states, one for each byte,
   `table[state * 256 + byte]`, kept in the `Cache` and cleared when it grows past a bound, the
   VM taking over if it's cleared too often. `is_match`, which is all tgrep asks of a line but for
   colors and `-w`, wants the DFA alone; `find` wants where a match starts too, which Rust's finds
   with a second DFA, of the pattern reversed, run back from where the first ended. Where it
   matches is where Rust's `regex` does: `tests/differential/`.
2. The table's index is the shape the checker doesn't prove in nested loops (Later, "An index
   into a slice in three nested `for` loops"): a refinement saying the table's length is the
   states' times 256, and a state less than their number, may carry it; or that item first.
3. Timed with `bench/run.py` on both trees, t-grep's README saying the numbers.

The aim: the pattern of classes within twice ripgrep's time on one thread, on both trees.

## What else is left

- The alternation of four literals, 1.8 times ripgrep's time on Linux's tree: the rarest bytes at
  one place of all four, `_` or `K`, are one byte in 25 of Linux's C, and each found is a look at
  four needles. ripgrep's Teddy looks for a few bytes of each literal at once, with vector
  instructions. Two places at once, eight bytes at a time in plain T (a byte of one with a byte of
  the other a gap after it), was tried and was slower: six comparisons a word for a `-i` needle's
  two sets of two. `-i pm_resume` is 1.4 times, looked for by `u` or `U`.
- Twelve threads: 1.5 to 1.8 times ripgrep's time on Linux's tree, with twice one thread's CPU,
  as they spin waiting for work ("Waiting without spinning", Later).
