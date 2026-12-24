//! `extern fn` (docs/40-extern.md): functions with the C calling
//! convention, under their own names. An *import* has no body: it's a C
//! function, whose calls are `unsafe`, as what it does is C's. An *export*
//! has one: a T function C can call.
//!
//! What crosses is C's scalars (E3): the integers, floats, `bool`, and as a
//! result `()` and `!`; and addresses (docs/112-ffi.md): a `core::ffi::Ptr`,
//! which C gives or keeps, and, to an import, a reference to a *C value*
//! (a scalar, a `Ptr`, or an array of them) or to a slice of them, lent
//! for the call (F1), and a `CStr`. Every bit pattern of a scalar or an
//! address is a value of its T type, so whatever C passes an export is
//! one, and an import's result needs no promise beyond its C signature.
//! Nothing else does, as T makes no promise of how anything else is laid
//! out.

use super::*;
use crate::traits::PLAIN;

/// The C functions the runtime needs from the platform that a program may
/// write in T, as exports (lemma P of docs/40-extern.md): their names.
/// The rest of the platform, the memory, is C's: what `t_platform_alloc`
/// gives back is a promise the runtime trusts, which no safe T could make.
pub(crate) const PLATFORM_HOOKS: [&str; 2] = ["t_platform_write", "t_platform_halt"];

/// The parameters and result of the platform's function `name`, if it's
/// one of `PLATFORM_HOOKS`, as the runtime calls it.
fn platform_hook(name: &str) -> Option<(Vec<Type>, Type)> {
    match name {
        "t_platform_write" => Some((vec![Type::Int(crate::types::IntTy::U8)], Type::Unit)),
        "t_platform_halt" => Some((Vec::new(), Type::Never)),
        _ => None,
    }
}

/// What an `extern fn` is, as checking its signature found it.
#[derive(Debug, Clone)]
pub(super) struct ExternFn {
    pub fn_id: FnId,
    /// Its name, which is its C name, where it's declared.
    pub name: Ident,
    /// Is it an import, which has no body?
    pub import: bool,
    /// Is it one of `PLATFORM_HOOKS`?
    pub hook: bool,
    /// The root module of its package, which is the only one whose C
    /// names it must differ from (F4).
    pub package: usize,
}

/// Is `t` a *C value*: one whose every bit pattern C may write is a value
/// of it, laid out as C's, so a reference to one may be lent to C (F1)? A
/// scalar, a `Ptr`, an import's type parameter, which is `Plain` (G1 of
/// docs/113-plain.md), or an array of them. `plain` names the import's.
fn c_value(t: &Type, plain: &[String]) -> bool {
    match t {
        Type::Int(_) | Type::Float(_) | Type::Bool => true,
        Type::Adt(n, ..) => n == super::PTR,
        Type::Param(p, _) => plain.contains(p),
        Type::Array(e, _) => c_value(e, plain),
        _ => false,
    }
}

/// Is type parameter `p` in `t`?
fn mentions(t: &Type, p: &str) -> bool {
    match t {
        Type::Param(q, _) => q == p,
        t => t.parts().any(|t| mentions(t, p)),
    }
}

/// Can an `extern fn`'s parameter be of type `t`, for an import or an
/// export? C passes an export scalars and addresses, a `Ptr`, and nothing
/// it lends, as it proves nothing of what's there. An import is lent C
/// values for the call, or a slice of them, and a C string (F1); a value of
/// one of its type parameters only behind a reference, where C sees a
/// `void *` at every type (G1).
fn crosses(t: &Type, import: bool, plain: &[String]) -> bool {
    match t {
        Type::Int(_) | Type::Float(_) | Type::Bool => true,
        Type::Adt(n, ..) if n == super::PTR => true,
        Type::Adt(n, ..) if n == super::CSTR => import,
        Type::Ref(_, _, inner) => {
            import
                && match &**inner {
                    Type::Slice(e) => c_value(e, plain),
                    inner => c_value(inner, plain),
                }
        }
        _ => false,
    }
}

