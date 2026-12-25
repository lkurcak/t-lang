// The array goes as the function returns.
fn f<'a>(other: &'a u8) -> &'a u8 {
    let xs = [1u8, 2];
    let s: &[u8] = &xs;
    if let [.., x] = s { x } else { other }
}

fn main() {}
// error: `xs` doesn't live long enough: it goes away when the function returns, but it's borrowed for longer than that
