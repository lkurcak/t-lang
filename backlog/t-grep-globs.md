[← Backlog](../BACKLOG.md)

# A `.gitignore` line that hangs t-grep

Found by the review of t-grep, 26 Dec 2026, on t 0.152.0.

`glob` (`ignore.t`) calls itself at each place a `*` could end, for every `*` in the pattern. So a
name that a pattern of many `*`s nearly matches takes time by a power of its length. With a file
named by 60 `a`s, and this one line in the `.gitignore` beside it:

| line | tgrep | ripgrep 14.1.0 |
|---|---:|---:|
| `*a*a*a*a*b` | 0.03 s | 0.005 s |
| `*a*a*a*a*a*a*b` | 1.9 | 0.005 |
| `*a*a*a*a*a*a*a*b` | 13.5 | 0.005 |
| `*a*a*a*a*a*a*a*a*b` | over 60, stopped | 0.005 |

`git status` takes 0.002 s with the last two. A tree from anyone else can hold such a line, and
tgrep reads it unasked. `any_depth` tries each `**/` the same way. It was so before t-grep#16 too,
which kept what the matcher does.

## What to do

Go back only to the last `*`, for a byte more, or, once that's at a `/`, to the last `**/`, for a
directory more. What came before either has matched as early as it can, so going back further finds
nothing new. It's a loop, with no recursion:

```rust
fn glob(pattern: &[u8], s: &[u8]) -> bool with {} {
    let mut p = pattern;
    let mut s = s;
    // At the start of `s` or just after a `/`, where `**` is any directories.
    let mut start = true;
    let mut star: Option<(&[u8], &[u8])> = None;
    let mut dirs: Option<(&[u8], &[u8])> = None;
    loop {
        match p {
            [] if s.is_empty() => return true,
            [b'*', b'*'] if start => return true,
            [b'*', b'*', b'/', rest @ ..] if start => {
                dirs = Some((rest, s));
                star = None;
                p = rest;
                continue;
            },
            [b'*', rest @ ..] => {
                star = Some((rest, s));
                start = false;
                p = rest;
                continue;
            },
            _ => {},
        }
        if let Some((rest, tail, after)) = one(p, s) {
            p = rest;
            s = tail;
            start = after;
        } else if let Some((rest, [b, tail @ ..])) = star && *b != b'/' {
            star = Some((rest, tail));
            start = false;
            p = rest;
            s = tail;
        } else if let Some((rest, from)) = dirs && let Some(tail) = inner(from) {
            dirs = Some((rest, tail));
            star = None;
            start = true;
            p = rest;
            s = tail;
        } else {
            return false;
        }
    }
}
```

`one` matches what isn't a `*` (`?`, a class, a byte) with the first byte of `s`, and gives what's
left of both and whether that byte was a `/`. `inner` gives what's after the first `/`. `any_depth`
and `literal` go. The file is 15 lines longer.

Tried in a copy:

- It checks with `--deny-warnings`, and all 36 tests pass.
- It agrees with today's `glob` on 173 million pairs: every pattern of up to five of
  ``*?[]!/\a-b`` with every string of up to four of ``a/b\]-``. And it agrees with git on 3,600
  random trees, but for `[[:alpha:]]`, which today's doesn't read either.
- Four, eight and sixteen `*a`s before the `*b` each take 0.002 s.

`globs` in `ignore.t` gets a case like the table's last, which hangs today.
