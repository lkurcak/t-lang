//! Floating-point values as the interpreter runs them: IEEE 754's binary32
//! and binary64, by their bits, with Rust's `f32` and `f64` doing each
//! operation, which round as IEEE 754 says, once (see docs/101-floats.md).
//!
//! A value is its bits, so two values are the same value when their bits
//! are (`Value`'s `==`, which the oracle's models compare): a NaN is the
//! same as itself, and `0.0` isn't `-0.0`. The program's `==` is IEEE's,
//! `equal` here, which is neither.

use crate::ast::BinOp;
use crate::types::FloatTy;

/// `x`'s bits, of type `t`, as Rust's float of that width.
fn f32_of(x: u64) -> f32 {
    f32::from_bits(u32::try_from(x).expect("an `f32`'s bits"))
}

fn f64_of(x: u64) -> f64 {
    f64::from_bits(x)
}

/// The bits of `x`, an `f32`.
fn bits32(x: f32) -> u64 {
    u64::from(x.to_bits())
}

/// `l op r`, of type `t`, for an arithmetic operator: IEEE's, rounded once.
pub(super) fn arith(op: BinOp, l: u64, r: u64, t: FloatTy) -> u64 {
    match t {
        FloatTy::F32 => {
            let (a, b) = (f32_of(l), f32_of(r));
            bits32(match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => a / b,
                _ => unreachable!("`{op}` isn't arithmetic of floats"),
            })
        }
        FloatTy::F64 => {
            let (a, b) = (f64_of(l), f64_of(r));
            (match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => a / b,
                _ => unreachable!("`{op}` isn't arithmetic of floats"),
            })
            .to_bits()
        }
    }
}

/// `l op r`, of type `t`, for a comparison: IEEE's, false of a NaN but
/// for `!=`.
pub(super) fn compare(op: BinOp, l: u64, r: u64, t: FloatTy) -> bool {
    let (a, b) = match t {
        FloatTy::F32 => (f64::from(f32_of(l)), f64::from(f32_of(r))),
        FloatTy::F64 => (f64_of(l), f64_of(r)),
    };
    match op {
        BinOp::Eq => a == b,
        BinOp::Ne => a != b,
        BinOp::Lt => a < b,
        BinOp::Le => a <= b,
        BinOp::Gt => a > b,
        BinOp::Ge => a >= b,
        _ => unreachable!("`{op}` isn't a comparison"),
    }
}

/// `-x`, of type `t`: its sign flipped, the rest of its bits as they are.
pub(super) fn neg(x: u64, t: FloatTy) -> u64 {
    match t {
        FloatTy::F32 => x ^ (1 << 31),
        FloatTy::F64 => x ^ (1 << 63),
    }
}

/// `x`, of type `t`, as `f64`: exactly, as each `f32` is an `f64`.
fn wide(x: u64, t: FloatTy) -> f64 {
    match t {
        FloatTy::F32 => f64::from(f32_of(x)),
        FloatTy::F64 => f64_of(x),
    }
}

/// `x`, of type `from`, as a `to`, if it's one, as `as` converts: the
/// same number, or a NaN for a NaN (whose bits aren't said), or an
/// infinity for the same infinity.
pub(super) fn to_float(x: u64, from: FloatTy, to: FloatTy) -> Option<u64> {
    let w = wide(x, from);
    match to {
        FloatTy::F64 => Some(w.to_bits()),
        FloatTy::F32 => {
            #[allow(clippy::cast_possible_truncation)]
            let n = w as f32;
            (w.is_nan() || f64::from(n) == w).then(|| bits32(n))
        }
    }
}

/// `x`, of type `from`, as integer `n`, if it's one: finite, with no
/// fraction. Whether that fits in the type converted to is the caller's.
pub(super) fn to_int(x: u64, from: FloatTy) -> Option<i128> {
    let w = wide(x, from);
    // Every finite `f64` past 2^127 is out of every integer type's range.
    if !w.is_finite() || w.trunc() != w || w.abs() >= 2f64.powi(127) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    Some(w as i128)
}

