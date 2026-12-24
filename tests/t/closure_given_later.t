// A closure's captures are worked out after those of each closure they're
// worked out from, wherever each is written: whether a value of a closure's
// type is moved or copied, whether it may be thrown away and how it's
// called are what that closure captures (docs/06c-closures.md, L4). Each of
// these stopped `t` 0.145.1, "`{closure}: core::mem::Copy` asked before the
// closure's captures were known".
use alloc::boxed::Box;

mod kept {
    // A struct with a field only this module sees: taken apart elsewhere
    // only if it's `Discard`, which it is if `T` is.
    #[derive(Discard)]
    pub struct Kept<T> { pub name: alloc::boxed::Box<u64>, pub extra: Option<T>, hidden: u8 }

    pub fn new<T>(n: u64) -> Kept<T> with alloc {
        Kept { name: alloc::boxed::Box::new(n), extra: None, hidden: 0 }
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let s = Box::new(41u64);
    // Given a closure written after it. `keep` holds a reference, so it's
    // `Copy`: `id` copies `k`, and `keep` is still there after.
    let id = |k| k;
    let keep = || *s + 1;
    let same = id(keep);
    out.line(&same())?;                         // expect: 42
    out.line(&keep())?;                         // expect: 42
    // One that isn't `Copy`, as it holds a box: moved.
    let id = |k| k;
    let boxed = Box::new(7u64);
    let owns = move || *boxed;
    let same = id(owns);
    out.line(&same())?;                         // expect: 7
    // At two removes: `outer`'s captures wait for `inner`'s, as it hands
    // `k` on, and those for `keep`'s.
    let inner = |k| k;
    let outer = |k| inner(k);
    let keep = || *s + 2;
    let same = outer(keep);
    out.line(&same())?;                         // expect: 43
    // A `move` closure of a variable later given a closure: it takes a
    // copy, as that closure captures nothing.
    let mut slot = None;
    let empty = move || slot.is_none();
    slot = Some(|| 1u8);
    out.line(&empty())?;                        // expect: true
    out.line(&empty())?;                        // expect: true
    out.line(&slot.is_none())?;                 // expect: false
    // One that isn't `Copy`: moved in, and given again after.
    let mut slot = None;
    let empty = || {
        let taken = slot;
        taken.is_none()
    };
    out.line(&empty())?;                        // expect: true
    slot = Some(move || *s);
    out.line(&slot.is_none())?;                 // expect: false
    let Some(read) = slot else { return Ok(()) };
    out.line(&read())?;                         // expect: 41
    // Taken apart by a pattern: whether that moves it is whether it may be
    // thrown away. It may, so `full` borrows `slot`, and can be called
    // again.
    let mut slot = None;
    let full = || match slot { Some(_) => 1u8, None => 0u8 };
    out.line(&full())?;                         // expect: 0
    out.line(&full())?;                         // expect: 0
    slot = Some(|| 2u8);
    out.line(&slot.is_none())?;                 // expect: false
    // A closure asked for before the one written in its body, and before
    // one it calls: `whole` captures what `part` does, `n` by `&mut`, and
    // takes `first` as calling it needs. Nothing asks what `part`'s type
    // is, behind a `&mut`: it's waited for as it's written there.
    let t = Box::new(40u64);
    let mut n = 1u8;
    let id = |k| k;
    let first = || *t + 1;
    let whole = || {
        let part = &mut || {
            n = 2;
        };
        part();
        first()
    };
    let mut same = id(whole);
    out.line(&same())?;                         // expect: 41
    out.line(&n)?;                              // expect: 2
    // Called through a `&mut` by a closure asked for before it.
    let id = |k| k;
    let mut set = || {
        n = 3;
        n
    };
    let r = &mut set;
    let call = || r();
    let mut same = id(call);
    out.line(&same())?;                         // expect: 3
    // A field moved out of a struct with a field that can't be seen here:
    // out of it alone, as the struct is `Discard`, which the closure in its
    // type decides.
    let mut k = kept::new(5);
    let name = move || *k.name;
    k.extra = Some(|| 2u8);
    out.line(&name())?;                         // expect: 5
    // Only what a body does something with is asked: `low` names `pair`,
    // whose type has `high`'s in it, and captures `pair.0`. So `high`,
    // which holds `low`, can go in `pair.1`.
    let mut pair = (1u8, None);
    let low = || pair.0;
    let high = move || low() + 1;
    out.line(&high())?;                         // expect: 2
    pair.1 = Some(high);
    Ok(())
}
