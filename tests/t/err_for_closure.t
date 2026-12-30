// A closure nobody called: said before its captures are known, which don't
// change that it's no iterator (`t check` stopped here since 0.90.0).
fn main() {
    let ones = || [1u8; 3];
    for _x in ones {}
}
// error: `{closure}` can't be iterated: it isn't an iterator, nor `IntoIterator`
