[← Backlog](../BACKLOG.md)

# A closure that calls one which captured a `&str` panics `t`

Found writing the book's chapter 9, on 0.145.0. This program makes `t check` panic, where it
should check:

```text
fn run<G: FnOnce() -> usize>(g: G) -> usize { g() }

fn main() {
    let pattern = "a";
    let keep = || pattern.len();
    let _ = run(|| keep());
}
```

```text
thread 'main' panicked at src/borrowck/regions.rs:813:14:
internal error: entered unreachable code: region `Erased` wasn't numbered
```

`var` is reached from `Regions::outlives`, `require` and `well_formed`, called by
`Builder::fn_value` (`src/borrowck/build`), by way of `operand_unreified`.

What it takes, and what it doesn't:

- The inner closure captures a `&'static str`. With `let n = 5usize; let pattern = &n;` and
  `|| *pattern` it checks, and with a `u32` captured it checks.
- The outer closure is handed to a generic function, `run` or `Threads::spawn`. `let both = ||
  keep(); both()` checks.
- `run(keep)`, the inner closure handed over itself, checks.
- It needn't call it: `os.threads.spawn(|| ask(&keep))`, with `fn ask<F: Fn(&str) -> bool>(keep:
  &F)`, panics too. That's how the book met it, a thread for each file of a grep, each lent the
  closure that says which lines are wanted.

The book's chapter 9 hands its threads the pattern, a `&str`, in place of the closure. When this
is fixed, its grep can keep chapter 8's `keep`, and `book/NEXT.md` says so.
