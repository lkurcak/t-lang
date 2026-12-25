//! What operators are written with.

use crate::fmt::Debug;
use crate::iter::{BoundedIterator, ExactSizeIterator};
use crate::num::{checked_add, greatest, least};

/// What can be called, taking it: `F: FnOnce(i64) -> i64` says a value
/// of type `F` can be called once with an `i64`, giving an `i64`.
/// Functions and closures have it, and nothing else can (see
/// docs/06c-closures.md).
#[intrinsic]
export trait FnOnce {}

/// What can be called, borrowing it mutably, so as often as wanted.
#[intrinsic]
export trait FnMut: FnOnce {}

/// What can be called, borrowing it, so as often as wanted, and from
/// anywhere it's shared.
#[intrinsic]
export trait Fn: FnMut {}

/// `start..end`: from `start` up to, not including, `end`. It's empty if
/// `start` isn't before `end`. Its fields are private, so only `a..b` and
/// `Range::new` make one.
#[derive(
    Discard where T: Discard,
    Debug where T: Debug,
    Eq where T: Eq,
    Send where T: Send,
    Sync where T: Sync,
)]
export struct Range<T> { start: T, end: T }

impl<T: Int> Range<T> {
    /// `start..end`.
    export fn new(start: T, end: T) -> { r: Range<T> | r.start() == start && r.end() == end } ends {
        Range { start, end }
    }

    /// Where it starts: where an iterator over it is up to.
    #[measure]
    export fn start(&self) -> T { self.start }

    /// Where it ends, not included.
    #[measure]
    export fn end(&self) -> T { self.end }
}

/// Counts up, and can't panic: it adds one only to what's less than the
/// end, which can't overflow, even at the end of its type, as the checker
/// proves of every integer type (see docs/08-refinement-types.md). What it
/// gives is where it started, and less than the end, which it keeps, and
/// it never goes back: so `for x in a..b` knows `a <= x` and `x < b` (see
/// docs/53-refined-type-arguments.md and docs/82-item-invariants.md).
impl<T: Int> Iterator for Range<T> {
    type Item = T;
    effect e = {};

    fn next(
        &mut self,
    ) -> { r: Option<{ v: T | v >= old(self.start()) && v < self.end() }> | r.is_some() == (old(self.start()) < self.end()) }
    ends
    ensures
        self.end() == old(self.end()),
        self.start() >= old(self.start()),
        (self.start() == old(self.start()) + 1 && old(self.start()) < self.end())
            || (self.start() == old(self.start()) && old(self.start()) >= self.end()),
    {
        if self.start < self.end {
            let n = self.start;
            self.start = self.start + 1;
            Some(n)
        } else {
            None
        }
    }
}

/// Counts down from the end, as `next` counts up from the start: what it
/// gives is at least the start, which it keeps, and less than the end it
/// had, which only comes down. Neither can panic: it takes one only from
/// what's more than the start.
impl<T: Int> DoubleEndedIterator for Range<T> {
    fn next_back(
        &mut self,
    ) -> { r: Option<{ v: T | v >= self.start() && v < old(self.end()) }> | r.is_some() == (self.start() < old(self.end())) }
    ends
    ensures
        self.start() == old(self.start()),
        self.end() <= old(self.end()),
        (self.end() + 1 == old(self.end()) && self.start() < old(self.end()))
            || (self.end() == old(self.end()) && self.start() >= old(self.end())),
    {
        if self.start < self.end {
            self.end = self.end - 1;
            Some(self.end)
        } else {
            None
        }
    }
}

/// A range of `usize`s knows how many it has left: what's from its start
/// to its end, or none if it's empty. Said by `start()` and `end()`, which
/// are exported, so a program's proofs see what it is. Its `Iterator` impl
/// is for every integer type, so the laws are proved from what `next`
/// says, at `usize` (docs/124-ranges-bounded.md).
impl BoundedIterator for Range<usize> {
    #[measure]
    fn most(&self) -> usize {
        if self.start() < self.end() { self.end() - self.start() } else { 0 }
    }
}

/// And exactly as many.
impl ExactSizeIterator for Range<usize> {}

