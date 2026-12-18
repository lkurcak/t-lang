[← Backlog](../BACKLOG.md)

# t-metal behind T

Found by the review of t-metal, 18 Dec 2026.

FRICTION.md was last brought up to date for t 0.113.0 (29 Nov). Since then the code has changed
under it twice, and T has added two things the code still works around. Each change below was tried
in a copy with t 0.143.0. Each checks with `--deny-warnings`, and `tests/run.sh` passes with the
same transcript.

## What FRICTION.md says that's no longer so

- **"the kernel's first test, `trap`'s `Hex`"** (its second entry). `Hex` went in 0.88.0, as the
  log's own small ones say. The test is `a_cause_is_sixteen_digits`.
- **"`into_ok()` where it can't fail"** (What worked). `into_ok` went in 0.103.0 (step 90), and
  `main.t` says `unwrap()`, which can't panic on a `Result<_, !>`. The bump to 0.103.0
  (t-metal#27) changed the code but not the log.
- **"t-libs' `hashmap` and `heap` list only `alloc`"** (What worked). Since t-metal#86 (0.139.0) the
  shell sorts its keys with alloc's heap, and it takes only `hashmap` from t-libs.
- **"No match guards (by design, docs/02)"**. Guards came in 0.137.0 (step 129). `command::parse`
  could be one `match`, `"help" if bare => Ok(Command::Help)`, as tried. But then each of the eight
  commands that take nothing is named twice, the second time for its usage. Whether that reads
  better is for the session doing it to decide, and the entry says which it chose.
- **"labelled"**, where the owner writes American. It's the one such word in t-metal. The forge
  check that the reviews of t-maze and t-life asked for would find it.

## What the code still works around

`shell/primes.t`'s sieve is two `while`s, each with an invariant that `composite.len() == n + 1`.
They can be two `for`s, with no invariant and nothing the checker can't prove:

```rust
for i in 2..=n {
    if !composite[i] {
        found.push(i as u32);
        for j in (i + i..n + 1).step_by(i) {
            composite[j] = true;
        }
    }
}
```

`..=` came in 0.126.0 (step 118) and `step_by` in 0.136.0 (step 128). `(i + i..=n).step_by(i)` is
refused with "`RangeInclusive<usize>` has no method `step_by`". That's a friction entry, and
evidence for the Later item that names `(a..=b).step_by(s)`.

Last, FRICTION.md's head, "Entries say what 0.86.0 (t-lang step 71) and 0.87.0 (step 72) fixed",
should say up to which `t` the entries are noted.
