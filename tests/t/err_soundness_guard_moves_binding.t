use alloc::string::String;

fn take(s: String) -> bool { s.len() > 2 }

// A guard can't move what its arm's pattern binds: it's bound once the
// guard holds, and the arms after may need the value whole.
fn f(o: Option<String>) -> usize {
    match o {
        Some(s) if take(s) => 1,
        Some(s) => s.len(),
        None => 0,
    }
}

fn main() {
    let _ = f(None);
}
// error: cannot move `s` in its arm's guard: what the pattern binds is only read there, as it's bound once the guard holds