impl Checker {
    /// Checks the generic parameters of `f`, an `extern fn` (`ext`) whose
    /// type is `scheme`, and gives back the names of its type parameters.
    /// An export has none: C calls it, as it is. An import may have type
    /// parameters, each `Plain`, which C is lent values of behind a
    /// reference, as a `void *` (lemma G1 of docs/113-plain.md); no
    /// lifetime, effect, `unsized` or const parameter, which nothing needs.
    fn extern_generics(
        &self,
        f: &FnDecl,
        ext: Extern,
        scheme: &Scheme,
    ) -> Result<Vec<String>, Error> {
        let g = &f.generics;
        if !ext.import {
            if let Some(p) = g.lifetimes.first().or(g.types.first()) {
                return Err(Error::ty(
                    p.span,
                    "an exported `extern fn` has no generic parameters: C calls it, as it is",
                ));
            }
            return Ok(Vec::new());
        }
        if let Some(l) = g.lifetimes.first() {
            return Err(Error::ty(
                l.span,
                "an imported `extern fn` has no lifetime parameters: what it's lent is lent for \
                 the call, and it gives back no reference",
            ));
        }
        let mut plain = Vec::new();
        for p in &g.types {
            let kind = match () {
                _ if g.effects.contains(&p.id) => Some("effect"),
                _ if g.unsized_.contains(&p.id) => Some("`unsized`"),
                _ if g.consts.iter().any(|(id, _)| *id == p.id) => Some("const"),
                _ => None,
            };
            if let Some(kind) = kind {
                return Err(Error::ty(
                    p.span,
                    format!(
                        "an imported `extern fn` has no {kind} parameter: only type parameters, \
                         each `Plain`, whose values C is lent behind a reference"
                    ),
                ));
            }
            let this = Type::Param(p.name.clone(), false);
            let is_plain = (scheme.preds.iter()).any(|q| {
                q.ty == this
                    && self
                        .traits
                        .implied(&q.trait_name)
                        .iter()
                        .any(|t| t == PLAIN)
            });
            if !is_plain {
                return Err(Error::ty(
                    p.span,
                    format!(
                        "a type parameter of an imported `extern fn` must be `Plain`: C is lent \
                         memory of it, which it reads and writes as bytes, so every pattern of a \
                         `{0}`'s bytes must be one; add a bound, `{0}: core::mem::Plain`",
                        p.name
                    ),
                ));
            }
            plain.push(p.name.clone());
        }
        Ok(plain)
    }

