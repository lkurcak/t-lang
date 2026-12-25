//! What's made only for what it proves, `by f(x);`, changes nothing outside
//! it (docs/139-by.md): it isn't run, so the refinement checker, which goes
//! through it as through any call, may know nothing after it that only
//! running it would have made so. It moves nothing out of a place that isn't
//! its own, lends none `&mut`, and gives none a value (lemma B2).

use super::build::Builder;
use super::describe;
use crate::error::Error;
use crate::mir::{Operand, Place, Rvalue, StmtKind};

/// Checks that each call `b`'s body makes only for what it proves leaves
/// everything that isn't its own as it was.
pub(super) fn unchanged(b: &Builder) -> Result<(), Error> {
    for (k, _, points) in b.body.unrun_calls() {
        let own = &b.body.unrun[k];
        for p in points {
            let s = &b.body.blocks[p.block.0].stmts[p.index];
            let StmtKind::Assign { place, value, .. } = &s.kind else {
                continue;
            };
            let outside = |p: &Place| !own.contains(&p.local.0);
            // Only an assignment gives another place a value, and
            // `modules::only_a_call` takes none.
            assert!(
                !outside(place),
                "`{}` is given a value by what isn't run",
                describe(b, place)
            );
            if let Rvalue::Ref(_, true, p) = value
                && outside(p)
            {
                return Err(Error::ty(
                    s.span,
                    format!(
                        "what's after `by` isn't run, so it can't change `{}`, which is lent \
                         `&mut` here",
                        describe(b, p)
                    ),
                ));
            }
            for o in value.operands() {
                if let Operand::Move(p) = o
                    && outside(p)
                {
                    let t = b.place_ty(p);
                    return Err(Error::ty(
                        s.span,
                        format!(
                            "what's after `by` isn't run, so it can't use up `{}`, a `{t}`, which \
                             isn't `Copy`: lend it, `&{}`",
                            describe(b, p),
                            describe(b, p)
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}
