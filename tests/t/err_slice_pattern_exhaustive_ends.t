// A slice of one `false` starts with no `true` and ends with none.
fn f(xs: &[bool]) -> u8 {
    match xs {
        [] => 0,
        [true, ..] => 1,
        [.., true] => 2,
        [_, _, ..] => 3,
    }
}

fn main() {}
// error: non-exhaustive `match`: `[false]` not covered