    /// Checks the signature of `f`, an `extern fn` (`ext`) whose type is
    /// `scheme`, and gives back its type: an import's calls are `unsafe`
    /// too, whatever it says.
    pub(super) fn extern_signature(
        &mut self,
        prog: &Program,
        f: &FnDecl,
        ext: Extern,
        i: usize,
        mut scheme: Scheme,
    ) -> Result<Scheme, Error> {
        // An export's C name is the program's, all of it: two libraries
        // couldn't each be sure of theirs (E4). An import's is a call
        // through a C name of its own (F4), which no other package's can
        // clash with. Whether a package is a program is its own, so this
        // is the same whether it's checked alone or in a program (lemma P2
        // of docs/26-packages.md).
        let root = self.modules.package_root(f.module);
        if !ext.import && (prog.packages.iter()).any(|p| p.root == root && p.library) {
            return Err(Error::ty(
                ext.span,
                "only a program can export an `extern fn`, not a library: a C name it defines \
                 is one for the whole program, which no library in it could be sure is its \
                 own; a library can import one, with no body",
            ));
        }
        let plain = self.extern_generics(f, ext, &scheme)?;
        let name = &f.name.name;
        let hook = platform_hook(name);
        if name == "main" || (name.starts_with("t_") && hook.is_none()) {
            return Err(Error::ty(
                f.name.span,
                format!(
                    "`{name}` is a name of the runtime's, in C: an `extern fn` can't be called \
                     `main`, or start with `t_`"
                ),
            ));
        }
        let Type::Fn(sig) = &mut scheme.ty else {
            unreachable!("a function's type")
        };
        for (p, t) in f.params.iter().zip(&sig.params) {
            if let Some(at) = self.refined_at(&p.ty).filter(|_| !ext.import) {
                return Err(not_proved(at, ext));
            }
            if !crosses(t, ext.import, &plain) {
                let generic = plain.iter().any(|p| mentions(t, p));
                let message = match ext.import {
                    true if generic => format!(
                        "an imported `extern fn` takes its type parameters' values only behind a \
                         reference, where C sees a `void *` at every type, not `{t}`"
                    ),
                    true => format!(
                        "an imported `extern fn` takes integers, floats, `bool`s, `Ptr`s and \
                         `CStr`s, and references to them, to arrays of them and to slices of \
                         them, which C is lent for the call, not `{t}`"
                    ),
                    false => format!(
                        "an exported `extern fn` takes only integers, floats, `bool`s and \
                         `Ptr`s: C lends nothing, as it proves nothing of what it points to, \
                         and a `{t}` is no C type"
                    ),
                };
                return Err(Error::ty(p.ty.span, message));
            }
            if let Some(at) = self.refined_inside(&p.ty) {
                return Err(Error::ty(
                    at,
                    "an `extern fn` takes no refinement behind a reference or an address: C \
                     may write what breaks it, and proves nothing of what's there",
                ));
            }
        }
        if let Some(at) = self.refined_at(&f.ret).filter(|_| ext.import) {
            return Err(not_proved(at, ext));
        }
        let ptr = matches!(&*sig.ret, Type::Adt(n, ..) if n == super::PTR);
        if !ptr
            && !matches!(
                &*sig.ret,
                Type::Int(_) | Type::Float(_) | Type::Bool | Type::Unit | Type::Never
            )
        {
            return Err(Error::ty(
                f.ret.span,
                format!(
                    "an `extern fn` gives back an integer, a float, a `bool`, a `Ptr`, `()` or \
                     `!`, which are what C's can, not `{}`",
                    sig.ret
                ),
            ));
        }
        if let Some(at) = self.refined_inside(&f.ret) {
            return Err(Error::ty(
                at,
                "an `extern fn` gives back no refinement behind an address: C proves nothing of \
                 what's there",
            ));
        }
        if let Some(e) = f.ensures.first() {
            return Err(Error::ty(
                e.span,
                "an `extern fn` promises nothing with `ensures`: an import's body is C's, which \
                 proves nothing of what it writes, and an export is lent no `&mut` to promise of",
            ));
        }
        if let Some(e) = &f.ends {
            return Err(Error::ty(
                e.span,
                "an `extern fn` can't say it `ends`: an import's body is C's, of which nothing is \
                 proved, and nothing of T's calls an export",
            ));
        }
        if ext.import {
            if hook.is_some() {
                return Err(Error::ty(
                    f.name.span,
                    format!(
                        "`{name}` is the platform's, which the runtime calls: a program can write \
                         it, with a body, but not declare it"
                    ),
                ));
            }
            // What C does is its own: that it keeps to what the import says
            // it does is its caller's to know (E1).
            let effects = sig.effects.effect_items().iter().cloned();
            *sig.effects = Type::effects(effects.chain([Type::Unsafe]));
        } else {
            // Nothing in T calls it for C to keep its obligations (E2).
            let unsafe_effect = (f.effects.iter().flat_map(|e| &e.items))
                .find(|e| matches!(&e.kind, EffectKind::Named(n) if n.name == "unsafe"));
            if let Some(e) = unsafe_effect {
                return Err(Error::ty(
                    e.span,
                    "an exported `extern fn` can't say `with unsafe`: C calls it, which keeps no \
                     obligations",
                ));
            }
            // Checked the same for either target (docs/71-t-metal-findings.md):
            // a run or a build for the hosted one refuses it, as the C
            // library's is the platform there (`crate::hosted`).
            if let Some((params, ret)) = &hook
                && (sig.params != *params || *sig.ret != *ret)
            {
                let params: Vec<String> = params.iter().map(|t| t.to_string()).collect();
                let ret = match ret {
                    Type::Unit => String::new(),
                    t => format!(" -> {t}"),
                };
                return Err(Error::ty(
                    f.name.span,
                    format!(
                        "the platform's `{name}` is a `fn({}){ret}`, as the runtime calls it",
                        params.join(", ")
                    ),
                ));
            }
        }
        // Only exports, which define C names, are in a program and so in
        // one package; an import's call is through a name of its own, so
        // another package's import of the same C function is no clash.
        let same = |e: &&ExternFn| e.name.name == *name && e.package == root;
        if let Some(other) = self.externs.iter().find(same) {
            return Err(Error::ty(
                f.name.span,
                format!("there's another `extern fn {name}` in this package: a C name is one"),
            )
            .with_note(other.name.span, "it's here"));
        }
        self.externs.push(ExternFn {
            fn_id: FnId(i),
            name: f.name.clone(),
            import: ext.import,
            hook: hook.is_some(),
            package: root,
        });
        Ok(scheme)
    }