/// Integer `n` as a `to`, if it's one exactly.
pub(super) fn of_int(n: i128, to: FloatTy) -> Option<u64> {
    let x = nearest(n, to);
    (to_int(x, to) == Some(n)).then_some(x)
}

/// The `to` nearest integer `n`, ties to even: `Float::nearest`.
#[allow(clippy::cast_precision_loss)]
pub(super) fn nearest(n: i128, to: FloatTy) -> u64 {
    match to {
        FloatTy::F32 => bits32(n as f32),
        FloatTy::F64 => (n as f64).to_bits(),
    }
}

/// The square root of `x`, of type `t`, rounded once, as IEEE 754 says
/// (and Rust's `sqrt` is).
pub(super) fn sqrt(x: u64, t: FloatTy) -> u64 {
    match t {
        FloatTy::F32 => bits32(f32_of(x).sqrt()),
        FloatTy::F64 => f64_of(x).sqrt().to_bits(),
    }
}

/// The `to` nearest `f64` `x`, ties to even: itself, as an `f64`.
#[allow(clippy::cast_possible_truncation)]
pub(super) fn nearest_f64(x: u64, to: FloatTy) -> u64 {
    match to {
        FloatTy::F32 => bits32(f64_of(x) as f32),
        FloatTy::F64 => x,
    }
}

/// How the interpreter shows `x`, of type `t`, in a message: as Rust's
/// `{:?}`, which core's `Display` writes too.
pub(super) fn show(x: u64, t: FloatTy) -> String {
    match t {
        FloatTy::F32 => format!("{:?}", f32_of(x)),
        FloatTy::F64 => format!("{:?}", f64_of(x)),
    }
}

/// Why a float of type `from` can't be converted to `to`, `"an `i32`"`
/// or the like: what the C backend says too, which can't write a float's
/// digits.
pub(super) fn not_as(from: FloatTy, to: &str) -> String {
    format!("`as` failed: the `{}` isn't {to}", from.name())
}

/// `a · b + c`, of type `t`, rounded once: IEEE 754's fusedMultiplyAdd,
/// `Float::mul_add`. Worked out here from the bits, as the C backend's shim
/// does where the machine has no instruction for it, rather than by the
/// C library's `fma`, so it's the same on every machine the interpreter
/// runs on (docs/106-math-speed.md).
pub(super) fn mul_add(a: u64, b: u64, c: u64, t: FloatTy) -> u64 {
    match t {
        FloatTy::F32 => bits32(fma32(f32_of(a), f32_of(b), f32_of(c))),
        FloatTy::F64 => fma64(f64_of(a), f64_of(b), f64_of(c)).to_bits(),
    }
}

/// `a · b + c` of `f32`s, rounded once. The product is exact as an `f64`,
/// of 48 bits, and can't overflow one; the sum is rounded to *odd* there
/// (the nearest, or else the other neighbour if the nearest's last bit is
/// even and it isn't exact), then to nearest as an `f32`, which is the
/// `f32` nearest the exact sum, as an `f64` has more than two more bits
/// (Boldo and Melquiond's theorem). Of an infinity or a NaN, the same as
/// unfused: the product is exact.
pub fn fma32(a: f32, b: f32, c: f32) -> f32 {
    let p = f64::from(a) * f64::from(b);
    let c = f64::from(c);
    let s = p + c;
    // Knuth's two-sum: `s + e` is `p + c` exactly.
    let bb = s - p;
    let e = (p - (s - bb)) + (c - bb);
    let s = if s.is_finite() && e != 0.0 && s.to_bits() & 1 == 0 {
        // The neighbour on the exact sum's side, whose last bit is odd.
        let away = (e > 0.0) == (s > 0.0);
        f64::from_bits(if away {
            s.to_bits() + 1
        } else {
            s.to_bits() - 1
        })
    } else {
        s
    };
    #[allow(clippy::cast_possible_truncation)]
    let r = s as f32;
    r
}

