// A blanket impl of a core trait would cover core's types too: its head is
// a type parameter, which is no package's.
impl<T: Eq> Ord for T {
    fn cmp(&self, other: &T) -> core::cmp::Ordering { core::cmp::Ordering::Equal }
}

fn main() {}
// error: `Ord` is `core`'s, and `T` is any type, so only `core` can implement it for them all; implement it for each type of your own instead
