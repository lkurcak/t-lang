// A kernel's name is its PTX's, which the runtime's names are beside.
#[kernel]
fn t_platform_halt(i: usize, o: &mut f32) with {} {
// error: a kernel can't be called `t_platform_halt`
    *o = i as f32;
}

fn main() {}
