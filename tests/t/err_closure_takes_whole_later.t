// A closure that takes a struct whole, as only its module may take it
// apart, holds every closure in its type: what's asked of it later is
// asked of them, so its captures wait for theirs though its body names
// none of them (docs/06c-closures.md, L4). `hold` asks whether `name` may
// be thrown away, which is whether the closure given to `other` may:
// 0.145.1 stopped there, short of the refusal.
use alloc::boxed::Box;

mod file {
    pub struct File<T> { pub extra: Option<T>, pub name: alloc::boxed::Box<u64> }

    impl<T: Discard> Discard for File<T> {
        fn discard(self) {}
    }
}

fn same<T>(_a: &Option<T>, _b: &Option<T>) with {} {}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut other = None;
    let f = file::File { extra: None, name: Box::new(41u64) };
    same(&f.extra, &other);
    let name = move || f.name;
    let hold = move || {
        let _r = &name;
        1u8
    };
    other = Some(|| 2u8);
    out.line(&hold())?;
    Ok(())
}
// error: can't take `File<{closure}>` apart here: it has a `discard` of its own, which only `file` may skip
