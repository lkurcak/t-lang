[← Backlog](../BACKLOG.md)

# `regex`'s speed, and t-grep's

The last part of a grep of T's (Done) timed `tgrep` beside ripgrep and GNU grep. It finds what
they find, file for file, and on one thread takes 6 to 115 times ripgrep's time: t-libs' `regex`
steps a Pike VM through every byte of every line, where ripgrep skips to a literal. The same VM
written in Rust takes half T's time, so T's C costs about 2 of those 6 to 115.

## The timings

`tgrep` built by `t` 0.144.0 with `--release` (clang 18.1.3, `-O3`), ripgrep 14.1.0, GNU grep
3.11, on an AMD Threadripper PRO 3975WX (32 cores, 64 threads), the files in memory: seconds,
best of 3 after one not timed, with t-grep's `bench/run.py`. All three search every file,
hidden ones and those a `.gitignore` leaves out too (`--hidden --no-ignore`; GNU grep `-r -I`,
with `LC_ALL=C`), and what each prints is what ripgrep does, sorted, in every row but one, below.

t-lang's tree at fd9cc25, by `git archive`: 4,088 files, 14 MB of text.

| pattern | tgrep, 1 thread | ripgrep, 1 | GNU grep | tgrep, 12 | ripgrep, 12 |
|---|---:|---:|---:|---:|---:|
| `-c 'fn [a-z_]+\('` | 0.377 | 0.064 | 0.052 | 0.076 | 0.015 |
| `-c Checker` | 0.372 | 0.036 | 0.040 | 0.074 | 0.011 |
| `-c qwertyzzy`, in no file | 0.368 | 0.035 | 0.037 | 0.075 | 0.012 |
| `-c -i checker` | 0.410 | 0.039 | 0.041 | 0.080 | 0.012 |
| `-c -w self` | 0.364 | 0.046 | 0.042 | 0.076 | 0.012 |
| `-c 'Refine\|Checker\|Walk'` | 0.802 | 0.037 | 0.043 | 0.167 | 0.011 |
| `-c -v e` | 0.207 | 0.078 | 0.046 | 0.057 | 0.016 |
| `'fn '`, 17,246 lines printed | 0.371 | 0.066 | 0.052 | 0.077 | 0.017 |

Linux 6.12, kernel.org's tarball: 86,618 files, 1.6 GB.

| pattern | tgrep, 1 thread | ripgrep, 1 | GNU grep | tgrep, 12 | ripgrep, 12 |
|---|---:|---:|---:|---:|---:|
| `-c PM_RESUME` | 36.3 | 0.85 | 1.14 | 3.22 | 0.11 |
| `-c qwertyzzy`, in no file | 35.0 | 0.84 | 0.95 | 3.11 | 0.11 |
| `-c -i pm_resume` | 40.4 | 0.93 | 1.46 | 3.57 | 0.12 |
| `-c -w PM_RESUME` | 36.4 | 0.84 | 1.14 | 3.22 | 0.11 |
| `-c '[A-Z]+_RESUME'` | 42.2 | 0.86 | 1.17 | 3.74 | 0.11 |
| `-c 'ERR_SYS\|PME_TURN_OFF\|LINK_REQ_RST\|CFG_BME_EVT'` | 107.4 | 0.93 | 1.96 | 27.0 | 0.12 |
| `-c '[A-Za-z0-9_]{5}\s+[A-Za-z0-9_]{5}\s+[A-Za-z0-9_]{5}'` | 91.0 | 3.41 | 4.55 | 13.3 | 0.34 |
| `'static int'`, 225,511 lines printed | 34.9 | 1.15 | 1.18 | 3.13 | 0.15 |

So on one thread tgrep takes 6 to 22 times ripgrep's time on t-lang's tree (`-v e` 2.7, as nearly
every line matches at once) and 27 to 115 on Linux's. In the pattern of classes, ripgrep's `\s`
is Unicode's, and a no-break space makes its count differ in some files: tgrep's counts are GNU
grep's, and ripgrep's with `(?-u)`, in every file.

## Where the time goes

- **The VM, at every byte.** gprof of `tgrep -j1 -c qwertyzzy` over t-lang's text as one file
  (14 MB): 28 million `List::push`es of a thread and 14 million `Threads::add`s, two and one at
  each byte, and nearly all the time in `vm.t`'s `search`. `-c ''`, which matches at each line's
  start, takes 0.03 s of the 0.35: reading, splitting into lines and starting a search on each.
- **The algorithm.** `vm.t`'s VM ported line for line to Rust takes 11 ns a byte on those lines,
  regex-automata's own `PikeVM` 17 to 20, Rust's `regex::bytes` 0.5 (it skips to a literal, or
  runs a DFA), and memchr's `memmem` over each file 0.04. ripgrep searches a buffer of many lines
  at once, and looks for the lines around a match only once it has one.
