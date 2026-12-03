// A call that gives back a `&mut T` it was lent may have written there one
// of the values of `T` it was given, so what's declared behind its result
// is "what's declared of the place lent, or one of those values". Given on
// in an `Option`, that was widened, as what a `let` declares is, and the
// value's case became "anything": so `bad` could write 99 into a field
// declared below 3 (since 0.78.0 or before; retrospective 23).
#[derive(Discard)]
struct S { a: { v: u8 | v < 3 } }

fn give<'a, T: Discard>(a: &'a mut T, v: T) -> &'a mut T with {} {
    let _ = v;
    a
}

fn bad(r: Option<&mut u8>) with {} {
    if let Some(r) = r {
        *r = 99;
    }
}

fn main() with {} {
    let mut s = S { a: 1 };
    bad(Some(give(&mut s.a, 2)));
    let _ = s;
}
// error: can't prove `v < 3` of what `bad` may write behind argument `r`
