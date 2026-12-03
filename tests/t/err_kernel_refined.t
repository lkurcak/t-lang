// What launches a kernel proves nothing of what it passes, as C proves
// nothing of what it passes an export: no refinement, though an alias.
type Small = { n: usize | n > 0 };

#[kernel]
fn k(i: usize, o: &mut usize, n: Small) with {} {
// error: a kernel takes no refinement: what launches it proves nothing of what it passes
    *o = i / n;
}

fn main() {}
