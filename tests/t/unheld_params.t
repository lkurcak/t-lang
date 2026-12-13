// A lifetime no field mentions borrows for as long as it says, as a `&'a ()`
// field would, and a type parameter no field mentions is held, as a `T`
// field would be: each covariant (lemma V1 of docs/05-ownership.md). What's
// known of the values of such a `T` is what's said of them where it's
// written.
use core::ffi::Ptr;

#[derive(Discard)]
struct At<'a> { at: Ptr<u32> }

impl<'a> At<'a> {
    fn of(x: &'a u32) -> At<'a> { At { at: Ptr::to(x) } }

    fn get(&self) -> u32 {
        // SAFETY: `'a` borrows what `at` is the address of.
        unsafe { self.at.read() }
    }
}

fn shorten<'a, 'b: 'a>(a: At<'b>) -> At<'a> { a }

#[derive(Discard)]
struct Of<T> { at: Ptr<u8> }

impl<T: Copy> Of<T> {
    fn of(x: &T) -> Of<T> { Of { at: Ptr::to(x).cast::<u8>() } }

    fn get(&self) -> T {
        // SAFETY: `at` is the address of a `T`.
        unsafe { self.at.cast::<T>().read() }
    }
}

fn widen(o: Of<{ y: usize | y < 3 }>) -> Of<usize> { o }

// One that holds another's: `'a` is covariant through it.
#[derive(Discard)]
struct Outer<'a> { inner: At<'a> }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let x = 5u32;
    let a = shorten(At::of(&x));
    out.line(&a.get())?; // expect: 5
    let o = Outer { inner: At::of(&x) };
    out.line(&o.inner.get())?; // expect: 5
    let s: { y: usize | y < 3 } = 2;
    let p: Of<{ y: usize | y < 3 }> = Of::of(&s);
    let xs = [10u8, 11, 12];
    out.line(&xs[p.get()])?;  // expect: 12
    out.line(&widen(p).get()) // expect: 2
}
