//! The GPU's code (docs/114-kernels.md): the PTX of the `#[kernel]`
//! functions of each package whose `core::gpu::ptx()` a program calls,
//! which a build compiles into the program.
//!
//! A package's kernels are monomorphised from them alone, as a program of
//! their own (`mono::kernels`), written as C for the GPU by the C backend
//! (`cgen::emit_kernels`), and compiled to PTX by clang (`cgen::compile_ptx`):
//! the same C a CPU runs, so the same operations, each float operation
//! rounded once.

use crate::cgen::{self, CompileError, Ptx};
use crate::error::{Error, Span};
use crate::mir::{Const, Operand, Rvalue, StmtKind};
use crate::mono::Executable;
use crate::source::Sources;
use crate::{CheckedProgram, lift};
use std::collections::BTreeMap;

/// The PTX of each package whose `core::gpu::ptx()` `exe`, which is
/// `program` monomorphised, calls, by its root module, with a 0 after it;
/// or why clang couldn't make one, at the first such call.
pub(crate) fn ptx(
    program: &CheckedProgram,
    exe: &Executable,
    sources: &Sources,
    options: cgen::Options,
) -> Result<Ptx, Error> {
    let mut out = Ptx::new();
    for (package, at) in wanted(exe) {
        let mut text = match package_ptx(program, package, sources, options) {
            Ok(text) => text.into_bytes(),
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
        out.insert(package, text);
    }
    Ok(out)
}

/// The kernels of the package whose root module is `package`, of
/// `program`, by their symbols in `lifted`, which is `program` lifted: the
/// same functions, each still with its name's id, all at the top.
fn kernels_of(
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

/// The PTX of the kernels of the package whose root module is `package`.
fn package_ptx(
    program: &CheckedProgram,
    package: usize,
    sources: &Sources,
    options: cgen::Options,
) -> Result<String, Why> {
    let lifted = lift::lift(program);
    let kernels = kernels_of(program.program(), &lifted.program, package);
    let exe = crate::mono::kernels(&lifted, kernels.clone());
    // What it would give is the PTX it's part of.
    if let Some(at) = wanted(&exe).into_values().next() {
        return Err(Inside(at));
    }
    let options = cgen::Options {
        lines: false,
        target: crate::Target::Freestanding,
        release: options.release,
    };
    cgen::compile_ptx(&cgen::emit_kernels(&exe, sources, options, &kernels)).map_err(Failed)
}

/// Each package whose `core::gpu::ptx()` a body of `exe` calls, by its root
/// module, with where it's first called.
fn wanted(exe: &Executable) -> BTreeMap<usize, Span> {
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
