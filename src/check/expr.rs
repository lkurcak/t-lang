//! Expressions: checking one against the type it must have (`check`), or
//! working out its type (`synth`), with blocks and loops.

use super::info::{Instance, Resolved};
use super::lints::{Unwrap, narrowable, unreachable_alt, unreachable_code, unused_label};
use super::meant::{Called, Meant};
use super::scope::{Binding, FnScope, to_closure};
use super::traits::Refused;
use super::typed::Res;
use super::{Checker, effects, generics, plural, source_name, traits, unify};
use crate::ast::*;
use crate::error::{Edit, Error, Fix, Span};
use crate::exhaust::{self, Redundant};
use crate::traits::Pred;
use crate::traits::{EQ, FLOAT, FN_ONCE, INT, ORD};
use crate::types::{FnType, IntTy, Region, Type, struct_fields, variant_fields};

impl Checker {
    /// Checks that `e` has type `want`.
    ///
    /// Mostly that's "synthesize, then unify". But this is *bidirectional*
    /// typing: checking is its own mode, which pushes the type that's wanted
    /// *down* into the expression, so its parts know their types before
    /// they're looked at.
    ///
    /// That matters for closures: in `apply(|p| p.x, ..)`, `p` gets its type
    /// from `apply`'s signature before the body reads `p.x`, which needs it.
    /// Blocks, `match` and `loop` pass `want` on to their results, so that
    /// reaches closures inside them too.
    ///
    /// A `!` fits whatever is wanted (T-Never).
    pub(super) fn check(&mut self, e: &Expr, want: &Type) -> Result<(), Error> {
        self.here = e.span;
        let got = match &e.kind {
            ExprKind::Block(stmts, tail) => self.block(stmts, tail.as_deref(), Some(want))?,
            ExprKind::Unsafe(block) => self.unsafe_block(e, block, Some(want))?,
            ExprKind::Match(scrutinee, arms) => self.match_expr(e, scrutinee, arms, Some(want))?,
            ExprKind::Loop(label, inv, body) => {
                self.loop_expr(label, None, inv.as_deref(), body, Some(want))?
            }
            ExprKind::If(c, then, Some(els)) => self.if_else(e, c, then, els, Some(want))?,
            ExprKind::Array(items) => match self.shallow(want) {
                Type::Array(elem, _) => self.array(e, items, Some(*elem))?,
                _ => self.synth(e)?,
            },
            // Each value against what's wanted of it, so a closure in a
            // tuple gets its parameters' types.
            ExprKind::Tuple(items) => match self.shallow(want) {
                Type::Tuple(ts) if ts.len() == items.len() => {
                    for (item, t) in items.iter().zip(&ts) {
                        self.check(item, t)?;
                    }
                    Type::Tuple(ts)
                }
                _ => self.synth(e)?,
            },
            ExprKind::Lambda(l) => {
                let sig = match self.shallow(want) {
                    // A function type is wanted: the closure takes and gives
                    // what it does, and is then that function (`reify`), if
                    // it captures nothing.
                    Type::Fn(sig) if sig.params.len() == l.params.len() => Some(sig),
                    // What a bound on a type to be inferred says calls of it
                    // take and give: `F: Fn(i64) -> i64` for `apply`'s `F`
                    // in `apply(|x| x + 1)`.
                    Type::Var(v) => self.wanted_sig(v, l.params.len()),
                    _ => None,
                };
                self.lambda(l, sig)?
            }
            // `&x` where a `&T` is wanted: `x` should be a `T`.
            ExprKind::Unary(op @ (UnOp::Ref | UnOp::RefMut), x) => match self.shallow(want) {
                Type::Ref(_, m, inner) if m == (*op == UnOp::RefMut) => {
                    // What may be unsized is only ever a place, borrowed.
                    let place = match self.shallow(&inner) {
                        Type::Var(v) => self.vars[v as usize].unsized_ok,
                        t => t.is_unsized(),
                    };
                    match place {
                        true => {
                            let t = self.synth_pointee(x)?;
                            // What holds a slice or a `str`, where that's
                            // wanted: the reference to it is coerced, below.
                            if self.points_to_held(&t, &inner, m) {
                                Type::Ref(Region::Erased, m, Box::new(t))
                            } else {
                                let clash = self.unify_or(&t, &inner, x.span, |a, b| {
                                    format!("expected `{b}`, found `{a}`")
                                });
                                clash.map_err(|err| {
                                    Meant::or_not(self.meant_value(e, &t, want), err)
                                })?;
                                Type::Ref(Region::Erased, m, inner)
                            }
                        }
                        false => {
                            match (m, &x.kind) {
                                (
                                    true,
                                    ExprKind::Var(..)
                                    | ExprKind::Field(..)
                                    | ExprKind::Unary(UnOp::Deref, _),
                                ) => self.check_lent_mut(x, &inner)?,
                                _ => self.check(x, &inner)?,
                            }
                            Type::Ref(Region::Erased, m, inner)
                        }
                    }
                }
                _ => self.synth(e)?,
            },
            _ => self.synth(e)?,
        };
        self.typed.exprs.insert(e.id, got.clone());
        self.note_never(e, &got);
        let got = self.variant_value(e, got)?;
        self.used_as(e, got, want)
    }

    /// Checks that `e`, a value of type `got`, can be used as a `want`: it's
    /// one, or it's made one, a closure a function (`reify`), a reference
    /// another (`coerce`), or a function one with more effects.
    fn used_as(&mut self, e: &Expr, got: Type, want: &Type) -> Result<(), Error> {
        let got = self.reify(e, got, want)?;
        if let Some(target) = self.coerce(e, &got, want) {
            return match self.unify(&target, want) {
                Ok(()) => Ok(()),
                Err(unify::Clash::Unsized(v, t)) => Err(self.unsized_var(v, &t, result_span(e))),
                Err(_) => {
                    let (want, got) = (self.solved(want), self.solved(&got));
                    let err =
                        Error::ty(result_span(e), format!("expected `{want}`, found `{got}`"));
                    Err(Meant::or_not(self.meant_value(e, &got, &want), err))
                }
            };
        }
        // A function gains effects: one that can't panic will do where
        // one that may is wanted, as nothing calling it counts on a panic.
        // Only as a whole value, here, not inside another type: there's no
        // subtyping.
        if let (Type::Fn(g), Type::Fn(w)) = (self.shallow(&got), self.shallow(want)) {
            let bare = |f: &FnType| Type::Fn(f.with_effects(Type::no_effects()));
            let (gs, ws) = (self.solved(&got), self.solved(want));
            self.unify_or(&bare(&g), &bare(&w), result_span(e), |_, _| {
                format!("expected `{ws}`, found `{gs}`")
            })?;
            let why = effects::Why::Coerce {
                got: gs.clone(),
                want: ws.clone(),
            };
            let (ge, we) = (self.solved(&g.effects), self.solved(&w.effects));
            // Or with effects being inferred, which wait for them.
            let open = |t: &Type| unify::has_vars(t) || super::infer::has_placeholder(t);
            if !open(&ge) && !open(&we) && !crate::traits::subset(&ge, &we) {
                let why = match unify::rigid_calls(&ws) {
                    Some(p) => unify::rigid_calls_text(&p),
                    None => String::new(),
                };
                return Err(Error::ty(
                    result_span(e),
                    format!("expected `{ws}`, found `{gs}`{why}"),
                ));
            }
            self.within(ge, we, result_span(e), why);
            return Ok(());
        }
        let fits = self.fits(&got, want, result_span(e), |got, want| {
            format!("expected `{want}`, found `{got}`")
        });
        fits.map_err(|err| Meant::or_not(self.meant_value(e, &got, want), err))
    }

    /// Checks `x`, a variable, a field or a `*`, of `&mut x` where a `&mut
    /// want` is wanted. It's lent as what it is, and never used as another
    /// type (`used_as`): what's written through the `&mut` is a `want`, and
    /// is in `x` after. A `&u8` in a `&mut u8` variable would be written
    /// through, and a function that panics called as one that can't (lemma
    /// U2 of docs/05-ownership.md).
    fn check_lent_mut(&mut self, x: &Expr, want: &Type) -> Result<(), Error> {
        let t = self.synth(x)?;
        // A field of what a call gives is no place, but a value of its own.
        if !self.typed.is_place(x) {
            return self.used_as(x, t, want);
        }
        let clash = self.unify_or(&t, want, x.span, |t, want| {
            format!("expected `{want}`, found `{t}`")
        });
        clash.map_err(|err| {
            let (t, want) = (self.solved(&t), self.solved(want));
            let err = Meant::or_not(self.meant_value(x, &t, &want), err);
            // What could be used as one, were it given and not lent.
            match (&t, &want) {
                (Type::Ref(..), Type::Ref(..)) | (_, Type::Fn(_)) => {
                    let x_text = crate::pretty::expr_text(x);
                    let why = format!(
                        "a `{want}` written through `&mut {x_text}` would be in `{x_text}`, \
                         which is a `{t}`"
                    );
                    err.with_note(x.span, why)
                }
                _ => err,
            }
        })
    }

    /// Checks that `r` has type `t`, that of `l`, as `l == r` or `l != r`
    /// wants.
    fn compared(&mut self, l: &Expr, op: BinOp, r: &Expr, t: &Type) -> Result<(), Error> {
        self.check(r, t).map_err(|err| {
            // `r`'s type is known if that's what was wrong.
            let expected = || {
                let found = self.solved(self.typed.exprs.get(&r.id)?);
                let want = self.solved(t);
                let e = Error::ty(err.span, format!("expected `{want}`, found `{found}`"));
                Some(self.meant_compared(l, op, r, t)?.said(e))
            };
            expected().unwrap_or(err)
        })
    }

    /// Like `unify_or`, but `got` fits if it's `!`, by T-Never, whatever
    /// `want` is. If `want` is a type not known yet, it's noted, to be `!`
    /// if nothing else decides it (see `solve_types`): in `let x = id(return);`
    /// the type argument of `id` is `!`.
    pub(super) fn fits(
        &mut self,
        got: &Type,
        want: &Type,
        span: Span,
        mismatch: impl FnOnce(&Type, &Type) -> String,
    ) -> Result<(), Error> {
        if self.shallow(got) != Type::Never {
            return self.unify_or(got, want, span, mismatch);
        }
        if let Type::Var(_) = self.shallow(want) {
            self.diverging.push(want.clone());
        }
        Ok(())
    }

    /// Requires `t`, the type of what `what` works on at `span`, to be an
    /// integer type, or one that implements `Int`.
    pub(super) fn integer(&mut self, t: &Type, span: Span, what: &str) -> Result<(), Error> {
        self.integer_or(t, span, what, "integers")
    }

    /// Is `t` an integer type, or one an integer type must be: a literal's,
    /// or a type parameter, opaque type or projection that's `Int`?
    pub(super) fn int_like(&self, t: &Type) -> bool {
        match t {
            Type::Int(_) => true,
            t @ Type::Var(_) => self.int_var(t),
            Type::Param(_, _) | Type::Opaque(..) | Type::Proj(..) => {
                !crate::check::unify::has_vars(t)
                    && (self.traits)
                        .implements(t, INT, &self.adts.proj.env, &self.adts.proj.local)
                        .is_ok()
            }
            _ => false,
        }
    }

