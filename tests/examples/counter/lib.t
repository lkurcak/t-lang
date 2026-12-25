//! Counters, whose examples all work.
//!
//! ```
//! use counter::Counter;
//! use units::dozen;
//!
//! let mut c = Counter::dozen();
//! c.add();
//! assert_eq(&c.get(), &(dozen() + 1));
//! ```

export mod deep;

/// A counter. An example may be in a list, and more than one of a thing:
///
/// 1. as statements:
///
///    ```
///    use counter::Counter;
///
///    let s = "as far in
///    as it's shown";
///    assert_eq(s, "as far in\nas it's shown");
///    assert_eq(&Counter::new(1).get(), &1);
///    ```
///
/// 2. or as a program:
///
///    ```t
///    use core::num::ParseIntError;
///    use counter::Counter;
///
///    static MADE: core::sync::Atomic<u32> = core::sync::Atomic::new(0);
///
///    fn parse(s: &str) -> Result<Counter, ParseIntError> { Ok(Counter::new(s.parse()?)) }
///
///    fn main() -> Result<(), ParseIntError> {
///        assert_eq(&parse("4")?.get(), &4);
///        assert_eq(&MADE.load(), &0);
///        Ok(())
///    }
///    ```
#[derive(Discard)]
export struct Counter { n: u32 }

/// What's made of a number, and the lists that a program with `alloc` has,
/// which this library doesn't.
///
/// ```
/// use alloc::list::List;
/// use counter::Counter;
///
/// let mut l = List::new();
/// l.push(Counter::new(2));
/// assert_eq(&l[0].get(), &2);
/// ```
impl Counter {
    /// One at `n`.
    export fn new(n: u32) -> Counter with {} { Counter { n } }

    /// One at twelve.
    export fn dozen() -> Counter { Counter { n: units::dozen() } }

    /// How far it is. What isn't T says what it is, as
    /// ```` ```text ```` does:
    ///
    /// ```text
    /// 3
    /// ```
    ///
    /// ```sh
    /// t test
    /// ```
    ///
    /// One that takes the `Os` is checked, and not run:
    ///
    /// ```
    /// use core::io::Error;
    /// use counter::Counter;
    ///
    /// fn main(os: std::Os) -> Result<(), Error> {
    ///     let mut out = os.stdout;
    ///     out.line(&Counter::new(3).get())?;
    ///     panic("it isn't run")
    /// }
    /// ```
    export fn get(&self) -> u32 with {} { self.n }

    /// Counts one more, and nothing of an example is dead code:
    ///
    /// ````rust
    /// #![allow(unused_variables)]
    ///
    /// struct Unread { field: u8 }
    ///
    /// let s = "```";
    /// let fences = "
    /// ```
    /// # Not hidden
    /// ````t
    /// ";
    /// ````
    ///
    /// What starts an item may start a statement too, and items have doc
    /// comments of their own:
    ///
    /// ```
    /// use core::ffi::Ptr;
    /// use core::str::from_utf8_unchecked;
    /// use core::sync::Send;
    ///
    /// /// It's nobody's.
    /// struct Nothing { n: Ptr<u8> }
    ///
    /// // SAFETY: nothing reads what it points to.
    /// unsafe impl Send for Nothing {}
    ///
    /// pub fn two() -> u8 { 2 }
    ///
    /// // SAFETY: it's UTF-8.
    /// unsafe { assert_eq(from_utf8_unchecked(b"2"), "2"); }
    /// ```
    ///
    /// Items alone are checked:
    ///
    /// ```
    /// use counter::Counter;
    ///
    /// fn twice(c: &mut Counter) with panic {
    ///     c.add();
    ///     c.add();
    /// }
    /// ```
    export fn add(&mut self) with panic {
        self.n += 1;
    }

    /// Nobody else sees this, so its example isn't one:
    ///
    /// ```
    /// nor is it T
    /// ```
    #[allow(dead_code)]
    pub fn reset(&mut self) {
        self.n = 0;
    }
}

/// What counts.
export trait Count {
    /// How many.
    ///
    /// ```
    /// use counter::Count;
    ///
    /// assert_eq(&true.count(), &1);
    /// ```
    fn count(&self) -> usize;
}

/// How far it is, said with the counter alone.
///
/// ```
/// use counter::{Count, Counter};
///
/// assert_eq(&Counter::new(7).count(), &7);
/// ```
impl Count for Counter {
    fn count(&self) -> usize { self.n as usize }
}

/// 1 for `true`, said here of a type that's another library's.
impl Count for bool {
    /// As a number, and the block isn't closed:
    ///
    /// ```
    /// use counter::Count;
    ///
    /// assert_eq(&false.count(), &0);
    fn count(&self) -> usize {
        if *self { 1 } else { 0 }
    }
}
