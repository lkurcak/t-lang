// The GPU calls a kernel as it is: a method has nothing for its `self`.
struct S {}

impl S {
    #[kernel]
// error: `#[kernel]` can only be on a function of a module
    fn k(i: usize, o: &mut f32) with {} {
        *o = i as f32;
    }
}

fn main() {}