    /// Is `t` a floating-point type, or one a floating-point type must be:
    /// a literal's, or a type parameter, opaque type or projection that's
    /// `Float`?
    pub(super) fn float_like(&self, t: &Type) -> bool {
        match t {
            Type::Float(_) => true,
            t @ Type::Var(_) => self.float_var(t),
            Type::Param(_, _) | Type::Opaque(..) | Type::Proj(..) => {
                !crate::check::unify::has_vars(t)
                    && (self.traits)
                        .implements(t, FLOAT, &self.adts.proj.env, &self.adts.proj.local)
                        .is_ok()
            }
            _ => false,
        }
    }

    /// Is comparison `id` a call of an `Ord` method, rather than the
    /// machine's comparison of integers, characters or floats? Asked
    /// before `finish_notes`.
    pub(super) fn is_ord_call(&self, id: NodeId) -> bool {
        (self.compares.get(&id)).is_some_and(|t| {
            let t = self.solved(t);
            t != Type::Char && !self.int_like(&t) && !self.float_like(&t)
        })
    }

    /// `x as ty`, where what's converted or what it's converted to is a
    /// float (`from_float`, `to_float`), of types `from` and `to`: the
    /// other must be an integer or floating-point type. Whether it may
    /// panic is the refinement checker's to say, but of floats into a
    /// type that has each of their values, which never does: `f32 as
    /// f64`, or `F as f64` and `F as F` of a type parameter `F: Float`.
    #[allow(clippy::too_many_arguments)]
    fn float_cast(
        &mut self,
        e: &Expr,
        x: &Expr,
        ty: &TypeExpr,
        from: &Type,
        to: &Type,
        from_float: bool,
        to_float: bool,
    ) -> Result<Type, Error> {
        let not = |t: &Type, dir: &str| {
            format!(
                "`as` converts between integer and floating-point types and `char`, not {dir} \
                 `{t}`"
            )
        };
        if !to_float {
            if !self.is_integer(to) {
                return Err(Error::ty(ty.span, not(to, "to")));
            }
            self.integer(to, ty.span, "`as`")?;
        }
        if !from_float {
            let solved = self.solved(from);
            if !self.is_integer(&solved) && !matches!(self.shallow(from), Type::Var(_)) {
                return Err(Error::ty(x.span, not(&solved, "from")));
            }
            self.integer(from, x.span, "`as`")?;
        }
        let from = self.solved(from);
        // Every `f32` is a value of each float type, a type parameter's
        // too, as `f32` is the narrower of the two `Float` has; and every
        // float is an `f64`.
        let exact = from_float
            && to_float
            && match (&from, to) {
                (_, Type::Float(crate::types::FloatTy::F64)) => true,
                (Type::Float(crate::types::FloatTy::F32), _) => true,
                (a, b) => a == b,
            };
        if !exact {
            self.operator(e, "`as`");
        }
        Ok(to.clone())
    }

    /// `integer`, saying that what `what` works on is `these`.
    fn integer_or(&mut self, t: &Type, span: Span, what: &str, these: &str) -> Result<(), Error> {
        let int = self.fresh_int(
            span,
            format!("the type of what {what} works on"),
            "say which integer type it is".into(),
        );
        self.unify_or(t, &int, span, |t, _| {
            format!("{what} works on {these}, not on `{t}`")
        })?;
        // A type parameter or opaque type is one only if it's `Int`: say
        // so here, rather than where the obligation fails.
        let t = self.solved(t);
        if matches!(t, Type::Param(_, _) | Type::Opaque(..) | Type::Proj(..))
            && !crate::check::unify::has_vars(&t)
            && (self.traits)
                .implements(&t, INT, &self.adts.proj.env, &self.adts.proj.local)
                .is_err()
        {
            let fix = match &t {
                Type::Param(p, _) => format!("; add a bound: `{p}: {INT}`"),
                _ => String::new(),
            };
            return Err(Error::ty(
                span,
                format!("{what} works on {these}, not on `{t}`{fix}"),
            ));
        }
        Ok(())
    }

    /// Requires `t`, the type of what a `!` at `span` works on, to be
    /// `bool` or an integer type, if it's known which, and else waits
    /// until it is (`Checker::nots`): which it is isn't guessed.
    pub(super) fn not_operand(&mut self, t: &Type, span: Span) -> Result<(), Error> {
        match self.shallow(t) {
            Type::Bool => Ok(()),
            Type::Var(_) if !self.int_var(t) => {
                self.nots.push((t.clone(), span));
                Ok(())
            }
            _ => self.integer_or(t, span, "`!`", "`bool` and integers"),
        }
    }

    /// Checks each `!` whose operand's type wasn't known when it was
    /// checked: it's `bool` or an integer type. One still not known is
    /// reported as such, later.
    pub(super) fn nots(&mut self) -> Result<(), Error> {
        for (t, span) in std::mem::take(&mut self.nots) {
            if let Type::Var(_) = self.shallow(&t)
                && !self.int_var(&t)
            {
                continue;
            }
            self.not_operand(&t, span)?;
        }
        Ok(())
    }

    /// Is `t` an integer type, or a type that may be one: a type parameter,
    /// opaque type or projection, which must then implement `Int`, or a
    /// variable for one?
    fn is_integer(&self, t: &Type) -> bool {
        match self.shallow(t) {
            Type::Int(_) | Type::Param(_, _) | Type::Opaque(..) | Type::Proj(..) => true,
            t @ Type::Var(_) => self.int_var(&t),
            _ => false,
        }
    }

    /// The type of two branches of types `a` and `b`, one of which runs:
    /// the other's, if one is `!`, or else both, which must be the same.
    pub(super) fn join(
        &mut self,
        a: &Type,
        b: &Type,
        span: Span,
        mismatch: impl FnOnce(&Type, &Type) -> String,
    ) -> Result<Type, Error> {
        match (self.shallow(a), self.shallow(b)) {
            (Type::Never, _) => Ok(b.clone()),
            (_, Type::Never) => Ok(a.clone()),
            _ => {
                self.unify_or(a, b, span, mismatch)?;
                Ok(a.clone())
            }
        }
    }

    /// Notes that the code checked so far diverges if `e` has type `t`, a
    /// `!`, which has no values to finish with.
    fn note_never(&mut self, e: &Expr, t: &Type) {
        if self.shallow(t) == Type::Never && self.diverges.is_none() {
            self.diverges = Some(e.span);
        }
    }

    /// `if c { then } else { els }`, `e`, with each branch checked against
    /// `want` if it's given, as it then is, so a closure in one is made a
    /// function if that's wanted (`reify`); or else of the type the two
    /// branches have, which must be the same.
    pub(super) fn if_else(
        &mut self,
        e: &Expr,
        c: &Expr,
        then: &Expr,
        els: &Expr,
        want: Option<&Type>,
    ) -> Result<Type, Error> {
        self.check(c, &Type::Bool)?;
        let before = self.diverges.take();
        let branch = |cx: &mut Self, b: &Expr| match want {
            Some(w) => cx.check(b, w).map(|()| w.clone()),
            None => cx.synth(b),
        };
        let t = branch(self, then)?;
        let then_diverges = self.diverges.take();
        let u = branch(self, els)?;
        let both = then_diverges.is_some() && self.diverges.is_some();
        self.diverges = before.or(both.then_some(e.span));
        match want {
            Some(w) => Ok(w.clone()),
            None => self.join(&t, &u, result_span(els), |t, u| {
                format!("`if` and `else` have different types: `{t}` and `{u}`")
            }),
        }
    }

    /// The array literal `e`, of `items`, whose values are wanted to be of
    /// type `elem`, if it's given.
    pub(super) fn array(
        &mut self,
        e: &Expr,
        items: &[Expr],
        elem: Option<Type>,
    ) -> Result<Type, Error> {
        let elem = elem.unwrap_or_else(|| {
            self.fresh(
                e.span,
                "the type of this array's values".into(),
                "say what it is, as in `let a: [i64; 0] = [];`".into(),
            )
        });
        for item in items {
            self.check(item, &elem)?;
        }
        let n = Type::Nat(items.len() as u64);
        Ok(Type::Array(Box::new(elem), Box::new(n)))
    }

    /// `got`, the type of `e`, or if `e` is a variant used as a value, the
    /// closure `Checker::variant_values` made of it, the function it is,
    /// whatever's wanted: as a function's name is a function, not a
    /// closure, two of them join (`reify`, lemma K1 of
    /// docs/110-variant-values.md). Not of a variant with a refined field:
    /// a call through the function wouldn't check it, as of a function
    /// with a refined parameter (`Walk::as_value`).
    fn variant_value(&mut self, e: &Expr, got: Type) -> Result<Type, Error> {
        let Some(v) = self.variant_values.get(&e.id) else {
            return Ok(got);
        };
        let refined =
            (self.variant_refined.get(&v.symbol)).and_then(|r| r.refined_field(v.variant));
        if let Some(j) = refined {
            let ExprKind::Lambda(l) = &e.kind else {
                unreachable!("a variant used as a value is a closure")
            };
            let fields: Vec<String> = (0..l.params.len()).map(|i| format!("x{i}")).collect();
            let fields = fields.join(", ");
            return Err(Error::ty(
                e.span,
                format!(
                    "`{}` can't be used as a value: its field {j} has a refinement, which a \
                     call through a value wouldn't check",
                    v.shown
                ),
            )
            .with_note(
                e.span,
                format!(
                    "a closure is checked where it's made: `|{fields}| {}({fields})`",
                    v.shown
                ),
            ));
        }
        let Type::Adt(symbol, ..) = self.shallow(&got) else {
            unreachable!("a variant used as a value is a closure")
        };
        let sig = self.traits.closures[&symbol].sig.clone();
        self.typed.reified.insert(e.id, symbol);
        Ok(Type::Fn(sig))
    }

    /// `got`, the type of `e`, or if it's a closure's and a function type
    /// is `want`ed, the function the closure is (*reified*): its body,
    /// called with nothing captured. Only a closure that captures nothing
    /// is one: what it captures has to be somewhere, and a function value
    /// is only code. Recorded for the borrow checker, which reads the
    /// closure's signature once its result's lifetimes are worked out.
    fn reify(&mut self, e: &Expr, got: Type, want: &Type) -> Result<Type, Error> {
        let (Type::Adt(symbol, ..), Type::Fn(sig)) = (self.shallow(&got), self.shallow(want))
        else {
            return Ok(got);
        };
        let Some(p) = self.closures.iter().find(|p| p.symbol == symbol) else {
            return Ok(got);
        };
        if let Some(id) = p.captured.first() {
            let name = &self.typed.binds[id].name;
            let at = first_use(&p.lambda.body, name).unwrap_or(p.lambda.body.span);
            let ps: Vec<String> = sig.params.iter().map(|p| p.to_string()).collect();
            return Err(Error::ty(
                result_span(e),
                format!(
                    "expected `{}`, found a closure that captures `{name}`",
                    self.solved(want)
                ),
            )
            .with_note(at, format!("`{name}` is captured here"))
            .with_note(
                result_span(e),
                format!(
                    "a function type only holds functions, and closures that capture \
                     nothing; to take this, take a type parameter `F: Fn({}) -> {}`",
                    ps.join(", "),
                    sig.ret
                ),
            ));
        }
        let sig = self.traits.closures[&symbol].sig.clone();
        self.typed.reified.insert(e.id, symbol);
        Ok(Type::Fn(sig))
    }

