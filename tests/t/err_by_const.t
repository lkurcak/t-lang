// What a const's value is may not rest on what it's said to be, by what's
// never run any more than by what is (docs/139-by.md, lemma B4).
const X: { x: u32 | x > 5 && x == 0 } = zero();
fn zero() -> { r: u32 | r > 5 && r == 0 } with {} ends {
    by so_it_says();
    0
}
fn so_it_says() -> { r: u32 | r > 5 && r == 0 } with {} ends { X }
fn main() {
    let _x = X;
}
// error: the value of const `X` depends on itself: working it out needs it
