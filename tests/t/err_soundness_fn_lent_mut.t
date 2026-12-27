// A function that can't panic is used as one that may, but not by `&mut`:
// one that does could then be written there, and be called by a `main` that
// says it can't panic (since 0.35.0 or before).
fn one() -> u8 { 1 }

fn boom() -> u8 with panic { panic("boom") }

fn set(slot: &mut fn() -> u8 with panic) {
    *slot = boom;
}

fn main() with {} {
    let mut f: fn() -> u8 = one;
    set(&mut f);
    let _n = f();
}
// error: expected `fn() -> u8 with panic`, found `fn() -> u8`
