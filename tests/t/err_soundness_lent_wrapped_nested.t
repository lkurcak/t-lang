// A `&mut` to a value that holds a reference a call gave: what the callee
// may write behind the inner reference is what's declared there, the
// place's declaration or one of the values the call had, not "anything".
#[derive(Discard)]
struct S { a: { v: u8 | v < 3 } }

fn give<'a, T: Discard>(a: &'a mut T, v: T) -> &'a mut T with {} {
    let _ = v;
    a
}

fn bad(o: &mut Option<&mut u8>) with {} {
    if let Some(r) = o {
        **r = 99;
    }
}

fn main() with {} {
    let mut s = S { a: 1 };
    let mut o = Some(give(&mut s.a, 2));
    bad(&mut o);
    let _ = s;
}
// error: can't prove `v < 3` of what `bad` may write behind argument `o`
