// It's a statement, or what a block ends with, and gives nothing.
fn three() -> { n: u32 | n == 3 } with {} ends { 3 }
fn main() {
    let x = by three();
}
// error: expected `;`, found `three`
