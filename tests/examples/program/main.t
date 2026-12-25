//! A program exports nothing, so it has no examples.

/// Twice `n`.
///
/// ```
/// nobody else can call it
/// ```
fn twice(n: u8) -> u8 with panic { n + n }

/// Exported, as if somebody could use it.
///
/// ```
/// nobody can call this either
/// ```
export fn thrice(n: u8) -> u8 with panic { n + n + n }

fn main() {
    let _ = twice(2);
}

#[test]
fn doubles() {
    assert_eq(&twice(2), &4);
}
