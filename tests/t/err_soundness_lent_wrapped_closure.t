// What's declared behind a reference a call gave, kept by a closure that
// writes through it: as for one given on in a value
// (`err_soundness_lent_wrapped_option.t`), "the place's declaration, or one
// of the values the call had" mustn't become "anything".
#[derive(Discard)]
struct S { a: { v: u8 | v < 3 } }

fn give<'a, T: Discard>(a: &'a mut T, v: T) -> &'a mut T with {} {
    let _ = v;
    a
}

fn main() with {} {
    let mut s = S { a: 1 };
    let r = give(&mut s.a, 2);
    let mut set = move || {
        *r = 99;
    };
    set();
    let _ = s;
}
// error: can't prove `v < 3` for what's written through `*r`
