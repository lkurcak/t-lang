/// The second argument's length, which panics if there's none.
pub fn second(n: usize) -> usize {
    let xs = [1usize];
    *xs.as_slice().get(n).unwrap()
}
