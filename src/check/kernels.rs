//! `#[kernel]` functions (docs/114-kernels.md): functions the GPU runs, a
//! thread for each index, given its own element of each buffer it writes.
//!
//! A kernel is an ordinary function, called on the CPU as any is. What
//! makes it a kernel is its signature, which says what the launch gives
//! each thread: its index, a `usize`, first; then for an `&mut T` or `&T`,
//! the thread's own element of a buffer of `T`s; for an `&[T]`, a whole
//! buffer, which every thread reads; and for a `T`, a value, the same for
//! every thread, each `T` `Plain`. And its effects, which are none: no
//! `global`, so it touches only what its arguments reach. So threads write
//! disjoint places, and read only what none writes, and what they do is
//! what a loop over the indices does, in any order (lemma K1).

use super::*;

/// A kernel, as checking its signature found it.
#[derive(Debug, Clone)]
pub(super) struct KernelFn {
    pub fn_id: FnId,
    /// Its name, which is its PTX's.
    pub name: Ident,
    /// The root module of its package, whose PTX module it's in, where its
    /// name must be its own.
    pub package: usize,
}

/// Is `t` a `Plain` type, one whose every pattern of bytes is a value: an
/// integer, a float, or an array of them (P1 of docs/113-plain.md)?
fn plain(t: &Type) -> bool {
    match t {
        Type::Int(_) | Type::Float(_) => true,
        Type::Array(e, _) => plain(e),
        _ => false,
    }
}

/// What a kernel can take, after its index, for an error's message.
const TAKES: &str = "after its index, a kernel takes `&mut T` and `&T`, its thread's own element \
                     of a buffer, `&[T]`, a whole buffer, and `T`, the same for every thread, each \
                     `T` an integer, a float or an array of them";

impl Checker {
    /// Checks the signature of `f`, a kernel, whose type is `scheme` (K2):
    /// what the GPU passes it is what its signature says it takes, as the
    /// launch gives it, which proves nothing of it.
    pub(super) fn kernel_signature(
        &mut self,
        f: &FnDecl,
        i: usize,
        scheme: &Scheme,
    ) -> Result<(), Error> {
        let other = [
            (f.test.map(|t| t.span), "`#[test]`"),
            (f.intrinsic, "`#[intrinsic]`"),
            (f.measure, "`#[measure]`"),
        ];
        if let Some((span, what)) = other.into_iter().find_map(|(s, w)| Some((s?, w))) {
            return Err(Error::ty(
                span,
                format!(
                    "a kernel can't be {what} as well: the GPU runs it, a thread for each index"
                ),
            ));
        }
        let name = &f.name.name;
        if (name == "main" && f.module == ROOT) || name.starts_with("t_") {
            return Err(Error::ty(
                f.name.span,
                format!(
                    "a kernel can't be called `{name}`: its name is its PTX's, which can't be \
                     `main`, or start with `t_`, as the runtime's names do"
                ),
            ));
        }
        let g = &f.generics;
        if let Some(p) = g.types.first() {
            return Err(Error::ty(
                p.span,
                "a kernel has no type parameters: the GPU calls it as it is, by its name, as C \
                 calls an export",
            ));
        }
        let Type::Fn(sig) = &scheme.ty else {
            unreachable!("a function's type")
        };
        let Some((index, rest)) = f.params.split_first() else {
            return Err(Error::ty(
                f.parens,
                "a kernel's first parameter is its thread's index, a `usize`",
            ));
        };
        if sig.params[0] != Type::Int(crate::types::IntTy::Usize)
            || self.refined_at(&index.ty).is_some()
        {
            return Err(Error::ty(
                index.ty.span,
                "a kernel's first parameter is its thread's index, a `usize`, of which nothing \
                 is known but what the kernel checks",
            ));
        }
        let mut writes = false;
        for (p, t) in rest.iter().zip(&sig.params[1..]) {
            if let Some(at) = self
                .refined_at(&p.ty)
                .or_else(|| self.refined_inside(&p.ty))
            {
                return Err(Error::ty(
                    at,
                    "a kernel takes no refinement: what launches it proves nothing of what it \
                     passes, as C proves nothing of what it passes an export; check what's \
                     needed in the kernel",
                ));
            }
            let elem = match t {
                Type::Ref(_, true, inner) if matches!(**inner, Type::Slice(_)) => {
                    return Err(Error::ty(
                        p.ty.span,
                        "a kernel can't take a whole buffer to write, `&mut [T]`: every thread \
                         would write it at once; each writes its own element, `&mut T`",
                    ));
                }
                Type::Ref(_, _, inner) => match &**inner {
                    Type::Slice(e) => e,
                    inner => {
                        writes |= matches!(t, Type::Ref(_, true, _));
                        inner
                    }
                },
                t => t,
            };
            if !plain(elem) {
                return Err(Error::ty(p.ty.span, format!("{TAKES}, not `{t}`")));
            }
            // C gives an array of none a byte, where `size_of` says it has
            // none (S of docs/113-plain.md): a buffer of them has no bytes,
            // and the entry's elements would be a byte apart in it.
            if elem.plain_size(8) == Some(0) {
                return Err(Error::ty(
                    p.ty.span,
                    format!(
                        "a kernel's `{elem}` takes no bytes, being an array of none: a launch \
                         passes nothing for it, and a buffer of them has no elements to give a \
                         thread"
                    ),
                ));
            }
        }
        if !writes {
            return Err(Error::ty(
                f.name.span,
                "a kernel takes its thread's own element of a buffer to write, an `&mut T`: what \
                 it writes there is all it does, and the shortest buffer it's given an element \
                 of says how many threads run",
            ));
        }
        if *sig.ret != Type::Unit {
            return Err(Error::ty(
                f.ret.span,
                "a kernel gives back nothing: what it does is what it writes, in its elements",
            ));
        }
        let package = self.modules.package_root(f.module);
        let same = |k: &&KernelFn| k.name.name == *name && k.package == package;
        if let Some(other) = self.kernels.iter().find(same) {
            return Err(Error::ty(
                f.name.span,
                format!(
                    "there's another kernel `{name}` in this package: a kernel's name is its \
                     PTX's, one for the package's PTX"
                ),
            )
            .with_note(other.name.span, "it's here"));
        }
        self.kernels.push(KernelFn {
            fn_id: FnId(i),
            name: f.name.clone(),
            package,
        });
        Ok(())
    }

    /// Checks, once effects are inferred, that each kernel of the package
    /// just checked has none (K3): no `global`, so it touches only what its
    /// arguments reach, as no `unsafe` either; and no `panic` or `alloc`,
    /// which the GPU has nothing for.
    pub(super) fn kernels_known(&mut self) -> Result<(), Error> {
        for k in std::mem::take(&mut self.kernels) {
            let Type::Fn(sig) = &self.fns[k.fn_id.0].scheme.ty else {
                continue;
            };
            let effects = self.with_inferred(&sig.effects);
            if let Some(bad) = effects.effect_items().first() {
                return Err(Error::ty(
                    k.name.span,
                    format!(
                        "a kernel has no effects, and `{}` has `{bad}`: the GPU runs it, a thread \
                         for each index, which has no heap, nothing to write to and no statics \
                         of the program's, and a thread can't stop the others for a panic",
                        k.name.name
                    ),
                ));
            }
        }
        Ok(())
    }
}
