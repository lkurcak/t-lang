//! Stopping the program, and checking what must be true on the way.

use crate::cmp::Eq;
use crate::fmt::{Debug, Display, Write};
use crate::result::Result;

/// Aborts the program, saying `why`: nothing after it runs, nothing is
/// cleaned up, and no value is left behind to use up (see
/// docs/07-effects.md). Its type is `!`, as it never returns.
#[intrinsic]
export fn panic(why: &str) -> ! with panic ends;

/// Aborts the program as `panic` does, saying `why` as its `Display`
/// writes it. Writing it can't fail, panic or allocate: the sink it's
/// written into can't, and `fmt` does only what its sink does.
#[blame_caller]
export fn panic_with<unsized D: Display>(why: &D) -> ! with panic {
    let mut m = Message::new();
    why.fmt(&mut m).unwrap();
    m.abort()
}

/// Panics, saying `assertion failed`, unless `ok`. So once it returns,
/// `ok` holds, and the checker knows it.
#[blame_caller]
export fn assert(ok: bool) with panic ends ensures ok {
    if !ok { panic("assertion failed") }
}

/// Panics unless `left == right`, saying what each is, by its `Debug`.
#[blame_caller]
export fn assert_eq<unsized T: Eq + Debug>(left: &T, right: &T) with panic {
    if !(left == right) { panic_with(&Mismatch { op: "==", left, right }) }
}

/// Panics unless `left != right`, saying what they are, by their `Debug`.
#[blame_caller]
export fn assert_ne<unsized T: Eq + Debug>(left: &T, right: &T) with panic {
    if left == right { panic_with(&Mismatch { op: "!=", left, right }) }
}

/// What a failed `assert_eq` or `assert_ne` says: what it compared, and
/// the values on each side.
#[derive(Discard)]
struct Mismatch<'a, unsized T> { op: &'a str, left: &'a T, right: &'a T }

/// `assertion `left == right` failed`, then each side on a line of its
/// own, by its `Debug`.
impl<'a, unsized T: Debug> Display for Mismatch<'a, T> {
    #[blame_caller]
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        w.put(
            &f"assertion `left {self.op} right` failed\n  left: {self.left:?}\n right: {self.right:?}",
        )
    }
}

/// Where a panic's message goes as it's written, before the program
/// stops: only `panic_with` makes one, and nothing gets one past it, so
/// writing one is no way to do I/O. Writing to it can't fail.
#[intrinsic]
struct Message {}

impl Message {
    /// An empty message.
    #[intrinsic]
    fn new() -> Message ends;

    /// Adds `s` to the message.
    #[intrinsic]
    fn push_str(&mut self, s: &str) ends;

    /// Adds `c` to the message.
    #[intrinsic]
    fn push_char(&mut self, c: char) ends;

    /// Aborts the program, saying the message.
    #[intrinsic]
    fn abort(self) -> ! with panic ends;
}

/// Text written into the message.
impl Write for Message {
    type Error = !;
    effect e = {};

    fn write_str(&mut self, s: &str) -> Result<(), !> ends {
        self.push_str(s);
        Ok(())
    }

    fn write_char(&mut self, c: char) -> Result<(), !> ends {
        self.push_char(c);
        Ok(())
    }
}
