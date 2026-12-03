// Nor a function inside another.
fn main() {
    #[kernel]
// error: `#[kernel]` can only be on a function of a module
    fn k(i: usize, o: &mut f32) with {} {
        *o = i as f32;
    }
}