impl<T: Int> Range<T> {
    /// Its start, then every `step`th value after it that's still before
    /// its end: `(0..10).step_by(4)` gives 0, 4 and 8. Each value is one
    /// addition, however big `step` is. A `step` of 0 would give the start
    /// forever, so it must be more than 0 (docs/128-step-by.md).
    ///
    /// ```
    /// let mut it = (0..10usize).step_by(4);
    /// assert_eq(&it.next(), &Some(0));
    /// assert_eq(&it.next(), &Some(4));
    /// assert_eq(&it.next(), &Some(8));
    /// assert_eq(&it.next(), &None);
    /// ```
    export fn step_by(
        self,
        step: { s: T | s > 0 },
    ) -> { r: StepBy<T> | r.start() == self.start() && r.end() == self.end() && r.step() == step }
    ends
    { StepBy { start: self.start, end: self.end, step } }
}

/// What `Range::step_by` gives: from `start` up to, not including, `end`,
/// `step` apart. Its fields are private, so only `step_by` makes one.
#[derive(
    Discard where T: Discard,
    Debug where T: Debug,
    Eq where T: Eq,
    Send where T: Send,
    Sync where T: Sync,
)]
export struct StepBy<T: Int> { start: T, end: T, step: { s: T | s > 0 } }

impl<T: Int> StepBy<T> {
    /// Where it's up to: the next value it gives, if it's before the end.
    #[measure]
    export fn start(&self) -> T { self.start }

    /// Where it ends, not included.
    #[measure]
    export fn end(&self) -> T { self.end }

    /// How far apart its values are: more than 0.
    #[measure]
    export fn step(&self) -> T { self.step }
}

/// Counts up by `step`, and can't panic: where adding it would pass the
/// end, or the greatest value of the type, it goes to the end instead.
/// What it gives is where it started, and less than the end, which it
/// keeps, and it never goes back: so `for x in (a..b).step_by(s)` knows
/// `a <= x` and `x < b`, as `for x in a..b` does.
impl<T: Int> Iterator for StepBy<T> {
    type Item = T;
    effect e = {};

    fn next(
        &mut self,
    ) -> { r: Option<{ v: T | v >= old(self.start()) && v < self.end() }> | r.is_some() == (old(self.start()) < self.end()) }
    ends
    ensures
        self.end() == old(self.end()),
        self.step() == old(self.step()),
        (self.start() > old(self.start()) && old(self.start()) < self.end())
            || (self.start() == old(self.start()) && old(self.start()) >= self.end()),
    {
        if self.start < self.end {
            let n = self.start;
            self.start = match checked_add(n, self.step) {
                Some(m) => if m < self.end { m } else { self.end },
                None => self.end,
            };
            Some(n)
        } else {
            None
        }
    }
}

/// A stride over `usize`s has at most what's from its start to its end
/// left: each value it gives takes at least one off, as its start goes up
/// by at least one. Not exactly: that's what's left divided by `step`,
/// rounded up, which a measure can't say, as the logic divides only by
/// constants (docs/72-division.md).
impl BoundedIterator for StepBy<usize> {
    #[measure]
    fn most(&self) -> usize {
        if self.start() < self.end() { self.end() - self.start() } else { 0 }
    }
}

/// `start..=end`: from `start` up to `end`, both included. It's empty if
/// `start` is after `end`. What it has left is always `start()..=end()`,
/// so `0..=255u8` needs no flag to say it's done: having given 255 from
/// its start, which can't go past it, it takes its end down to 254 (see
/// docs/118-inclusive-ranges.md). Its fields are private, so only `a..=b`
/// and `RangeInclusive::new` make one.
#[derive(
    Discard where T: Discard,
    Debug where T: Debug,
    Eq where T: Eq,
    Send where T: Send,
    Sync where T: Sync,
)]
export struct RangeInclusive<T> { start: T, end: T }

impl<T: Int> RangeInclusive<T> {
    /// `start..=end`.
    export fn new(
        start: T,
        end: T,
    ) -> { r: RangeInclusive<T> | r.start() == start && r.end() == end } ends {
        RangeInclusive { start, end }
    }

    /// The least value it has left, if it has any.
    #[measure]
    export fn start(&self) -> T { self.start }

    /// The greatest value it has left, if it has any.
    #[measure]
    export fn end(&self) -> T { self.end }
}

/// Counts up, and can't panic: it gives its start and takes it up by one,
/// but at the greatest value of its type, which can't go up, it takes its
/// end down instead, and that was its start too. What it gives is at
/// least where it started and at most its end, and neither ever goes
/// back: so `for x in a..=b` knows `a <= x` and `x <= b`. Each value it
/// gives brings the two one closer, so a count kept by hand and what's
/// left, `end() - start() + 1`, never grow together.
impl<T: Int> Iterator for RangeInclusive<T> {
    type Item = T;
    effect e = {};

