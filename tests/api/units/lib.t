//! What shapes are measured in: a dependency's.

/// Meters. A `Meters` is a number of them.
#[derive(Copy, Discard)]
export struct Meters { export n: u64 }

/// What's counted.
export trait Count {
    /// How many.
    fn count(&self) -> u64;
}
