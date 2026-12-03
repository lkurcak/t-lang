// A reference a call gave, in a temporary that's lent: what may be written
// behind it is what's declared there, the place's declaration or one of the
// values the call had, not "anything" (`err_soundness_lent_wrapped_option.t`;
// accepted by 0.119.0 and before).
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

fn lent(s: &mut S) with {} {
    bad(&mut Some(give(&mut s.a, 2)));
}

fn as_mut(s: &mut S) with {} {
    if let Some(r) = Some(give(&mut s.a, 2)).as_mut() {
        **r = 99;
    }
}

fn main() {
    let mut s = S { a: 1 };
    lent(&mut s);
    as_mut(&mut s);
    let _ = s;
}
// error: can't prove `v < 3` of what `bad` may write behind argument `o`
// error: can't prove `v < 3` for what's written through `**r`
