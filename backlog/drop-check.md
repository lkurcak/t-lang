[← Backlog](../BACKLOG.md)

# A drop that uses only what the drops it reaches can reach

From t-grep's `FRICTION.md` ("A value's drop at the end of its scope is a use of its borrows"),
reproduced on 0.144.0:

```rust
use alloc::list::List;

#[derive(Discard)]
struct Shared { n: usize }

impl Shared {
    fn into_n(self) -> usize { self.n }
}

#[derive(Discard)]
struct Walk<'a> { s: &'a Shared, l: List<u8> }

fn main() with alloc {
    let shared = Shared { n: 1 };
    let walk = Walk { s: &shared, l: List::new() };
    let k = walk.s.n + walk.l.len();
    let n = shared.into_n(); // error: cannot move out of `shared` while `shared` is borrowed
}
```

The note says `walk` "is dropped here, which may call a `discard` that uses what it borrows".
Without the `List<u8>` it checks. `Walk` has no `discard` of its own, and the one drop it reaches,
the list's, holds no reference, so nothing at the end of `main` can use `shared`: Rust's drop
check, RFC 1238's, accepts it. t-grep moved its threads and its walk into a function of their own,
so that `walk` is gone before `shared` is taken apart.

Step 20 chose the conservative check, "any drop that may reach a `discard` of its own uses the
whole value", and said that relaxing it later accepts more programs and breaks none ("Conservative
drop check" in `docs/20-destructors.md`). The relaxation is RFC 1238's: a value with no `discard`
of its own uses, as it's dropped, what its fields' drops use, field by field, and a type's
parameter whose values its `discard` can't reach is free to dangle. `#[may_dangle]`, the promise a
list would make, is another step (`docs/20-destructors.md`'s table, and `docs/46-unsafe-cell.md`).