    fn next(&mut self) -> Option<{ v: T | v >= old(self.start()) && v <= old(self.end()) }>
    ends
    ensures
        self.start() >= old(self.start()),
        self.end() <= old(self.end()),
        (self.start() + old(self.end()) == old(self.start()) + self.end() + 1
            && old(self.start()) <= old(self.end()))
            || (self.start() == old(self.start())
                && self.end() == old(self.end())
                && self.start() > self.end()),
    {
        if self.start > self.end {
            None
        } else {
            let n = self.start;
            if n < greatest::<T>() {
                self.start = n + 1;
            } else {
                self.end = n - 1;
            }
            Some(n)
        }
    }
}

/// Counts down from the end, as `next` counts up from the start: it gives
/// its end and takes it down by one, but at the least value of its type
/// takes its start up instead.
impl<T: Int> DoubleEndedIterator for RangeInclusive<T> {
    fn next_back(&mut self) -> Option<{ v: T | v >= old(self.start()) && v <= old(self.end()) }>
    ends
    ensures
        self.start() >= old(self.start()),
        self.end() <= old(self.end()),
        (self.start() + old(self.end()) == old(self.start()) + self.end() + 1
            && old(self.start()) <= old(self.end()))
            || (self.start() == old(self.start())
                && self.end() == old(self.end())
                && self.start() > self.end()),
    {
        if self.start > self.end {
            None
        } else {
            let n = self.end;
            if n > least::<T>() {
                self.end = n - 1;
            } else {
                self.start = n + 1;
            }
            Some(n)
        }
    }
}

/// Whether to go on, with a `C`, or stop early, with a `B`.
#[derive(
    Discard where B: Discard, C: Discard,
    Copy where B: Copy, C: Copy,
    Debug where B: Debug, C: Debug,
    Eq where B: Eq, C: Eq,
    Send where B: Send, C: Send,
    Sync where B: Sync, C: Sync,
)]
export enum ControlFlow<B, C> { Continue(C), Break(B) }

/// What `?` works on: a value that either goes on, as an `Output`, or
/// stops the function early, as a `Residual`, from which a value of the
/// function's result type is made. `e?` means
///
/// ```text
/// match Try::branch(e) {
///     ControlFlow::Continue(v) => v,
///     ControlFlow::Break(r) => return Try::from_residual(r),
/// }
/// ```
///
/// so `?` returns early only into a type with the same `Residual`. Neither
/// method has effects, so neither has a `?`.
export trait Try {
    /// What `e?` gives where it goes on: the `T` of an `Option<T>`.
    type Output;

    /// What it stops with, and hands on: the `Err` of a `Result`, whose type
    /// says that it holds no `Ok`.
    type Residual;

    /// Go on with what's in it, or stop with the rest.
    fn branch(self) -> ControlFlow<Self::Residual, Self::Output>;

    /// What a function returns when a `?` in it stops early.
    fn from_residual(r: Self::Residual) -> Self;
}

/// An `Option`'s `?` gives what's in a `Some`, or returns `None`. What goes
/// up is an `Option<!>`, which can only be a `None`, so it goes into an
/// `Option` of any type, and into nothing else.
impl<T> Try for Option<T> {
    type Output = T;
    type Residual = Option<!>;

    fn branch(self) -> ControlFlow<Option<!>, T> ends {
        match self {
            Some(v) => ControlFlow::Continue(v),
            None => ControlFlow::Break(None),
        }
    }

    fn from_residual(r: Option<!>) -> Option<T> ends {
        match r {
            None => None,
        }
    }
}

/// A `Result`'s `?` gives what's in an `Ok`, or returns the `Err`. What goes
/// up is a `Result<!, E>`, which can only be an `Err`, so it goes into a
/// `Result` with the same error type, and into nothing else: an error isn't
/// converted.
impl<T, E> Try for Result<T, E> {
    type Output = T;
    type Residual = Result<!, E>;

    fn branch(self) -> ControlFlow<Result<!, E>, T> ends {
        match self {
            Ok(v) => ControlFlow::Continue(v),
            Err(e) => ControlFlow::Break(Err(e)),
        }
    }

    fn from_residual(r: Result<!, E>) -> Result<T, E> ends {
        match r {
            Err(e) => Err(e),
        }
    }
}
