// Equality bounds that say a projection is another type parameter: a
// struct that needs one, its inherent impl and an impl of a trait with a
// measure, both saying it, and refinements naming that measure, in a
// signature and in a struct's field.

trait Tr {
    type N: Copy;
}

impl Tr for u8 {
    type N = u16;
}

trait Sized2 {
    #[measure]
    fn size(&self) -> usize;
}

#[derive(Discard)]
struct W<F: Copy, T: Tr<N = F>> { t: T, f: F, n: usize }

impl<F: Copy, T: Tr<N = F>> W<F, T> {
    fn new(t: T, f: F, n: usize) -> { w: W<F, T> | w.size() == n } { W { t, f, n } }

    fn get(&self) -> F { self.f }
}

impl<F: Copy, T: Tr<N = F>> Sized2 for W<F, T> {
    #[measure]
    fn size(&self) -> usize { self.n }
}

// A field's refinement names the measure, of an impl that needs the
// equality.
#[derive(Discard)]
struct Two<F: Copy, T: Tr<N = F>> { w: W<F, T>, k: { k: usize | k < w.size() } }

fn at<F: Copy, T: Tr<N = F>>(two: &Two<F, T>) -> usize { two.k }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let w: { w: W<u16, u8> | w.size() == 3 } = W::new(1, 7, 3);
    out.line(&w.get())?; // expect: 7
    let two = Two { w, k: 2 };
    out.line(&at(&two))?; // expect: 2
    Ok(())
}
