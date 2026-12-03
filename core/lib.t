//! The core library: what every program can use. It's written in T, checked
//! like any other code, and needs no allocation and no I/O. What the checker
//! takes on trust is its intrinsics: `mem::swap`, `mem::size_of`, `panic::panic`,
//! `num::least`, `num::greatest`, `num::wrapping_mul`, a float's
//! bits, square root and nearest values in `float`,
//! a slice's few in `slice`, an array's three and `from_fn` in `array`, a
//! string's two in `str`, a cell's `replace` in `cell`, an atomic's in
//! `sync`, a volatile value's three in `volatile`, an address's and a C
//! string's in `ffi`, and the GPU's code in `gpu`.
//!
//! The items `prelude` brings in are in scope in every module, unless a
//! module declares or imports something by the same name.

export mod array;
export mod cell;
export mod char;
export mod cmp;
export mod ffi;
export mod float;
export mod fmt;
export mod gpu;
export mod io;
export mod iter;
export mod mem;
export mod num;
export mod ops;
export mod option;
export mod panic;
export mod prelude;
export mod result;
export mod slice;
export mod str;
export mod sync;
export mod time;
export mod volatile;
