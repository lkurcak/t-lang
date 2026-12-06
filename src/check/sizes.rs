//! Types too big for memory, as the program is checked: of each type the
//! program's own code has, of a value or named, those whose layout is
//! known, with no type parameter or length still to come in them, whose
//! values would take more than a machine's greatest `isize` (lemma A7 of
//! docs/22-arrays.md). What's only known at a copy's types, lowering
//! finds (`size::too_big`).

use super::{Checker, NoteKind};
use crate::error::{Error, Span};
use crate::mono::Shape;
use crate::size::{Held, Sizes};
use crate::types::{AdtKind, Adts, Subst, Type};
use std::collections::HashMap;

/// What a type holds as its declaration says, at its arguments, and the
/// lengths whose consts' values are known.
struct Declared<'a> {
    adts: &'a Adts,
    consts: &'a HashMap<String, crate::consts::Value>,
}

impl Held for Declared<'_> {
    fn held(&self, t: &Type) -> Option<Shape> {
        let Type::Adt(symbol, _, args) = t else {
            return None;
        };
        // A closure's is what it captures, as lowering finds.
        if crate::types::is_closure(symbol) {
            return None;
        }
        if crate::intrinsic::is_intrinsic_type(symbol) {
            return Some(Shape::Intrinsic);
        }
        let def = self.adts.get(symbol)?;
        if def.params.len() != args.len() {
            return None;
        }
        let s = Subst::new(&def.params, args);
        let at = |t: &Type| self.adts.normalise(&s.apply(t));
        Some(match &def.kind {
            AdtKind::Struct(fs) => Shape::Struct(fs.iter().map(|(_, t)| at(t)).collect()),
            AdtKind::Enum(vs) => Shape::Enum(
                (vs.iter())
                    .map(|(n, fs)| (n.clone(), fs.iter().map(at).collect()))
                    .collect(),
            ),
        })
    }

    fn length(&self, n: &Type) -> Option<u64> {
        match n {
            Type::Const(symbol) => match self.consts.get(symbol)? {
                crate::consts::Value::Int(n) => u64::try_from(*n).ok(),
                _ => None,
            },
            n => crate::size::nat(n),
        }
    }
}

/// Where a type is in the program, for saying which is the first too big.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// A struct or enum where it's declared.
    Declared,
    /// A field or variant where it's declared.
    Member,
    /// Anywhere else.
    Other,
}

impl Checker {
    /// The first type too big for memory in the program's own code, by
    /// where it is: each declared name's type and type arguments
    /// (`own_notes`), and each type the MIR of its functions and closures
    /// has, of a local or of what a statement makes. A use's types are a
    /// local's, or what a statement names, or in one of those.
    ///
    /// A struct or enum where it's declared is said after its fields and
    /// variants, as one of those too big is better said where it is.
    pub(super) fn too_big(&self) -> Result<(), Error> {
        let mut types: Vec<(Span, &Type, Place)> = Vec::new();
        for n in (self.info.own_notes.iter()).filter(|n| n.def == Some(n.span)) {
            let place = match &n.kind {
                NoteKind::Struct(_) | NoteKind::Enum(_) => Place::Declared,
                NoteKind::Field(_) | NoteKind::Variant(..) => Place::Member,
                _ => Place::Other,
            };
            types.extend(n.ty.iter().chain(&n.args).map(|t| (n.span, t, place)));
        }
        let own = (self.fns.iter()).filter(|f| !self.modules.in_library(f.module));
        let mut todo: Vec<crate::mir::Key> =
            own.map(|f| crate::mir::Key::Fn(f.symbol.clone())).collect();
        while let Some(key) = todo.pop() {
            let Some(body) = self.info.mir.get(&key) else {
                continue;
            };
            let locals = body.locals.iter().map(|l| (l.span, &l.ty, Place::Other));
            types.extend(locals);
            for st in body.blocks.iter().flat_map(|b| &b.stmts) {
                statement_types(st, &mut types, &mut todo);
            }
        }
        // What has no place of its own, as a const's MIR, is where it's
        // declared, which its note is.
        types.retain(|(span, ..)| *span != Span::new(0, 0));
        let held = Declared {
            adts: &self.adts,
            consts: &self.info.const_values,
        };
        if !crate::size::any_too_big(&held, types.iter().map(|(_, t, _)| *t)) {
            return Ok(());
        }
        types.sort_by_key(|(span, ..)| (span.start, span.end));
        let mut sizes = Sizes::new(&held);
        let mut declared: Vec<(Span, &Type)> = Vec::new();
        for (span, t, place) in types {
            if place != Place::Member {
                for (span, t) in declared.drain(..) {
                    if let Some((t, layout)) = sizes.too_big(t) {
                        return Err(crate::size::error(span, &t, &layout));
                    }
                }
            }
            if place == Place::Declared {
                declared.push((span, t));
            } else if let Some((t, layout)) = sizes.too_big(t) {
                return Err(crate::size::error(span, &t, &layout));
            }
        }
        for (span, t) in declared {
            if let Some((t, layout)) = sizes.too_big(t) {
                return Err(crate::size::error(span, &t, &layout));
            }
        }
        unreachable!("a type too big is somewhere")
    }
}

/// The types statement `st` names, at its span (`mir::named_types`); and
/// the closures it makes, whose bodies are the function's too.
fn statement_types<'b>(
    st: &'b crate::mir::Statement,
    types: &mut Vec<(Span, &'b Type, Place)>,
    closures: &mut Vec<crate::mir::Key>,
) {
    use crate::mir::{Agg, Rvalue, StmtKind};
    let named = crate::mir::named_types(st, |_| &[]);
    types.extend(named.into_iter().map(|t| (st.span, t, Place::Other)));
    if let StmtKind::Assign {
        value: Rvalue::Aggregate(Agg::Closure(id), ..),
        ..
    } = &st.kind
    {
        closures.push(crate::mir::Key::Closure(*id));
    }
}
