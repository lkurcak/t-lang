// A struct named in a `where` clause's bound is found, as one in `<..>`
// is: until 0.139.3 it was "unknown type `W`".
#[derive(Discard)]
struct W {
    v: u8,
}

trait Tr {
    type Out;
    fn out(self) -> Self::Out;
}

trait Src {
    type Item;
    fn first(&self) -> u8;
}

impl Src for W {
    type Item = W;
    fn first(&self) -> u8 {
        self.v
    }
}

impl Tr for W {
    type Out = W;
    fn out(self) -> W {
        self
    }
}

fn first<T: Tr>(x: T) -> u8 where T::Out: Src<Item = W> + Discard {
    let o = x.out();
    o.first()
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&first(W { v: 4 }))?; // expect: 4
    Ok(())
}
