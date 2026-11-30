// A lend framed by the types it writes: a matrix of `f32`s lends its
// values as a `&mut [f32]` and says its shape stays, as nothing it writes
// is a `usize` (docs/109-what-a-lend-keeps.md). So does an image of
// bytes, and a picture lending one of its pixels.
use alloc::list::List;

#[derive(Discard)]
struct Matrix { rows: usize, cols: usize, data: { d: List<f32> | d.len() == rows * cols } }

impl Matrix {
    fn zeros(
        rows: usize,
        cols: usize,
    ) -> Option<{ m: Matrix | m.rows() == rows && m.cols() == cols }> with alloc {
        match core::num::checked_mul(rows, cols) {
            Some(n) => Some(Matrix { rows, cols, data: List::filled(n, 0.0) }),
            None => None,
        }
    }

    #[measure]
    fn rows(&self) -> usize { self.rows }

    #[measure]
    fn cols(&self) -> usize { self.cols }

    #[measure]
    fn size(&self) -> usize { self.data.len() }

    fn as_mut_slice(&mut self) -> { s: &mut [f32] | s.len() == old(self.size()) }
    ensures
        self.rows() == old(self.rows())
            && self.cols() == old(self.cols())
            && self.size() == old(self.size()),
    { self.data.as_mut_slice() }

    fn get(&self, i: { i: usize | i < self.rows() }, j: { j: usize | j < self.cols() }) -> f32 {
        self.data[i * self.cols + j]
    }
}

#[derive(Discard)]
struct Image {
    width: usize,
    height: usize,
    depth: u8,
    px: { p: List<u8> | p.len() == width * height },
}

impl Image {
    #[measure]
    fn width(&self) -> usize { self.width }

    #[measure]
    fn height(&self) -> usize { self.height }

    /// Its bytes, to change; `depth` is a `u8` too, so it isn't named.
    fn bytes(&mut self) -> { s: &mut [u8] | s.len() == old(self.width()) * old(self.height()) }
    ensures
        self.width() == old(self.width()) && self.height() == old(self.height()),
    { self.px.as_mut_slice() }
}

#[derive(Copy, Discard)]
struct Pixel { r: u8, g: u8 }

#[derive(Discard)]
struct Picture { first: Pixel, count: usize }

impl Picture {
    fn first(&mut self) -> &mut Pixel ensures self.count == old(self.count) { &mut self.first }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let Some(mut m) = Matrix::zeros(2, 3) else {
        return Ok(());
    };
    let s = m.as_mut_slice();
    s[5] = 1.5;
    out.line(&m.get(1, 2))?; // expect: 1.5
    let mut img = Image { width: 2, height: 2, depth: 8, px: List::filled(4, 0) };
    let b = img.bytes();
    b[3] = 255;
    out.line(&img.width())?; // expect: 2
    out.line(&img.depth)?;   // expect: 8
    let mut p = Picture { first: Pixel { r: 1, g: 2 }, count: 1 };
    let f = p.first();
    f.g = 9;
    let c: { c: usize | c == 1 } = p.count;
    out.line(&c)?;         // expect: 1
    out.line(&p.first.g)?; // expect: 9
    Ok(())
}
