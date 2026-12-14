//! What both parts read: the input's numbers, one a line.

use alloc::list::List;

/// Each line's number, or the line that isn't one.
pub fn numbers(text: &str) -> Result<List<u64>, &str> with alloc {
    let mut out = List::new();
    for line in text.lines() {
        match line.parse::<u64>() {
            Ok(n) => out.push(n),
            Err(_) => return Err(line),
        }
    }
    Ok(out)
}

#[test]
fn reads_each_line() {
    let read = numbers("1\n22\n");
    assert(read.is_ok());
}
