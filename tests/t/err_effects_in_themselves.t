// What `again` gives may do what the closure it's made of does, for all its
// type says, and that's what `f` does: `f`'s effects would be `<impl Fn() ..
// as FnOnce>::e` of a type with them in it. Each time round they were twice as
// big, and `t check` never ended, to 0.154.1.
fn again<F: Fn() + Discard>(f: F) -> impl Fn() + Discard { move || f() }

fn f(n: u64) {
    let g = again(move || if n > 0 { f(n - 1) });
    g();
}

fn main() { f(3); }
// error: can't infer the effects of `f`, which would have themselves in them: `g` may do whatever what it's made of does, and that calls `f` again
