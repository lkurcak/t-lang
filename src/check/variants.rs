//! A variant with fields, written without them, as the function that makes
//! it (see docs/110-variant-values.md): `E::V`, where `V`'s fields are of
//! types `T1, .., Tn`, means `|x1, .., xn| E::V(x1, .., xn)`, a closure
//! that captures nothing, which the checker makes a `fn(T1, .., Tn) -> E`
//! whatever's wanted of it (`Checker::variant_value`), as a function's name
//! is a value of the function's type.
//!
//! Lemma K1: it's what a program could write, `let f: fn(T1, .., Tn) -> E
//! = |x1, .., xn| E::V(x1, .., xn);`, so whatever holds of that holds of
//! it, and nothing new is checked, compiled or run. It captures nothing:
//! what its body names are its parameters, and `E` and `V`, which aren't
//! variables. Its parameters' names start with `{`, which no program can
//! write, so no name of the program's is hidden, and none is shown or
//! renamed (`info::unwritten`).
//!
//! It's rewritten once what each type's name means is known
//! (`names::names`), as a local enum is known only then, and before any
//! body is checked, so that every pass sees the closure.

use super::Checker;
use super::names::Scoped;
use crate::ast::*;
use crate::error::Span;
use std::collections::HashMap;
use std::sync::Arc;

/// A variant used as a value, which `Checker::variant_values` made a
/// closure of: its enum, by symbol, and the names it was written with.
#[derive(Debug, Clone)]
pub(super) struct VariantValue {
    pub(super) symbol: String,
    pub(super) variant: usize,
    /// `E::V`, as written, for messages.
    pub(super) shown: String,
}

impl Checker {
    /// Rewrites each variant with fields that the functions of the package
    /// whose items come after `from` use as a value, as the module docs say,
    /// noting each in `variant_values`.
    pub(super) fn variant_values(&mut self, prog: &mut Program, from: Counts) {
        // The variants of the package's local enums, which only the
        // functions they're in can name: only a package with local types
        // has any, and finding them is a walk of every function.
        let mut local = HashMap::new();
        if self.types[from.all_types..]
            .iter()
            .any(|d| d.parent.is_some())
        {
            let all = prog.all_types();
            for ((d, _), def) in all.iter().zip(&self.types).skip(from.all_types) {
                if let (TypeDecl::Enum(e), Some(_)) = (d, def.parent) {
                    local.insert(def.symbol.clone(), arities(e));
                }
            }
        }
        let Program {
            types,
            traits,
            impls,
            fns,
            next_id,
            ..
        } = prog;
        let mut w = Rewrite {
            cx: self,
            types,
            top: None,
            local,
            next_id: *next_id,
            made: Vec::new(),
        };
        for f in &mut fns[from.fns..] {
            w.expr(std::sync::Arc::make_mut(&mut f.body));
        }
        for d in &mut impls[from.impls..] {
            for f in &mut d.methods {
                w.expr(std::sync::Arc::make_mut(&mut f.body));
            }
        }
        for t in &mut traits[from.traits..] {
            for m in t.methods.iter_mut().filter(|m| m.provided) {
                w.expr(std::sync::Arc::make_mut(&mut m.decl.body));
            }
        }
        let (made, after) = (std::mem::take(&mut w.made), w.next_id);
        *next_id = after;
        self.variant_values.extend(made);
    }
}

/// How many fields each variant of `e` has, by name.
fn arities(e: &EnumDecl) -> Vec<(String, usize)> {
    let variants = e.variants.iter();
    variants
        .map(|v| (v.name.name.clone(), v.fields.len()))
        .collect()
}

/// The walk of `Checker::variant_values`.
struct Rewrite<'c> {
    cx: &'c Checker,
    /// The top-level types, `Program::types`.
    types: &'c [TypeDecl],
    /// Their indices there, by symbol, once one is needed.
    top: Option<HashMap<String, usize>>,
    /// The variants of the local enums, by symbol.
    local: HashMap<String, Vec<(String, usize)>>,
    next_id: u32,
    /// What's been rewritten: by the closure's node, the variant it makes.
    made: Vec<(NodeId, VariantValue)>,
}

impl Rewrite<'_> {
    fn id(&mut self) -> NodeId {
        self.next_id += 1;
        NodeId(self.next_id - 1)
    }

    fn expr(&mut self, e: &mut Expr) {
        if let ExprKind::Variant(ty, _, member, args, false) = &e.kind
            && args.is_empty()
            && let Some(Scoped::Adt(symbol)) = self.cx.type_names.get(&ty.id)
            && let Some((v, n)) = self.fields(symbol, &member.name)
            && n > 0
        {
            let value = VariantValue {
                symbol: symbol.clone(),
                variant: v,
                shown: format!("{}::{}", ty.name, member.name),
            };
            self.eta(e, n);
            self.made.push((e.id, value));
            return;
        }
        e.each_child_mut(&mut |c| self.expr(c));
    }

    /// Which variant of enum `symbol` is called `name`, and how many fields
    /// it has, if it's an enum and has one.
    fn fields(&mut self, symbol: &str, name: &str) -> Option<(usize, usize)> {
        let find = |vs: &[(String, usize)]| {
            let v = vs.iter().position(|(n, _)| n == name)?;
            Some((v, vs[v].1))
        };
        if let Some(vs) = self.local.get(symbol) {
            return find(vs);
        }
        let (types, mods) = (self.types, &self.cx.modules.mods);
        let top = self.top.get_or_insert_with(|| {
            let symbols = types
                .iter()
                .map(|d| format!("{}{}", mods[d.module()].prefix, d.name().name));
            symbols.enumerate().map(|(i, s)| (s, i)).collect()
        });
        match &types[*top.get(symbol)?] {
            TypeDecl::Enum(e) => find(&arities(e)),
            TypeDecl::Struct(_) | TypeDecl::Alias(_) => None,
        }
    }

    /// Makes `e`, `E::V` of a variant with `n` fields, the closure `|x1,
    /// .., xn| E::V(x1, .., xn)`. The closure keeps `e`'s node and span,
    /// and the call in it `E` and `V` as written, which is where what's
    /// shown of them is; what wasn't written is at an empty span.
    fn eta(&mut self, e: &mut Expr, n: usize) {
        let span = e.span;
        let at = Span::new(span.start, span.start);
        let names: Vec<String> = (0..n).map(|i| format!("{{field{i}}}")).collect();
        let params = names
            .iter()
            .map(|name| LambdaParam {
                mutable: None,
                name: Ident {
                    name: name.clone(),
                    span: at,
                    id: self.id(),
                },
                ty: None,
                pat: None,
            })
            .collect();
        let args = names
            .iter()
            .map(|name| Expr {
                kind: ExprKind::Var(name.clone(), Vec::new()),
                span: at,
                id: self.id(),
            })
            .collect();
        let ExprKind::Variant(ty, targs, member, _, _) =
            std::mem::replace(&mut e.kind, ExprKind::Unit)
        else {
            unreachable!("a variant")
        };
        let body = Expr {
            kind: ExprKind::Variant(ty, targs, member, args, true),
            span,
            id: self.id(),
        };
        let lambda = Lambda::new(self.id(), params, None, body);
        e.kind = ExprKind::Lambda(Arc::new(lambda));
    }
}
