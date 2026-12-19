// The note on a borrow kept by a drop names the value whose drop keeps it:
// `walk`, dropped at the end, which holds `&shared`. Not `early`, which
// held it too but is dropped before the move, nor `seen`, dropped after
// the move and before `walk`, which holds no reference (t-grep's,
// docs/137-t-grep-found.md).
use alloc::list::List;

struct Shared { n: u8 }

impl Shared {
    fn into_n(self) -> u8 {
        let Shared { n } = self;
        n
    }
}

#[derive(Discard)]
struct Walk<'a> { s: &'a Shared, l: List<u8> }

fn main() with alloc {
    let shared = Shared { n: 1 };
    let sh = &shared;
    {
        let early = Walk { s: sh, l: List::new() };
        let _ = early.s;
    }
    let walk = Walk { s: sh, l: List::new() };
    let seen: List<u8> = List::new();
    let _ = shared.into_n();
    let _ = walk.s;
    let _ = seen.len();
}
// error: `walk` is dropped here, which may call a `discard`