    /// If `e`, a reference of type `got`, is wanted as a reference of type
    /// `want` that it isn't, the reference it can be *coerced* to: it's
    /// borrowed again, as `&**e` say. A `&mut T` can be used as a `&T`,
    /// since there's nothing a `&T` can do that a `&mut T` can't, and a
    /// `&Box<T>` or `&&T` as a `&T`, by following the box or reference to
    /// what it points to, as Rust's *deref coercion* does. Recorded for the
    /// borrow checker, and for `lift` to write out. And at the end of
    /// those, what holds a slice or a `str` as that (`lends_as`), `&[T; N]`
    /// and `&List<T>` as `&[T]` and `&String` as `&str`, which the borrow
    /// checker writes out as the call of `as_slice` or `as_str` that a
    /// program could write: so what's known of it is what that says.
    fn coerce(&mut self, e: &Expr, got: &Type, want: &Type) -> Option<Type> {
        let (Type::Ref(_, gm, a), Type::Ref(_, wm, b)) = (self.shallow(got), self.shallow(want))
        else {
            return None;
        };
        if wm && !gm {
            return None;
        }
        let mut a = *a;
        let mut derefs = 0;
        loop {
            let (sa, sb) = (self.shallow(&a), self.shallow(&b));
            if matches!(sa, Type::Var(_)) || matches!(sb, Type::Var(_)) || sa.same_shape(&sb) {
                break;
            }
            match sa {
                Type::Box(inner) => a = *inner,
                Type::Ref(_, m, inner) if m || !wm => a = *inner,
                _ => break,
            }
            derefs += 1;
        }
        let (from, to) = (self.shallow(&a), self.shallow(&b));
        if let Some((name, lent)) = lends_as(&from, &to, wm) {
            let method = self.lending_method(name, &from)?;
            self.typed.coerced.insert(e.id, (derefs, wm));
            self.typed.unsized_.insert(e.id, method);
            self.info.coercions.insert(e.id, (derefs, wm));
            return Some(Type::Ref(Region::Erased, wm, Box::new(lent)));
        }
        if derefs == 0 && gm == wm {
            return None;
        }
        self.typed.coerced.insert(e.id, (derefs, wm));
        self.info.coercions.insert(e.id, (derefs, wm));
        Some(Type::Ref(Region::Erased, wm, Box::new(a)))
    }

    /// Does `t` point to a `want`, a slice or a `str`, or to what holds one,
    /// or is it what does, so that a reference to `t` can be used as one to
    /// it (`coerce`)?
    fn points_to_held(&self, t: &Type, want: &Type, mutable: bool) -> bool {
        let (mut t, want) = (self.shallow(t), self.shallow(want));
        while let Type::Box(inner) | Type::Ref(_, _, inner) = &t {
            t = self.shallow(inner);
        }
        let is_one = matches!(
            (&t, &want),
            (Type::Str, Type::Str) | (Type::Slice(_), Type::Slice(_))
        );
        is_one || lends_as(&t, &want, mutable).is_some()
    }

    /// Method `name` of `t`, an array, a `List` or a `String`, that lends
    /// what it holds, with its type arguments at `t`.
    fn lending_method(&mut self, name: &str, t: &Type) -> Option<(String, Vec<Type>)> {
        let found = self.traits.impls.iter().find_map(|d| {
            let (_, symbol) = d.methods.iter().find(|(m, _)| m == name)?;
            let mut found = std::collections::HashMap::new();
            let matched = d.trait_name.is_none()
                && d.library.is_none()
                && crate::traits::matches(&d.self_ty, t, &d.params, &mut found);
            matched.then(|| {
                let args = d.params.iter().map(|p| found[p].clone()).collect();
                (symbol.clone(), args)
            })
        })?;
        let id = self.fn_position(&found.0)?;
        self.uses().fns.insert(crate::check::scope::FnId(id));
        Some(found)
    }

    /// Computes ("synthesizes") the type of `e`.
    pub(super) fn synth(&mut self, e: &Expr) -> Result<Type, Error> {
        self.here = e.span;
        let t = self.synth_inner(e)?;
        self.settle_goals()?;
        self.typed.exprs.insert(e.id, t.clone());
        self.note_never(e, &t);
        self.variant_value(e, t)
    }

    /// The type of `e`, a place borrowed or a method's receiver, which
    /// may be what a slice reference points to, `*s`: the one place a
    /// `[T]` can be, as it's never used as a value there.
    pub(super) fn synth_pointee(&mut self, e: &Expr) -> Result<Type, Error> {
        if let ExprKind::Unary(UnOp::Deref, x) = &e.kind {
            let t = self.synth(x)?;
            if let Type::Ref(_, _, inner) = self.shallow(&t)
                && inner.is_unsized()
            {
                self.typed.exprs.insert(e.id, (*inner).clone());
                return Ok(*inner);
            }
        }
        self.synth(e)
    }

