// `&m`, of a `&mut` variable where a `&&T` is wanted, lends `&*m`, borrowed
// again, and not `m` itself: that would give a `&'b T` for as long as `m`'s
// own `'b`, with `*m` free to change under it (since 0.35.0 or before).
use alloc::list::List;

fn get<'a, 'b>(s: &'a &'b List<u64>) -> &'b List<u64> { *s }

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut a = List::from_slice([1u64, 2, 3].as_slice());
    let m = &mut a;
    let r = get(&m).as_slice();
    *m = List::new();
    out.line(r.get(2).unwrap_or(&0))
}
// error: cannot assign to `*m` while `*m` is borrowed
