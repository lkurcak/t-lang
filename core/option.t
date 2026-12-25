//! Optional values.

/// A value that may be missing: `Some(x)`, or `None`.
///
/// ```
/// fn half(n: u8) -> Option<u8> {
///     if n % 2 == 0 { Some(n / 2) } else { None }
/// }
///
/// fn main() {
///     assert_eq(&half(6), &Some(3));
///     if let Some(n) = half(6) {
///         assert(n < 6);
///     }
///     assert_eq(&half(3).unwrap_or(0), &0);
/// }
/// ```
#[derive(Discard, Copy, Debug, Eq, Send, Sync)]
export enum Option<T> { None, Some(T) }

impl<T> Option<T> {
    /// Is it `Some`? A measure: a refinement can say which it is.
    #[measure]
    export fn is_some(&self) -> bool {
        match self {
            Some(_) => true,
            None => false,
        }
    }

    /// Is it `None`?
    #[measure]
    export fn is_none(&self) -> bool { !self.is_some() }

    /// A reference to what's in it, if anything.
    export fn as_ref(&self) -> Option<&T> ends {
        match self {
            Some(x) => Some(x),
            None => None,
        }
    }

    /// A mutable reference to what's in it, if anything.
    export fn as_mut(&mut self) -> Option<&mut T> ends {
        match self {
            Some(x) => Some(x),
            None => None,
        }
    }

    /// What's in it, or else a panic. Where it's known to be a `Some`, it
    /// can't panic.
    #[blame_caller]
    export fn unwrap(self) -> T with panic if self.is_none() ends {
        self.expect("`unwrap` of `None`")
    }

    /// What's in it, or else a panic, saying `why`. Where it's known to be
    /// a `Some`, it can't panic.
    #[blame_caller]
    export fn expect(self, why: &str) -> T with panic if self.is_none() ends {
        match self {
            Some(x) => x,
            None => crate::panic::panic(why),
        }
    }

    /// Takes what's in it out, leaving `None`.
    ///
    /// ```
    /// let mut o = Some('a');
    /// assert_eq(&o.take(), &Some('a'));
    /// assert_eq(&o, &None);
    /// ```
    export fn take(&mut self) -> { r: Option<T> | r == old(*self) } ends ensures self.is_none() {
        crate::mem::replace(self, None)
    }

    /// What's in the `Some`, as an `Ok`, or else `err`, as the `Err`: so
    /// `?` can give an error where there's nothing.
    ///
    /// ```
    /// fn first(s: &str) -> Result<char, &str> {
    ///     let c = s.chars().next().ok_or("nothing there")?;
    ///     Ok(c)
    /// }
    ///
    /// fn main() {
    ///     assert_eq(&first("ab"), &Ok('a'));
    ///     assert_eq(&first(""), &Err("nothing there"));
    /// }
    /// ```
    export fn ok_or<E: Discard>(self, err: E) -> Result<T, E> ends {
        match self {
            Some(x) => Ok(x),
            None => Err(err),
        }
    }

    /// `f` of what's in it, if anything. On `None`, `f` is thrown away
    /// uncalled, so it must be `Discard`.
    ///
    /// ```
    /// let some = Some(2u8);
    /// assert_eq(&some.map(|n| n < 5), &Some(true));
    /// ```
    export fn map<U, F: FnOnce(T) -> U + Discard>(self, f: F) -> Option<U> with F::e {
        match self {
            Some(x) => Some(f(x)),
            None => None,
        }
    }

    /// `f` of what's in it, if anything, which may itself be `None`. On
    /// `None`, `f` is thrown away uncalled.
    ///
    /// ```
    /// let s = "8080";
    /// let port = s.strip_prefix('8').and_then(|rest| rest.find('8'));
    /// assert_eq(&port, &Some(1));
    /// ```
    export fn and_then<U, F: FnOnce(T) -> Option<U> + Discard>(self, f: F) -> Option<U> with F::e {
        match self {
            Some(x) => f(x),
            None => None,
        }
    }

    /// `f` of what's in it, or else `default`. One of the two is thrown
    /// away: `default` on `Some`, so `U` must be `Discard`, and `f`
    /// uncalled on `None`.
    export fn map_or<U: Discard, F: FnOnce(T) -> U + Discard>(self, default: U, f: F) -> U
    with F::e
    {
        match self {
            Some(x) => f(x),
            None => default,
        }
    }

    /// `f` of what's in it, or else what `default` makes. The other is
    /// thrown away uncalled, so `U` needn't be `Discard`.
    export fn map_or_else<U, D: FnOnce() -> U + Discard, F: FnOnce(T) -> U + Discard>(
        self,
        default: D,
        f: F,
    ) -> U with {D::e, F::e} {
        match self {
            Some(x) => f(x),
            None => default(),
        }
    }

    /// Is it a `Some` that `f` says yes to? `f` is given what's in it, so
    /// `T` needn't be `Discard`; on `None` it's thrown away uncalled. Where
    /// it says yes, it's known to be a `Some`.
    export fn is_some_and<F: FnOnce(T) -> bool + Discard>(
        self,
        f: F,
    ) -> { r: bool | !r || self.is_some() } with F::e {
        match self {
            Some(x) => f(x),
            None => false,
        }
    }

    /// What's in it, or else what `f` makes. Nothing is thrown away but
    /// `f`, uncalled, so `T` needn't be `Discard`.
    export fn unwrap_or_else<F: FnOnce() -> T + Discard>(self, f: F) -> T with F::e {
        match self {
            Some(x) => x,
            None => f(),
        }
    }

    /// What's in it, or else what `f` gives, which may be `None` too. On
    /// `Some`, `f` is thrown away uncalled.
    export fn or_else<F: FnOnce() -> Option<T> + Discard>(self, f: F) -> Option<T> with F::e {
        match self {
            Some(x) => Some(x),
            None => f(),
        }
    }
}

impl<T: Discard> Option<T> {
    /// What's in it, or else `default`. One of the two is thrown away.
    export fn unwrap_or(self, default: T) -> T ends {
        match self {
            Some(x) => x,
            None => default,
        }
    }

    /// What's in it, if `p` says yes to it, or else `None`: what `p` says
    /// no to is thrown away, and on `None` `p` is, uncalled.
    export fn filter<P: FnOnce(&T) -> bool + Discard>(self, p: P) -> Option<T> with P::e {
        match self {
            Some(x) => if p(&x) { Some(x) } else { None },
            None => None,
        }
    }
}

impl<'a, T: Copy> Option<&'a T> {
    /// What it points to, copied, if anything: `Option<&T>` to
    /// `Option<T>`.
    export fn copied(self) -> Option<T> ends {
        match self {
            Some(x) => Some(*x),
            None => None,
        }
    }
}
