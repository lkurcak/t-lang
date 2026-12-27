[← Backlog](../BACKLOG.md)

# `&m` of a `&mut`, where a `&&T` is wanted

Found by the review of T of 27 Dec 2026, on 0.152.4. Safe code can read memory that was freed, and
write through a `&`:

```rust
use alloc::list::List;

fn get<'a, 'b>(s: &'a &'b List<u64>) -> &'b List<u64> { *s }

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut a = List::from_slice([1u64, 2, 3].as_slice());
    let m = &mut a;
    let r = get(&m).as_slice();
    *m = List::new();
    out.line(r.get(2).unwrap_or(&0))
}
```

`t check` takes it, `t run --interp` says "type soundness violated", and AddressSanitizer
"heap-use-after-free". So does 0.35.0, the oldest release that was tried and could read it. The other
way, `set(&mut m, &b); *m = 5;`, where `set` is `fn(slot: &'a mut &'b u8, v: &'b u8)`, writes 5 into
`b`, which isn't `mut`.

## Why

`m` is coerced there, from a `&'b mut List<u64>` to a `&'b List<u64>`, which should borrow `*m` again.
The checker notes that on `m`, inside the `&m`, and the borrow checker's lowering of `&x` never looks
for a note on `x`: it lends `m` itself (`place`, `src/borrowck/build.rs`). Then `relate`
(`src/borrowck/regions.rs`) takes a `&'b mut T` for a `&'b T` without a word. So `get` gives a
`&'b List<u64>`, good for as long as `m`'s own lifetime, and nothing says `*m` is lent.

Where the types differ by more than the `mut`, `relate` stops `t check`, "relating `str` to `&str`", and
that happens in programs anyone could write: `value(boxed(&b))`, of a function that gives a `&Box<u8>`
where a `&u8` is wanted, or `let s: &str = m;` of a `&mut &str`.

`err_soundness_coerce_ref_ref_arg.t` and the 7 beside it in `tests/t` have what's coerced as the
argument itself, never behind a `&` of its own.

## What was tried

[The patch](coerced-lends/coerced.patch):

- `lent` is what `&x` and `&mut x` borrow: `x`'s place, or, where `x` is coerced, a temporary that holds
  what it is as that. A `let` with a type and an argument go through it too.
- `place` gives what's there before any coercion. It coerced what a call gave, and its caller did again.
- `relate` takes no `&mut` for a `&`, so a place that's still missed stops `t check` and isn't a hole.

[`chains.py`](coerced-lends/chains.py) writes each chain of `&`, `&mut` and `Box` up to three long, in
each place where a shorter one is wanted, honest and with a lie, a write to what's lent. Of 64,770
programs:

| | 0.152.4 | with the patch |
|---|---|---|
| lies taken | 32 | 0 |
| lies that stop `t check` | 2,497 | 0 |
| honest ones taken | 3,154 | 4,822 |
| honest ones that stop it | 1,869 | 0 |

The rest are refused. 13,770 more, the lies of a `&'static str`, are left out:
it's copied out of what's lent, so they're right. The whole suite passes with this patch and the other
three of the same review, T's 11 programs check, and `t check` takes what it did, of `fn main() {}` and
of t-fmt's `main.t`.

## What's left

- `set(&mut m, &b)` now changes a temporary, and `m` still points to `a`. It's sound, and no use to
  anyone. rustc refuses it, "mismatched types", and T's checker could too, by coercing nothing behind a
  `&mut`. That's the better end, and wasn't tried. (rustc refuses `get(&m)` as well, so to coerce
  nothing behind a `&` either is the other way to close the hole, at the cost of what's taken today.)
- `get(if yes { &m } else { &z })` is refused, as the temporary ends with its branch, where 0.152.4 took
  it, lie or not. Eight of the honest programs above are of that kind, and no other that 0.152.4 took is
  refused. Both `t` and rustc refuse a temporary written there, `&&*m`, already.
- `chains.py` is to be a family of `tests/generated`, as `CLAUDE.md` asks of a rule. It's read with
  [`bulk.rs`](mutants-in-process.md).

It changes what `t` takes, so it's a release.
