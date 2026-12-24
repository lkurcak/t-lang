//! A package's functions that end: by what they're given, of their own.

/// Something that goes a step.
export trait Step {
    fn step(&self, n: u64) -> u64;
}

/// `n` steps of `t`.
export fn steps<T: Step>(t: &T, n: u64) -> u64 with {} ends by n {
    if n == 0 { 0 } else { t.step(steps(t, n - 1)) }
}

/// Says nothing of ending.
export fn quiet(n: u64) -> u64 with {} { n }
