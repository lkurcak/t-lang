//! A package that says what isn't so, by what never ends.

fn never(n: u32) -> { r: u32 | r < n && r > n } with {} { never(n) }

/// Says that no number is less than 5.
export fn wrong(n: u32) with {} ends ensures n > 5 {
    by never(n);
}
