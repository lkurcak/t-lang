//! In a directory with the name of a library of T's, so its examples call it
//! `library`. It depends on `units`, and doesn't use it.

/// Five.
///
/// ```
/// use library::five;
///
/// assert_eq(&five(), &5);
/// ```
///
/// ```
/// let n: () = library::five();
/// ```
export fn five() -> u8 { 5 }
