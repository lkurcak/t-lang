//! A package's lemmas, for others to call after `by`.

/// What a lemma may be given: a number that's no more than 9.
export trait Digit {
    fn digit(&self) -> { d: u32 | d <= 9 } with {};
}

/// Of two numbers, one after the other, one is even.
export fn even(n: u32) with {} ends by n ensures n * (n + 1) % 2 == 0 {
    if n > 0 {
        by even(n - 1);
    }
}

/// The sum of the numbers up to `n`.
export fn gauss(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} ends {
    by even(n);
    n as u64 * (n as u64 + 1) / 2
}

/// Any lemma that's given an impl.
export fn given<T: Digit>(t: &T, n: u32) with {} ends ensures n * (n + 1) % 2 == 0 {
    if t.digit() > 3 { by even(n) } else { even(n) }
}