/// `a · b + c` of `f64`s, rounded once, by integers: each a sign, an
/// exponent and an integer significand, the product of two significands
/// exact in 106 bits, then the sum, then one rounding, to nearest, ties to
/// even.
pub fn fma64(a: f64, b: f64, c: f64) -> f64 {
    if !a.is_finite() || !b.is_finite() || a == 0.0 || b == 0.0 {
        // The product is exact, 0, an infinity or a NaN, so unfused is fused.
        return a * b + c;
    }
    if !c.is_finite() {
        // An infinity plus a finite product, or a NaN.
        return c;
    }
    if c == 0.0 {
        // The product isn't 0, so it's the product rounded once, of its
        // own sign, even if that underflows to a zero.
        return a * b;
    }
    let (sa, ea, ma) = parts(a);
    let (sb, eb, mb) = parts(b);
    let (sc, ec, mc) = parts(c);
    // Each as `m · 2^e`, `m` with its top bit at bit 125: `x` the product,
    // whose lowest 20 bits are then 0, `y` the addend, whose lowest 73 are.
    let (x, ex) = top(u128::from(ma) * u128::from(mb), ea + eb);
    let (y, ey) = top(u128::from(mc), ec);
    let ((big, e, sign), (small, es, small_sign)) = if (ex, x) >= (ey, y) {
        ((x, ex, sa ^ sb), (y, ey, sc))
    } else {
        ((y, ey, sc), (x, ex, sa ^ sb))
    };
    let small = shift_jam(small, e - es);
    let r = if sign == small_sign {
        big + small
    } else {
        big - small
    };
    if r == 0 {
        // Exactly 0, as `x + -x` is: `0.0`.
        return 0.0;
    }
    round_f64(sign, r, e)
}

/// Finite nonzero `x` as its sign, `e` and `m`, of `x = ±m · 2^e`.
fn parts(x: f64) -> (bool, i32, u64) {
    let bits = x.to_bits();
    let field = i32::try_from((bits >> 52) & 0x7FF).expect("11 bits");
    let frac = bits & ((1 << 52) - 1);
    match field {
        0 => (bits >> 63 == 1, -1074, frac),
        _ => (bits >> 63 == 1, field - 1075, frac | (1 << 52)),
    }
}

/// `m · 2^e`, of a nonzero `m` below 2^126, with `m`'s top bit at bit 125.
fn top(m: u128, e: i32) -> (u128, i32) {
    let shift = m.leading_zeros() - 2;
    (m << shift, e - i32::try_from(shift).expect("a shift"))
}

/// `v` shifted right `d` bits, and its lowest bit set if any bit shifted
/// out was (*jammed*): so it's odd if it isn't exact. Of a sum whose other
/// part is even, that keeps it off every point rounding can be decided at,
/// a tie included, which are even, and so it rounds as the exact sum does.
fn shift_jam(v: u128, d: i32) -> u128 {
    match u32::try_from(d).expect("the lesser's exponent") {
        0 => v,
        d if d >= 128 => u128::from(v != 0),
        d => (v >> d) | u128::from(v & ((1 << d) - 1) != 0),
    }
}

/// The `f64` nearest `±r · 2^e`, of a nonzero `r` below 2^127, ties to even:
/// `r` with all but its top 53 bits rounded off, or, below the least
/// normal, all below 2^-1074.
fn round_f64(negative: bool, r: u128, e: i32) -> f64 {
    let t = 127 - i32::try_from(r.leading_zeros()).expect("a count");
    let drop = (t - 52).max(-1074 - e);
    let (mut m, mut q) = if drop <= 0 {
        (r << drop.unsigned_abs(), e + drop)
    } else if drop >= 128 {
        // Below half the least subnormal, as `r` is below 2^127.
        (0, e + drop)
    } else {
        let d = drop.unsigned_abs();
        let (m, rem, half) = (r >> d, r & ((1 << d) - 1), 1u128 << (d - 1));
        let up = rem > half || (rem == half && m & 1 == 1);
        (m + u128::from(up), e + drop)
    };
    if m == 1 << 53 {
        m >>= 1;
        q += 1;
    }
    let sign = u64::from(negative) << 63;
    let m = u64::try_from(m).expect("53 bits");
    let bits = if m < 1 << 52 {
        // A subnormal, whose `q` is -1074, or 0.
        m
    } else {
        match u64::try_from(q + 1075).expect("a biased exponent") {
            field if field >= 2047 => 0x7FF0_0000_0000_0000,
            field => (field << 52) | (m - (1 << 52)),
        }
    };
    f64::from_bits(sign | bits)
}

