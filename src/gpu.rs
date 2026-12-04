//! The GPU's code (docs/114-kernels.md): the PTX of the `#[kernel]`
//! functions of each package whose `core::gpu::ptx()` a program calls,
//! which a build compiles into the program.
//!
//! A package's kernels are monomorphised from them alone, as a program of
//! their own (`mono::kernels`), written as C for the GPU by the C backend
//! (`cgen::emit_kernels`), and compiled to PTX by clang (`cgen::compile_ptx`):
//! the same C a CPU runs, so the same operations, each float operation
//! rounded once. After the PTX and its 0 comes a line for each kernel, of
//! what it takes (`params`), which a launch checks its arguments against
//! (lemma K6).

use crate::cgen::{self, CompileError, Ptx};
use crate::error::{Error, Span};
use crate::mir::{Const, Operand, Rvalue, StmtKind};
use crate::mono::Executable;
use crate::source::Sources;
use crate::types::Type;
use crate::{CheckedProgram, lift};
use std::collections::BTreeMap;
use std::fmt::Write;

/// The PTX of each package whose `core::gpu::ptx()` `exe`, which is
/// `program` monomorphised, calls, by its root module, with a 0 after it
/// and then its kernels' parameters (`params`); or why clang couldn't make
/// one, at the first such call.
pub(crate) fn ptx(
    program: &CheckedProgram,
    exe: &Executable,
    sources: &Sources,
    options: cgen::Options,
) -> Result<Ptx, Error> {
    let mut out = Ptx::new();
    for (package, at) in wanted(exe) {
        let (mut text, params) = match package_ptx(program, package, sources, options) {
            Ok((text, params)) => (text.into_bytes(), params),
            Err(Inside(at)) => {
                return Err(Error::ty(
                    at,
                    "a kernel can't use `core::gpu::ptx`, the PTX it's compiled to, which it's \
                     part of",
                ));
            }
            Err(Failed(e)) => return Err(Error::ty(at, e.to_string())),
        };
        text.push(0);
        text.extend(params.into_bytes());
        out.insert(package, text);
    }
    Ok(out)
}

/// The kernels of the package whose root module is `package`, of
/// `program`, by their symbols in `lifted`, which is `program` lifted: the
/// same functions, each still with its name's id, all at the top.
pub(crate) fn kernels_of(
    program: &crate::ast::Program,
    lifted: &crate::ast::Program,
    package: usize,
) -> Vec<String> {
    let ids: Vec<_> = (program.fns.iter())
        .filter(|f| f.kernel.is_some() && program.package_of(f.module) == package)
        .map(|f| f.name.id)
        .collect();
    (lifted.fns.iter())
        .filter(|f| f.kernel.is_some() && ids.contains(&f.name.id))
        .map(|f| f.name.name.clone())
        .collect()
}

/// Why a package's PTX couldn't be made.
enum Why {
    /// What its kernels call calls `core::gpu::ptx`, here.
    Inside(Span),
    /// clang couldn't compile them.
    Failed(CompileError),
}
use Why::*;

/// The PTX of the kernels of the package whose root module is `package`,
/// and what they take (`params`).
fn package_ptx(
    program: &CheckedProgram,
    package: usize,
    sources: &Sources,
    options: cgen::Options,
) -> Result<(String, String), Why> {
    let (c, params) = package_c(program, package, sources, options).map_err(Inside)?;
    Ok((cgen::compile_ptx(&c).map_err(Failed)?, params))
}

/// The C of the kernels of the package whose root module is `package`,
/// for the GPU, and what they take (`params`): or where what they call
/// calls `core::gpu::ptx`, which would give the PTX they're part of.
pub(crate) fn package_c(
    program: &CheckedProgram,
    package: usize,
    sources: &Sources,
    options: cgen::Options,
) -> Result<(String, String), Span> {
    let lifted = lift::lift(program);
    let kernels = kernels_of(program.program(), &lifted.program, package);
    let exe = crate::mono::kernels(&lifted, kernels.clone());
    if let Some(at) = wanted(&exe).into_values().next() {
        return Err(at);
    }
    let options = cgen::Options {
        lines: false,
        target: crate::Target::Freestanding,
        release: options.release,
    };
    let c = cgen::emit_kernels(&exe, sources, options, &kernels);
    Ok((c, params(&exe, &kernels)))
}

/// A line for each of `kernels`, of `exe`: its PTX's name, then a word
/// for each parameter after its index, of how the launch passes it, as
/// the entry `cgen::emit_kernels` writes takes it, and how many bytes its
/// `T` takes, as `core::gpu::Param` reads it: `w` for an `&mut T`, its
/// thread's own element to write, `r` for an `&T`, `a` for an `&[T]`, the
/// whole buffer, and `v` for a value. Each `T` is `Plain`, of a byte at
/// least (K2), so its size is C's, and the entry's elements are that far
/// apart.
fn params(exe: &Executable, kernels: &[String]) -> String {
    let mut out = String::new();
    for k in kernels {
        let body = exe.body(k).expect("a kernel's body");
        out.push_str(cgen::c_name(k));
        // Local 0 is the result, 1 the index, and the parameters after it
        // the rest.
        for local in body.locals.iter().take(body.params + 1).skip(2) {
            let (kind, t) = match local.ty.erased() {
                Type::Ref(_, mutable, inner) => match *inner {
                    Type::Slice(e) => ('a', *e),
                    inner if mutable => ('w', inner),
                    inner => ('r', inner),
                },
                t => ('v', t),
            };
            let size = t.plain_size(8).expect("a kernel's `Plain` type");
            let _ = write!(out, " {kind}{size}");
        }
        out.push('\n');
    }
    out
}

/// Each package whose `core::gpu::ptx()` a body of `exe` calls, by its root
/// module, with where it's first called.
pub(crate) fn wanted(exe: &Executable) -> BTreeMap<usize, Span> {
    let mut out = BTreeMap::new();
    let mut names: Vec<&String> = exe.body_names().collect();
    names.sort();
    for name in names {
        let body = exe.body(name).expect("a body");
        for s in body.blocks.iter().flat_map(|b| &b.stmts) {
            if let StmtKind::Assign {
                value: Rvalue::Aggregate(_, _, os),
                ..
            } = &s.kind
            {
                for o in os {
                    if let Operand::Const(Const::Ptx(p)) = o {
                        out.entry(*p).or_insert(s.span);
                    }
                }
            }
        }
    }
    out
}
