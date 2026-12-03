// What C is lent for a call, `&mut` for it to write, a slice for it to
// read or fill, a C string, and what it gives back or keeps, a `Ptr`
// (docs/112-ffi.md). The interpreter stops at the call.
use core::ffi::{CStr, Ptr};

/// A handle of C's: never made in T, so never warned of.
struct Db {}

extern fn db_open(path: CStr, db: &mut Ptr<Db>) -> i32;
extern fn db_sum(db: Ptr<Db>, xs: &[f32], n: { n: usize | n <= xs.len() }, out: &mut f32) -> i32;
extern fn db_fill(buf: &mut [u8; 16], name: &mut [u8]);
extern fn db_args(args: &[Ptr<u8>], extra: Ptr<Ptr<u8>>) -> Ptr<u64>;
extern fn cuMemAlloc_v2(dptr: &mut u64, bytes: usize) -> i32;

fn main() {
    let mut db = Ptr::null();
    let xs = [1.0f32, 2.0];
    let mut sum = 0.0;
    let mut buf = [0u8; 16];
    let mut name = [0u8; 4];
    let mut d = 0u64;
    let n = 3u32;
    let args = [Ptr::to(&n).cast()];
    // SAFETY: each writes only what it's lent.
    unsafe {
        let _ = db_open(c"x.db", &mut db);
        // error: `db_open` is a C function, which the interpreter can't call
        let _ = db_sum(db, xs.as_slice(), 2, &mut sum);
        db_fill(&mut buf, name.as_mut_slice());
        let _ = db_args(args.as_slice(), Ptr::null());
        let _ = cuMemAlloc_v2(&mut d, 8);
    }
}
