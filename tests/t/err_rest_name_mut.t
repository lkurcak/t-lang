fn f(xs: &[u8]) -> usize {
    match xs {
        [_, mut rest @ ..] => rest.len(),
        _ => 0,
    }
}

fn main() {}
// error: `rest` can't be `mut` here: it's bound by reference, as the pattern looks through a reference to get to it