    fn synth_inner(&mut self, e: &Expr) -> Result<Type, Error> {
        match &e.kind {
            ExprKind::For(_)
            | ExprKind::IfLet(..)
            | ExprKind::WhileLet(..)
            | ExprKind::Range(..)
            | ExprKind::Try(..)
            | ExprKind::Format(_)
            | ExprKind::Index(..) => {
                unreachable!("rewritten when paths are resolved")
            }
            ExprKind::Where(..) | ExprKind::Clauses(_) | ExprKind::Ends(_) => {
                unreachable!("only a loop's invariant is one, which isn't run")
            }
            //   τ an integer type          ------------------- (T-True/False)
            //  ------------------- (T-Int)   Γ ⊢ true : bool
            //      Γ ⊢ 42 : τ
            //
            // Which integer type is worked out from how it's used, as any
            // type the program doesn't write: there's no default. That it
            // fits in its type is checked once that's known (`literals`).
            ExprKind::Int(n, suffix) => {
                let ty = match suffix {
                    Some(t) => Type::Int(*t),
                    None => self.fresh_int(
                        e.span,
                        "the type of this integer".into(),
                        "say which integer type it is, as `5i64` does".into(),
                    ),
                };
                self.literals.push(super::Literal {
                    float: None,
                    node: e.id,
                    span: e.span,
                    value: i128::from(*n),
                    ty: ty.clone(),
                });
                Ok(ty)
            }
            //   τ a floating-point type
            //  ------------------------ (T-Float)
            //      Γ ⊢ 2.5 : τ
            //
            // As an integer literal: which type is worked out from how
            // it's used, with no default. Its value is the nearest of that
            // type, which must not be an infinity (`literals`).
            ExprKind::Float(x, suffix) => {
                let ty = match suffix {
                    Some(t) => Type::Float(*t),
                    None => self.fresh_float(
                        e.span,
                        "the type of this float".into(),
                        "say which floating-point type it is, as `2.5f64` does".into(),
                    ),
                };
                self.literals.push(super::Literal {
                    float: Some(x.clone()),
                    node: e.id,
                    span: e.span,
                    value: 0,
                    ty: ty.clone(),
                });
                Ok(ty)
            }
            ExprKind::Bool(_) => Ok(Type::Bool),

            //  -------------- (T-Char)   ------------------------ (T-Str)
            //   Γ ⊢ 'a' : char             Γ ⊢ "a" : &'static str
            //
            // A literal's bytes are the program's: they're there for as long
            // as it runs, and nothing changes them. So a string literal is a
            // shared reference of any lifetime, and a byte string literal
            // too, `&'static [u8]`.
            ExprKind::Char(_) => Ok(Type::Char),
            ExprKind::Str(_) => Ok(Type::Ref(Region::Static, false, Box::new(Type::Str))),
            ExprKind::ByteStr(_) => Ok(Type::Ref(
                Region::Static,
                false,
                Box::new(Type::Slice(Box::new(Type::Int(IntTy::U8)))),
            )),
            // A C string literal is the struct of its bytes and a 0, as
            // `CStr::from_bytes` would find them, at `'static`.
            ExprKind::CStr(_) => Ok(Type::Adt(
                super::CSTR.to_string(),
                vec![Region::Static],
                Vec::new(),
            )),

            //  -------------- (T-Unit)
            //   Γ ⊢ () : ()
            ExprKind::Unit => Ok(Type::Unit),

            //   Γ ⊢ eᵢ : τ  (i = 1..k)
            //  --------------------------- (T-Array)
            //   Γ ⊢ [e₁, .., eₖ] : [τ; k]
            //
            // As many values as it lists: its length is in its type, so no
            // value of the type has another (lemma A1 of docs/22-arrays.md).
            ExprKind::Array(items) => self.array(e, items, None),
            //   Γ ⊢ e1 : T1  ..  Γ ⊢ en : Tn    n ≥ 2
            //  ---------------------------------------- (T-Tuple)
            //       Γ ⊢ (e1, .., en) : (T1, .., Tn)
            //
            // The product's introduction: a struct literal of the struct a
            // tuple is taken for, its fields `0` to `n - 1` (lemma T1 of
            // docs/58-tuples.md). Its eliminators are `t.0` (T-Field) and
            // patterns.
            ExprKind::Tuple(items) => {
                let mut ts = Vec::new();
                for item in items {
                    ts.push(self.synth(item)?);
                }
                Ok(Type::Tuple(ts))
            }

            //   Γ ⊢ v : τ   τ: Copy   n a literal or const parameter
            //  ------------------------------------------------------ (T-Repeat)
            //                  Γ ⊢ [v; n] : [τ; n]
            //
            // `n` copies of `v`, so it must be `Copy`; for `n` = 0, `v` is
            // dropped, which `Copy` allows too, as `Copy: Discard`. `n` is
            // known before the program runs, so it can be the array's length.
            ExprKind::Repeat(v, n) => {
                let len = match &n.kind {
                    ExprKind::Int(k, None | Some(crate::types::IntTy::Usize)) => Type::Nat(*k),
                    ExprKind::Var(name, targs)
                        if targs.is_empty()
                            && self.binding(name).is_none()
                            && self.type_params.is_const(name) =>
                    {
                        self.type_params.ty(name)
                    }
                    ExprKind::Var(name, targs)
                        if targs.is_empty()
                            && let Some(Binding::Fn(f)) = self.const_binding(name, n.id)
                            && self.fns[f.0].konst
                            && !self.fns[f.0].is_static =>
                    {
                        Type::Const(self.fns[f.0].symbol.clone())
                    }
                    _ => {
                        return Err(Error::ty(
                            n.span,
                            "an array's length must be an integer literal, a const parameter or \
                             a const",
                        ));
                    }
                };
                self.check(n, &Type::Int(crate::types::IntTy::Usize))?;
                let t = self.synth(v)?;
                let copy = Pred {
                    ty: t.clone(),
                    trait_name: crate::traits::COPY.to_string(),
                };
                self.oblige(copy, v.span, traits::Why::Repeat)?;
                Ok(Type::Array(Box::new(t), Box::new(len)))
            }

            //   (x : T) ∈ Γ
            //  ------------- (T-Var)
            //   Γ ⊢ x : T
            //
            // If x is a generic function, T is its type with the type
            // arguments substituted for its type parameters: the ones written
            // in `x::<..>`, or else a fresh variable for each (see `lookup`).
            ExprKind::Var(name, targs) => {
                let Some((t, res)) = self.lookup(name, targs, e.span, e.id)? else {
                    let unknown = format!("unknown variable `{name}`");
                    // `replace`, which isn't in the prelude: say where it is.
                    let path = self.modules.core_fn(name).filter(|_| !name.contains("::"));
                    let Some(path) = path else {
                        let meant = self.meant_variable(name, e.span);
                        return Err(Meant::or_not(meant, Error::ty(e.span, unknown)));
                    };
                    let fix = Fix::new(
                        format!("import `{path}`"),
                        vec![Edit::insert(
                            self.modules.ends[self.module],
                            format!("\nuse {path};\n"),
                        )],
                    );
                    return Err(Error::ty(
                        e.span,
                        format!(
                            "{unknown}; the core library has `{path}`: import it with `use \
                             {path};`"
                        ),
                    )
                    .with_fix(fix));
                };
                self.typed.vars.insert(e.id, res);
                Ok(t)
            }

            //   Γ ⊢ e : τ  τ: Int     Γ ⊢ e : bool         Γ ⊢ e : τ  τ: Int
            //  ------------------ (T-Neg) -------------- (T-Not) ------------------ (T-Compl)
            //     Γ ⊢ -e : τ            Γ ⊢ !e : bool           Γ ⊢ !e : τ
            //
            // `-x` panics if its result doesn't fit in `τ`: at the least
            // value of a signed type, which has no positive counterpart, and
            // at all but 0 of an unsigned one. Unless it's proved not to
            // (see `refine`): `-5` can't, as `-` of a literal is a literal.
            ExprKind::Unary(UnOp::Neg, x) => {
                let t = self.synth(x)?;
                // Of a float, it flips the sign, which never panics.
                if self.float_like(&self.solved(&t)) {
                    return Ok(t);
                }
                if let ExprKind::Int(..) = x.kind
                    && let Some(l) = self.literals.iter_mut().find(|l| l.node == x.id)
                {
                    l.value = -l.value;
                    l.span = e.span;
                }
                self.integer(&t, e.span, "`-`")?;
                self.operator(e, "`-`");
                Ok(t)
            }
            // `!` of a `bool` is its negation; of an integer, it flips each
            // bit, which is its type's least plus its greatest, minus it:
            // that's in its type, so it never panics. Which it is is said
            // by the operand's type, and only by that: if that isn't known
            // yet, it waits (see `not_operand`).
            ExprKind::Unary(UnOp::Not, x) => {
                let t = self.synth(x)?;
                self.not_operand(&t, e.span)?;
                Ok(t)
            }

            //   Γ ⊢ e : σ   σ, τ integer types or char
            //  ----------------------------------------- (T-As)
            //               Γ ⊢ e as τ : τ
            //
            // The same number, as a `τ`: it panics if it doesn't fit in
            // one, unless that's proved not to happen (see `refine`), as it
            // always is from a type into one with a wider range. It never
            // changes the number, so unlike Rust's `as` it never truncates.
            // A character's number is its scalar value, and a number fits
            // in a `char` if it's one: not a surrogate, nor past `10FFFF`.
            //
            //   Γ ⊢ e : σ   σ, τ integer or floating-point types
            //  ----------------------------------------------- (T-AsF)
            //               Γ ⊢ e as τ : τ
            //
            // Of floats too, the same number: it panics if there's none in
            // `τ`, as for a float that's NaN, an infinity, has a fraction or
            // is out of an integer type's range, or for an integer too big
            // to be a `τ` exactly; unless that's proved not to happen, as it
            // always is if every `σ` is a `τ`, `f32 as f64` or `i32 as f64`
            // (docs/101-floats.md). Rounding is `Float::nearest`'s.
            ExprKind::As(x, ty) => {
                let from = self.synth(x)?;
                let to = self.resolve(ty)?;
                let from_float = self.float_like(&self.solved(&from));
                let to_float = self.float_like(&to);
                if from_float || to_float {
                    return self.float_cast(e, x, ty, &from, &to, from_float, to_float);
                }
                let not = |t: &Type, dir: &str| {
                    format!(
                        "`as` converts between integer and floating-point types and `char`, not \
                         {dir} `{t}`"
                    )
                };
                let from_char = matches!(self.shallow(&from), Type::Char);
                if !from_char
                    && !self.is_integer(&from)
                    && !matches!(self.shallow(&from), Type::Var(_))
                {
                    return Err(Error::ty(x.span, not(&self.solved(&from), "from")));
                }
                if !from_char {
                    self.integer(&from, x.span, "`as`")?;
                }
                let to_char = matches!(to, Type::Char);
                if !to_char && !self.is_integer(&to) {
                    return Err(Error::ty(ty.span, not(&to, "to")));
                }
                if !to_char {
                    self.integer(&to, ty.span, "`as`")?;
                }
                self.operator(e, "`as`");
                Ok(to)
            }

            //        Γ ⊢ e : T                   Γ ⊢ e : T
            //  ---------------------- (T-Ref)  -------------------------- (T-RefMut)
            //   Γ ⊢ &e : &'r T                Γ ⊢ &mut e : &'r mut T
            //
            // The region `'r` is how long the borrow lasts. Nothing here
            // decides that; the borrow checker works it out, and checks that
            // `e` is a place that lives that long and isn't used in a way
            // that clashes with the borrow while it lasts. `&` of a value
            // that isn't a place borrows a temporary holding it.
            ExprKind::Unary(op @ (UnOp::Ref | UnOp::RefMut), x) => {
                let t = self.synth_pointee(x)?;
                Ok(Type::Ref(Region::Erased, *op == UnOp::RefMut, Box::new(t)))
            }

            //   Γ ⊢ e : &'r T         Γ ⊢ e : &'r mut T         Γ ⊢ e : Box<T>
            //  --------------- (T-Deref) ------------------- ------------------
            //    Γ ⊢ *e : T              Γ ⊢ *e : T              Γ ⊢ *e : T
            //
            // What a slice reference points to is no value of its own: it's
            // only a place, to borrow or call a method of (`synth_pointee`).
            ExprKind::Unary(UnOp::Deref, x) => {
                let t = self.synth(x)?;
                match self.shallow(&t) {
                    Type::Ref(_, _, inner) if inner.is_unsized() => {
                        Err(generics::unsized_slice(e.span, self.solved(&inner)))
                    }
                    Type::Ref(_, _, inner) | Type::Box(inner) => Ok(*inner),
                    Type::Var(_) => Err(Error::ty(
                        x.span,
                        "the type of this must be known to use `*` on it; add a type annotation",
                    )),
                    t => Err(Error::ty(
                        e.span,
                        format!("can't use `*` on `{t}`: only on a reference or a box"),
                    )),
                }
            }

            //   Γ ⊢ p : T    p is a place    Γ ⊢ e : T
            //  ---------------------------------------- (T-Assign)
            //               Γ ⊢ p = e : ()
            //
            // Whether `p` may be changed, by being declared `mut` or being
            // behind a `&mut`, is for the borrow checker. Whether it's a
            // place at all can need its type: `get(q).x` is one, `(*get(q)).x`,
            // where `get` gives a reference (`Typed::is_place`).
            ExprKind::Assign(op, place, value) => {
                let not_place = || {
                    Error::ty(
                        place.span,
                        "can't assign to this: only to a variable, a field, or what `*` points to",
                    )
                };
                if !matches!(
                    place.kind,
                    ExprKind::Var(..) | ExprKind::Field(..) | ExprKind::Unary(UnOp::Deref, _)
                ) {
                    return Err(not_place());
                }
                let t = self.synth(place)?;
                // `make().x`, of a `make` that gives a struct: what's
                // assigned would go with the struct, at the end of the
                // statement.
                if !self.typed.is_place(place) {
                    return Err(Error::ty(
                        place.span,
                        "can't assign to a field of a temporary value, which is dropped at the \
                         end of the statement; keep the value in a variable with `let`, and \
                         assign to its field",
                    ));
                }
                if let ExprKind::Var(name, _) = &place.kind {
                    match self.typed.vars.get(&place.id) {
                        Some(Res::Local(_)) => {}
                        Some(Res::Const(_)) => {
                            return Err(Error::ty(
                                place.span,
                                format!("cannot assign to `{name}`, a const parameter"),
                            ));
                        }
                        Some(Res::Static(_)) => {
                            return Err(Error::ty(
                                place.span,
                                format!(
                                    "cannot assign to `{name}`, a static: it's only ever \
                                     shared, so it changes only through what's in it, like an \
                                     atomic"
                                ),
                            ));
                        }
                        _ => return Err(not_place()),
                    }
                }
                match op {
                    None => {
                        self.check(value, &t)?;
                    }
                    // As `l op r` does: `r` is a `u32` for a shift, and only
                    // `&`, `|`, `^` and `>>` can't panic.
                    // Of a float, `+=`, `-=`, `*=` and `/=` as `+`, `-`, `*`
                    // and `/` are.
                    Some(op)
                        if matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div)
                            && self.float_like(&self.solved(&t)) =>
                    {
                        self.check(value, &t)?;
                    }
                    Some(op) => {
                        self.integer(&t, place.span, &format!("`{op}=`"))?;
                        match op {
                            BinOp::Shl | BinOp::Shr => {
                                self.check(value, &Type::Int(crate::types::IntTy::U32))?
                            }
                            _ => self.check(value, &t)?,
                        }
                        if !matches!(
                            op,
                            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shr
                        ) {
                            self.operator(e, format!("`{op}=`"));
                        }
                    }
                }
                Ok(Type::Unit)
            }

            //   Γ ⊢ c : bool    Γ ⊢ body : ()
            //  ------------------------------- (T-While)
            //     Γ ⊢ while c { body } : ()
            //
            // The body may not run at all, so whether it diverges doesn't
            // matter to what comes after, and nor does a `break` in it.
            ExprKind::While(label, c, inv, body) => {
                self.loop_expr(label, Some(c), inv.as_deref(), body, None)
            }

            ExprKind::Loop(label, inv, body) => {
                self.loop_expr(label, None, inv.as_deref(), body, None)
            }

            //   Γ ⊢ e : R    R is what the function returns
            //  -------------------------------------------- (T-Return)
            //               Γ ⊢ return e : !
            //
            // `return` is short for `return ()`. Its own type is `!`: it
            // never finishes, as control leaves for the caller.
            ExprKind::Return(value) => {
                let ret = match self.ret.clone() {
                    Some(ret) => ret,
                    None => {
                        let what = "the type of what this closure returns".to_string();
                        let ret = self.fresh(
                            e.span,
                            what,
                            "annotate it, e.g. `|x| -> i64 { .. }`".into(),
                        );
                        self.ret = Some(ret.clone());
                        ret
                    }
                };
                match value {
                    Some(v) => {
                        self.check(v, &ret)?;
                    }
                    None => self.unify_or(&Type::Unit, &ret, e.span, |_, ret| {
                        format!("a `return` with no value returns `()`, but this returns `{ret}`")
                    })?,
                }
                Ok(Type::Never)
            }

            //   Γ ⊢ e : T    the loop around is a `loop` of type T
            //  --------------------------------------------------- (T-Break)
            //                 Γ ⊢ break e : !
            //
            //   the loop around is a `loop` of type () or a `while`
            //  ---------------------------------------------------- (T-Break-Unit)
            //                  Γ ⊢ break : !
            //
            //   there's a loop around
            //  ----------------------- (T-Continue)
            //   Γ ⊢ continue : !
            //
            // The loop is the innermost, or with a label, the one with it.
            ExprKind::Break(label, value) => {
                let i = self.target(e.span, "break", label.as_ref())?;
                let Target::Loop(lp) = &self.loops[i] else {
                    unreachable!("a loop")
                };
                if lp.is_while && value.is_some() {
                    return Err(Error::ty(
                        e.span,
                        "a `break` with a value only works in a `loop`: a `while` loop can end \
                         without a `break`, and then it has no value to give",
                    ));
                }
                let target = lp.value.clone().or_else(|| lp.want.clone());
                let t = match (value, target) {
                    (Some(v), Some(t)) => {
                        self.check(v, &t)?;
                        Some(t)
                    }
                    (Some(v), None) => Some(self.synth(v)?),
                    (None, target) => {
                        if let Some(t) = &target {
                            self.unify_or(&Type::Unit, t, e.span, |_, t| {
                                format!(
                                    "a `break` with no value gives the loop `()`, but it should \
                                     be `{t}`"
                                )
                            })?;
                        }
                        Some(Type::Unit)
                    }
                };
                // A value of type `!` never gets as far as the `break`.
                let t = t.filter(|t| self.shallow(t) != Type::Never);
                if let (Some(t), Target::Loop(lp)) = (t, &mut self.loops[i])
                    && lp.value.is_none()
                {
                    lp.value = Some(t);
                }
                Ok(Type::Never)
            }
            ExprKind::Continue(label) => {
                self.target(e.span, "continue", label.as_ref())?;
                Ok(Type::Never)
            }

            ExprKind::Binary(op, l, r) => self.binary(e, op, l, r),
            ExprKind::Call(f, args) => self.call(e, f, args),
            ExprKind::MethodCall(x, name, targs, args) => self.method_call(e, x, name, targs, args),

            //   Γ ⊢ c : bool   Γ ⊢ a : T   Γ ⊢ b : T
            //  --------------------------------------- (T-If)
            //        Γ ⊢ if c { a } else { b } : T
            //
            //   Γ ⊢ c : bool   Γ ⊢ a : ()
            //  --------------------------- (T-If-NoElse)
            //     Γ ⊢ if c { a } : ()
            //
            // If one branch is a `!`, the `if` has the other's type (T-Never).
            // It diverges if both branches do.
            ExprKind::If(c, then, els) => {
                let t = match els {
                    Some(els) => self.if_else(e, c, then, els, None)?,
                    None => {
                        self.check(c, &Type::Bool)?;
                        let before = self.diverges.take();
                        let t = self.synth(then)?;
                        self.diverges = before;
                        self.fits(&t, &Type::Unit, result_span(then), |t, _| {
                            format!("`if` without `else` must have type `()`, found `{t}`")
                        })?;
                        Type::Unit
                    }
                };
                Ok(t)
            }

            ExprKind::Block(stmts, tail) => self.block(stmts, tail.as_deref(), None),

            // What's in it is checked as a block's, but the obligations of
            // the unsafe operations in it are its own: they're kept here,
            // so its sites don't have the effect `unsafe` (see `effects`).
            ExprKind::Unsafe(block) => self.unsafe_block(e, block, None),

            // What it gives is dropped, and what's proved of it, or by it,
            // is all that's left.
            ExprKind::By(call) => self.by(call),

            //   struct S { f1: T1, .., fn: Tn }    Γ ⊢ e1 : T1  ..  Γ ⊢ en : Tn
            //  ---------------------------------------------------------------- (T-Struct)
            //               Γ ⊢ S { f1: e1, .., fn: en } : S
            //
            // A product type is *introduced* by giving every field.
            //
            // For a generic struct, S is `S<A1, .., Ak>`, with the type
            // arguments written or a fresh variable for each type parameter,
            // and T1..Tn mention them.
            ExprKind::StructLit(name, targs, inits) => {
                let ty = self.struct_type(name, targs)?;
                let Type::Adt(symbol, ..) = &ty else {
                    unreachable!("a struct")
                };
                let symbol = symbol.clone();
                self.not_intrinsic(&symbol, name.span)?;
                let fields = struct_fields(&self.adts, &ty).expect("a struct");
                let mut given = vec![false; fields.len()];
                for init in inits {
                    let Some(i) = fields.iter().position(|(f, _)| *f == init.name.name) else {
                        let e = Error::ty(
                            init.name.span,
                            format!("`{}` has no field `{}`", name.name, init.name.name),
                        );
                        return Err(Meant::or_not(self.meant_name_of(&ty, &init.name, None), e));
                    };
                    if given[i] {
                        return Err(Error::ty(
                            init.name.span,
                            format!("field `{}` is given twice", init.name.name),
                        ));
                    }
                    given[i] = true;
                    self.field_visible(&symbol, &init.name)?;
                    self.note_field(&symbol, &init.name, &fields[i].1);
                    self.check(&init.value, &fields[i].1)?;
                }
                if let Some(i) = given.iter().position(|g| !g) {
                    return Err(Error::ty(
                        e.span,
                        format!("missing field `{}` in `{}`", fields[i].0, name.name),
                    ));
                }
                self.uses().types.insert(symbol.clone());
                self.uses().structs.insert(symbol);
                Ok(ty)
            }

            //   Γ ⊢ e : S    struct S { .., f: T, .. }
            //  ---------------------------------------- (T-Field)
            //               Γ ⊢ e.f : T
            //
            // ...and *eliminated* by taking any one field out.
            //
            // Unlike most rules, this one needs e's type *now*: which struct
            // it is decides what T is. So it can't be a variable to solve
            // later.
            //
            // If e is a reference or a box, the field is of what it points
            // to, at any depth: `r.x` for `r: &Point` is `(*r).x`.
            ExprKind::Field(x, field) => {
                let t = self.synth(x)?;
                let mut t = self.solved(&t);
                let mut derefs = 0;
                while let Type::Ref(_, _, inner) | Type::Box(inner) = t {
                    t = *inner;
                    derefs += 1;
                }
                if let Type::Var(_) = t {
                    return Err(Error::ty(
                        x.span,
                        format!(
                            "the type of this must be known to read its field `{}`; \
                             add a type annotation",
                            field.name
                        ),
                    ));
                }
                let fields = struct_fields(&self.adts, &t).unwrap_or_default();
                match fields
                    .into_iter()
                    .enumerate()
                    .find(|(_, (f, _))| *f == field.name)
                {
                    Some((i, (_, ft))) => {
                        if let Type::Adt(s, ..) = &t {
                            self.field_visible(s, field).map_err(|err| {
                                Meant::or_not(self.meant_call_of(&t, field, x), err)
                            })?;
                            self.note_field(&s.clone(), field, &ft);
                        }
                        self.typed.fields.insert(e.id, (derefs, i));
                        Ok(ft)
                    }
                    None => {
                        let e =
                            Error::ty(field.span, format!("`{t}` has no field `{}`", field.name));
                        Err(Meant::or_not(self.meant_name_of(&t, field, Some(x)), e))
                    }
                }
            }

            //   enum E { .., V(T1, .., Tn), .. }    Γ ⊢ e1 : T1  ..  Γ ⊢ en : Tn
            //  ----------------------------------------------------------------- (T-Variant)
            //                   Γ ⊢ E::V(e1, .., en) : E
            //
            // A sum type is *introduced* by picking one variant and giving its
            // fields. Its eliminator is `match`.
            ExprKind::Variant(ty, targs, variant, args, ..) if self.is_box(ty) => {
                let def = self.defs.types.get(super::BOX).copied();
                let kind = super::NoteKind::Struct(ty.name.clone());
                self.note(ty.span, kind, None, def);
                self.box_new(e, targs, variant, args)
            }
            ExprKind::Variant(ty, targs, method, args, parens) if !self.is_variant(ty, method) => {
                self.path(e, ty, targs, method, args, *parens)
            }
            ExprKind::Variant(ty, targs, variant, args, ..) => {
                let (t, i) = self.variant(ty, targs, variant)?;
                let fields = variant_fields(&self.adts, &t, i);
                if fields.len() != args.len() {
                    return Err(Error::ty(
                        e.span,
                        format!(
                            "`{}::{}` has {} but {} {} supplied",
                            ty.name,
                            variant.name,
                            plural(fields.len(), "field"),
                            args.len(),
                            if args.len() == 1 { "was" } else { "were" },
                        ),
                    ));
                }
                for (arg, field) in args.iter().zip(&fields) {
                    self.check(arg, field)?;
                }
                let Type::Adt(symbol, ..) = &t else {
                    unreachable!("an enum")
                };
                let (ty, variant) = (symbol.clone(), variant.name.clone());
                self.uses().types.insert(ty.clone());
                self.uses().variants.insert((ty, variant));
                Ok(t)
            }

            ExprKind::Match(scrutinee, arms) => self.match_expr(e, scrutinee, arms, None),

            ExprKind::Lambda(l) => self.lambda(l, None),
        }
    }

    // `l op r`, by the rule for its operator.
    fn binary(&mut self, e: &Expr, op: &BinOp, l: &Expr, r: &Expr) -> Result<Type, Error> {
        match op {
            //   Γ ⊢ l : τ   Γ ⊢ r : τ   τ: Int
            //  -------------------------------- (T-Arith)   for + - * / %
            //          Γ ⊢ l + r : τ
            //
            // Both sides are of the same integer type: none is widened.
            // Each may panic, if its result doesn't fit in `τ`, or `/` and
            // `%` by zero. Unless it's proved not to (see `refine`): `x / 2`
            // can't.
            //
            //   Γ ⊢ l : τ   Γ ⊢ r : τ   τ: Float
            //  ---------------------------------- (T-FArith)  for + - * /
            //          Γ ⊢ l + r : τ
            //
            // Of floats, the exact result rounded to the nearest `τ`, as
            // IEEE 754 says: never a panic, but an infinity or NaN. No `%`
            // (docs/101-floats.md).
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                let t = self.synth(l)?;
                self.check(r, &t)?;
                if *op != BinOp::Rem && self.float_like(&self.solved(&t)) {
                    return Ok(t);
                }
                self.integer(&t, l.span, &format!("`{op}`"))?;
                self.operator(e, format!("`{op}`"));
                Ok(t)
            }

            //   Γ ⊢ l : τ   Γ ⊢ r : τ   τ: Int
            //  -------------------------------- (T-Bits)    for & | ^
            //          Γ ⊢ l & r : τ
            //
            // Bit by bit, on two's complement: the result is in `τ`
            // whatever the operands are, so these never panic.
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                let t = self.synth(l)?;
                self.check(r, &t)?;
                self.integer(&t, l.span, &format!("`{op}`"))?;
                Ok(t)
            }

            //   Γ ⊢ l : τ   Γ ⊢ n : u32   τ: Int
            //  ---------------------------------- (T-Shift)   for << >>
            //          Γ ⊢ l << n : τ
            //
            // `l << n` is `l` times 2^n, and panics if that doesn't fit in
            // `τ`, unless it's proved not to (see `refine`); `l >> n` is `l`
            // divided by 2^n, rounding down, which always fits. How far is a
            // `u32`, whatever `τ` is: it's a count, not a `τ`.
            BinOp::Shl | BinOp::Shr => {
                let t = self.synth(l)?;
                self.integer(&t, l.span, &format!("`{op}`"))?;
                self.check(r, &Type::Int(crate::types::IntTy::U32))?;
                if *op == BinOp::Shl {
                    self.operator(e, format!("`{op}`"));
                }
                Ok(t)
            }

            //   Γ ⊢ l : T   Γ ⊢ r : T   T: Ord
            //  ------------------------------- (T-Cmp)     for < <= > >=
            //         Γ ⊢ l < r : bool
            //
            // `<` is `Ord::lt(&l, &r)`, and `<=`, `>` and `>=` its `le`,
            // `gt` and `ge`: it looks at its operands where they are, as
            // `==` does, and moves neither. Of an integer type, which is
            // `Ord` as `Int: Ord`, it's the machine's comparison, which the
            // refinement checker reasons about. That's the same answer:
            // core's `Ord` for each integer type compares with it, and no
            // program can say otherwise, as both are core's (lemma L3 of
            // docs/17.1-library-items.md). Of `char`s too: core's `Ord`
            // for `char` compares their numbers, `c as u32` (lemma C1 of
            // docs/62-t-chess-findings.md).
            //
            // If T isn't known yet, the obligation waits, and so does
            // which it is: an integer type then makes it the machine's.
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let t = self.synth(l)?;
                self.check(r, &t)?;
                if self.solved(&t) == Type::Char {
                    return Ok(Type::Bool);
                }
                // IEEE's: false if either is NaN. Floats aren't `Ord`, whose
                // laws NaN breaks (docs/101-floats.md).
                if self.float_like(&self.solved(&t)) {
                    return Ok(Type::Bool);
                }
                if self.int_like(&self.solved(&t)) {
                    self.integer(&t, l.span, &format!("`{op}`"))?;
                    return Ok(Type::Bool);
                }
                let method = traits::trait_method_symbol(ORD, op.ord_method());
                self.pending
                    .push((e.id, e.span, Instance::Fn(method, vec![t.clone()])));
                self.compares.insert(e.id, t.clone());
                let pred = Pred {
                    ty: t,
                    trait_name: ORD.into(),
                };
                self.oblige(pred, e.span, traits::Why::Compare(*op))?;
                Ok(Type::Bool)
            }

            //   Γ ⊢ l : bool   Γ ⊢ r : bool
            //  ----------------------------- (T-Logic) for && ||
            //       Γ ⊢ l && r : bool
            //
            // The right side may not run, so whether it diverges doesn't
            // matter to what comes after.
            BinOp::And | BinOp::Or => {
                self.check(l, &Type::Bool)?;
                let before = self.diverges.take();
                self.check(r, &Type::Bool)?;
                self.diverges = before;
                Ok(Type::Bool)
            }

            //   Γ ⊢ l : T   Γ ⊢ r : T   T: Eq
            //  ------------------------------- (T-Eq) for == !=
            //         Γ ⊢ l == r : bool
            //
            // `==` is `Eq::eq(&l, &r)`, and `!=` its negation, so T
            // must implement `Eq`. `i64`, `bool` and `()` do, and
            // references and boxes if what they point to does: they
            // compare that, not addresses. A struct or enum does if
            // it says so, with `#[derive(Eq)]` to compare field by
            // field, or an impl of its own. Functions don't, and can't:
            // whether two functions do the same for every argument is
            // undecidable, and comparing them by address would make
            // `==` depend on how the compiler laid out the code. A type
            // parameter `T` does if a bound says so, `T: Eq`.
            //
            // If T isn't fully known yet, as in `|a, b| a == b`, the
            // obligation waits until it is, at the end of the function.
            //
            // Being a call of `eq`, it's a use of it, at `T`: for
            // monomorphisation to make the copies of the impls' `eq`s it
            // may call, and for the check against polymorphic recursion
            // to see it.
            //
            // Of floats, it's IEEE's `==`, not `Eq`'s: NaN isn't equal to
            // itself, and `0.0 == -0.0`, so floats aren't `Eq`, whose `==`
            // is an equivalence (docs/101-floats.md). If the type isn't
            // known yet, and turns out to be a float's, the obligation is
            // dropped (`prove_all`), and so is the use of `eq`.
            BinOp::Eq | BinOp::Ne => {
                let t = self.synth(l)?;
                self.compared(l, *op, r, &t)?;
                if self.float_like(&self.solved(&t)) {
                    return Ok(Type::Bool);
                }
                let eq = traits::trait_method_symbol(EQ, "eq");
                self.equalities.insert(e.id, t.clone());
                self.pending
                    .push((e.id, e.span, Instance::Fn(eq, vec![t.clone()])));
                let pred = Pred {
                    ty: t,
                    trait_name: EQ.into(),
                };
                self.oblige(pred, e.span, traits::Why::Compare(*op))?;
                Ok(Type::Bool)
            }
        }
    }

    //   Γ ⊢ f : fn(T1, .., Tn) -> R    Γ ⊢ a1 : T1  ..  Γ ⊢ an : Tn
    //  ------------------------------------------------------------ (T-App)
    //                  Γ ⊢ f(a1, .., an) : R
    //
    // If f's type isn't known yet, it's a function: one taking n
    // arguments of some types, returning some type.
    fn call(&mut self, e: &Expr, f: &Expr, args: &[Expr]) -> Result<Type, Error> {
        let ft = self.synth(f)?;
        let what = match &f.kind {
            ExprKind::Var(name, _) => format!("`{name}`"),
            _ => "this call".to_string(),
        };
        let (callee, targs) = match self.typed.vars.get(&f.id) {
            Some(super::typed::Res::Fn(symbol, targs)) => (Some(symbol.clone()), targs.clone()),
            _ => (None, Vec::new()),
        };
        let (params, ret) = match self.shallow(&ft) {
            Type::Fn(sig) => {
                self.call_effect(e.span, Some(e.id), what, *sig.effects, callee.clone());
                if let Some(callee) = &callee {
                    self.call_targs(e.id, callee, &targs);
                }
                (sig.params, *sig.ret)
            }
            t @ Type::Var(_) if self.int_var(&t) || self.float_var(&t) => {
                let t = self.shown(&t);
                return Err(Error::ty(f.span, format!("`{t}` is not a function")));
            }
            Type::Var(_) => {
                let params: Vec<Type> = args
                    .iter()
                    .map(|a| {
                        let what = "the type of this argument".to_string();
                        self.fresh(a.span, what, "add a type annotation".into())
                    })
                    .collect();
                let it = "the type of this call".to_string();
                let ret = self.fresh(e.span, it, "add a type annotation".into());
                let effects = self.fresh_effects(e.span, "the effects of this call".into());
                let sig = Type::func_with(params.clone(), ret.clone(), effects.clone());
                self.unify(&ft, &sig)
                    .unwrap_or_else(|_| unreachable!("fresh variables fit anything"));
                self.call_effect(e.span, Some(e.id), what, effects, None);
                (params, ret)
            }
            // A closure, or what a bound says can be called, or a
            // reference to one: what its signature says. How the
            // call gets at it is worked out once that's known
            // (`settle_calls`).
            t => {
                let sig = Type::Proj(
                    Box::new(t.clone()),
                    FN_ONCE.into(),
                    crate::traits::SIG.into(),
                );
                let Type::Fn(sig) = self.shallow(&sig) else {
                    let hint = match &t {
                        Type::Param(p, _) => format!(
                            "; to call it, say what it takes and gives with a bound, \
                             like `{p}: Fn(i64) -> i64`"
                        ),
                        _ => String::new(),
                    };
                    // A local of the name, which may hide a function's:
                    // say which it is, not only its type.
                    if let (ExprKind::Var(name, _), Some(super::typed::Res::Local(id))) =
                        (&f.kind, self.typed.vars.get(&f.id))
                    {
                        let what = match self.fn_params.contains_key(id) {
                            true => "a parameter",
                            false => "a variable",
                        };
                        return Err(Error::ty(
                            f.span,
                            format!("`{name}` is {what} of type `{t}`, not a function{hint}"),
                        ));
                    }
                    return Err(Error::ty(f.span, format!("`{t}` is not a function{hint}")));
                };
                let pred = Checker::callable_pred(&t);
                self.oblige(pred, f.span, traits::Why::Call)?;
                self.calls.push((e.id, t, e.span));
                self.call_effect(e.span, Some(e.id), what, *sig.effects, None);
                (sig.params, *sig.ret)
            }
        };
        if params.len() != args.len() {
            return Err(Error::ty(
                e.span,
                format!(
                    "this function takes {} argument{} but {} {} supplied",
                    params.len(),
                    if params.len() == 1 { "" } else { "s" },
                    args.len(),
                    if args.len() == 1 { "was" } else { "were" },
                ),
            ));
        }
        for (arg, param) in args.iter().zip(&params) {
            self.check(arg, param)?;
        }
        Ok(ret)
    }

    //   Γ ⊢ e : &..&S    m is a method of S of type fn(R, T1, .., Tn) -> U
    //   R is S, &S or &mut S    Γ ⊢ a1 : T1  ..  Γ ⊢ an : Tn
    //  ------------------------------------------------------------------ (T-Method)
    //                   Γ ⊢ e.m(a1, .., an) : U
    //
    // A method call is a call of the method with `e` as its first
    // argument, its *receiver*: what `e` points to, through any
    // number of references and boxes, as a field is (T-Field), and
    // then borrowed, if the method takes `&self` or `&mut self`. So
    // `v.push(1)` is `<V>::push(&mut v, 1)`, and for `r: &&V`,
    // `r.len()` is `<V>::len(&**r)`. That's all the adjusting there
    // is: at most one `&` or `&mut`.
    //
    // Which method `m` is depends on S, so S must be known here, as
    // for a field. See `lookup_method` for how it's found.
    /// Makes each `x[i]` that place `e` is, or is in through fields and
    /// `*`s, `index_mut`'s rather than `index`'s: `e` is written through,
    /// as the receiver of a method that takes `&mut self`. The parser
    /// decides it for `x[i] = v` and `&mut x[i]` (`parser::written`); a
    /// method's receiver needs the method's type first. Only an `x[i]`
    /// rewritten as `*x.index(i)`, whose method's name has no text of its
    /// own, is changed (see docs/59-lends.md).
    fn written_receiver(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Field(x, _) => self.written_receiver(x),
            ExprKind::Unary(UnOp::Deref, inner) => {
                if let ExprKind::MethodCall(x, name, targs, args) = &inner.kind
                    && name.name == "index"
                    && name.span.start == name.span.end
                    && targs.is_empty()
                    && let [i] = args.as_slice()
                {
                    self.index_mut_instead(inner, x, name, i);
                    self.written_receiver(x);
                } else {
                    self.written_receiver(inner);
                }
            }
            _ => {}
        }
    }

    /// Resolves call `call`, `x.index(i)` from `x[i]`, as `x.index_mut(i)`
    /// instead, if `x`'s type has one: the same index, a `&mut` result.
    fn index_mut_instead(&mut self, call: &Expr, x: &Expr, name: &Ident, i: &Expr) {
        let Some(t) = self.typed.exprs.get(&x.id).cloned() else {
            return;
        };
        let mut base = self.solved(&t);
        let mut derefs = 0;
        while let Type::Ref(_, _, inner) | Type::Box(inner) = base {
            base = self.solved(&inner);
            derefs += 1;
        }
        let ident = Ident {
            name: "index_mut".into(),
            span: name.span,
            id: name.id,
        };
        let Ok(found) = self.method_of(&base, &ident, &[]) else {
            return;
        };
        let Type::Fn(sig) = &found.ty else {
            return;
        };
        let receiver = Type::Ref(Region::Erased, true, Box::new(base));
        let index = self.typed.exprs.get(&i.id).cloned();
        let fits = sig.params.len() == 2
            && self.unify(&receiver, &sig.params[0]).is_ok()
            && index.is_some_and(|t| self.unify(&t, &sig.params[1]).is_ok());
        if !fits {
            return;
        }
        self.typed.exprs.insert(call.id, (*sig.ret).clone());
        self.call_effect(
            call.span,
            Some(call.id),
            "`index_mut`".to_string(),
            (*sig.effects).clone(),
            Some(found.symbol.clone()),
        );
        self.resolved(&ident, &found, true);
        let res = Res::Fn(found.symbol.clone(), found.args.clone());
        self.typed
            .methods
            .insert(call.id, (res, derefs, Some(true)));
        let resolved = Resolved {
            symbol: found.symbol.clone(),
            derefs,
            autoref: Some(true),
        };
        self.info.methods.insert(name.id, resolved);
    }

    /// What's wrong with `x[a..b]`, if that's what the call of `name` with
    /// `args` on `x`, a `base`, was written as, where `[..]` takes an
    /// integer, as `params` say, and `base` has a `slice`: an index is of
    /// one value, and the values from one index up to another are
    /// `slice`'s, which says so better than that a range isn't a `usize`.
    fn index_by_range(
        &self,
        x: &Expr,
        base: &Type,
        name: &Ident,
        params: &[Type],
        args: &[Expr],
    ) -> Option<Error> {
        let index =
            name.span.start == name.span.end && matches!(name.name.as_str(), "index" | "index_mut");
        let ([Type::Int(_)], [arg]) = (params, args) else {
            return None;
        };
        // A range's type is named by no text either (`ExprKind::Range`).
        let ExprKind::Variant(range, _, _, ends, _) = &arg.kind else {
            return None;
        };
        let inclusive = match range.name.as_str() {
            "core::ops::Range" => false,
            "core::ops::RangeInclusive" => true,
            _ => return None,
        };
        let [lo, hi] = &ends[..] else {
            return None;
        };
        if !index || range.span.start != range.span.end {
            return None;
        }
        // Of what's written to, `slice_mut`'s.
        let (slice, amp) = match name.name == "index_mut" {
            true => ("slice_mut", "&mut"),
            false => ("slice", "&"),
        };
        self.inherent_named(base, slice)?;
        let text = crate::pretty::expr_text;
        let (x, lo, hi) = (text(x), text(lo), text(hi));
        let (end, past) = match inclusive {
            false => (hi, String::new()),
            true => (
                "end".to_string(),
                format!("; its range leaves its end out, so that's one past `{hi}`"),
            ),
        };
        Some(Error::ty(
            arg.span,
            format!(
                "`[..]` takes one index, not a range: the values from one index up to another \
                 are `{x}.{slice}({lo}..{end})`, a reference to them, so with no `{amp}` before \
                 it{past}"
            ),
        ))
    }

    fn method_call(
        &mut self,
        e: &Expr,
        x: &Expr,
        name: &Ident,
        targs: &[TypeExpr],
        args: &[Expr],
    ) -> Result<Type, Error> {
        let t = self.synth_pointee(x)?;
        let mut base = self.solved(&t);
        let mut derefs = 0;
        while let Type::Ref(_, _, inner) | Type::Box(inner) = base {
            base = *inner;
            derefs += 1;
        }
        if let Type::Var(_) = base {
            return Err(Error::ty(
                x.span,
                format!(
                    "the type of this must be known to call its method `{}`; add a \
                     type annotation",
                    name.name
                ),
            ));
        }
        let found = match self.method_of(&base, name, targs) {
            Ok(found) => found,
            Err(Refused::Other(err)) => return Err(err),
            // `s.f(1)` for a field `f` that holds a function.
            Err(Refused::Missing(missing)) => match struct_fields(&self.adts, &base)
                .and_then(|fs| fs.into_iter().find(|(f, _)| *f == name.name))
            {
                Some((_, Type::Fn(_))) => {
                    let field = Span::new(x.span.start, name.span.end);
                    return Err(Error::ty(
                        name.span,
                        format!(
                            "`{base}` has no method `{0}`, but it has a field `{0}`, which \
                             holds a function; to call that, put the field in \
                             parentheses",
                            name.name
                        ),
                    )
                    .with_fix(Fix::new(
                        "put the field in parentheses",
                        vec![Edit::insert(field.start, "("), Edit::insert(field.end, ")")],
                    )));
                }
                _ => {
                    let called = Called {
                        call: e,
                        x,
                        derefs,
                        targs,
                        args,
                    };
                    return Err(self.meant_method(missing, &base, name, &called));
                }
            },
        };
        if !found.receiver {
            return Err(Error::ty(
                name.span,
                format!(
                    "`{}` doesn't take `self`, so it can't be called with `.`; call it \
                     as `{}::{}(..)`",
                    name.name,
                    source_name(&base.to_string()),
                    name.name
                ),
            ));
        }
        let Type::Fn(sig) = &found.ty else {
            unreachable!("a method has a function type")
        };
        let autoref = match self.shallow(&sig.params[0]) {
            Type::Ref(_, m, _) => Some(m),
            _ => None,
        };
        // A method taking `self` by value takes a value: not of a type
        // that may have no size, which is only ever a place (lemma U4).
        if autoref.is_none() && base.is_unsized() {
            return Err(generics::unsized_slice(x.span, &base));
        }
        // A method that takes `&mut self` writes through its receiver: an
        // `x[i]` it is, or is in, is `index_mut`'s, as for `x[i] = v`.
        if autoref == Some(true) {
            self.written_receiver(x);
        }
        let receiver = match autoref {
            Some(m) => Type::Ref(Region::Erased, m, Box::new(base.clone())),
            None => base.clone(),
        };
        self.unify(&receiver, &sig.params[0])
            .unwrap_or_else(|_| unreachable!("the method is of what's before the `.`"));
        let params = &sig.params[1..];
        if params.len() != args.len() {
            return Err(Error::ty(
                e.span,
                format!(
                    "method `{}` takes {} but {} {} supplied",
                    name.name,
                    plural(params.len(), "argument"),
                    args.len(),
                    if args.len() == 1 { "was" } else { "were" },
                ),
            ));
        }
        if let Some(err) = self.index_by_range(x, &base, name, params, args) {
            return Err(err);
        }
        let ret = (*sig.ret).clone();
        let params = params.to_vec();
        let what = format!("`{}`", name.name);
        self.call_effect(
            e.span,
            Some(e.id),
            what,
            (*sig.effects).clone(),
            Some(found.symbol.clone()),
        );
        self.call_targs(e.id, &found.symbol, &found.args);
        self.resolved(name, &found, targs.is_empty());
        for (arg, param) in args.iter().zip(&params) {
            self.check(arg, param)?;
        }
        let res = Res::Fn(found.symbol.clone(), found.args.clone());
        self.typed.methods.insert(e.id, (res, derefs, autoref));
        let resolved = Resolved {
            symbol: found.symbol.clone(),
            derefs,
            autoref,
        };
        self.info.methods.insert(name.id, resolved);
        if let Type::Adt(symbol, _, args) = &base
            && symbol == "core::result::Result"
            && found.of_trait.is_none()
            && Unwrap::METHODS.contains(&name.name.as_str())
        {
            let call = Unwrap {
                method: name.name.clone(),
                span: Span::new(name.span.start, e.span.end),
            };
            self.unwraps.push((call, args[1].clone()));
        }
        if let Some(pred) = found.of_trait {
            self.oblige(pred, name.span, traits::Why::Method(name.name.clone()))?;
        }
        Ok(ret)
    }

    //   Γ ⊢ body : ()    the `break`s in body give T
    //  ---------------------------------------------- (T-Loop)
    //            Γ ⊢ loop { body } : T
    //
    //   Γ ⊢ body : ()    no `break` in body gets out
    //  -------------------------------------------- (T-Loop-Never)
    //            Γ ⊢ loop { body } : !
    //
    // The only way out of a `loop` is a `break`, so its value is what they
    // give it. With none, it never ends.
    //
    // `loop_expr` checks a `while` too, with its condition `cond`: T-While.
    // An `invariant p`, `inv`, isn't an expression: it's never run, and is
    // checked as the predicate it is (`Checker::loop_invariant`).
    // A `break` in the condition is for a loop around the `while`, as the
    // condition isn't part of its body. A loop's label can't be one a loop
    // around it has, which `break` couldn't get to past it, and one that
    // nothing uses gets a warning.
    fn loop_expr(
        &mut self,
        label: &Option<Label>,
        cond: Option<&Expr>,
        inv: Option<&Expr>,
        body: &Expr,
        want: Option<&Type>,
    ) -> Result<Type, Error> {
        if let Some(p) = inv {
            self.loop_invariant(p)?;
        }
        if let Some(c) = cond {
            self.check(c, &Type::Bool)?;
        }
        if let Some(l) = label {
            let outer = self.loops.iter().rev().map_while(|t| match t {
                Target::Loop(lp) => Some(lp),
                Target::Closure => None,
            });
            if let Some(outer) = outer
                .filter_map(|lp| lp.label.as_ref())
                .find(|o| o.name.name == l.name.name)
            {
                let name = &l.name.name;
                return Err(Error::ty(
                    l.name.span,
                    format!(
                        "a loop around this one is labelled `{name}` already, so a `break {name}` \
                         in here couldn't get to it; give this one another label"
                    ),
                )
                .with_note(outer.name.span, format!("`{name}` is that loop's label")));
            }
        }
        let before = self.diverges.take();
        self.loops.push(Target::Loop(Box::new(LoopCx {
            label: label.clone(),
            used: false,
            is_while: cond.is_some(),
            want: want.cloned(),
            value: None,
        })));
        let what = match cond {
            Some(_) => "a `while` loop's body",
            None => "a `loop`'s body",
        };
        let result = self.loop_body(body, what);
        let Some(Target::Loop(lp)) = self.loops.pop() else {
            unreachable!("pushed a loop")
        };
        self.diverges = before;
        result?;
        if let (Some(l), false) = (&lp.label, lp.used) {
            self.warnings.push(unused_label(l));
        }
        Ok(match cond {
            Some(_) => Type::Unit,
            None => lp.value.unwrap_or(Type::Never),
        })
    }

    /// Checks the body of a `while` or `loop`, which must be a `()`, as a
    /// value would have nowhere to go. `what` names it in the message.
    fn loop_body(&mut self, body: &Expr, what: &str) -> Result<(), Error> {
        let t = self.synth(body)?;
        self.fits(&t, &Type::Unit, result_span(body), |t, _| {
            format!(
                "expected `()`, found `{t}`: {what} has nowhere for a value to go; add `;` to \
                 discard it"
            )
        })
    }

    /// The index in `loops` of the loop a `break` or `continue` (`what`) at
    /// `span` goes to: the innermost, or the one with `label`, which is then
    /// used.
    fn target(&mut self, span: Span, what: &str, label: Option<&Ident>) -> Result<usize, Error> {
        let closure = || {
            Error::ty(
                span,
                format!(
                    "can't `{what}` out of a closure: its body is a function of its own, so the \
                     loop around it isn't its to leave"
                ),
            )
        };
        let Some(label) = label else {
            return match self.loops.last() {
                Some(Target::Loop(_)) => Ok(self.loops.len() - 1),
                Some(Target::Closure) => Err(closure()),
                None => Err(Error::ty(span, format!("`{what}` outside of a loop"))),
            };
        };
        let named = |t: &Target| match t {
            Target::Loop(lp) => lp.label.as_ref().is_some_and(|l| l.name.name == label.name),
            Target::Closure => false,
        };
        let Some(i) = self.loops.iter().rposition(named) else {
            return Err(Error::ty(
                label.span,
                format!("no loop around this `{what}` is labelled `{}`", label.name),
            ));
        };
        if self.loops[i..].iter().any(|t| matches!(t, Target::Closure)) {
            return Err(closure());
        }
        if let Target::Loop(lp) = &mut self.loops[i] {
            lp.used = true;
        }
        Ok(i)
    }

    //   Γ ⊢ e1 : T1    Γ, x : T1 ⊢ rest : T
    //  ------------------------------------- (T-Let)
    //     Γ ⊢ { let x = e1; rest } : T
    //
    // `Γ, x : T1` is "Γ extended with x" (shadowing any earlier x).
    // Expression statements `e;` are typed and their value discarded. An
    // `if`/`match`/block statement without the `;` must be `()`.
    //
    // With a pattern, `let p = e1;` extends Γ with every variable `p` binds.
    // `p` must be *irrefutable* (match every value of type T1): there's no
    // other branch to take if it doesn't.
    //
    // `want` is the expected type of the result, when checking (see `check`).
    //
    // A nested `fn` extends the context of the whole block, before it as
    // well as after, so that it can be recursive, and nested functions can
    // call each other. Its body is checked as if it were at the top level.
    //
    //   Γ ⊢ { stmts } diverges
    //  ------------------------ (T-Block-Never)
    //    Γ ⊢ { stmts } : !
    //
    // A block with no tail is a `()`, unless it never gets to its end, say
    // as it ends with a `return`: then it's a `!`. Code that comes after
    // something that diverges never runs, and gets a warning.
    pub(super) fn block(
        &mut self,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        want: Option<&Type>,
    ) -> Result<Type, Error> {
        let scope = self.locals.len();
        let fns: Vec<&FnDecl> = stmts.iter().filter_map(Stmt::as_fn).collect();
        for (i, f) in fns.iter().enumerate() {
            if fns[..i].iter().any(|g| g.name.name == f.name.name) {
                return Err(Error::ty(
                    f.name.span,
                    format!("`{}` is already defined", f.name.name),
                ));
            }
        }
        if !fns.is_empty() {
            let fns = fns.iter().map(|f| self.nested_ids[&f.name.id]).collect();
            self.scopes.push(FnScope { at: scope, fns });
        }
        // If the code before the block diverges, that's for the code
        // around it to warn about.
        let mut warned = self.diverges.is_some();
        for (k, stmt) in stmts.iter().enumerate() {
            if !warned
                && self.diverges.is_some()
                && let Some(span) = stmt_span(stmt)
            {
                self.warnings.push(unreachable_code(span));
                warned = true;
            }
            match stmt {
                Stmt::Fn(f) => {
                    let fix = to_closure(f, stmts, k, tail);
                    self.nested(f, fix)?;
                }
                // Checked with the others, before any function.
                Stmt::Type(_) => {}
                Stmt::Let { pat, ty, init, .. } => {
                    // `let x;`: given its value later, by assignment, which
                    // can only give a whole variable one.
                    let deferred = match (&pat.kind, init) {
                        (_, Some(_)) => None,
                        (PatternKind::Bind(name, _), None) => Some(name),
                        (_, None) => {
                            return Err(Error::ty(
                                pat.span,
                                "a `let` with no value can only declare a variable, like \
                                 `let x;`, as assignment gives a variable its value",
                            ));
                        }
                    };
                    let t = match (ty, init) {
                        (Some(ann), init) => {
                            let t = self.resolve_refined(ann)?;
                            self.let_refinement(pat, ann, &t, init.is_some())?;
                            self.mention(&t);
                            match init {
                                // The `else` of a `let .. else`, which must
                                // be a `!` (`modules::Rewrite::let_else`).
                                Some(init) if self.modules.must_leave.contains(&pat.id) => {
                                    let u = self.synth(init)?;
                                    self.fits(&u, &t, result_span(init), |u, _| {
                                        format!(
                                            "the `else` of a `let .. else` must not finish, but \
                                             this one can, as a `{u}`: end it with `return`, \
                                             `break`, `continue` or a call that returns `!`"
                                        )
                                    })?;
                                }
                                Some(init) => self.check(init, &t)?,
                                None => {}
                            }
                            t
                        }
                        (None, Some(init)) => self.synth(init)?,
                        (None, None) => {
                            let name = deferred.expect("a variable");
                            self.fresh(
                                pat.span,
                                format!("the type of `{name}`"),
                                format!("annotate it, e.g. `let {name}: i64;`"),
                            )
                        }
                    };
                    let mut binds = Vec::new();
                    let p = (self.pattern(pat, &t, None, &mut binds))
                        .map_err(|e| self.slice_meant(e, pat, init.as_deref(), &t))?;
                    self.note_binds(&binds, ty.is_none());
                    binds.iter().for_each(|l| self.bind(l));
                    let t = self.solved(&t);
                    // Only alternatives can be unreachable here. A whole `let`
                    // pattern only is when the value can't exist, like a
                    // `Never` parameter, and then nothing is wrong.
                    let p = [p];
                    let pats = std::slice::from_ref(pat);
                    for r in exhaust::redundant(&self.adts, &t, &p, &[]) {
                        match r {
                            Redundant::Alt(span) => self.warnings.push(unreachable_alt(span, pats)),
                            Redundant::Trim(span, lo, hi) => {
                                self.warnings.push(narrowable(span, lo, hi, pats));
                            }
                            Redundant::Arm(_) => {}
                        }
                    }
                    if let Some(missing) = exhaust::missing(&self.adts, &t, &p) {
                        let message = match self.modules.closure_params.contains(&pat.id) {
                            true => format!(
                                "refutable pattern in closure parameter: `{missing}` not covered; \
                                 take a name, and `match` on it"
                            ),
                            false => format!(
                                "refutable pattern in `let`: `{missing}` not covered; use `match` instead"
                            ),
                        };
                        return Err(Error::ty(pat.span, message));
                    }
                    self.locals.extend(binds);
                }
                Stmt::Expr(e) => {
                    let t = self.synth(e)?;
                    self.dropped.push((e.span, t));
                }
                // Rust's rule, and the reason for it: in
                // `if c { 10 } else { 20 } - x` the `if` is its own statement,
                // and its value would silently be thrown away.
                Stmt::BlockLike(e) => {
                    let t = self.synth(e)?;
                    let what = match e.kind {
                        ExprKind::If(..) => "`if`",
                        ExprKind::Match(..) => "`match`",
                        ExprKind::Loop(..) => "`loop`",
                        _ => "block",
                    };
                    let (start, end) = (e.span.start, e.span.end);
                    self.fits(&t, &Type::Unit, result_span(e), |t, _| {
                        format!(
                            "expected `()`, found `{t}`: this {what} is a statement, so its \
                             value would be lost; add `;` to discard it, or wrap it in \
                             parentheses to use it in an expression"
                        )
                    })
                    .map_err(|err| {
                        err.with_fix(Fix::new(
                            "add `;` to discard the value",
                            vec![Edit::insert(end, ";")],
                        ))
                        .with_fix(Fix::new(
                            "wrap it in parentheses",
                            vec![Edit::insert(start, "("), Edit::insert(end, ")")],
                        ))
                    })?;
                }
            }
        }
        if let (false, Some(_), Some(tail)) = (warned, self.diverges, tail) {
            self.warnings.push(unreachable_code(tail.span));
        }
        let t = match (tail, want) {
            (Some(tail), Some(want)) => {
                self.check(tail, want)?;
                want.clone()
            }
            (Some(tail), None) => self.synth(tail)?,
            (None, _) if self.diverges.is_some() => Type::Never,
            (None, _) => Type::Unit,
        };
        self.end_scope(scope);
        if !fns.is_empty() {
            self.scopes.pop();
        }
        Ok(t)
    }
}

