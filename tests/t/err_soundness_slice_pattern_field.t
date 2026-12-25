// `high` names `low`, so what's written to it alone could break it.
struct Range { low: u8, high: { h: u8 | low < h } }

fn f(xs: &mut [Range]) {
    if let [Range { low, .. }, ..] = xs {
        *low = 200;
    }
}

fn main() {}
// error: can't bind `low` by `&mut`: the refinement of field `high` of `Range` names it, which a write through the reference could break
