[← Backlog](../BACKLOG.md)

# t-grep's docs behind its code

Found by the review of t-grep, 26 Dec 2026, on t 0.152.0, beside ripgrep 14.1.0 and GNU grep 3.11.

## What the code no longer does

- **The README's first example** shows `pool.t:37: jobs: Mutex<Deque<Job>>,` and `pool.t:44`. It's
  `pool.t:51: jobs: Mutex<Queue>,` and `pool.t:56` since t-grep#14, and `-c 'fn [a-z_]+\('` finds
  14 in `pool.t`, not 13. The last review found the same example stale. It searches t-grep's own
  source, so any change to that can make it wrong, and nothing runs it. Take the two examples from
  `main.run` instead, on `tests/tree`, where `t test` checks what they print.
- **FRICTION.md, "Threads on a shared queue"**: a `Mutex<Deque<Job>>`, an `Atomic<usize>` of how many
  are in it and an `Atomic<bool>` that the walk is over. Since t-grep#14 it's a `Mutex<Queue>`, which
  holds both, and a `Condvar`, as "No way to wait but spinning" says further down.
- **FRICTION.md, "Nothing panics"**: the globs are matched "through `first` and `last`, which give
  `Option<(u8, &[u8])>` from `split_at`". t-grep#16 made them slice patterns.
- **`search.t`'s first lines**: `regex` finds a literal "without running its VM". It's the lazy DFA
  that would run, and `candidate` goes by the bytes a match can start with too, if there's no
  literal.
- **The README's "Speed"**: "up to 2.6 times the CPU of one thread, as its threads spun". On Linux's
  tree, twelve threads now take 1.4 to 1.9 times it: 1.67 s for `-c PM_RESUME`, where one takes
  1.01, 2.45 and 1.75 for the alternation, 2.58 and 1.33 for `'static int'`. The tables' times
  hold, within 0.06 s.

## What "Where it isn't ripgrep" leaves out

- **UTF-16.** ripgrep reads a file that starts with UTF-16's byte order mark as text. To tgrep it's
  binary, as it has 0 bytes, and so it is to GNU grep.
- **UTF-8's byte order mark.** ripgrep leaves it out, so `^hit` matches the first line of a file
  that starts with it. In tgrep and GNU grep it doesn't.
- **A `\n` in the pattern.** `tgrep 'foo\nbar'` finds nothing, without a word, and ends with 1.
  ripgrep says that a `\n` isn't allowed, and ends with 2.
- **What git reads in a `.gitignore` and neither tgrep nor ripgrep does**: `[[:alpha:]]`, and `***/`
  as `**/`. `ignore.t` says "Each line is a glob, as git reads it".
