// An impl's header must say what the struct's equality bound needs, even
// where another impl just before it said it.
trait Tr {
    type N: Copy;
}

trait Get {
    fn get(&self) -> usize;
}

#[derive(Discard)]
struct W<F: Copy, T: Tr<N = F>> { t: T, f: F }

impl<F: Copy, T: Tr<N = F>> W<F, T> {
    fn f(&self) -> F { self.f }
}

impl<F: Copy, T: Tr> Get for W<F, T> {
    fn get(&self) -> usize { 0 }
}

fn main(os: std::Os) -> Result<(), std::io::Error> { Ok(()) }
// error: `W` needs `T::N` to be `F`, and nothing says it is; say it is with a bound: `T: Tr<N = F>`
