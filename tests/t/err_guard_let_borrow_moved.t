use alloc::list::List;

// What a guard's `let` borrows of what the pattern binds is borrowed from
// the value matched, which the arm then moves out of.
fn f(o: Option<List<u8>>) -> u8 {
    match o {
        Some(v) if let Some(w) = v.get(0) => {
            let l = v;
            let _ = l.len();
            *w
        },
        _ => 0,
    }
}

fn main() {
    let _ = f(None);
}
// error: cannot move out of `o.0` while `o.0` is borrowed
