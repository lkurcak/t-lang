//! Examples that are wrong, each in one way. The directory isn't a name in T
//! as it is, so they call it `not_right`.

/// Refused, by what's checked of it.
///
/// ```
/// let n: bool = not_right::one();
/// ```
///
/// ```
/// let _ = not_right::hidden();
/// ```
///
/// ```
/// let n = 256u8;
/// ```
///
/// ```
/// let xs = [1u8, 2];
/// let _ = xs[2];
/// ```
export fn one() -> u8 { 1 }

/// Refused, as it's written.
///
/// ```
/// let a = (1;
/// ```
///
/// ```
/// let c = 'ab';
/// ```
///
/// ```
/// let _ = f"{1 +}";
/// ```
///
/// ```
/// if true {
/// ```
///
/// ```
/// }
/// ```
///
/// ```
/// fn main() {}
///
/// main();
/// ```
///
/// ```
/// mod elsewhere;
/// ```
///
/// ```
/// 1u8 + 1
/// ```
export fn two() -> u8 { 2 }

/// It fails as it runs.
///
/// ```
/// use not_right::three;
///
/// assert_eq(&three(), &4);
/// ```
///
/// ```
/// fn main() -> Result<(), &'static str> { Err("no") }
/// ```
///
/// ```
/// fn main() -> std::ExitCode { std::ExitCode::new(3) }
/// ```
export fn three() -> u8 { 3 }

/// Words that mean something elsewhere.
///
/// ```no_run
/// let _ = 1u8;
/// ```
///
/// ```t,ignore
/// let _ = 1u8;
/// ```
///
/// ```rust should_panic
/// let _ = 1u8;
/// ```
///
/// ```
/// # use not_right::four;
/// let _ = four();
/// ```
export fn four() -> u8 { 4 }

/// It works, but for what there's a warning of.
///
/// ```
/// let mut n = 5u8;
/// ```
///
/// ```
/// // SAFETY: said of nothing, as a line's between.
/// let two = 2u8;
/// unsafe { assert_eq(&two, &2); }
/// ```
export fn five() -> u8 { 5 }

#[allow(dead_code)]
pub fn hidden() -> u8 { 0 }
