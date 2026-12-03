// Every thread would write a whole buffer at once: a race.
type Buf<'a> = &'a mut [f32];

#[kernel]
fn k(i: usize, o: &mut f32, all: Buf<'_>) with {} {
// error: a kernel can't take a whole buffer to write, `&mut [T]`
    let _ = (i, o, all);
}

fn main() {}
