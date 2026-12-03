// A kernel's name is its PTX's, one in its package's PTX, though in
// another module.
mod a {
    #[kernel]
    fn k(i: usize, o: &mut f32) with {} {
        *o = i as f32;
    }
}

#[kernel]
fn k(i: usize, o: &mut f64) with {} {
// error: there's another kernel `k` in this package
    *o = i as f64;
}

fn main() {}
