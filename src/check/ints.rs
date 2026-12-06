//! Integer literals: that each fits in its type (see docs/11-integers.md);
//! and floating-point ones: that each is finite in its type (docs/101-floats.md).
//!
//! A literal's type is worked out from how it's used, so whether it fits
//! can only be checked once that's known, at the end of the function. In
//! generic code, of a type parameter `T: Int`, it must fit in every integer
//! type there is, so be from 0 to 127, as `T` may be any of them; of a
//! `T: Unsigned`, in every unsigned one, 0 to 255, and of a `T: Signed`,
//! in every signed one, -128 to 127. Of `usize` and `isize`, it must fit
//! on every machine, so in 32 bits.

use super::Checker;
use crate::error::Error;
use crate::traits::{SIGNED, UNSIGNED};
use crate::types::{FloatTy, IntTy, Type};

/// The values every `usize` and `isize` can hold, whatever the machine: a
/// 32-bit one's. What depends on it is a compiler's to say, not the
/// checker's, which proves only what holds on every machine (see
/// docs/11-integers.md).
pub(crate) fn portable_range(t: IntTy) -> (i128, i128) {
    match t {
        IntTy::Isize => IntTy::I32.range_64(),
        IntTy::Usize => IntTy::U32.range_64(),
        t => t.range_64(),
    }
}

/// That `value`, a `usize` or `isize` `t` written in the program, doesn't
/// fit in it on a machine where it's 32 bits wide.
pub(crate) fn may_not_fit(value: impl std::fmt::Display, t: IntTy) -> String {
    let (lo, hi) = portable_range(t);
    format!(
        "`{value}` may not fit in {}, which may be 32 bits wide, whose values are then {lo} to \
         {hi}",
        t.a()
    )
}

/// What every integer type can hold: 0 to 127.
pub(crate) const EVERY_INT: (i128, i128) = (0, 127);

/// What every integer type a type parameter `t` may be can hold: every
/// unsigned one, 0 to 255, if it's `Unsigned`; every signed one, -128 to
/// 127, if it's `Signed`; and else every one.
pub(crate) fn param_range(cx: &Checker, t: &Type) -> (i128, i128) {
    let is = |name| {
        (cx.traits)
            .implements(t, name, &cx.adts.proj.env, &cx.adts.proj.local)
            .is_ok()
    };
    if is(UNSIGNED) {
        IntTy::U8.range_64()
    } else if is(SIGNED) {
        IntTy::I8.range_64()
    } else {
        EVERY_INT
    }
}

impl Checker {
    /// Checks that every literal of the function fits in its type, those
    /// whose types are known: the rest can't be inferred, which is said
    /// later.
    pub(super) fn literals(&mut self) -> Result<(), Error> {
        for l in std::mem::take(&mut self.literals) {
            self.info.literals.insert(l.node, self.solved(&l.ty));
            if let Some(text) = &l.float {
                // The nearest value, which must not be an infinity: of a
                // type parameter, in `f32`, whose finite values are all
                // `f64`'s too.
                let t = match self.solved(&l.ty) {
                    Type::Float(t) => t,
                    Type::Var(_) => continue,
                    _ => FloatTy::F32,
                };
                if crate::types::float_bits(text, t).is_none() {
                    let of = match self.solved(&l.ty) {
                        Type::Float(_) => t.a(),
                        p => format!("`{p}`, which may be an `f32`"),
                    };
                    return Err(Error::ty(
                        l.span,
                        format!("`{text}` is too big for {of}: its nearest value is an infinity"),
                    ));
                }
                continue;
            }
            let (lo, hi) = match self.solved(&l.ty) {
                Type::Int(t) => portable_range(t),
                Type::Var(_) => continue,
                t => param_range(self, &t),
            };
            if (lo..=hi).contains(&l.value) {
                continue;
            }
            let message = match self.solved(&l.ty) {
                Type::Int(t @ (IntTy::Isize | IntTy::Usize))
                    if {
                        let (lo, hi) = t.range_64();
                        (lo..=hi).contains(&l.value)
                    } =>
                {
                    may_not_fit(l.value, t)
                }
                Type::Int(t) => format!(
                    "`{}` doesn't fit in {}, whose values are {lo} to {hi}",
                    l.value,
                    t.a()
                ),
                t => {
                    let half = match (lo, hi) {
                        (0, 255) => Some("Unsigned"),
                        (-128, _) => Some("Signed"),
                        _ => None,
                    };
                    match half {
                        Some(h) => format!(
                            "`{}` may not fit in `{t}`: a literal of a type parameter that's \
                             `{h}` must fit in every {} integer type, so be between {lo} and {hi}",
                            l.value,
                            h.to_lowercase()
                        ),
                        None => format!(
                            "`{}` may not fit in `{t}`: a literal of a type parameter must fit in \
                             every integer type, so be between 0 and 127",
                            l.value
                        ),
                    }
                }
            };
            return Err(Error::ty(l.span, message));
        }
        Ok(())
    }
}
