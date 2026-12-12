// What `old(..)` reads is kept four levels deep (docs/30-postconditions.md).
// Deeper, nothing is known of it, which the note says: not that the
// condition isn't in the logic, which it is.
fn keep(a: &mut &mut &mut &mut &mut u8) ensures *****a == old(*****a) {
}

fn main() {}
// error: an `old(..)` reads what a parameter held more than four levels down, each reference, box and struct on the way one: what was there at the call isn't kept that deep, so nothing is known of it
