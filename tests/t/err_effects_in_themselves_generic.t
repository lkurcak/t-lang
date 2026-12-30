// As `err_effects_in_themselves.t`, of a generic function, and of what's given
// twice, so each time round it's nine times as big.
fn again<F: Fn() + Discard>(f: F) -> impl Fn() + Discard { move || f() }

fn f<G: Fn() + Discard + Copy>(n: u64, g: G) {
    let c = again(again(move || if n > 0 { f(n - 1, g) }));
    c();
}

fn main() { f(3, || ()); }
// error: can't infer the effects of `f`, which would have themselves in them: `c` may do whatever what it's made of does, and that calls `f` again
