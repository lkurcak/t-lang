// What C is lent for a call, keeps and gives back (docs/112-ffi.md), with
// the C file beside it: out-parameters, a handle of C's, slices it reads
// and fills, an array, C strings both ways, memory C owns that T writes,
// and an export that takes an address.
use core::ffi::{CStr, Ptr};

/// A counter of C's, which T never sees inside.
struct Counter {}

extern fn ptr_open(name: CStr, out: &mut Ptr<Counter>) -> i32;
extern fn ptr_count(c: Ptr<Counter>) -> i64;
extern fn ptr_close(c: Ptr<Counter>);
extern fn ptr_sum(xs: &[f32], n: { n: usize | n <= xs.len() }, out: &mut f32) -> i32;
extern fn ptr_fill(buf: &mut [u8], n: { n: usize | n <= buf.len() });
extern fn ptr_square(xs: &mut [i32; 4]);
extern fn ptr_name() -> Ptr<u8>;
extern fn ptr_args(args: &[Ptr<i64>], n: { n: usize | n <= args.len() }, out: &mut i64);
extern fn ptr_numbers() -> Ptr<i32>;
extern fn ptr_cells() -> Ptr<i64>;
extern fn ptr_cells_sum(xs: Ptr<i64>) -> i64;
extern fn ptr_cells_free(xs: Ptr<i64>);
extern fn ptr_call_back() -> i64;

extern fn on_cell(x: Ptr<i64>) -> i64 {
    // SAFETY: `ptr_call_back` passes the address of an `i64` of its own.
    let v = unsafe { x.read() };
    v + 1
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut c = Ptr::null();
    // SAFETY: `ptr_open` reads the name, and writes a counter's address.
    let status = unsafe { ptr_open(c"seven!!", &mut c) };
    out.line(&status)?;
    out.line(&c.is_null())?;
    // SAFETY: `c` is the counter `ptr_open` made, closed once, after.
    let n = unsafe { ptr_count(c) };
    out.line(&n)?;
    unsafe { ptr_close(c) };
    let xs = [1.5f32, 2.0, 0.25];
    let mut sum = 0.0f32;
    // SAFETY: `ptr_sum` reads `n` floats and writes the sum.
    let _ = unsafe { ptr_sum(xs.as_slice(), xs.len(), &mut sum) };
    out.line(&sum)?;
    let mut buf = [0u8; 5];
    // SAFETY: `ptr_fill` writes `n` bytes.
    unsafe { ptr_fill(buf.as_mut_slice(), 5) };
    out.line(&buf[4])?;
    let mut four = [1i32, 2, 3, 4];
    // SAFETY: `ptr_square` writes the four it's lent.
    unsafe { ptr_square(&mut four) };
    out.line(&four[3])?;
    // SAFETY: `ptr_name`'s string lasts as long as the program.
    let name = unsafe { CStr::from_ptr(ptr_name()) };
    if let Some(s) = name.to_str() {
        out.line(s)?;
    }
    let (a, b) = (40i64, 2i64);
    let args = [Ptr::to(&a), Ptr::to(&b)];
    let mut total = 0;
    // SAFETY: `ptr_args` reads an `i64` through each of the two.
    unsafe { ptr_args(args.as_slice(), 2, &mut total) };
    out.line(&total)?;
    // SAFETY: `ptr_numbers` gives three `i32`s of C's, never changed.
    let ns = unsafe { ptr_numbers().slice(3) };
    out.line(&ns[2])?;
    // SAFETY: as above.
    let first = unsafe { ptr_numbers().read() };
    out.line(&first)?;
    // SAFETY: `ptr_cells` gives four `i64`s of C's, which T alone writes
    // until they're freed, once.
    let cells = unsafe { ptr_cells() };
    unsafe { cells.write(30) };
    let rest = unsafe { cells.slice_mut(4) };
    rest[3] = 12;
    // SAFETY: the slice is done with, and C reads them.
    let all = unsafe { ptr_cells_sum(cells) };
    out.line(&all)?;
    unsafe { ptr_cells_free(cells) };
    // SAFETY: `ptr_call_back` calls `on_cell` with an address of its own.
    let back = unsafe { ptr_call_back() };
    out.line(&back)?;
    Ok(())
}
// prints: 0
// prints: false
// prints: 7
// prints: 3.75
// prints: 101
// prints: 16
// prints: ptr-lib
// prints: 42
// prints: 6
// prints: 4
// prints: 42
// prints: 21
