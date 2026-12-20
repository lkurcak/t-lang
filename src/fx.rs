//! A hash quicker than the standard library's: rustc's `FxHasher`. What's
//! hashed with it needs to resist no one, and a map that uses it visits its
//! entries in an order that depends only on what's in it, where the
//! standard library's picks a new order each time a program runs.

/// rustc's `FxHasher`. Public, though no one outside can name it, as the
/// maps of `ast::Measures`, whose fields are, hash with it.
#[derive(Default)]
pub struct Fx(u64);

impl std::hash::Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for w in words {
            self.write_u64(u64::from_le_bytes(*w));
        }
        for &b in rest {
            self.write_u64(u64::from(b));
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn write_u8(&mut self, n: u8) {
        self.write_u64(u64::from(n));
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
}

/// Maps and sets that hash with `Fx`.
pub type FxBuild = std::hash::BuildHasherDefault<Fx>;