/// The method of `t` that lends what it holds as a `want`, and as what, where
/// a reference to a `t` can be used as one to that: `as_slice` of an array or
/// a `List`, or `as_mut_slice`, and `as_str` of a `String`. Nothing else is
/// used as what it holds: a program's own type says so by a method's name
/// (docs/146-lending-with-ref.md).
pub(super) fn lends_as(t: &Type, want: &Type, mutable: bool) -> Option<(&'static str, Type)> {
    let elem = match (t, want) {
        (Type::Array(elem, _), Type::Slice(_)) => (**elem).clone(),
        (Type::Adt(symbol, _, args), Type::Slice(_)) if symbol == super::LIST => args[0].clone(),
        (Type::Adt(symbol, ..), Type::Str) if symbol == super::STRING && !mutable => {
            return Some(("as_str", Type::Str));
        }
        _ => return None,
    };
    let name = if mutable { "as_mut_slice" } else { "as_slice" };
    Some((name, Type::Slice(Box::new(elem))))
}

/// What a `break` or `continue` goes to.
#[derive(Clone, Debug)]
pub(crate) enum Target {
    Loop(Box<LoopCx>),
    /// The start of a closure's body, which is a function of its own: no
    /// `break` gets out of it.
    Closure,
}

/// A loop being checked.
#[derive(Clone, Debug)]
pub(crate) struct LoopCx {
    label: Option<Label>,
    /// Whether a `break` or `continue` has used its label.
    used: bool,
    /// A `while`, whose `break` can't give a value, rather than a `loop`.
    is_while: bool,
    /// The type of the loop's value wanted from it, when checking.
    want: Option<Type>,
    /// The type of the values its `break`s give it, once one is seen. It
    /// stays `None` if none ever gets out, so then the loop never ends, and
    /// is a `!`.
    value: Option<Type>,
}

/// Where a statement is, if it's code, which runs, rather than a nested
/// function or type.
pub(super) fn stmt_span(stmt: &Stmt) -> Option<Span> {
    match stmt {
        Stmt::Let { span, .. } => Some(*span),
        Stmt::Expr(e) | Stmt::BlockLike(e) => Some(e.span),
        Stmt::Fn(_) | Stmt::Type(_) => None,
    }
}

/// Where variable `name` is first used in `e`, if it is.
pub(crate) fn first_use(e: &Expr, name: &str) -> Option<Span> {
    match &e.kind {
        ExprKind::Var(n, _) if n == name => Some(e.span),
        _ => e.children().into_iter().find_map(|c| first_use(c, name)),
    }
}

/// Where to point when an expression has the wrong type: for a block that's
/// its final expression, not the whole multi-line block.
pub(crate) fn result_span(e: &Expr) -> Span {
    match &e.kind {
        ExprKind::Block(_, Some(tail)) => result_span(tail),
        _ => e.span,
    }
}