#[cfg(test)]
mod tests {
    use super::{fma32, fma64};

    /// A xorshift generator: the same cases every run.
    struct Bits(u64);

    impl Bits {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        /// An `f64` of any sign and significand, its exponent field in
        /// `lo..hi`.
        fn float(&mut self, lo: u64, hi: u64) -> f64 {
            let b = self.next();
            let field = lo + (b >> 52) % (hi - lo);
            f64::from_bits((b & 0x800F_FFFF_FFFF_FFFF) | (field << 52))
        }
    }

    fn same(x: f64, y: f64) -> bool {
        x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan())
    }

    /// `fma64` against the machine's own fused multiply-add, which Rust's
    /// `mul_add` is where it has one (and else the C library's): of
    /// random bits, of sums that nearly cancel, of products near the
    /// least normal and the greatest finite, and of every special value.
    #[test]
    #[cfg_attr(not(all(target_os = "linux", target_arch = "x86_64")), ignore)]
    fn fma64_is_the_machines() {
        let mut g = Bits(0x9E37_79B9_7F4A_7C15);
        let special = [
            0.0,
            -0.0,
            1.0,
            -1.0,
            f64::INFINITY,
            -f64::INFINITY,
            f64::NAN,
            f64::MAX,
            f64::MIN_POSITIVE,
            5e-324,
        ];
        for a in special {
            for b in special {
                for c in special {
                    assert!(same(fma64(a, b, c), a.mul_add(b, c)), "{a:e} {b:e} {c:e}");
                }
            }
        }
        for i in 0..400_000 {
            let (a, b, c) = match i % 6 {
                // Anything.
                0 => (g.float(0, 2047), g.float(0, 2047), g.float(0, 2047)),
                // Ordinary sizes, near each other.
                1 => (
                    g.float(1000, 1050),
                    g.float(1000, 1050),
                    g.float(1000, 1050),
                ),
                // `c` nearly `-a · b`: the sum cancels.
                2 | 3 => {
                    let (a, b) = (g.float(900, 1150), g.float(900, 1150));
                    let p = -(a * b);
                    let nudge = (g.next() % 9) as i64 - 4;
                    (a, b, f64::from_bits(p.to_bits().wrapping_add_signed(nudge)))
                }
                // Products near and below the least normal.
                4 => (g.float(0, 540), g.float(400, 560), g.float(0, 60)),
                // Products near the greatest finite.
                _ => (
                    g.float(1500, 1600),
                    g.float(1500, 1600),
                    g.float(2000, 2047),
                ),
            };
            assert!(same(fma64(a, b, c), a.mul_add(b, c)), "{a:e} {b:e} {c:e}");
        }
    }

    /// `fma32` the same, against `f32::mul_add`.
    #[test]
    #[cfg_attr(not(all(target_os = "linux", target_arch = "x86_64")), ignore)]
    fn fma32_is_the_machines() {
        let mut g = Bits(0xD1B5_4A32_D192_ED03);
        for i in 0..400_000 {
            let w = g.next();
            #[allow(clippy::cast_possible_truncation)]
            let f = |b: u64| f32::from_bits(b as u32);
            let (a, b) = (f(w), f(w >> 32));
            let c = match i % 3 {
                0 => f(g.next()),
                1 => {
                    let p = -(a * b);
                    f32::from_bits(
                        p.to_bits()
                            .wrapping_add((g.next() % 9) as u32)
                            .wrapping_sub(4),
                    )
                }
                _ => f(g.next() & 0x80FF_FFFF | 0x0C00_0000),
            };
            let (x, y) = (fma32(a, b, c), a.mul_add(b, c));
            assert!(
                x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()),
                "{a:e} {b:e} {c:e}"
            );
        }
    }
}