- **T's C.** In tgrep the VM takes 22 to 25 ns a byte, twice the Rust port's. `List::push` and
  `Threads::add` stay calls; built with `T_LANG_CFLAGS='-mllvm -inline-threshold=2000'` tgrep
  takes 0.26 s on the file where it took 0.35. (Later: "T's C for a Pike VM".) A loop of T's
  that looks for a byte, `while i < s.len() { if s[i] == b ..`, takes 0.47 ns a byte, the same in
  C 0.24, and glibc's `memchr` 0.016.
- **Threads.** Twelve threads take tgrep's time down 5 times on t-lang's tree and 11 on Linux's
  for a literal, ripgrep's 4 and 8, with little spinning: 38.6 s of CPU on 12 threads where one
  took 36.6. Not for the alternation, 4 times, nor the pattern of classes, 7: there, 12 threads
  use 3 and 1.8 times one thread's CPU. In `drivers/net`, the alternation on 12 threads spends
  6 to 10 s in the kernel where one thread spends 0.05, with 670,000 to 1,150,000 voluntary
  context switches, threads asleep in `futex_wait_queue`: glibc's `malloc`, which T's hosted
  runtime calls, under `regex`'s lists of threads, made and grown anew at every search, every
  line. With mimalloc preloaded, the same binary spends 0.05 s there, and takes 1.28 s where it
  took 2.28. The lists are made anew because a `Cache` can't keep them ("What t-grep found").
- **Not the walk.** `-l '^'`, which opens each file and reads its start, takes tgrep 0.031 s on
  t-lang's tree, GNU grep 0.032 and ripgrep 0.061.

## A skip to the first byte, tried

When no thread is alive, `search` can skip to the next place of the byte every match starts with,
if the program starts with a `Range` of one byte: 15 lines in `vm.t`, `first_byte` and a `find`,
which checked as written, no fact asked for. Every count the same:

| pattern, one thread | tgrep | with the skip | ripgrep | GNU grep |
|---|---:|---:|---:|---:|
| t-lang's tree, `-c Checker` | 0.372 | 0.061 | 0.036 | 0.040 |
| t-lang's tree, `-c qwertyzzy` | 0.368 | 0.057 | 0.035 | 0.037 |
| t-lang's tree, `-c 'fn [a-z_]+\('` | 0.377 | 0.084 | 0.064 | 0.052 |
| t-lang's tree, `'fn '`, lines printed | 0.371 | 0.078 | 0.066 | 0.052 |
| Linux's, `-c PM_RESUME` | 36.3 | 4.76 | 0.85 | 1.14 |
| Linux's, `-c qwertyzzy` | 35.0 | 3.75 | 0.84 | 0.95 |
| Linux's, `-c -w PM_RESUME` | 36.4 | 4.91 | 0.84 | 1.14 |
| Linux's, `'static int'`, lines printed | 34.9 | 6.47 | 1.15 | 1.18 |

On 12 threads, t-lang's `-c Checker` takes 0.013 s, ripgrep's 0.011, and Linux's `-c PM_RESUME`
0.50, ripgrep's 0.11. What's left on Linux is its 39.6 million lines: `-c ''`, which starts a
search at each and matches at once, takes 3.9 s on one thread, and `-l '^'`, the walk and each
file's first read, 0.93 (ripgrep 1.62, GNU grep 0.72). About 75 ns a line, a search's start and
its lists, as tgrep searches each line apart.

An alternation, `-i` and a class have no one first byte, and take what they did.

## What to do

In t-libs' `regex` and in t-grep, each timed again with `bench/run.py` on both trees, t-grep's
README saying the numbers:

1. The skip above, then a set of first bytes, as a table of 256 (an alternation's, `-i`'s, a
   class's), and a literal a match must hold where it doesn't start with one
   (`[A-Z]+_RESUME`'s `_RESUME`): found, then the VM run on its line alone.
2. tgrep searching a buffer whole, not each line: once the VM is skipped, what's left is about
   75 ns a line, 3 s of Linux's 4.8 on one thread. It wants `regex` to find a match in a buffer
   and tgrep to find its line, or a search that stops at a line's end (`(?m)` with classes that
   leave the `\n` out: "What `regex` gives the program" in the grep's plan, now in git).
3. Then, for what no literal helps, as `-c -v e` and a pattern of classes alone: a lazy DFA,
   `table[state * 256 + byte]`, the shape the checker doesn't prove in nested loops (Later, "An
   index into a slice in three nested `for` loops").

The aim is ripgrep's time within twice on one thread for the patterns with a literal, on both
trees. `regex`'s friction log's "Speed — unsure" gets what this found, and t-libs' `CLAUDE.md`,
which sends a reader to the grep's plan, `backlog/grep.md`, gone, sends them to t-grep.
