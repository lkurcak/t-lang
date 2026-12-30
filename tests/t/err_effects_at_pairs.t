// `f` calls itself at a type twice as big, which isn't allowed, and so is what
// it does, a call of an `impl Fn()` made of one: that's said before they're
// worked out, as each time round took twice as long (`t check` didn't end, to
// 0.154.1).
fn hold<T: Discard + Copy>(_t: T) -> impl Fn() + Discard { || () }

fn f<T: Discard + Copy>(n: u64, t: T) {
    hold(t)();
    if n > 0 { f(n - 1, (t, t)); }
}

fn main() { f(3, 1u8); }
// error: polymorphic recursion: `f` uses itself with `T` = `(T, T)`, a bigger type each time round, so monomorphising it would never end
