// What's known of what a box holds goes with the box when it's moved, to
// a variable, into a struct, or out of a parameter; and a box or a shared
// reference moved out of a variable into a tuple or an argument still
// holds, or points to, what it did when the variable is given a new value
// before it's read (retrospective 25).
use alloc::boxed::Box;

#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

#[derive(Discard)]
struct Held { b: Box<M> }

fn boxed(n: usize) -> { b: Box<M> | b.rows() == n } with alloc { Box::new(M { r: n }) }

fn need3(k: { k: usize | k == 3 }) -> usize with {} { k }

fn five(x: { x: Box<M> | x.r == 5 }, _y: u8) -> { k: usize | k == 5 } with {} { x.r }

fn moved() -> usize with alloc {
    let b = boxed(3);
    let c = b;
    need3(c.rows())
}

fn made_moved() -> usize with alloc {
    let b = Box::new(M { r: 3 });
    let c = b;
    need3(c.rows())
}

fn into_struct() -> usize with alloc {
    let b = boxed(3);
    let s = Held { b };
    need3(s.b.rows())
}

fn from_parameter(b: { b: Box<M> | b.rows() == 3 }) -> usize with {} {
    let c = b;
    need3(c.rows())
}

fn old_box() -> { k: usize | k == 5 } with alloc {
    let mut b = boxed(5);
    let k = (
        b,
        {
            b = boxed(3);
            1u8
        },
    ).0.rows();
    let _ = need3(b.rows());
    k
}

fn old_argument() -> { k: usize | k == 5 } with alloc {
    let mut b = Box::new(M { r: 5 });
    five(b, {
        b = Box::new(M { r: 3 });
        1u8
    })
}

fn old_reference() -> { k: usize | k == 5 } with {} {
    let m5 = M { r: 5 };
    let m3 = M { r: 3 };
    let mut r = &m5;
    let k = (
        r,
        {
            r = &m3;
            1u8
        },
    ).0.r;
    let _ = need3(r.r);
    k
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    out.line(&moved())?;                  // expect: 3
    out.line(&made_moved())?;             // expect: 3
    out.line(&into_struct())?;            // expect: 3
    out.line(&from_parameter(boxed(3)))?; // expect: 3
    out.line(&old_box())?;                // expect: 5
    out.line(&old_argument())?;           // expect: 5
    out.line(&old_reference())?;          // expect: 5
    Ok(())
}
