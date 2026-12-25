//! Results of what can fail.

use crate::option::Option;

/// What worked, `Ok(x)`, or why it didn't, `Err(e)`.
///
/// ```
/// use core::num::ParseIntError;
///
/// fn sum(a: &str, b: &str) -> Result<u32, ParseIntError> {
///     // An `Err` is what `sum` gives back at once.
///     let (a, b): (u32, u32) = (a.parse()?, b.parse()?);
///     Ok(checked_add(a, b).unwrap_or(0))
/// }
///
/// fn main() {
///     assert_eq(&sum("2", "3"), &Ok(5));
///     assert(sum("2", "three").is_err());
/// }
/// ```
#[derive(Discard, Copy, Debug, Eq, Send, Sync)]
export enum Result<T, E> { Ok(T), Err(E) }

impl<T, E> Result<T, E> {
    /// Is it `Ok`? A measure: a refinement can say which it is.
    #[measure]
    export fn is_ok(&self) -> bool {
        match self {
            Ok(_) => true,
            Err(_) => false,
        }
    }

    /// Is it `Err`?
    #[measure]
    export fn is_err(&self) -> bool { !self.is_ok() }

    /// References to what's in it.
    export fn as_ref(&self) -> Result<&T, &E> ends {
        match self {
            Ok(x) => Ok(x),
            Err(e) => Err(e),
        }
    }

    /// `f` of what's in an `Ok`.
    export fn map<U, F: FnOnce(T) -> U + Discard>(self, f: F) -> Result<U, E> with F::e {
        match self {
            Ok(x) => Ok(f(x)),
            Err(e) => Err(e),
        }
    }

    /// `f` of what's in an `Ok`, which may itself fail.
    export fn and_then<U, F: FnOnce(T) -> Result<U, E> + Discard>(self, f: F) -> Result<U, E>
    with F::e
    {
        match self {
            Ok(x) => f(x),
            Err(e) => Err(e),
        }
    }

    /// `f` of what's in an `Err`.
    ///
    /// ```
    /// use core::num::ParseIntError;
    ///
    /// #[derive(Discard)]
    /// enum Why { Port(ParseIntError) }
    ///
    /// fn port(s: &str) -> Result<u16, Why> { s.parse().map_err(Why::Port) }
    ///
    /// fn main() {
    ///     assert(port("80").is_ok());
    ///     let Err(Why::Port(_)) = port("no") else { panic("it's no number") };
    /// }
    /// ```
    export fn map_err<G, F: FnOnce(E) -> G + Discard>(self, f: F) -> Result<T, G> with F::e {
        match self {
            Ok(x) => Ok(x),
            Err(e) => Err(f(e)),
        }
    }

    /// What's in an `Ok`, or else `f` of the error. The error goes to `f`
    /// rather than being thrown away, so neither `T` nor `E` need be
    /// `Discard`.
    export fn unwrap_or_else<F: FnOnce(E) -> T + Discard>(self, f: F) -> T with F::e {
        match self {
            Ok(x) => x,
            Err(e) => f(e),
        }
    }

    /// `f` of what's in an `Err`, which may recover from it, or fail with
    /// an error of another type. An `Ok` is kept, and `f` thrown away.
    export fn or_else<G, F: FnOnce(E) -> Result<T, G> + Discard>(self, f: F) -> Result<T, G>
    with F::e
    {
        match self {
            Ok(x) => Ok(x),
            Err(e) => f(e),
        }
    }
}

impl<T, E: Discard> Result<T, E> {
    /// What's in an `Ok`, throwing away an `Err`.
    export fn ok(self) -> Option<T> ends {
        match self {
            Ok(x) => Some(x),
            Err(_e) => None,
        }
    }
}

impl<T: Discard, E> Result<T, E> {
    /// What's in an `Err`, throwing away an `Ok`.
    export fn err(self) -> Option<E> ends {
        match self {
            Ok(_x) => None,
            Err(e) => Some(e),
        }
    }
}

impl<T: Discard, E: Discard> Result<T, E> {
    /// What's in an `Ok`, or else `default`.
    export fn unwrap_or(self, default: T) -> T ends {
        match self {
            Ok(x) => x,
            Err(_e) => default,
        }
    }
}

impl<T, E: Discard> Result<T, E> {
    /// What's in an `Ok`, or else a panic. The error is thrown away. Where
    /// it's known to be an `Ok`, it can't panic: as one whose error type is
    /// `!`, such as what a sink that can't fail gives, a `String` (see
    /// `core::fmt`), is.
    #[blame_caller]
    export fn unwrap(self) -> T with panic if self.is_err() ends {
        self.expect("`unwrap` of `Err`")
    }

    /// What's in an `Ok`, or else a panic, saying `why`. The error is
    /// thrown away. Where it's known to be an `Ok`, it can't panic.
    #[blame_caller]
    export fn expect(self, why: &str) -> T with panic if self.is_err() ends {
        match self {
            Ok(x) => x,
            Err(_) => crate::panic::panic(why),
        }
    }
}
