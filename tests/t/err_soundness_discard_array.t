// Dropping an array drops its values, so it may call a `discard` that reads
// what they borrow, as `err_soundness_discard_dangling.t`'s does.
struct Peek<'a> { r: &'a i64, out: &'a mut std::io::Stdout }

impl<'a> Discard for Peek<'a> {
    fn discard(self) {
        let _ = self.out.line(self.r);
    }
}

fn main(os: std::Os) {
    let mut out = os.stdout;
    let _p;
    {
        let x = 5;
        _p = [Peek { r: &x, out: &mut out }];
    }
}
// error: `x` doesn't live long enough