    /// Checks, once effects are inferred, that what C may call when it's
    /// in the middle of something doesn't need what it's in the middle
    /// of. An export may be called from an interrupt, while the code it
    /// interrupted is allocating, and the allocator can't be started again
    /// before it ends, so it can't allocate (lemma E2); that it frees
    /// nothing follows, as it owns nothing on the heap. The platform's
    /// functions do nothing that needs the platform (lemma P): a panic in
    /// `t_platform_write` would write, and allocating would need memory,
    /// which may be why it's writing. Using a static is fine: a device's
    /// state can be in one.
    pub(super) fn externs_known(&mut self) -> Result<(), Error> {
        for e in self.externs.iter().filter(|e| !e.import) {
            let Type::Fn(sig) = &self.fns[e.fn_id.0].scheme.ty else {
                continue;
            };
            let effects = self.with_inferred(&sig.effects);
            let allowed = |t: &Type| match e.hook {
                true => *t == Type::Global,
                false => matches!(t, Type::Global | Type::Panic),
            };
            let Some(bad) = (effects.effect_items().iter()).find(|t| !allowed(t)) else {
                continue;
            };
            let name = &e.name.name;
            let why = match e.hook {
                true => format!(
                    "the platform's `{name}` may only use statics: the runtime calls it while it \
                     panics, or runs out of memory, so it can't have `{bad}`"
                ),
                false => format!(
                    "C may call `{name}` from an interrupt, in the middle of an allocation, which \
                     can't be started again before it ends: an export can't have `{bad}`"
                ),
            };
            return Err(Error::ty(e.name.span, why));
        }
        Ok(())
    }
}

impl Checker {
    /// Where `t` is refined, if it is: `{ x: u32 | x > 0 }`, or an alias
    /// of one (`Checker::written_out`).
    pub(super) fn refined_at(&mut self, t: &TypeExpr) -> Option<Span> {
        let written = self.written_out(t);
        matches!(written.kind, TypeExprKind::Refined(..)).then_some(t.span)
    }

    /// Where a part of `t` below its top is refined, if one is: behind a
    /// reference, in a slice, an array or a type argument, as `&mut { x:
    /// u8 | x < 5 }` or `Ptr<{ x: u8 | x < 5 }>`, which C could write past.
    pub(super) fn refined_inside(&mut self, t: &TypeExpr) -> Option<Span> {
        let written = self.written_out(t);
        let parts: Vec<&TypeExpr> = match &written.kind {
            TypeExprKind::Ref(_, _, inner)
            | TypeExprKind::Slice(inner)
            | TypeExprKind::Array(inner, _) => vec![&**inner],
            TypeExprKind::Named(_, args) => args.iter().collect(),
            TypeExprKind::Tuple(ts) => ts.iter().collect(),
            _ => Vec::new(),
        };
        let parts: Vec<TypeExpr> = parts.into_iter().cloned().collect();
        for p in &parts {
            if let Some(at) = self.refined_at(p).or_else(|| self.refined_inside(p)) {
                return Some(at);
            }
        }
        None
    }
}

/// That a refinement at `at`, on `extern fn` `ext`, can't be: C proves
/// nothing.
fn not_proved(at: Span, ext: Extern) -> Error {
    let message = match ext.import {
        true => {
            "an imported `extern fn` gives back no refinement: what a C function gives back \
                 is only what its C type says"
        }
        false => {
            "an exported `extern fn` takes no refinement: C calls it, and proves nothing of \
                  what it passes"
        }
    };
    Error::ty(at, message)
}
