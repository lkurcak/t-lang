// An array of none takes no bytes, where C gives it one: a buffer of them
// has nothing for a thread.
#[kernel]
fn none(_: usize, o: &mut [f32; 0]) with {} {
// error: a kernel's `[f32; 0]` takes no bytes, being an array of none
    *o = [];
}

fn main() {}
