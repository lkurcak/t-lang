// What a call leaves behind a `&mut` whose place isn't known, as this `push` into a field of
// `rows[0]`, isn't what was there before it, or its postcondition would contradict that.
use alloc::list::List;

#[derive(Discard)]
struct Row { items: List<u8> }

fn main() with alloc {
    let mut rows: List<Row> = List::new();
    rows.push(Row { items: List::new() });
    rows[0].items.push(9);
    let a = [0u8];
    let _x = a[1];
}
// error: can't prove `i < self.len()` for argument `i` of `index`
