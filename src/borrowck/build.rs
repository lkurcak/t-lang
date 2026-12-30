//! Lowering a checked function body to MIR (see `mir.rs`), and generating
//! the region constraints its types give as it goes: where a value of one
//! type goes into a place of another, the first must be a subtype of the
//! second (`Regions::subtype`); where something is borrowed, the borrow
//! can't outlive what it borrows; where a function is used, what its
//! signature assumes must hold.
//!
//! Every expression is lowered to *write its value into a place*
//! (`expr_into`), or to *be* a place (`place`), or an operand (`operand`).
//! Each statement's temporaries go out of scope at its end. `return`,
//! `break` and `continue` end the statements and scopes they leave,
//! innermost first, on their way to where they go.
//!
//! What's built here is also what runs (see `mir.rs`): once checked, the
//! body is kept, monomorphisation copies it, and the interpreter runs the
//! copies. So the order things happen in, and when memory goes away, is
//! decided here and only here. What running needs and checking doesn't,
//! constants' values, operators' nodes, which arm a `match` takes, rides
//! along where the analyses ignore it.

use super::regions::{AdtInfo, Regions};
use crate::ast::*;
use crate::check::typed::Res;
use crate::check::{Checker, GPU_PTX, first_use};
use crate::error::Span;
use crate::mir::*;
use crate::traits::FN_ONCE;
use crate::traits::{FnKind, SIG};
use crate::types::{AdtKind, Adts, Region, Scheme, Subst, Type, struct_fields, variant_fields};
use std::collections::HashMap;

/// A borrow: of `place`, `&mut` or not, for as long as region variable
/// `region` says, made at `point`.
#[derive(Clone)]
pub(crate) struct Loan {
    pub(crate) place: Place,
    pub(crate) mutable: bool,
    pub(crate) region: usize,
    pub(crate) point: Point,
    pub(crate) span: Span,
    /// For a closure's capture short of a place its body names, why
    /// (`Captured::cut`), as a note on a clash with it says.
    pub(crate) why: Option<String>,
    /// Of the place alone, not what it points to: only giving it, or a
    /// place it's in, a new value, moving it or lending it `&mut` clashes.
    /// A `match` with guards holds one of each reference or box what it
    /// matches is found through (lemma G2 of docs/129-guards.md).
    pub(crate) shallow: bool,
}

/// A place a borrow an argument waits for is found through (lemma A5 of
/// docs/83-sources.md): a reference or box it dereferences. From where the
/// argument is (`from`) until the borrows are taken (`until`), nothing may
/// give it a new value, so that finding the place then finds the one it
/// would have where the argument is. The statements in between are the
/// later arguments', in the block `from` is in and those made from
/// `first_block` on.
pub(crate) struct Pin {
    pub(crate) place: Place,
    /// The place borrowed, through it.
    pub(crate) borrowed: Place,
    pub(crate) from: Point,
    pub(crate) first_block: usize,
    pub(crate) until: Option<Point>,
    /// The argument's.
    pub(crate) span: Span,
}

/// An argument of a call, worked out: a value, or a place to borrow,
/// `&mut` or not, just before the call (see `Builder::call_into`), and
/// maybe then coerced, as the checker says: reborrowed through `.0` more
/// `*`s, `&mut` if `.1`.
pub(crate) enum Arg {
    Value(Operand, Type, Span),
    /// The last is the text of the place, if the program writes the borrow
    /// as a `&mut` (`StmtNote::Borrow`).
    Borrow(Place, bool, Option<(usize, bool)>, Span, Option<String>),
}

/// A closure found in the body: its code, its type there, and where it is.
pub(crate) struct ClosureUse<'a> {
    pub(crate) lambda: &'a Lambda,
    pub(crate) ty: Type,
    pub(crate) span: Span,
}

pub(crate) struct Builder<'a> {
    pub(crate) cx: &'a Checker,
    /// The checker's structs and enums, with what the equality bounds in
    /// scope say in terms of this body's regions (see `Builder::new`).
    adts: &'a Adts,
    pub(crate) info: &'a AdtInfo,
    pub(crate) body: Body,
    pub(crate) regions: Regions,
    pub(crate) loans: Vec<Loan>,
    /// What the borrows arguments wait for go through (`Pin`).
    pub(crate) pins: Vec<Pin>,
    pub(crate) closures: Vec<ClosureUse<'a>>,
    /// Is the body a closure's?
    pub(crate) closure: bool,
    /// The regions of the types its opaque types stand for, each of which
    /// must be one of its lifetimes (see `borrowck::member_constraints`),
    /// with where the opaque type is written, and as what.
    pub(crate) members: Vec<(usize, Span, String)>,
    block: Bb,
    /// The locals of each scope being lowered, innermost last.
    scopes: Vec<Scope>,
    /// The temporaries of each statement being lowered, innermost last.
    temps: Vec<Vec<Local>>,
    /// Each variable's local, by its id.
    vars: HashMap<NodeId, Local>,
    /// In a `match` arm's guard, where each variable its pattern binds is,
    /// by its id: read through a reference to where it'll be bound from,
    /// `*v`, or that reference, `v`, for one bound by reference (lemma G1
    /// of docs/129-guards.md).
    in_guard: HashMap<NodeId, Place>,
    /// Each reference a guard reads a variable through (`in_guard`), with
    /// the variable's name and whether it's bound by value, for messages,
    /// which write `*v` as the variable, or `v` for one bound by reference.
    pub(crate) views: HashMap<Local, (String, bool)>,
    /// What each const pattern of the `match` being lowered compares with,
    /// worked out before it, by the pattern's id (`Builder::const_values`).
    consts: HashMap<NodeId, Local>,
    /// In a closure's body, where each place it captured is, by the
    /// variable's id, with the fields and `*`s from the variable to it:
    /// `*(*env).x` for one captured by reference, and `(*env).x` or
    /// `env.x` for one captured by value.
    captured: HashMap<NodeId, Vec<(Vec<Proj>, Place)>>,
    /// The loops being lowered, innermost last.
    loops: Vec<LoopFrame>,
    /// Each temporary that holds a value used as a place, `get(p)` of
    /// `get(p).x`, and the expression, which messages write it as.
    pub(crate) held: HashMap<Local, &'a Expr>,
    /// Each temporary that `lent` made, and the expression it's of.
    pub(crate) lent_as: HashMap<Local, &'a Expr>,
    /// Whether control can get to each block, as far as is known: a block
    /// is lowered after every block that jumps to it but those that jump
    /// back to the start of a loop, which control gets to anyway.
    live: Vec<bool>,
    /// What the refinement checker needs to know of the body besides.
    pub(crate) notes: Notes,
}

/// A scope's locals, and how many statements were being lowered when it
/// started: those it's inside.
struct Scope {
    locals: Vec<Local>,
    temps: usize,
}

/// A loop being lowered: its label, if it has one, where a `continue` and
/// a `break` in it go, where a `break` puts the value it gives a `loop`,
/// and how many scopes and statements it's inside, which those leave the
/// rest of.
struct LoopFrame {
    label: Option<String>,
    head: Bb,
    after: Bb,
    dest: Option<Place>,
    scopes: usize,
    temps: usize,
    /// Its `Notes::loops`.
    note: usize,
}

impl<'a> Builder<'a> {
    /// Is local `l` the iterator a `for` goes through, named or not
    /// (`modules::Rewrite::for_loop`)?
    pub(crate) fn for_iterator(&self, l: Local) -> bool {
        (self.notes.ids.get(l.0).copied().flatten()).is_some_and(|id| self.cx.is_for_iterator(id))
    }

    /// A builder for a body whose regions are `regions`. `adts` must be
    /// `local_adts` of them: projections normalised by an equality bound in
    /// scope get the bound's regions, which are universal regions of the
    /// body, and so must already be numbered as its variables.
    pub(crate) fn new(
        cx: &'a Checker,
        adts: &'a Adts,
        info: &'a AdtInfo,
        regions: Regions,
    ) -> Builder<'a> {
        Builder {
            cx,
            adts,
            info,
            body: Body {
                locals: Vec::new(),
                blocks: vec![Block::default()],
                params: 0,
                env: Vec::new(),
                changed_by_closures: Vec::new(),
                unique_by_closures: Vec::new(),
                heads: Vec::new(),
                drop_uses: Default::default(),
                refinements: Vec::new(),
                unsafe_blocks: Vec::new(),
                guesses: Vec::new(),
                unrun: Vec::new(),
            },
            regions,
            loans: Vec::new(),
            pins: Vec::new(),
            closures: Vec::new(),
            closure: false,
            members: Vec::new(),
            block: Bb(0),
            scopes: vec![Scope {
                locals: Vec::new(),
                temps: 0,
            }],
            temps: Vec::new(),
            vars: HashMap::new(),
            in_guard: HashMap::new(),
            views: HashMap::new(),
            consts: HashMap::new(),
            captured: HashMap::new(),
            loops: Vec::new(),
            held: HashMap::new(),
            lent_as: HashMap::new(),
            live: vec![true],
            notes: Notes::default(),
        }
    }

    pub(crate) fn adts(&self) -> &'a Adts {
        self.adts
    }

    /// The function's return place and parameters, of these types, with
    /// regions numbered. Parameters are named by `params`: their names and
    /// ids. For a closure's body, the closure comes first, `env`, of type
    /// `env_ty`: by `&`, `&mut` or by value as `env_ref` says, holding
    /// what it captured, `vars`, written at `span`.
    pub(crate) fn signature(
        &mut self,
        ret: Type,
        params: &[(String, NodeId, Type)],
        env: Option<(Type, Option<bool>, Vec<EnvVar>, Span)>,
    ) {
        self.new_local(ret, LocalKind::Return, None, Span::new(0, 0));
        if let Some((env_ty, by_ref, vars, span)) = env {
            let l = self.new_local(env_ty, LocalKind::Env, None, span);
            // Taking apart a closure that's called by value, as its body
            // does what it likes with what it owns.
            self.body.locals[l.0].mutable = true;
            self.scope().push(l);
            for (i, v) in vars.iter().enumerate() {
                let mut p = Place::local(l);
                if by_ref.is_some() {
                    p = p.project(Proj::Deref);
                }
                p = p.project(Proj::Field(i));
                if v.capture != Capture::Value {
                    p = p.project(Proj::Deref);
                }
                self.captured
                    .entry(v.id)
                    .or_default()
                    .push((v.path.clone(), p));
            }
            self.body.env = vars;
        }
        for (name, id, ty) in params {
            let bind = &self.cx.typed().binds[id];
            let (mutable, mut_span, by_ref) = (bind.mutable, bind.mut_span, bind.by_ref);
            let l = self.new_local(ty.clone(), LocalKind::Param, Some(name.clone()), bind.span);
            self.body.locals[l.0].mutable = mutable;
            self.body.locals[l.0].mut_span = mut_span;
            self.body.locals[l.0].by_ref = by_ref;
            self.notes.ids[l.0] = Some(*id);
            self.vars.insert(*id, l);
            self.scope().push(l);
        }
        self.body.params = self.body.locals.len() - 1;
    }

    /// Lowers `body` as what the function returns, then drops the
    /// parameters, and returns. Code control can't get to, like that after
    /// a `return`, is left out, as it never runs.
    pub(crate) fn lower(&mut self, body: &'a Expr) {
        self.temps.push(Vec::new());
        self.expr_into(body, &Place::local(RETURN));
        self.end_temps(body.span);
        let params = std::mem::take(&mut self.scopes[0].locals);
        let end = Span::new(body.span.end.saturating_sub(1), body.span.end);
        for l in params.into_iter().rev() {
            self.push(StmtKind::Dead(l), end);
        }
        let at = crate::check::result_span(body);
        self.notes.returns.insert(self.block, (at, true));
        self.terminate(Term::Return);
        self.prune();
    }

    /// Empties the blocks control never gets to, and forgets the loans made
    /// in them: what's left of an expression that a jump in it leaves, like
    /// the `&x` of `f(return 1, &x)`.
    fn prune(&mut self) {
        let reached = self.body.blank_unreached();
        self.loans.retain(|l| reached[l.point.block.0]);
    }

    /// The innermost scope's locals.
    fn scope(&mut self) -> &mut Vec<Local> {
        &mut self.scopes.last_mut().expect("a scope").locals
    }

    fn push_scope(&mut self) {
        let temps = self.temps.len();
        self.scopes.push(Scope {
            locals: Vec::new(),
            temps,
        });
    }

    fn new_local(&mut self, ty: Type, kind: LocalKind, name: Option<String>, span: Span) -> Local {
        self.body.locals.push(LocalDecl {
            ty,
            kind,
            mutable: kind == LocalKind::Temp || kind == LocalKind::Return,
            name,
            span,
            mut_span: None,
            by_ref: None,
            deferred: false,
            of_static: None,
        });
        self.notes.ids.push(None);
        Local(self.body.locals.len() - 1)
    }

    /// A new temporary of type `ty`, for the value of what's at `span`,
    /// which goes out of scope at the end of the statement.
    fn temp(&mut self, ty: Type, span: Span) -> Local {
        let l = self.new_local(ty, LocalKind::Temp, None, span);
        match self.temps.last_mut() {
            Some(temps) => temps.push(l),
            None => self.scope().push(l),
        }
        l
    }

    fn point(&self) -> Point {
        Point {
            block: self.block,
            index: self.body.blocks[self.block.0].stmts.len(),
        }
    }

    fn push(&mut self, kind: StmtKind, span: Span) {
        self.body.blocks[self.block.0]
            .stmts
            .push(Statement { kind, span });
    }

    fn new_block(&mut self) -> Bb {
        self.body.blocks.push(Block::default());
        self.live.push(false);
        Bb(self.body.blocks.len() - 1)
    }

    fn terminate(&mut self, t: Term) {
        let block = &mut self.body.blocks[self.block.0];
        if block.term.is_some() {
            return;
        }
        block.term = Some(t);
        if self.live[self.block.0] {
            for b in self.body.successors(self.block) {
                self.live[b.0] = true;
            }
        }
    }

    /// Can control get to what's being lowered? Not after a jump, until
    /// somewhere another path gets to. Code it can't get to never runs, so
    /// it isn't lowered, or borrow checked.
    fn reachable(&self) -> bool {
        self.live[self.block.0]
    }

    fn goto(&mut self, b: Bb) {
        self.terminate(Term::Goto(b));
    }

    /// Writes `value`, of type `ty`, to `place`, which needs `ty` to be a
    /// subtype of the place's type.
    fn assign(&mut self, place: &Place, value: Rvalue, ty: &Type, span: Span, declare: bool) {
        let want = self.place_ty(place);
        self.regions.subtype(self.info, ty, &want, span);
        self.push(
            StmtKind::Assign {
                place: place.clone(),
                value,
                declare,
            },
            span,
        );
    }

    /// Ends the innermost statement, the one at `span`: its temporaries go
    /// out of scope, the last made first, right after it.
    fn end_temps(&mut self, span: Span) {
        let temps = self.temps.pop().expect("a statement");
        for l in temps.into_iter().rev() {
            self.push(StmtKind::Dead(l), Span::new(span.end, span.end));
        }
    }

    /// Ends the innermost scope, of the block at `span`: its locals go out
    /// of scope, the last declared first, at its `}`.
    fn end_scope(&mut self, span: Span) {
        let locals = self.scopes.pop().expect("a scope").locals;
        let end = Span::new(span.end.saturating_sub(1), span.end);
        for l in locals.into_iter().rev() {
            self.push(StmtKind::Dead(l), end);
        }
    }

    /// The type of expression `e`, as the checker found it, with a new
    /// region variable for each region in it.
    /// The type of `e`'s value: if it's a closure used as a function
    /// (*reified*), the function's.
    fn ty(&mut self, e: &Expr) -> Type {
        let t = self.unreified_ty(e);
        match self.cx.typed().reified.get(&e.id) {
            Some(symbol) => self.cx.traits().closures[symbol].sig_at(&t),
            None => t,
        }
    }

    /// The type of `e`, before it's reified, if it is: the closure's.
    fn unreified_ty(&mut self, e: &Expr) -> Type {
        let t = self.cx.typed().exprs.get(&e.id);
        let t = self
            .cx
            .solution(t.expect("the checker saw every expression"));
        self.regions.fresh_regions(&t)
    }

    /// The type of what's at `place`.
    pub(crate) fn place_ty(&self, place: &Place) -> Type {
        let mut t = self.body.locals[place.local.0].ty.clone();
        for p in &place.proj {
            t = project(self.adts(), &t, *p);
        }
        t
    }

    // Expressions.

    /// Lowers `e` to write its value to `dest`.
    fn expr_into(&mut self, e: &'a Expr, dest: &Place) {
        if !self.reachable() {
            return;
        }
        if self.is_coerced(e) {
            let (o, t) = self.operand(e);
            self.assign(dest, Rvalue::Use(o), &t, e.span, false);
            return;
        }
        self.expr_into_uncoerced(e, dest);
    }

    fn expr_into_uncoerced(&mut self, e: &'a Expr, dest: &Place) {
        if !self.reachable() {
            return;
        }
        let span = e.span;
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
            // A string literal's region is a new variable, constrained by
            // nothing but its uses: its bytes are there as long as the
            // program runs, so it may be as long as any of them needs.
            ExprKind::Int(..)
            | ExprKind::Float(..)
            | ExprKind::Bool(_)
            | ExprKind::Char(_)
            | ExprKind::Str(_)
            | ExprKind::ByteStr(_)
            | ExprKind::Unit => {
                let t = self.ty(e);
                let c = self.literal(e);
                self.assign(dest, Rvalue::Use(Operand::Const(c)), &t, span, false);
            }
            // A C string literal is its struct, of its bytes and the 0 after
            // them, which is the one `CStr`'s field says there is.
            ExprKind::CStr(text) => {
                let t = self.ty(e);
                let mut bytes = text.as_bytes().to_vec();
                bytes.push(0);
                let o = Operand::Const(Const::Bytes(bytes));
                let value = Rvalue::Aggregate(Agg::Struct, t.erased(), vec![o]);
                self.assign(dest, value, &t, span, false);
            }
            // `-` of a literal is a literal: `-128` is an `i8`, though `128`
            // isn't.
            ExprKind::Unary(UnOp::Neg, x) if let ExprKind::Int(n, _) = x.kind => {
                let t = self.ty(e);
                let c = Const::Int(-i128::from(n), self.erased_ty(x));
                (self.notes.stmts).insert(self.point(), StmtNote::Negated(e.id));
                self.assign(dest, Rvalue::Use(Operand::Const(c)), &t, span, false);
            }
            ExprKind::Var(..) | ExprKind::Field(..) | ExprKind::Unary(UnOp::Deref, _) => {
                let (o, t) = self.operand(e);
                self.assign(dest, Rvalue::Use(o), &t, span, false);
            }
            ExprKind::Unary(op @ (UnOp::Ref | UnOp::RefMut), x) => {
                let p = self.lent(x);
                let (r, t) = self.borrow(&p, *op == UnOp::RefMut, span);
                if *op == UnOp::RefMut {
                    let text = crate::pretty::expr_text(x);
                    self.notes
                        .stmts
                        .insert(self.point(), StmtNote::Borrow(text));
                }
                self.assign(
                    dest,
                    Rvalue::Ref(r, *op == UnOp::RefMut, p),
                    &t,
                    span,
                    false,
                );
            }
            ExprKind::Unary(op, x) => {
                let (o, _) = self.operand(x);
                let t = self.ty(e);
                self.assign(dest, Rvalue::Unary(*op, o, e.id), &t, span, false);
            }
            // An integer, which is `Copy`, as the same number.
            ExprKind::As(x, _) => {
                let (o, _) = self.operand(x);
                let t = self.ty(e);
                let value = Rvalue::Cast(o, t.erased(), e.id);
                self.assign(dest, value, &t, span, false);
            }
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or), l, r) => {
                self.expr_into(l, dest);
                let (rhs, join) = (self.new_block(), self.new_block());
                let test = Operand::Copy(dest.clone());
                match op {
                    BinOp::And => self.terminate(Term::Branch(test, rhs, join)),
                    _ => self.terminate(Term::Branch(test, join, rhs)),
                }
                self.block = rhs;
                self.expr_into(r, dest);
                self.goto(join);
                self.block = join;
            }
            // Looked at where they are, not used up: `==` and `<` borrow.
            ExprKind::Binary(
                op @ (BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge),
                l,
                r,
            ) => {
                let after = self.quiet(r);
                let mut l = self.place(l);
                // The left side is what it is now, whatever the right does
                // (lemma E1 of docs/91-evaluation-order.md): read now if
                // it's `Copy`, and else borrowed now, so the right can't
                // change it.
                if !after && self.reachable() {
                    let t = self.place_ty(&l);
                    l = match self.cx.is_copy(&t) {
                        true => {
                            let tmp = self.temp(t.clone(), span);
                            let value = Rvalue::Use(Operand::Copy(l));
                            self.assign(&Place::local(tmp), value, &t, span, false);
                            Place::local(tmp)
                        }
                        false => {
                            let (region, rt) = self.borrow(&l, false, span);
                            let tmp = self.temp(rt.clone(), span);
                            let value = Rvalue::Ref(region, false, l);
                            self.assign(&Place::local(tmp), value, &rt, span, false);
                            Place::local(tmp).project(Proj::Deref)
                        }
                    };
                }
                // As what the left side is, which it may be coerced to.
                let r = self.lent(r);
                let (lt, rt) = (self.place_ty(&l), self.place_ty(&r));
                self.regions.same(self.info, &lt, &rt, span);
                let value = Rvalue::Binary(*op, Operand::Copy(l), Operand::Copy(r), e.id);
                self.assign(dest, value, &Type::Bool, span, false);
            }
            ExprKind::Binary(op, l, r) => {
                let after = self.quiet(r);
                let (l, _) = self.operand_before(l, after);
                let (r, _) = self.operand(r);
                let t = self.ty(e);
                self.assign(dest, Rvalue::Binary(*op, l, r, e.id), &t, span, false);
            }
            // A call of a closure, or of what a bound says can be called:
            // with it for a receiver, as a method's, borrowed for `Fn` and
            // `FnMut` and taken for `FnOnce`, through any references to it.
            // What it takes and gives is what its type's signature says,
            // with the regions it has here.
            ExprKind::Call(callee, args)
                if let Some(&(derefs, kind)) = self.cx.typed().calls.get(&e.id) =>
            {
                let mut recv = self.place(callee);
                for _ in 0..derefs {
                    recv = recv.project(Proj::Deref);
                }
                let t = self.place_ty(&recv);
                let sig = Type::Proj(Box::new(t.clone()), FN_ONCE.into(), SIG.into());
                let Type::Fn(mut sig) = self.adts().normalise(&sig) else {
                    unreachable!("`{t}` can be called")
                };
                let (receiver, recv_ty) = match kind {
                    FnKind::FnOnce => {
                        let (o, ot) = self.use_place(recv, callee.span);
                        (Arg::Value(o, ot.clone(), callee.span), ot)
                    }
                    kind => {
                        let m = kind == FnKind::FnMut;
                        let r = Region::Var(self.regions.fresh());
                        let rt = Type::Ref(r, m, Box::new(t));
                        (Arg::Borrow(recv, m, None, callee.span, None), rt)
                    }
                };
                sig.params.insert(0, recv_ty);
                self.call_into(
                    Operand::Const(Const::Receiver(kind)),
                    Type::Fn(sig),
                    Some(receiver),
                    args,
                    dest,
                    (span, e.id),
                );
            }
            // `core::gpu::ptx()`: the PTX of the kernels of the package
            // it's called in, as a C string, as a `c"..."` literal is one,
            // whose bytes the build makes (docs/114-kernels.md).
            ExprKind::Call(f, _) if self.is_gpu_ptx(f.id) => self.gpu_ptx(e, dest),
            ExprKind::Variant(_, _, _, _, true) if self.is_gpu_ptx(e.id) => self.gpu_ptx(e, dest),
            ExprKind::Call(f, args) => {
                let (f, ft) = self.operand(f);
                self.call_into(f, ft, None, args, dest, (span, e.id));
            }
            // The receiver first: what's before the `.`, through its `*`s,
            // borrowed if the method takes `&self` or `&mut self`, which,
            // like any borrow passed, happens after the arguments.
            ExprKind::MethodCall(x, _, _, args) => {
                let (res, derefs, autoref) = self.cx.typed().methods[&e.id].clone();
                let Res::Fn(symbol, targs) = res else {
                    unreachable!("a method is a function")
                };
                let ft = self.fn_value(&symbol, &targs, span);
                let mut recv = self.place(x);
                for _ in 0..derefs {
                    recv = recv.project(Proj::Deref);
                }
                let receiver = match autoref {
                    Some(m) => {
                        let text = (m && derefs == 0).then(|| crate::pretty::expr_text(x));
                        Arg::Borrow(recv, m, None, x.span, text)
                    }
                    None => {
                        let (o, t) = self.use_place(recv, x.span);
                        Arg::Value(o, t, x.span)
                    }
                };
                let f = Operand::Const(self.fn_const(&symbol, &targs));
                self.call_into(f, ft, Some(receiver), args, dest, (span, e.id));
            }
            // A `for`'s `IntoIterator::into_iter(it)` of an iterator `it`:
            // `it` itself, by the one impl an iterator has, whose body is
            // `self` (lemma F1 of docs/73-for-over-collections.md). Left
            // out, so a fact about `it` is one about what the loop goes
            // through, as `0..n`'s end is. Only where the call's type is
            // seen to be `it`'s, as it is by that impl.
            ExprKind::Variant(_, _, _, args, true)
                if self.cx.is_for_head(e.id)
                    && self.erased_ty(e) == self.erased_ty(&args[0])
                    && self.cx.implements_iterator(&self.erased_ty(&args[0])) =>
            {
                self.expr_into(&args[0], dest);
            }
            // A path to a method: the method, as a function, maybe called.
            ExprKind::Variant(_, _, _, args, parens)
                if let Some(Res::Fn(symbol, targs)) = self.cx.typed().vars.get(&e.id) =>
            {
                let ft = self.fn_value(symbol, targs, span);
                let f = Operand::Const(self.fn_const(symbol, targs));
                match parens {
                    true => self.call_into(f, ft, None, args, dest, (span, e.id)),
                    false => self.assign(dest, Rvalue::Use(f), &ft, span, false),
                }
            }
            ExprKind::If(c, then, els) => {
                let test = self.condition(c);
                let (yes, no, join) = (self.new_block(), self.new_block(), self.new_block());
                self.terminate(Term::Branch(test, yes, no));
                self.block = yes;
                self.expr_into(then, dest);
                self.goto(join);
                self.block = no;
                match els {
                    Some(els) => self.expr_into(els, dest),
                    None => {
                        let unit = Rvalue::Use(Operand::Const(Const::Unit));
                        self.assign(dest, unit, &Type::Unit, span, false);
                    }
                }
                self.goto(join);
                self.block = join;
            }
            ExprKind::While(label, c, inv, body) => {
                self.loop_into(label, Some(c), inv.as_deref(), body, None, span);
                let unit = Rvalue::Use(Operand::Const(Const::Unit));
                self.assign(dest, unit, &Type::Unit, span, false);
            }
            ExprKind::Loop(label, inv, body) => {
                self.loop_into(label, None, inv.as_deref(), body, Some(dest), span)
            }
            // The value goes where the function's result does, then
            // everything in scope goes away, the parameters too.
            ExprKind::Return(value) => {
                let ret = Place::local(RETURN);
                match value {
                    Some(v) => self.expr_into(v, &ret),
                    None => self.assign(
                        &ret,
                        Rvalue::Use(Operand::Const(Const::Unit)),
                        &Type::Unit,
                        span,
                        false,
                    ),
                }
                self.unwind(0, 0, span);
                let at = value.as_ref().map_or(span, |v| v.span);
                self.notes.returns.insert(self.block, (at, false));
                self.diverge(Term::Return);
            }
            ExprKind::Break(label, value) => {
                let lp = self.target(label);
                let (after, scopes, temps) = (lp.after, lp.scopes, lp.temps);
                if let Some(dest) = lp.dest.clone() {
                    match value {
                        Some(v) => self.expr_into(v, &dest),
                        None => {
                            let unit = Rvalue::Use(Operand::Const(Const::Unit));
                            self.assign(&dest, unit, &Type::Unit, span, false);
                        }
                    }
                }
                self.unwind(scopes, temps, span);
                self.diverge(Term::Goto(after));
            }
            ExprKind::Continue(label) => {
                let lp = self.target(label);
                let (head, scopes, temps, note) = (lp.head, lp.scopes, lp.temps, lp.note);
                self.unwind(scopes, temps, span);
                self.notes.loops[note].continues.insert(self.block, span);
                self.diverge(Term::Goto(head));
            }
            // The value first, then the place, as in Rust.
            ExprKind::Assign(op, place, value) => {
                let (mut v, vt) = self.operand(value);
                // The value comes first, so it's read before a call in the
                // place, as `index_mut` in `s[0] = s[1]`, borrows anything.
                if calls_in(place) && matches!(v, Operand::Copy(_)) {
                    let tmp = self.temp(vt.clone(), value.span);
                    self.assign(&Place::local(tmp), Rvalue::Use(v), &vt, value.span, false);
                    v = Operand::Move(Place::local(tmp));
                }
                let p = self.place(place);
                let note = StmtNote::Assign {
                    value: value.span,
                    place: crate::pretty::expr_text(place),
                };
                self.notes.stmts.insert(self.point(), note);
                match op {
                    Some(op) => {
                        let value = Rvalue::Binary(*op, Operand::Copy(p.clone()), v, e.id);
                        self.assign(&p, value, &vt, span, false);
                    }
                    None => self.assign(&p, Rvalue::Use(v), &vt, span, false),
                }
                let unit = Rvalue::Use(Operand::Const(Const::Unit));
                self.assign(dest, unit, &Type::Unit, span, false);
            }
            ExprKind::Block(stmts, tail) => self.block(stmts, tail.as_deref(), dest, span),
            ExprKind::Unsafe(block) => {
                self.body.unsafe_blocks.push(span);
                self.expr_into_uncoerced(block, dest)
            }
            // Lowered as it would be if it were run, its temporaries gone
            // before its end, so that nothing outside it names one.
            ExprKind::By(call) => {
                let (k, first) = (self.body.unrun.len(), self.body.locals.len());
                self.push(StmtKind::By(k), span);
                self.temps.push(Vec::new());
                let t = self.ty(call);
                let value = self.temp(t, call.span);
                self.expr_into(call, &Place::local(value));
                self.end_temps(call.span);
                self.push(StmtKind::Done(k), span);
                self.body.unrun.push(first..self.body.locals.len());
                let unit = Rvalue::Use(Operand::Const(Const::Unit));
                self.assign(dest, unit, &Type::Unit, span, false);
            }
            ExprKind::StructLit(_, _, inits) => {
                let t = self.ty(e);
                self.regions.well_formed(self.adts(), self.info, &t, span);
                let fields = struct_fields(self.adts(), &t).expect("a struct");
                let mut ops: Vec<Option<Operand>> = vec![None; fields.len()];
                let mut spans = vec![span; fields.len()];
                for (k, init) in inits.iter().enumerate() {
                    let i = fields.iter().position(|(f, _)| *f == init.name.name);
                    let i = i.expect("the checker found the field");
                    spans[i] = init.value.span;
                    let after = inits[k + 1..].iter().all(|i| self.quiet(&i.value));
                    let (o, ot) = self.operand_before(&init.value, after);
                    self.regions
                        .subtype(self.info, &ot, &fields[i].1, init.value.span);
                    ops[i] = Some(o);
                }
                let ops = ops.into_iter().map(|o| o.expect("every field")).collect();
                let note = StmtNote::Operands(spans, Vec::new());
                self.notes.stmts.insert(self.point(), note);
                self.assign(
                    dest,
                    Rvalue::Aggregate(Agg::Struct, t.erased(), ops),
                    &t,
                    span,
                    false,
                );
            }
            // `Box::new(x)`: the one expression of a box type that names
            // one, as no struct or enum is one.
            ExprKind::Variant(_, _, _, args, ..) if matches!(self.ty(e), Type::Box(_)) => {
                let t = self.ty(e);
                let Type::Box(inner) = &t else {
                    unreachable!("`Box::new` makes a box")
                };
                let (o, ot) = self.operand(&args[0]);
                self.regions.subtype(self.info, &ot, inner, args[0].span);
                self.notes.sites.insert(self.point(), e.id);
                self.assign(
                    dest,
                    Rvalue::Aggregate(Agg::Box, t.erased(), vec![o]),
                    &t,
                    span,
                    false,
                );
            }
            ExprKind::Variant(_, _, variant, args, ..) => {
                let t = self.ty(e);
                self.regions.well_formed(self.adts(), self.info, &t, span);
                let i = variant_index(self.adts(), &t, &variant.name);
                let fields = variant_fields(self.adts(), &t, i);
                let mut ops = Vec::new();
                for (k, (a, f)) in args.iter().zip(&fields).enumerate() {
                    let after = args[k + 1..].iter().all(|a| self.quiet(a));
                    let (o, ot) = self.operand_before(a, after);
                    self.regions.subtype(self.info, &ot, f, a.span);
                    ops.push(o);
                }
                let spans = args.iter().map(|a| a.span).collect();
                let note = StmtNote::Operands(spans, Vec::new());
                self.notes.stmts.insert(self.point(), note);
                self.assign(
                    dest,
                    Rvalue::Aggregate(Agg::Variant(i), t.erased(), ops),
                    &t,
                    span,
                    false,
                );
            }
            // A struct literal of the struct a tuple is taken for, its
            // fields in order (lemma T1 of docs/58-tuples.md).
            ExprKind::Tuple(items) => {
                let t = self.ty(e);
                let Type::Tuple(ts) = &t else {
                    unreachable!("a tuple literal makes a tuple")
                };
                let mut ops = Vec::new();
                for (k, (a, et)) in items.iter().zip(ts).enumerate() {
                    let after = items[k + 1..].iter().all(|a| self.quiet(a));
                    let (o, ot) = self.operand_before(a, after);
                    self.regions.subtype(self.info, &ot, et, a.span);
                    ops.push(o);
                }
                self.assign(
                    dest,
                    Rvalue::Aggregate(Agg::Struct, t.erased(), ops),
                    &t,
                    span,
                    false,
                );
            }
            ExprKind::Array(items) => {
                let t = self.ty(e);
                let Type::Array(elem, _) = &t else {
                    unreachable!("an array literal makes an array")
                };
                let mut ops = Vec::new();
                for (k, a) in items.iter().enumerate() {
                    let after = items[k + 1..].iter().all(|a| self.quiet(a));
                    let (o, ot) = self.operand_before(a, after);
                    self.regions.subtype(self.info, &ot, elem, a.span);
                    ops.push(o);
                }
                self.assign(
                    dest,
                    Rvalue::Aggregate(Agg::Array, t.erased(), ops),
                    &t,
                    span,
                    false,
                );
            }
            // `[v; n]` copies `v`, which is `Copy`; `n` is a constant.
            ExprKind::Repeat(v, _) => {
                let t = self.ty(e);
                let Type::Array(elem, _) = &t else {
                    unreachable!("a repeat makes an array")
                };
                let (o, ot) = self.operand(v);
                self.regions.subtype(self.info, &ot, elem, v.span);
                self.assign(
                    dest,
                    Rvalue::Aggregate(Agg::Repeat, t.erased(), vec![o]),
                    &t,
                    span,
                    false,
                );
            }
            ExprKind::Match(scrutinee, arms) => self.match_into(scrutinee, arms, dest, span),
            // A closure that captures is a struct of what it captures: a
            // reference to each variable, borrowed here for as long as the
            // closure lasts, or its value, moved or copied in.
            ExprKind::Lambda(l) => {
                let t = self.unreified_ty(e);
                let captures = self.cx.typed().modes.get(&l.id).cloned();
                let fields = struct_fields(self.adts(), &t).unwrap_or_default();
                let mut ops = Vec::new();
                for (i, c) in captures.iter().flatten().enumerate() {
                    let (id, mode) = (&c.var, &c.mode);
                    let place = self.captured_place(*id, &c.path);
                    let name = &self.cx.typed().binds[id].name;
                    let at = first_use(&l.body, name).unwrap_or(l.body.span);
                    let (o, ot) = match mode {
                        Capture::Value => self.use_place(place, at),
                        Capture::Ref | Capture::Mut | Capture::Unique => {
                            let m = *mode != Capture::Ref;
                            match mode {
                                Capture::Mut => self.body.changed_by_closures.push(at),
                                Capture::Unique => self.body.unique_by_closures.push(at),
                                _ => {}
                            }
                            let (r, rt) = self.borrow(&place, m, at);
                            if let Some(loan) = self.loans.last_mut() {
                                loan.why = c.cut.clone();
                            }
                            let tmp = self.temp(rt.clone(), at);
                            let value = Rvalue::Ref(r, m, place);
                            self.assign(&Place::local(tmp), value, &rt, at, false);
                            (Operand::Move(Place::local(tmp)), rt)
                        }
                    };
                    self.regions.subtype(self.info, &ot, &fields[i].1, at);
                    ops.push(o);
                }
                self.closures.push(ClosureUse {
                    lambda: l,
                    ty: t.clone(),
                    span,
                });
                let value = Rvalue::Aggregate(Agg::Closure(l.id), t.erased(), ops);
                self.assign(dest, value, &t, span, false);
            }
        }
    }

    /// The references and boxes `place` is found through, each a place
    /// that `place` dereferences, outermost first.
    fn through(&self, place: &Place) -> Vec<Place> {
        let mut t = self.body.locals[place.local.0].ty.clone();
        let mut through = Vec::new();
        for (i, p) in place.proj.iter().enumerate() {
            if *p == Proj::Deref && matches!(t, Type::Ref(..) | Type::Box(_)) {
                through.push(Place {
                    local: place.local,
                    proj: place.proj[..i].to_vec(),
                });
            }
            t = project(self.adts(), &t, *p);
        }
        through
    }

    /// Pins what place `place`, an argument's borrow that waits for the
    /// later arguments, is found through (`Pin`): each reference or box it
    /// dereferences, read here, where the argument is (so a `&mut` to it
    /// in use here clashes: `loans::check`), and changed by none of the
    /// later arguments (`loans::pins`). Nothing's added to the body: what
    /// runs is as before.
    fn pin(&mut self, place: &Place, span: Span) {
        let (from, first_block) = (self.point(), self.body.blocks.len());
        for q in self.through(place) {
            self.pins.push(Pin {
                place: q,
                borrowed: place.clone(),
                from,
                first_block,
                until: None,
                span,
            });
        }
    }

    /// A call of `f`, of type `ft`, with arguments `args`, after `first`
    /// if there is one: a method's receiver, or what's called, for a
    /// closure or what a bound says can be called.
    ///
    /// The arguments are worked out in order, but a borrow of a place,
    /// `&v` or `&mut v`, is only taken once they all have been, just
    /// before the call: `v.push(v.len())` is `let n = v.len(); v.push(n)`.
    /// Only the borrow waits. What the place is made from, if it isn't a
    /// variable's (`&mut make().f`), is worked out in order, so nothing a
    /// program does happens later than it's written. And finding a place
    /// is only following fields and `*`s, whose references and boxes the
    /// later arguments may not change (`pin`, lemma A5 of
    /// docs/83-sources.md), so when it's done can't be seen, except by the
    /// borrow checker, which then sees no clash.
    ///
    /// And as this is what runs, that's when the program does it. A
    /// borrow the checker made, by a coercion, waits too: `r` used as a
    /// `&T` when it's a `&Box<T>` is a borrow of place `**r`, and `&mut b`
    /// used as a `&T` borrows `b` and then reborrows through that. So does
    /// the reborrow of a `&mut` at a place, `g` passed on as `&mut *g`
    /// (lemma A4 of docs/81-contradictions-and-fn-types.md).
    ///
    /// `ft` has its projections worked out already, with the regions this
    /// call has (`instantiate`): `T::Out` at `T = Pair<'?1, '?2>` is the
    /// impl's type with `'?1` and `'?2` where its lifetimes are, so the
    /// constraints relate each argument and the result to the regions they
    /// really have. Worked out with regions erased and then given new ones,
    /// they'd relate them to nothing.
    fn call_into(
        &mut self,
        f: Operand,
        ft: Type,
        first: Option<Arg>,
        args: &'a [Expr],
        dest: &Place,
        (span, at): (Span, NodeId),
    ) {
        let Type::Fn(sig) = ft else {
            unreachable!("calling `{ft}`")
        };
        // A higher-ranked function type is called at new lifetimes.
        let vars: Vec<Region> = sig
            .bound
            .iter()
            .map(|_| Region::Var(self.regions.fresh()))
            .collect();
        let (params, ret) = sig.instantiate(&vars);
        // What's called, and a receiver taken by value, are worked out
        // before the arguments (lemma E1 of docs/91-evaluation-order.md).
        let after = args.iter().all(|a| self.quiet(a));
        let f = match f {
            Operand::Copy(p) => {
                let t = self.place_ty(&p);
                self.read_before(Operand::Copy(p), t, span, after).0
            }
            f => f,
        };
        let first = match first {
            Some(Arg::Value(o, t, at)) => {
                let (o, t) = self.read_before(o, t, at, after);
                Some(Arg::Value(o, t, at))
            }
            first => first,
        };
        let pins = self.pins.len();
        if let Some(Arg::Borrow(place, _, _, at, _)) = &first {
            self.pin(place, *at);
        }
        let mut pending: Vec<Arg> = first.into_iter().collect();
        for (i, a) in args.iter().enumerate() {
            let after = args[i + 1..].iter().all(|a| self.quiet(a));
            let coerced = self.cx.typed().coerced.get(&a.id).copied();
            // An array or a list as a slice, or a `String` as a `str`, is a
            // call, of `as_slice` or `as_str`, made here.
            if self.cx.typed().unsized_.contains_key(&a.id) {
                let (o, t) = self.operand(a);
                pending.push(Arg::Value(o, t, a.span));
                continue;
            }
            let arg = match (&a.kind, coerced) {
                (ExprKind::Unary(op @ (UnOp::Ref | UnOp::RefMut), x), _) => {
                    let m = *op == UnOp::RefMut;
                    let text = m.then(|| crate::pretty::expr_text(x));
                    Arg::Borrow(self.lent(x), m, coerced, a.span, text)
                }
                (_, Some((derefs, m))) => {
                    let mut p = self.place(a);
                    for _ in 0..=derefs {
                        p = p.project(Proj::Deref);
                    }
                    Arg::Borrow(p, m, None, a.span, None)
                }
                // A `&mut` at a place is reborrowed, `&mut *g` (`use_place`):
                // that borrow waits too, as it does written (lemma A4 of
                // docs/81-contradictions-and-fn-types.md).
                (_, None) if self.is_mut_ref_place(a) => {
                    let p = self.place(a).project(Proj::Deref);
                    Arg::Borrow(p, true, None, a.span, None)
                }
                (_, None) => {
                    let (o, t) = self.operand_before(a, after);
                    Arg::Value(o, t, a.span)
                }
            };
            if let Arg::Borrow(place, _, _, at, _) = &arg {
                self.pin(place, *at);
            }
            pending.push(arg);
        }
        // The later arguments are worked out: the borrows are taken now.
        // (The pins of calls in the arguments are theirs, ended already.)
        let until = self.point();
        for pin in &mut self.pins[pins..] {
            pin.until.get_or_insert(until);
        }
        let mut ops = Vec::new();
        let mut spans = Vec::new();
        for (a, p) in pending.into_iter().zip(params.iter()) {
            let (o, t, at) = match a {
                Arg::Value(o, t, at) => (o, t, at),
                Arg::Borrow(place, m, coerced, at, text) => {
                    let (r, t) = self.borrow(&place, m, at);
                    let tmp = self.temp(t.clone(), at);
                    if let Some(text) = text {
                        self.notes
                            .stmts
                            .insert(self.point(), StmtNote::Borrow(text));
                    }
                    self.assign(&Place::local(tmp), Rvalue::Ref(r, m, place), &t, at, false);
                    let (o, t) = match coerced {
                        Some((derefs, m)) => self.reborrow(&Place::local(tmp), derefs, m, at),
                        None => (Operand::Move(Place::local(tmp)), t),
                    };
                    (o, t, at)
                }
            };
            self.regions.subtype(self.info, &t, p, at);
            ops.push(o);
            spans.push(at);
        }
        let texts = match &f {
            Operand::Const(Const::Fn(..)) => Vec::new(),
            _ => args.iter().map(crate::pretty::expr_text).collect(),
        };
        let note = StmtNote::Operands(spans, texts);
        self.notes.stmts.insert(self.point(), note);
        self.notes.sites.insert(self.point(), at);
        self.assign(dest, Rvalue::Call(f, ops), &ret, span, false);
        // A function that returns a `!` never does.
        if ret == Type::Never {
            self.diverge(Term::Unreachable);
        }
    }

    /// A `while c { body }`, or with no `c`, a `loop { body }`, whose
    /// `break`s put the value they give it in `dest`.
    fn loop_into(
        &mut self,
        label: &Option<Label>,
        c: Option<&'a Expr>,
        inv: Option<&'a Expr>,
        body: &'a Expr,
        dest: Option<&Place>,
        span: Span,
    ) {
        let (head, after) = (self.new_block(), self.new_block());
        self.body.heads.push(head);
        let note = self.notes.loops.len();
        self.notes.loops.push(LoopNote {
            head,
            span,
            blocks: Vec::new(),
            end: body_end(body),
            continues: Default::default(),
        });
        let (inv, ends) = match inv {
            Some(p) => p.without_ends(),
            None => (Vec::new(), None),
        };
        let ends = ends.map(|by| {
            let span = by[0].span.to(by[by.len() - 1].span);
            self.body.refinements.push(Refinement {
                parts: by.iter().map(|e| (String::new(), e.clone())).collect(),
                env: Vec::new(),
            });
            let r = self.body.refinements.len() - 1;
            self.push(StmtKind::Enters(r), span);
            (r, span)
        });
        self.goto(head);
        self.block = head;
        if let (Some(first), Some(last)) = (inv.first(), inv.last()) {
            let span = first.span.to(last.span);
            let whole = match &inv[..] {
                [p] => (*p).clone(),
                _ => Expr {
                    kind: ExprKind::Clauses(inv.iter().map(|p| (*p).clone()).collect()),
                    span,
                    id: first.id,
                },
            };
            let env = self.read_named(&[&whole], span);
            self.body.refinements.push(Refinement {
                parts: vec![(String::new(), whole)],
                env,
            });
            self.push(StmtKind::Holds(self.body.refinements.len() - 1), span);
        }
        if let Some((r, span)) = ends {
            let by = self.body.refinements[r].parts.clone();
            let by: Vec<&Expr> = by.iter().map(|(_, e)| e).collect();
            self.body.refinements[r].env = self.read_named(&by, span);
            self.push(StmtKind::Down(r), span);
        }
        if let Some(c) = c {
            let test = self.condition(c);
            let inside = self.new_block();
            self.terminate(Term::Branch(test, inside, after));
            self.block = inside;
        }
        self.loops.push(LoopFrame {
            label: label.as_ref().map(|l| l.name.name.clone()),
            head,
            after,
            dest: dest.cloned(),
            scopes: self.scopes.len(),
            temps: self.temps.len(),
            note,
        });
        self.temps.push(Vec::new());
        let t = self.ty(body);
        let unit = self.temp(t, body.span);
        self.expr_into(body, &Place::local(unit));
        self.end_temps(body.span);
        self.goto(head);
        self.loops.pop();
        let inside = (after.0 + 1..self.body.blocks.len()).map(Bb);
        self.notes.loops[note].blocks = std::iter::once(head).chain(inside).collect();
        self.block = after;
    }

    /// The variables `preds`, a loop's invariant or what it ends by, at
    /// `span`, name, and where each is, at the head of its loop: each is
    /// read there (`Inspect`), so the borrow checker sees that it's there,
    /// and not lent `&mut` across the head (decision D4 of
    /// docs/54-loop-invariants.md). Then only the interpreter checks what
    /// they say (`Holds`, `Down`).
    fn read_named(&mut self, preds: &[&Expr], span: Span) -> Vec<(String, Place)> {
        let mut names = Vec::new();
        for p in preds {
            pred_names(p, "", &mut names);
        }
        let env: Vec<(String, Place)> = (names.into_iter())
            .filter_map(|n| Some((n.to_string(), self.named(n)?)))
            .collect();
        for (_, place) in &env {
            self.push(StmtKind::Inspect(place.clone()), span);
        }
        env
    }

    /// The loop a `break` or `continue` with `label` goes to: the innermost,
    /// or the one with that label.
    fn target(&self, label: &Option<Ident>) -> &LoopFrame {
        let lp = match label {
            None => self.loops.last(),
            Some(l) => self
                .loops
                .iter()
                .rev()
                .find(|lp| lp.label.as_ref() == Some(&l.name)),
        };
        lp.expect("the checker found the loop")
    }

    /// Ends the statements and scopes inside the first `scopes` scopes and
    /// `temps` statements, innermost first, for a jump at `span` out of
    /// them.
    fn unwind(&mut self, scopes: usize, temps: usize, span: Span) {
        let mut dead = Vec::new();
        let mut t = self.temps.len();
        for scope in self.scopes[scopes..].iter().rev() {
            while t > scope.temps.max(temps) {
                t -= 1;
                dead.extend(self.temps[t].iter().rev());
            }
            dead.extend(scope.locals.iter().rev());
        }
        while t > temps {
            t -= 1;
            dead.extend(self.temps[t].iter().rev());
        }
        for l in dead {
            self.push(StmtKind::Dead(l), span);
        }
    }

    /// Ends the block being lowered with `t`, which never goes on to what
    /// comes next. What does, if anything, is in a new block nothing goes
    /// to, so it isn't lowered.
    fn diverge(&mut self, t: Term) {
        self.terminate(t);
        self.block = self.new_block();
    }

    /// Lowers condition `c` of an `if` or `while`, as a statement of its
    /// own, into a `bool` that lasts as long as the statement around it.
    fn condition(&mut self, c: &'a Expr) -> Operand {
        let test = self.temp(Type::Bool, c.span);
        self.temps.push(Vec::new());
        self.expr_into(c, &Place::local(test));
        self.end_temps(c.span);
        Operand::Copy(Place::local(test))
    }

    /// `e` as an operand, with its type. A place is copied out of, or moved
    /// out of if its type isn't `Copy`. A `&mut` is *reborrowed*: what it
    /// points to is borrowed again, for as long as the new reference is
    /// used, so the old one can be used again after. Anything else is
    /// lowered into a temporary, which is moved out of.
    ///
    /// A closure used as a function (*reified*, see `Checker::reify`) is
    /// cast to it: to its body, called with what it captured, which is
    /// nothing. The function's type is the closure's signature, which has
    /// its result's lifetimes worked out by now.
    fn operand(&mut self, e: &'a Expr) -> (Operand, Type) {
        let Some(symbol) = self.cx.typed().reified.get(&e.id).cloned() else {
            return self.operand_unreified(e);
        };
        let (o, t) = self.operand_unreified(e);
        let ft = self.cx.traits().closures[&symbol].sig_at(&t);
        let tmp = self.temp(ft.clone(), e.span);
        let value = Rvalue::Cast(o, ft.erased(), e.id);
        self.assign(&Place::local(tmp), value, &ft, e.span, false);
        (Operand::Move(Place::local(tmp)), ft)
    }

    /// `e`'s value, as an operand with others worked out after it: what
    /// it is now, whatever they do (lemma E1 of
    /// docs/91-evaluation-order.md). `quiet_after` says they do nothing
    /// that could change it (`quiet`).
    fn operand_before(&mut self, e: &'a Expr, quiet_after: bool) -> (Operand, Type) {
        let (o, t) = self.operand(e);
        self.read_before(o, t, e.span, quiet_after)
    }

    /// Operand `o`, of type `t`, read here if it's a `Copy` place, which
    /// is otherwise read where it's used, after the operands that follow
    /// it are worked out: into a temporary, as a place that isn't `Copy`
    /// is moved into one (`use_place`). Not if what follows is quiet: then
    /// the place is what it'll be there.
    fn read_before(
        &mut self,
        o: Operand,
        t: Type,
        span: Span,
        quiet_after: bool,
    ) -> (Operand, Type) {
        if quiet_after || !matches!(o, Operand::Copy(_)) || !self.reachable() {
            return (o, t);
        }
        let tmp = self.temp(t.clone(), span);
        self.assign(&Place::local(tmp), Rvalue::Use(o), &t, span, false);
        (Operand::Move(Place::local(tmp)), t)
    }

    /// Does working `e` out as an operand leave every place as it is, and
    /// usable? Then an operand before it needn't be read before it
    /// (`read_before`). So of a literal, a function's name, a `Copy` place
    /// that's read, a `&` of a place, and an operator on such. Not a
    /// `&mut` of a place, written or made by reborrowing a `&mut`
    /// variable: once it's taken, what's behind it can't be read until
    /// it's used, so `(*r, r)` and `f(*r, r)` read `*r` first. Nor
    /// anything that may call, assign or move: saying no is always right,
    /// and only costs a temporary.
    fn quiet(&self, e: &Expr) -> bool {
        let typed = self.cx.typed();
        if typed.reified.contains_key(&e.id) || typed.unsized_.contains_key(&e.id) {
            return false;
        }
        match &e.kind {
            ExprKind::Int(..)
            | ExprKind::Float(..)
            | ExprKind::Bool(_)
            | ExprKind::Char(_)
            | ExprKind::Str(_)
            | ExprKind::ByteStr(_)
            | ExprKind::CStr(_)
            | ExprKind::Unit => true,
            ExprKind::Unary(UnOp::Ref, x) => quiet_place(x),
            ExprKind::Var(..) | ExprKind::Field(..) | ExprKind::Unary(UnOp::Deref, _) => {
                if matches!(typed.vars.get(&e.id), Some(Res::Fn(..) | Res::Const(_))) {
                    return true;
                }
                let read = match (typed.coerced.get(&e.id).copied(), self.erased_ty(e)) {
                    (Some((_, mutable)), _) | (None, Type::Ref(_, mutable, _)) => !mutable,
                    (None, t) => self.cx.is_copy(&t),
                };
                self.is_operand_place(e) && quiet_place(e) && read
            }
            ExprKind::Unary(UnOp::Neg | UnOp::Not, x) | ExprKind::As(x, _) => self.quiet(x),
            ExprKind::Binary(_, l, r) => self.quiet(l) && self.quiet(r),
            _ => false,
        }
    }

    /// Is `e` a place, which `operand` uses as one (`use_place`), rather
    /// than a value it works out?
    fn is_operand_place(&self, e: &Expr) -> bool {
        let local_var = match &e.kind {
            ExprKind::Var(..) => matches!(
                self.cx.typed().vars.get(&e.id),
                Some(Res::Local(_) | Res::Static(_))
            ),
            _ => true,
        };
        let place = matches!(
            e.kind,
            ExprKind::Field(..) | ExprKind::Unary(UnOp::Deref, _)
        );
        place || (matches!(e.kind, ExprKind::Var(..)) && local_var)
    }

    /// Is `e`, an argument the checker didn't coerce, a `&mut` at a place,
    /// which `operand` would reborrow there and then?
    fn is_mut_ref_place(&self, e: &Expr) -> bool {
        !self.cx.typed().reified.contains_key(&e.id)
            && self.is_operand_place(e)
            && matches!(self.erased_ty(e), Type::Ref(_, true, _))
    }

    fn operand_unreified(&mut self, e: &'a Expr) -> (Operand, Type) {
        let coerced = self.cx.typed().coerced.get(&e.id).copied();
        if self.is_operand_place(e) {
            let p = self.place(e);
            return match coerced {
                Some((derefs, m)) => {
                    let (o, t) = self.reborrow(&p, derefs, m, e.span);
                    self.unsize(e, o, t)
                }
                None => self.use_place(p, e.span),
            };
        }
        let (o, t) = match &e.kind {
            // A const's value is what calling it gives: a function of no
            // parameters, whose body is its value once that's worked out
            // (see `crate::consts`).
            ExprKind::Var(_, _)
                if let Some(Res::Item(symbol)) = self.cx.typed().vars.get(&e.id) =>
            {
                let symbol = symbol.clone();
                let t = self.ty(e);
                let tmp = self.temp(t.clone(), e.span);
                let ft = self.fn_value(&symbol, &[], e.span);
                let f = Operand::Const(self.fn_const(&symbol, &[]));
                self.call_into(f, ft, None, &[], &Place::local(tmp), (e.span, e.id));
                (Operand::Move(Place::local(tmp)), t)
            }
            ExprKind::Var(_, _) => {
                let (c, t) = match &self.cx.typed().vars[&e.id] {
                    Res::Fn(symbol, targs) => (
                        self.fn_const(symbol, targs),
                        self.fn_value(symbol, targs, e.span),
                    ),
                    Res::Const(name) => (
                        Const::Param(name.clone()),
                        Type::Int(crate::types::IntTy::Usize),
                    ),
                    Res::Local(_) | Res::Static(_) => unreachable!("a place"),
                    Res::Item(_) => unreachable!("lowered above"),
                };
                (Operand::Const(c), t)
            }
            _ => {
                let t = self.unreified_ty(e);
                let tmp = self.temp(t.clone(), e.span);
                self.expr_into_uncoerced(e, &Place::local(tmp));
                (Operand::Move(Place::local(tmp)), t)
            }
        };
        match (coerced, o) {
            (Some((derefs, m)), Operand::Move(p)) => {
                let (o, t) = self.reborrow(&p, derefs, m, e.span);
                self.unsize(e, o, t)
            }
            (_, o) => (o, t),
        }
    }

    /// `o`, of type `t`, the reference `e` was coerced to: if that's to what
    /// holds a slice or a `str` that was wanted, an array, a `List` or a
    /// `String`, given to its `as_slice`, `as_mut_slice` or `as_str`, as the
    /// checker says (`Typed::unsized_`), so the slice is what that call says,
    /// as long as what holds it (lemma C1 of docs/73-for-over-collections.md).
    fn unsize(&mut self, e: &'a Expr, o: Operand, t: Type) -> (Operand, Type) {
        let Some((symbol, targs)) = self.cx.typed().unsized_.get(&e.id).cloned() else {
            return (o, t);
        };
        let Type::Ref(_, m, inner) = &t else {
            unreachable!("what holds it is coerced by reference")
        };
        let lent = match &**inner {
            Type::Array(elem, _) => Type::Slice(elem.clone()),
            Type::Adt(symbol, _, args) if symbol == crate::check::LIST => {
                Type::Slice(Box::new(args[0].clone()))
            }
            Type::Adt(symbol, ..) if symbol == crate::check::STRING => Type::Str,
            t => unreachable!("`{t}` lends no slice or `str`"),
        };
        let slice = Type::Ref(Region::Erased, *m, Box::new(lent));
        let slice = self.regions.fresh_regions(&slice);
        let tmp = self.temp(slice.clone(), e.span);
        let ft = self.fn_value(&symbol, &targs, e.span);
        let f = Operand::Const(self.fn_const(&symbol, &targs));
        let receiver = Arg::Value(o, t, e.span);
        self.call_into(
            f,
            ft,
            Some(receiver),
            &[],
            &Place::local(tmp),
            (e.span, e.id),
        );
        (Operand::Move(Place::local(tmp)), slice)
    }

    /// Place `p`, used as a value at `span`: copied, or a `&mut` reborrowed,
    /// or else moved out of, by the type it has here: in generic code, a
    /// value of a type parameter that isn't known to be `Copy` moves,
    /// whatever type it turns out to be, so that the body means the same at
    /// every type, as monomorphisation copies this MIR.
    fn use_place(&mut self, p: Place, span: Span) -> (Operand, Type) {
        match self.place_ty(&p) {
            Type::Ref(_, true, _) => self.reborrow(&p, 0, true, span),
            t if self.cx.is_copy(&t) => (Operand::Copy(p), t),
            // Moved into a temporary of its own, so that where it's moved is
            // this expression.
            t => {
                let tmp = self.temp(t.clone(), span);
                let value = Rvalue::Use(Operand::Move(p));
                self.assign(&Place::local(tmp), value, &t, span, false);
                (Operand::Move(Place::local(tmp)), t)
            }
        }
    }

    /// Does the path with id `id` name `core::gpu::ptx`?
    fn is_gpu_ptx(&self, id: NodeId) -> bool {
        matches!(self.cx.typed().vars.get(&id), Some(Res::Fn(s, _)) if s == GPU_PTX)
    }

    /// `core::gpu::ptx()`, call `e`, into `dest`: a `CStr` of the PTX of the
    /// package being checked, which the build makes (`crate::gpu`).
    fn gpu_ptx(&mut self, e: &Expr, dest: &Place) {
        let t = self.ty(e);
        let o = Operand::Const(Const::Ptx(self.cx.package_being_checked()));
        let value = Rvalue::Aggregate(Agg::Struct, t.erased(), vec![o]);
        self.assign(dest, value, &t, e.span, false);
    }

    /// `&*p` or `&mut *p`, for reference `p`, in a new temporary, with
    /// `derefs` more `*`s.
    fn reborrow(&mut self, p: &Place, derefs: usize, mutable: bool, span: Span) -> (Operand, Type) {
        let mut target = p.project(Proj::Deref);
        for _ in 0..derefs {
            target = target.project(Proj::Deref);
        }
        let (r, t) = self.borrow(&target, mutable, span);
        let tmp = self.temp(t.clone(), span);
        let value = Rvalue::Ref(r, mutable, target);
        self.assign(&Place::local(tmp), value, &t, span, false);
        (Operand::Move(Place::local(tmp)), t)
    }

    /// The type of function `symbol` used with type arguments `targs`, with
    /// a new region variable for each of its lifetime parameters, and the
    /// constraints for what its signature assumes: its bounds, and that its
    /// parameter and return types make sense.
    fn fn_value(&mut self, symbol: &str, targs: &[Type], span: Span) -> Type {
        let scheme = self.cx.scheme(symbol);
        self.instantiate(scheme, targs, span)
    }

    /// Function `symbol` at type arguments `targs`, as a value.
    fn fn_const(&self, symbol: &str, targs: &[Type]) -> Const {
        let targs = targs.iter().map(|t| self.cx.solution(t).erased()).collect();
        Const::Fn(symbol.to_string(), targs)
    }

    /// The type of expression `e`, as the checker found it, regions erased:
    /// for running, which doesn't care for them.
    fn erased_ty(&self, e: &Expr) -> Type {
        let t = self.cx.typed().exprs.get(&e.id);
        (self.cx)
            .solution(t.expect("the checker saw every expression"))
            .erased()
    }

    /// The value of literal `e`.
    fn literal(&self, e: &Expr) -> Const {
        match &e.kind {
            ExprKind::Int(n, _) => Const::Int(i128::from(*n), self.erased_ty(e)),
            ExprKind::Float(x, _) => {
                Const::Float(crate::mir::FloatLit::Text(x.clone()), self.erased_ty(e))
            }
            ExprKind::Bool(b) => Const::Bool(*b),
            ExprKind::Char(c) => Const::Char(*c),
            ExprKind::Str(s) => Const::Str(s.clone()),
            ExprKind::ByteStr(b) => Const::Bytes(b.clone()),
            ExprKind::Unit => Const::Unit,
            _ => unreachable!("a literal"),
        }
    }

    /// Function type `scheme` at type arguments `targs`, as `fn_value`
    /// does it. Each type argument gets new region variables once, so that
    /// where the scheme mentions a type parameter twice, it's the same
    /// type: `replace`'s `T`s, say.
    fn instantiate(&mut self, scheme: &Scheme, targs: &[Type], span: Span) -> Type {
        let targs: Vec<Type> = targs
            .iter()
            .map(|t| {
                let t = self.cx.solution(t);
                self.regions.fresh_regions(&t)
            })
            .collect();
        let vars: Vec<Region> = scheme
            .lifetimes
            .iter()
            .map(|_| Region::Var(self.regions.fresh()))
            .collect();
        let s = Subst::new(&scheme.params, &targs).with_regions(&scheme.lifetimes, &vars);
        // Projections are worked out only now, with the regions just made:
        // `<W<'?3> as Tr>::Out` is the impl's type with `'?3` where its
        // lifetime is. Worked out by the checker, with regions erased, and
        // then given new ones, they'd be tied to nothing.
        let t = self.adts().normalise(&s.apply(&scheme.ty));
        // What its equality bounds say holds of the types they're at, with
        // their regions: `T: Tr<Out = &'a i64>` at `T` = `W<'?1>` relates
        // `<W<'?1> as Tr>::Out` and `&'?2 i64`, so `'?1` is `'?2`. The
        // checker saw they're the same type but for regions.
        for (lhs, rhs) in &scheme.eqs {
            let lhs = self.adts().normalise(&s.apply(lhs));
            let rhs = self.adts().normalise(&s.apply(rhs));
            self.regions.equate(self.info, &lhs, &rhs, span);
        }
        for b in &scheme.bounds {
            match b {
                crate::types::Bound::Region(a, b) => {
                    let b = crate::types::Bound::Region(s.region(a), s.region(b));
                    self.regions.require(&[b], span);
                }
                crate::types::Bound::Param(p, r) => {
                    let arg = s.apply(p);
                    self.regions.type_outlives(&arg, &s.region(r), span);
                }
                crate::types::Bound::Proj(p, r) => {
                    let arg = self.adts().normalise(&s.apply(p));
                    self.regions.type_outlives(&arg, &s.region(r), span);
                }
            }
        }
        if let Type::Fn(sig) = &t {
            for p in sig.params.iter().chain([&*sig.ret]) {
                self.regions.well_formed(self.adts(), self.info, p, span);
            }
        }
        t
    }

    /// Borrows `place`, for a new region: a loan, made here. What's
    /// borrowed must outlive the borrow, and a borrow through a reference
    /// can't outlive that reference's region either.
    fn borrow(&mut self, place: &Place, mutable: bool, span: Span) -> (usize, Type) {
        let r = self.regions.fresh();
        let mut t = self.body.locals[place.local.0].ty.clone();
        // The references it's through, outermost first.
        let mut through = Vec::new();
        for p in &place.proj {
            if let (Proj::Deref, Type::Ref(q, m, _)) = (p, &t) {
                through.push((q.clone(), *m));
            }
            t = project(self.adts(), &t, *p);
        }
        // From the innermost out, up to and including the first `&`: what
        // a `&'a` points to stays put for all of `'a`, whatever happens to
        // the way it was got to, so the borrow may last that long. Through
        // a `&mut`, only as long as that lasts, as it's unique only that
        // long. (Rust's *supporting prefixes*.)
        for (q, m) in through.into_iter().rev() {
            self.regions.outlives(&q, &Region::Var(r), span);
            if !m {
                break;
            }
        }
        self.regions.type_outlives(&t, &Region::Var(r), span);
        self.loans.push(Loan {
            place: place.clone(),
            mutable,
            region: r,
            point: self.point(),
            span,
            why: None,
            shallow: false,
        });
        (r, Type::Ref(Region::Var(r), mutable, Box::new(t)))
    }

    /// The local of variable `id`, if it's one of this body's own.
    pub(crate) fn var_local(&self, id: NodeId) -> Option<Local> {
        self.vars.get(&id).copied()
    }

    /// Where the variable in scope named `name` is, if there's one.
    fn named(&self, name: &str) -> Option<Place> {
        let locals = self.scopes.iter().rev().flat_map(|s| s.locals.iter().rev());
        let local = locals
            .copied()
            .find(|l| self.body.locals[l.0].name.as_deref() == Some(name));
        if let Some(l) = local {
            return Some(Place::local(l));
        }
        // A variable a predicate names is captured whole
        // (`Checker::settle_closure`).
        let typed = self.cx.typed();
        let captured = self.captured.iter();
        (captured.into_iter())
            .find(|(id, _)| typed.binds[*id].name == name)
            .and_then(|(_, ps)| ps.iter().find(|(path, _)| path.is_empty()))
            .map(|(_, p)| p.clone())
    }

    /// Where variable `id` is: its local, or in a closure's body, if it
    /// captured it, where in the closure.
    fn var_place(&self, id: NodeId) -> Place {
        self.captured_place(id, &[])
    }

    /// Where place `path` in variable `id` is: in its local, or in a
    /// closure's body, if it captured it, in the place it captured that
    /// it's in, which there is one of (lemma K4 of
    /// docs/76-widths-and-captures.md).
    fn captured_place(&self, id: NodeId, path: &[Proj]) -> Place {
        if let Some(p) = self.in_guard.get(&id) {
            let mut p = p.clone();
            path.iter().for_each(|proj| p = p.project(*proj));
            return p;
        }
        let Some(places) = self.captured.get(&id) else {
            let mut p = Place::local(self.vars[&id]);
            path.iter().for_each(|proj| p = p.project(*proj));
            return p;
        };
        let Some((at, place)) = places.iter().find(|(at, _)| path.starts_with(at)) else {
            unreachable!(
                "a place in `{}` its closure didn't capture",
                self.cx.typed().binds[&id].name
            )
        };
        let mut p = place.clone();
        path[at.len()..]
            .iter()
            .for_each(|proj| p = p.project(*proj));
        p
    }

    /// Did the checker make another value of `e`: a reference used as
    /// another, or a closure as a function?
    fn is_coerced(&self, e: &Expr) -> bool {
        let typed = self.cx.typed();
        typed.coerced.contains_key(&e.id) || typed.reified.contains_key(&e.id)
    }

    /// The place that `&x` or `&mut x` borrows: `x`'s own, unless the
    /// checker coerced `x`, as the `&mut` variable `m` in `&m` where a
    /// `&&T` is wanted. Then it's what `x` is as that, `&*m`, a value of its
    /// own: `m` itself, lent as a `&&'b T`, would give a `&'b T` for as long
    /// as `m`'s `'b`, with nothing lent of what it points to (lemma U1 of
    /// docs/05-ownership.md). And the place a pattern or a comparison looks
    /// at, where a type is wanted of it.
    fn lent(&mut self, x: &'a Expr) -> Place {
        if !self.is_coerced(x) {
            return self.place(x);
        }
        let (o, t) = self.operand(x);
        let tmp = self.temp(t.clone(), x.span);
        self.lent_as.insert(tmp, x);
        self.assign(&Place::local(tmp), Rvalue::Use(o), &t, x.span, false);
        Place::local(tmp)
    }

    /// Where the value of place expression `e` is: a variable, with any
    /// fields and `*`s, and those of any references and boxes a field
    /// looks through. Anything else is lowered into a temporary. It's `e` as
    /// it is, before anything it's coerced to: `lent` is what it is as that.
    fn place(&mut self, e: &'a Expr) -> Place {
        let typed = self.cx.typed();
        // In a closure's body, a place in a variable it captured.
        if !self.captured.is_empty()
            && let Some((id, path)) = typed.place_path(e)
            && self.captured.contains_key(&id)
        {
            return self.captured_place(id, &path);
        }
        match &e.kind {
            ExprKind::Var(..) => match typed.vars.get(&e.id) {
                Some(Res::Local(id)) => return self.var_place(*id),
                // A static is what a `&'static` to it points to, so it's
                // only ever shared: there's no `&mut` to one, no moving
                // out, no assigning (lemma Y4 of docs/38-statics.md).
                Some(Res::Static(symbol)) => {
                    let symbol = symbol.clone();
                    let t = self.ty(e);
                    let r = Type::Ref(Region::Static, false, Box::new(t));
                    let tmp = self.temp(r.clone(), e.span);
                    let ExprKind::Var(name, _) = &e.kind else {
                        unreachable!("a variable")
                    };
                    self.body.locals[tmp.0].of_static = Some(name.clone());
                    let value = Rvalue::Use(Operand::Const(Const::Static(symbol)));
                    // A site, as a call is: of `global`, which its function
                    // may say it has only when a condition holds
                    // (docs/90-conditional-effects.md).
                    self.notes.sites.insert(self.point(), e.id);
                    self.assign(&Place::local(tmp), value, &r, e.span, false);
                    return Place::local(tmp).project(Proj::Deref);
                }
                _ => {}
            },
            ExprKind::Field(x, _) => {
                let (derefs, i) = typed.fields[&e.id];
                let mut p = self.place(x);
                for _ in 0..derefs {
                    p = p.project(Proj::Deref);
                }
                return p.project(Proj::Field(i));
            }
            ExprKind::Unary(UnOp::Deref, x) => return self.place(x).project(Proj::Deref),
            // A variant, `match Some { f => f(1) }`: a function wherever
            // it is, with no type wanted of it (`Checker::variant_value`),
            // though it's lowered as the closure it stands for.
            ExprKind::Lambda(_) if typed.reified.contains_key(&e.id) => return self.lent(e),
            _ => {}
        }
        let t = self.ty(e);
        let tmp = self.temp(t, e.span);
        self.held.insert(tmp, e);
        self.expr_into_uncoerced(e, &Place::local(tmp));
        Place::local(tmp)
    }

    // Blocks and statements.

    fn block(&mut self, stmts: &'a [Stmt], tail: Option<&'a Expr>, dest: &Place, span: Span) {
        self.push_scope();
        for stmt in stmts {
            if !self.reachable() {
                break;
            }
            match stmt {
                Stmt::Let { pat, ty, init, .. } => {
                    self.let_stmt(pat, ty.as_deref(), init.as_deref())
                }
                Stmt::Expr(e) | Stmt::BlockLike(e) => {
                    self.temps.push(Vec::new());
                    let t = self.ty(e);
                    let value = self.temp(t, e.span);
                    self.expr_into(e, &Place::local(value));
                    self.end_temps(e.span);
                }
                Stmt::Fn(_) | Stmt::Type(_) => {}
            }
        }
        match tail {
            _ if !self.reachable() => {}
            Some(tail) => {
                self.temps.push(Vec::new());
                self.expr_into(tail, dest);
                self.end_temps(tail.span);
            }
            None => {
                let unit = Rvalue::Use(Operand::Const(Const::Unit));
                self.assign(dest, unit, &Type::Unit, span, false);
            }
        }
        self.end_scope(span);
    }

    /// `let pat: ann = init;`. A plain variable gets the value; a pattern
    /// takes it apart where it is. If `init` is `&x` of a value that isn't a
    /// place, the temporary holding it lives to the end of the block, as in
    /// the interpreter.
    fn let_stmt(&mut self, pat: &'a Pattern, ann: Option<&TypeExpr>, init: Option<&'a Expr>) {
        let Some(init) = init else {
            let l = self.declare_var(pat, ann);
            let decl = &mut self.body.locals[l.0];
            decl.deferred = true;
            // It has no value yet, as if it had just gone out of scope: not
            // even one from the last time round a loop.
            let span = decl.span;
            self.push(StmtKind::Dead(l), span);
            return;
        };
        if let ExprKind::Unary(op @ (UnOp::Ref | UnOp::RefMut), x) = &init.kind
            && (!self.cx.typed().is_place(x) || self.is_coerced(x))
        {
            self.temps.push(Vec::new());
            let coerced = self.is_coerced(x).then(|| self.operand(x));
            let t = coerced
                .as_ref()
                .map_or_else(|| self.ty(x), |(_, t)| t.clone());
            let kept = self.new_local(t, LocalKind::Temp, None, x.span);
            self.scope().push(kept);
            match coerced {
                Some((o, t)) => {
                    self.assign(&Place::local(kept), Rvalue::Use(o), &t, x.span, false);
                }
                None => self.expr_into(x, &Place::local(kept)),
            }
            self.end_temps(x.span);
            self.temps.push(Vec::new());
            let mutable = *op == UnOp::RefMut;
            let (r, t) = self.borrow(&Place::local(kept), mutable, init.span);
            let tmp = self.temp(t.clone(), init.span);
            let value = Rvalue::Ref(r, mutable, Place::local(kept));
            self.assign(&Place::local(tmp), value, &t, init.span, false);
            // `&mut 5` where a `&` is wanted, and `&[a, b]` where a slice
            // is: the slice of it.
            let (o, t) = match self.cx.typed().coerced.get(&init.id).copied() {
                Some((derefs, m)) => self.reborrow(&Place::local(tmp), derefs, m, init.span),
                None => (Operand::Move(Place::local(tmp)), t),
            };
            let (Operand::Move(p), _) = self.unsize(init, o, t) else {
                unreachable!("a temporary")
            };
            // An alternative of an or-pattern may compare with a const.
            self.const_values(pat);
            self.declare(pat);
            self.bind(pat, &p);
            self.end_temps(init.span);
            return;
        }
        self.temps.push(Vec::new());
        match &pat.kind {
            PatternKind::Bind(..) => {
                // What the refinement names is what's in scope before the
                // variable is.
                // As the refinement checker read it, with aliases written
                // out (`Info::written`).
                let written = ann.map(|t| self.cx.as_read(t));
                let refinement = written.map(|t| t.refinements()).filter(|r| !r.is_empty());
                let refinement = refinement.map(|all| {
                    let mut names = Vec::new();
                    for (_, v, pred) in &all {
                        let mut more = Vec::new();
                        pred_names(pred, &v.name, &mut more);
                        for n in more {
                            if !names.contains(&n) {
                                names.push(n);
                            }
                        }
                    }
                    let env = (names.into_iter())
                        .filter_map(|n| Some((n.to_string(), self.named(n)?)))
                        .collect();
                    Refinement {
                        parts: (all.iter())
                            .map(|(_, v, pred)| (v.name.clone(), (*pred).clone()))
                            .collect(),
                        env,
                    }
                });
                let l = self.declare_var(pat, ann);
                // A reference coerced to another, or to a slice of an
                // array, is a new value, of a type of its own, which the
                // variable gets.
                let (value, t) = match self.is_coerced(init) {
                    true => self.operand(init),
                    false => {
                        let t = self.ty(init);
                        let tmp = self.temp(t.clone(), init.span);
                        self.expr_into(init, &Place::local(tmp));
                        let value = match self.cx.is_copy(&t) {
                            true => Operand::Copy(Place::local(tmp)),
                            false => Operand::Move(Place::local(tmp)),
                        };
                        (value, t)
                    }
                };
                self.assign(&Place::local(l), Rvalue::Use(value), &t, pat.span, true);
                if let Some(r) = refinement {
                    self.body.refinements.push(r);
                    let r = self.body.refinements.len() - 1;
                    self.push(StmtKind::Refine(l, r), pat.span);
                }
            }
            _ => {
                let p = self.lent(init);
                self.inspect(pat, &p);
                self.const_values(pat);
                self.declare(pat);
                self.bind(pat, &p);
            }
        }
        self.end_temps(init.span);
    }

    /// `match scrutinee { arms }`, into `dest`. The scrutinee is looked at
    /// where it is, then one arm runs, binding its variables from it.
    ///
    /// An arm with a guard runs only where the guard holds too, worked out
    /// once its pattern has matched, before it binds anything; where it
    /// doesn't, the arms after it are tried. So the arms are tested a run
    /// at a time, each run up to one with a guard, with what none of them
    /// matches, and what the guard turns down, going on to the next run
    /// (lemma G2 of docs/129-guards.md).
    fn match_into(&mut self, scrutinee: &'a Expr, arms: &'a [Arm], dest: &Place, span: Span) {
        self.temps.push(Vec::new());
        let p = self.place(scrutinee);
        for arm in arms {
            self.inspect(&arm.pat, &p);
        }
        for arm in arms {
            self.const_values(&arm.pat);
        }
        // While the guards run, a shared borrow of what's matched, read at
        // the end of each, so that none of them can change it (lemma G2);
        // and of each reference or box it's found through, shallow, so
        // that none of them can point it at another value.
        let held = arms.iter().any(|a| a.guard.is_some()).then(|| {
            let at = scrutinee.span;
            let (r, t) = self.borrow(&p, false, at);
            let made = self.loans.last().expect("just made").clone();
            if let Some(loan) = self.loans.last_mut() {
                loan.why = Some(
                    "by the `match`, so that none of its guards can change what it matches".into(),
                );
            }
            for q in self.through(&p) {
                self.loans.push(Loan {
                    place: q,
                    shallow: true,
                    why: Some(
                        "by the `match`, which finds what it matches through it, so that none \
                         of its guards can change which value that is"
                            .into(),
                    ),
                    ..made.clone()
                });
            }
            let l = self.temp(t.clone(), at);
            self.assign(
                &Place::local(l),
                Rvalue::Ref(r, false, p.clone()),
                &t,
                at,
                true,
            );
            Place::local(l).project(Proj::Deref)
        });
        let blocks: Vec<Bb> = arms.iter().map(|_| self.new_block()).collect();
        let join = self.new_block();
        // A run at least: a `match` with no arms is a `Term::Match` too.
        let mut from = 0;
        loop {
            let to = (arms[from..].iter())
                .position(|a| a.guard.is_some())
                .map_or(arms.len(), |i| from + i + 1);
            let next = (to < arms.len()).then(|| self.new_block());
            let mut pats: Vec<Pat> = (arms[from..to].iter())
                .map(|arm| self.pat(&arm.pat, &p))
                .collect();
            let mut targets = blocks[from..to].to_vec();
            if let Some(next) = next {
                pats.push(Pat::Any);
                targets.push(next);
            }
            self.terminate(Term::Match(p.clone(), pats, targets));
            for (arm, &b) in arms[from..to].iter().zip(&blocks[from..to]) {
                self.block = b;
                let (scopes, temps) = (self.scopes.len(), self.temps.len());
                self.push_scope();
                // A guard's temporaries, its `let`s' values among them, last
                // as long as the arm, and so do the arm's then.
                if let Some(g) = &arm.guard {
                    self.temps.push(Vec::new());
                    let held = held.as_ref().expect("made where an arm has a guard");
                    self.guard(arm, g, &p, held, (scopes, temps), next);
                }
                self.declare(&arm.pat);
                self.bind(&arm.pat, &p);
                self.expr_into(&arm.body, dest);
                if arm.guard.is_some() {
                    self.end_temps(arm.body.span);
                }
                self.end_scope(arm.body.span);
                self.goto(join);
            }
            match next {
                Some(next) => self.block = next,
                None => break,
            }
            from = to;
        }
        self.block = join;
        self.end_temps(span);
    }

    /// The guard `g` of `arm`, whose pattern matched the value at `p`:
    /// each of its conditions in turn, going on to `next`, the arms after,
    /// where one doesn't hold, out of the scopes and statements `out` says
    /// how many of are outside the arm, and to what's after it where they
    /// all do (lemma G2 of docs/129-guards.md). What the pattern binds is
    /// read where it is, through references to it; what a `let` in it
    /// binds lasts as long as the arm. `held` is read at the end, either
    /// way, so the borrow of the value lasts as long as the guard.
    fn guard(
        &mut self,
        arm: &'a Arm,
        g: &'a Chain,
        p: &Place,
        held: &Place,
        out: (usize, usize),
        next: Option<Bb>,
    ) {
        // A guard in this one puts back what this one sees.
        let outer = self.in_guard.clone();
        self.guard_views(&arm.pat, p);
        // With no arms after, the guard of one the arms before cover all of
        // can't be turned down, as it's never reached.
        let next = next.unwrap_or_else(|| {
            let b = self.new_block();
            let here = self.block;
            self.block = b;
            self.terminate(Term::Unreachable);
            self.block = here;
            b
        });
        let mut fails = Vec::new();
        for cond in &g.conds {
            let no = self.new_block();
            let yes = self.new_block();
            match cond {
                Cond::Bool(e) => {
                    let test = self.condition(e);
                    self.terminate(Term::Branch(test, yes, no));
                    self.block = yes;
                }
                Cond::Let(l) => {
                    let v = self.place(&l.expr);
                    self.inspect(&l.pat, &v);
                    self.const_values(&l.pat);
                    let pats = vec![self.pat(&l.pat, &v), Pat::Any];
                    self.terminate(Term::Match(v.clone(), pats, vec![yes, no]));
                    self.block = yes;
                    self.declare(&l.pat);
                    self.bind(&l.pat, &v);
                }
            }
            fails.push(no);
        }
        let here = self.block;
        for no in fails {
            self.block = no;
            self.push(StmtKind::Inspect(held.clone()), g.span());
            self.unwind(out.0, out.1, g.span());
            self.goto(next);
        }
        self.block = here;
        self.push(StmtKind::Inspect(held.clone()), g.span());
        self.in_guard = outer;
    }

    /// Where each variable pattern `p` binds is to the guard of its arm, as
    /// `p` matched the value at `place`: through a shared reference to the
    /// place it'll be bound from, made here, read through for one bound by
    /// value (`in_guard`).
    fn guard_views(&mut self, p: &Pattern, place: &Place) {
        let mut place = place.clone();
        for _ in 0..self.peels(p) {
            place = place.project(Proj::Deref);
        }
        match &p.kind {
            PatternKind::Bind(..) => {
                let typed = self.cx.typed();
                let id = typed.sites[&p.id];
                let by_value = typed.binds[&id].by_ref.is_none();
                let name = typed.binds[&id].name.clone();
                let (r, t) = self.borrow(&place, false, p.span);
                if let Some(loan) = self.loans.last_mut() {
                    loan.why = Some(format!("by the guard, which reads `{name}` where it is"));
                }
                let view = match self.in_guard.get(&id) {
                    Some(v) => v.local,
                    None => {
                        let decl = self.regions.fresh_regions(&t);
                        let l = self.new_local(decl, LocalKind::Temp, None, p.span);
                        self.scope().push(l);
                        self.views.insert(l, (name, by_value));
                        let v = match by_value {
                            true => Place::local(l).project(Proj::Deref),
                            false => Place::local(l),
                        };
                        self.in_guard.insert(id, v);
                        l
                    }
                };
                self.assign(
                    &Place::local(view),
                    Rvalue::Ref(r, false, place),
                    &t,
                    p.span,
                    true,
                );
            }
            PatternKind::Variant(_, _, v, pats) => {
                let t = self.place_ty(&place);
                let i = variant_index(self.adts(), &t, &v.name);
                for (j, q) in self.placed(pats, &t, Some(i)) {
                    self.guard_views(q, &place.project(Proj::Variant(i, j)));
                }
            }
            PatternKind::Struct(_, _, fields, _) => {
                let t = self.place_ty(&place);
                for fp in fields {
                    let j = field_index(self.adts(), &t, &fp.name.name);
                    self.guard_views(&fp.pat, &place.project(Proj::Field(j)));
                }
            }
            PatternKind::Array(pats) | PatternKind::Tuple(pats) => {
                for (q, at) in self.values(pats, &place) {
                    self.guard_views(q, &at);
                }
            }
            PatternKind::Ref(inner, _) => self.guard_views(inner, &place.project(Proj::Deref)),
            // Each variable is where the alternative that matched has it.
            PatternKind::Or(alts) if has_binds(p) => {
                let blocks: Vec<Bb> = alts.iter().map(|_| self.new_block()).collect();
                let join = self.new_block();
                let pats = alts.iter().map(|alt| self.pat(alt, &place)).collect();
                self.terminate(Term::Match(place.clone(), pats, blocks.clone()));
                for (alt, b) in alts.iter().zip(blocks) {
                    self.block = b;
                    self.guard_views(alt, &place);
                    self.goto(join);
                }
                self.block = join;
            }
            _ => {}
        }
    }

    /// How many references pattern `p` looks through (match ergonomics).
    fn peels(&self, p: &Pattern) -> usize {
        let peels = &self.cx.typed().peels;
        peels.get(&p.id).copied().unwrap_or(0)
    }

    /// Reads what pattern `p` tests in the value at `place`, so that it
    /// can't be changed while it's being looked at.
    fn inspect(&mut self, p: &Pattern, place: &Place) {
        let mut place = place.clone();
        for _ in 0..self.peels(p) {
            place = place.project(Proj::Deref);
        }
        match &p.kind {
            PatternKind::Path(..) => unreachable!("resolved into a variant (`check::modules`)"),
            PatternKind::Int(..)
            | PatternKind::Range(..)
            | PatternKind::Bool(_)
            | PatternKind::Str(_)
            | PatternKind::Const(_)
            | PatternKind::Unit => self.push(StmtKind::Inspect(place), p.span),
            PatternKind::Rest(_) => unreachable!("only among others, which `values` places"),
            PatternKind::Variant(_, _, v, pats) => {
                self.push(StmtKind::Inspect(place.clone()), p.span);
                let t = self.place_ty(&place);
                let i = variant_index(self.adts(), &t, &v.name);
                for (j, q) in self.placed(pats, &t, Some(i)) {
                    self.inspect(q, &place.project(Proj::Variant(i, j)));
                }
            }
            PatternKind::Struct(_, _, fields, _) => {
                let t = self.place_ty(&place);
                for fp in fields {
                    let j = field_index(self.adts(), &t, &fp.name.name);
                    self.inspect(&fp.pat, &place.project(Proj::Field(j)));
                }
            }
            PatternKind::Array(pats) | PatternKind::Tuple(pats) => {
                // How long a slice is.
                if let Type::Slice(_) = self.place_ty(&place) {
                    self.push(StmtKind::Inspect(place.clone()), p.span);
                }
                for (q, at) in self.values(pats, &place) {
                    self.inspect(q, &at);
                }
            }
            PatternKind::Or(alts) => {
                (self.reached(alts).iter()).for_each(|a| self.inspect(a, &place));
            }
            PatternKind::Ref(inner, _) => self.inspect(inner, &place.project(Proj::Deref)),
            PatternKind::Wild | PatternKind::Bind(..) => {}
        }
    }

    /// What pattern `p` tests of the value at `place`, for running it.
    fn pat(&self, p: &Pattern, place: &Place) -> Pat {
        let mut place = place.clone();
        let peels = self.peels(p);
        for _ in 0..peels {
            place = place.project(Proj::Deref);
        }
        let pat = match &p.kind {
            PatternKind::Path(..) => unreachable!("resolved into a variant (`check::modules`)"),
            PatternKind::Wild | PatternKind::Bind(..) | PatternKind::Unit => Pat::Any,
            PatternKind::Rest(_) => unreachable!("only among others, which `values` places"),
            PatternKind::Const(_) => Pat::Eq(self.consts[&p.id]),
            PatternKind::Int(n, _) => Pat::Range(Some(*n), Some(*n)),
            PatternKind::Range(lo, hi, ..) => Pat::Range(*lo, *hi),
            PatternKind::Bool(b) => Pat::Bool(*b),
            PatternKind::Str(s) => Pat::Str(s.clone()),
            PatternKind::Variant(_, _, v, pats) => {
                let t = self.place_ty(&place);
                let i = variant_index(self.adts(), &t, &v.name);
                let mut fields = vec![Pat::Any; variant_fields(self.adts(), &t, i).len()];
                for (j, q) in self.placed(pats, &t, Some(i)) {
                    fields[j] = self.pat(q, &place.project(Proj::Variant(i, j)));
                }
                Pat::Variant(i, fields)
            }
            PatternKind::Struct(_, _, fields, _) => {
                let t = self.place_ty(&place);
                let fields = (fields.iter())
                    .map(|fp| {
                        let j = field_index(self.adts(), &t, &fp.name.name);
                        (j, self.pat(&fp.pat, &place.project(Proj::Field(j))))
                    })
                    .collect();
                Pat::Struct(fields)
            }
            PatternKind::Array(pats) if let Type::Slice(_) = self.place_ty(&place) => {
                let mut front = Vec::new();
                let mut back = has_rest(pats).then(Vec::new);
                for (q, at) in self.values(pats, &place) {
                    match (at.proj.last(), &mut back) {
                        (Some(Proj::Front(_)), _) => front.push(self.pat(q, &at)),
                        (Some(Proj::Back(..)), Some(back)) => back.push(self.pat(q, &at)),
                        // The rest's name.
                        _ => {}
                    }
                }
                Pat::Slice(front, back)
            }
            PatternKind::Array(pats) => {
                let t = self.place_ty(&place);
                let placed = self.placed(pats, &t, None);
                let mut values = vec![Pat::Any; self.arity(&t, None)];
                for (j, q) in placed {
                    values[j] = self.pat(q, &place.project(Proj::Field(j)));
                }
                Pat::Array(values)
            }
            // A tuple is a struct, its fields in order (lemma T1 of
            // docs/58-tuples.md).
            PatternKind::Tuple(pats) => {
                let t = self.place_ty(&place);
                Pat::Struct(
                    (self.placed(pats, &t, None).into_iter())
                        .map(|(j, q)| (j, self.pat(q, &place.project(Proj::Field(j)))))
                        .collect(),
                )
            }
            PatternKind::Or(alts) => Pat::Or(
                (self.reached(alts).iter())
                    .map(|a| self.pat(a, &place))
                    .collect(),
            ),
            PatternKind::Ref(inner, _) => {
                Pat::Deref(Box::new(self.pat(inner, &place.project(Proj::Deref))))
            }
        };
        (0..peels).fold(pat, |pat, _| Pat::Deref(Box::new(pat)))
    }

    /// Declares the variables `p` binds, in the innermost scope.
    fn declare(&mut self, p: &Pattern) {
        match &p.kind {
            PatternKind::Bind(..) => {
                self.declare_var(p, None);
            }
            PatternKind::Variant(_, _, _, pats)
            | PatternKind::Array(pats)
            | PatternKind::Tuple(pats) => pats.iter().for_each(|q| self.declare(q)),
            PatternKind::Struct(_, _, fields, _) => {
                fields.iter().for_each(|f| self.declare(&f.pat))
            }
            // Each alternative binds the same variables.
            PatternKind::Or(alts) => self.declare(&alts[0]),
            PatternKind::Ref(inner, _) | PatternKind::Rest(Some(inner)) => self.declare(inner),
            _ => {}
        }
    }

    /// Declares the variable binding pattern `p` binds, if it isn't yet,
    /// with the type annotation `ann` says, lifetimes and all.
    fn declare_var(&mut self, p: &Pattern, ann: Option<&TypeExpr>) -> Local {
        let typed = self.cx.typed();
        let id = typed.sites[&p.id];
        if let Some(l) = self.vars.get(&id) {
            return *l;
        }
        let bind = &typed.binds[&id];
        let t = self.cx.solution(&bind.ty);
        let t = self.regions.fresh_regions(&t);
        let l = self.new_local(t, LocalKind::Var, Some(bind.name.clone()), bind.span);
        self.body.locals[l.0].mutable = bind.mutable;
        self.body.locals[l.0].mut_span = bind.mut_span;
        self.body.locals[l.0].by_ref = bind.by_ref;
        if let Some(t) = ann.and_then(|t| self.cx.written_type(t)) {
            self.body.locals[l.0].ty = self.regions.renumber(&t);
        }
        self.notes.ids[l.0] = Some(id);
        self.vars.insert(id, l);
        self.scope().push(l);
        l
    }

    /// Gives the variables `p` binds their values, from the value at
    /// `place`, which `p` matches: moved or copied out of it, or borrowed
    /// from it if they bind by reference. A value that isn't `Discard`,
    /// taken apart by value, is then used up (`consume`).
    fn bind(&mut self, p: &Pattern, place: &Place) {
        let peels = self.peels(p);
        let mut place = place.clone();
        for _ in 0..peels {
            place = place.project(Proj::Deref);
        }
        match &p.kind {
            PatternKind::Bind(..) => {
                let typed = self.cx.typed();
                let id = typed.sites[&p.id];
                let l = self.vars[&id];
                let dest = Place::local(l);
                match typed.binds[&id].by_ref {
                    None => {
                        let t = self.place_ty(&place);
                        let o = match self.cx.is_copy(&t) {
                            true => Operand::Copy(place),
                            false => Operand::Move(place),
                        };
                        self.assign(&dest, Rvalue::Use(o), &t, p.span, true);
                    }
                    Some(m) => {
                        let (r, t) = self.borrow(&place, m, p.span);
                        self.assign(&dest, Rvalue::Ref(r, m, place), &t, p.span, true);
                    }
                }
            }
            PatternKind::Variant(_, _, v, pats) => {
                let t = self.place_ty(&place);
                let i = variant_index(self.adts(), &t, &v.name);
                for (j, q) in self.placed(pats, &t, Some(i)) {
                    self.bind(q, &place.project(Proj::Variant(i, j)));
                }
                self.consume(&place, Some(i), p);
            }
            PatternKind::Struct(_, _, fields, _) => {
                let t = self.place_ty(&place);
                for fp in fields {
                    let j = field_index(self.adts(), &t, &fp.name.name);
                    self.bind(&fp.pat, &place.project(Proj::Field(j)));
                }
                self.consume(&place, None, p);
            }
            PatternKind::Array(pats) | PatternKind::Tuple(pats) => {
                for (q, at) in self.values(pats, &place) {
                    self.bind(q, &at);
                }
                self.consume(&place, None, p);
            }
            // What's behind a reference isn't the body's own, so nothing
            // under one is used up.
            PatternKind::Ref(inner, _) => self.bind(inner, &place.project(Proj::Deref)),
            // Whichever alternative matched binds the variables, and uses up
            // what it takes apart.
            PatternKind::Or(alts)
                if !alts.is_empty() && (has_binds(p) || self.consumes(p, &place)) =>
            {
                let alts = self.reached(alts);
                let blocks: Vec<Bb> = alts.iter().map(|_| self.new_block()).collect();
                let join = self.new_block();
                let pats = alts.iter().map(|alt| self.pat(alt, &place)).collect();
                self.terminate(Term::Match(place.clone(), pats, blocks.clone()));
                for (alt, b) in alts.iter().zip(blocks) {
                    self.block = b;
                    self.bind(alt, &place);
                    self.goto(join);
                }
                self.block = join;
            }
            _ => {}
        }
    }
}

impl<'a> Builder<'a> {
    /// How many values a value of type `t` has, as a pattern takes it
    /// apart: variant `variant`'s fields, if it's an enum, an array's
    /// values, or a tuple's or struct's fields.
    fn arity(&self, t: &Type, variant: Option<usize>) -> usize {
        match (variant, t) {
            (Some(i), t) => variant_fields(self.adts(), t, i).len(),
            (None, Type::Array(_, n)) => match **n {
                Type::Nat(n) => usize::try_from(n).expect("a length that fits"),
                _ => unreachable!("an array a pattern takes apart has a length (lemma A6)"),
            },
            (None, Type::Tuple(ts)) => ts.len(),
            (None, t) => struct_fields(self.adts(), t).expect("a struct").len(),
        }
    }

    /// The patterns `pats` of the values of a `t` (of variant `variant`, if
    /// it's an enum), each with the index of the value it's for: a `..`
    /// among them stands for the ones they don't name (`ast::rest_fields`).
    fn placed<'p>(
        &self,
        pats: &'p [Pattern],
        t: &Type,
        variant: Option<usize>,
    ) -> Vec<(usize, &'p Pattern)> {
        rest_fields(pats, self.arity(t, variant)).expect("as many as the checker saw")
    }

    /// The patterns `pats` of the values of the tuple, array or slice at
    /// `place`, each with where its value is there: a slice's from its first,
    /// or, after a `..`, from its last, and what `rest @ ..` names, what's
    /// between them (docs/143-slice-patterns.md).
    fn values<'p>(&self, pats: &'p [Pattern], place: &Place) -> Vec<(&'p Pattern, Place)> {
        let t = self.place_ty(place);
        let Type::Slice(_) = t else {
            return (self.placed(pats, &t, None).into_iter())
                .map(|(j, q)| (q, place.project(Proj::Field(j))))
                .collect();
        };
        let (front, rest) = slice_parts(pats);
        let mut out: Vec<(&Pattern, Place)> = (front.iter().enumerate())
            .map(|(i, q)| (q, place.project(Proj::Front(i))))
            .collect();
        if let Some((name, back)) = rest {
            let (f, b) = (front.len(), back.len());
            out.extend(name.map(|q| (q, place.project(Proj::Rest(f, b)))));
            let last = |i: usize| place.project(Proj::Back(b - 1 - i, f + b));
            out.extend(back.iter().enumerate().map(|(i, q)| (q, last(i))));
        }
        out
    }

    /// Those of the alternatives `alts` that a value may get to: all but the
    /// ones the checker made up and found none does (`Typed::unreached`).
    fn reached<'p>(&self, alts: &'p [Pattern]) -> Vec<&'p Pattern> {
        let not = &self.cx.typed().unreached;
        alts.iter().filter(|a| !not.contains(&a.id)).collect()
    }

    /// Works out the value each const pattern in `p` compares with, into
    /// a temporary of the `match`'s, before it looks at anything: what a
    /// use of the const would give, which can't have an effect (docs/36,
    /// C1), so when it's worked out makes no difference (lemma P3 of
    /// docs/100-patterns.md).
    fn const_values(&mut self, p: &'a Pattern) {
        match &p.kind {
            PatternKind::Const(e) => {
                let t = self.ty(e);
                let tmp = self.temp(t, e.span);
                self.expr_into(e, &Place::local(tmp));
                self.consts.insert(p.id, tmp);
            }
            PatternKind::Variant(_, _, _, pats)
            | PatternKind::Array(pats)
            | PatternKind::Tuple(pats)
            | PatternKind::Or(pats) => pats.iter().for_each(|q| self.const_values(q)),
            PatternKind::Struct(_, _, fields, _) => {
                fields.iter().for_each(|f| self.const_values(&f.pat))
            }
            PatternKind::Ref(inner, _) => self.const_values(inner),
            _ => {}
        }
    }
}

impl Builder<'_> {
    /// Uses up the value at `place`, of variant `variant` if it's an enum,
    /// taken apart by pattern `p`, if it's owned and isn't
    /// `Discard`. Matching it through a reference only looks at it.
    ///
    /// By the type known here, not the one the value has when it runs: in
    /// generic code, a `W<T>` that the checker can't show is `Discard` is
    /// used up here even where it turns out to be, so that it's dropped at
    /// the same point at every type, as a destructor would see. One left
    /// there, as its type is `Discard`, is marked `Kept`, for the
    /// interpreter to check it is at the type it turns out to be.
    fn consume(&mut self, place: &Place, variant: Option<usize>, p: &Pattern) {
        if self.consumes_at(place) {
            self.push(StmtKind::Consume(place.clone(), variant), p.span);
        } else if !super::moves::owned(self, place).1 {
            self.push(StmtKind::Kept(place.clone()), p.span);
        }
    }

    /// Is the value at `place` used up by a pattern that takes it apart? If
    /// it's owned, and it isn't `Discard`, or has a `discard` of its own,
    /// which taking it apart skips: in its module, that's how a value is
    /// ended another way, and elsewhere it's an error (`moves::abstraction`).
    fn consumes_at(&self, place: &Place) -> bool {
        let t = self.place_ty(place);
        let own = matches!(&t, Type::Adt(s, ..) if self.cx.traits().own_discard(s));
        !super::moves::owned(self, place).1 && (own || !self.cx.is_discard(&t))
    }

    /// Does pattern `p`, matching the value at `place`, use up anything?
    fn consumes(&self, p: &Pattern, place: &Place) -> bool {
        let mut place = place.clone();
        for _ in 0..self.peels(p) {
            place = place.project(Proj::Deref);
        }
        match &p.kind {
            PatternKind::Variant(_, _, v, pats) => {
                let t = self.place_ty(&place);
                let i = variant_index(self.adts(), &t, &v.name);
                self.consumes_at(&place)
                    || (self.placed(pats, &t, Some(i)).into_iter())
                        .any(|(j, q)| self.consumes(q, &place.project(Proj::Variant(i, j))))
            }
            PatternKind::Struct(_, _, fields, _) => {
                let t = self.place_ty(&place);
                self.consumes_at(&place)
                    || fields.iter().any(|fp| {
                        let j = field_index(self.adts(), &t, &fp.name.name);
                        self.consumes(&fp.pat, &place.project(Proj::Field(j)))
                    })
            }
            PatternKind::Array(pats) | PatternKind::Tuple(pats) => {
                self.consumes_at(&place)
                    || (self.values(pats, &place).into_iter()).any(|(q, at)| self.consumes(q, &at))
            }
            PatternKind::Or(alts) => {
                (self.reached(alts).into_iter()).any(|a| self.consumes(a, &place))
            }
            PatternKind::Ref(inner, _) => self.consumes(inner, &place.project(Proj::Deref)),
            // These take nothing apart. A `Rest` stands for values no
            // pattern names, and a `Path` has been resolved.
            PatternKind::Wild
            | PatternKind::Bind(..)
            | PatternKind::Int(..)
            | PatternKind::Range(..)
            | PatternKind::Bool(_)
            | PatternKind::Unit
            | PatternKind::Str(_)
            | PatternKind::Const(_)
            | PatternKind::Rest(_)
            | PatternKind::Path(..) => false,
        }
    }
}

/// The names in predicate `e` other than `binder`, each once.
fn pred_names<'e>(e: &'e Expr, binder: &str, out: &mut Vec<&'e str>) {
    if let ExprKind::Var(name, _) = &e.kind
        && name != binder
        && !out.contains(&name.as_str())
    {
        out.push(name);
    }
    e.each_child(&mut |c| pred_names(c, binder, out));
}

/// Does `p` bind any variables?
fn has_binds(p: &Pattern) -> bool {
    !p.binds().is_empty()
}

/// The type of what's at projection `p` of a value of type `t`.
pub(crate) fn project(adts: &Adts, t: &Type, p: Proj) -> Type {
    match (p, t) {
        (Proj::Deref, Type::Ref(_, _, inner) | Type::Box(inner)) => (**inner).clone(),
        // An array's values are its fields, in order, in a pattern: one of
        // a known length (`Type::Nat`), which only a pattern takes apart.
        (Proj::Field(_), Type::Array(elem, _)) => (**elem).clone(),
        // A slice's too, and the rest of one is a slice.
        (Proj::Front(_) | Proj::Back(..), Type::Slice(elem)) => (**elem).clone(),
        (Proj::Rest(..), t @ Type::Slice(_)) => t.clone(),
        (Proj::Field(i), t) => struct_fields(adts, t).expect("a struct")[i].1.clone(),
        (Proj::Variant(v, i), t) => variant_fields(adts, t, v)[i].clone(),
        (p, t) => unreachable!("{p:?} of `{t}`"),
    }
}

/// The index of variant `name` of enum type `t`.
fn variant_index(adts: &Adts, t: &Type, name: &str) -> usize {
    let Type::Adt(symbol, ..) = t else {
        unreachable!("variant of `{t}`")
    };
    match &adts[symbol].kind {
        AdtKind::Enum(variants) => variants.iter().position(|(v, _)| v == name),
        AdtKind::Struct(_) => None,
    }
    .expect("the checker found the variant")
}

/// The index of field `name` of struct type `t`.
fn field_index(adts: &Adts, t: &Type, name: &str) -> usize {
    let fields = struct_fields(adts, t).expect("a struct");
    let i = fields.iter().position(|(f, _)| f == name);
    i.expect("the checker found the field")
}

/// Does place expression `e` call something on the way to where it is, as
/// `*s.index_mut(i)`, which `s[i]` is?
/// Is `e` a place whose path has nothing to work out: a variable, or a
/// field or `*` of one?
fn quiet_place(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Var(..) => true,
        ExprKind::Field(x, _) | ExprKind::Unary(UnOp::Deref, x) => quiet_place(x),
        _ => false,
    }
}

fn calls_in(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Call(..) | ExprKind::MethodCall(..) => true,
        ExprKind::Field(x, _) | ExprKind::Unary(UnOp::Deref, x) => calls_in(x),
        _ => false,
    }
}

/// The `}` of loop body `body`. A `for`'s, as its rewrite goes round it
/// (docs/06e), is a block of one character, of a `match` of the iterator's
/// `next` whose first arm is the body the program wrote: that one's.
fn body_end(body: &Expr) -> Span {
    let mut body = body;
    if body.span.end - body.span.start == 1
        && let ExprKind::Block(stmts, None) = &body.kind
        && let [Stmt::BlockLike(step)] = stmts.as_slice()
        && let ExprKind::Match(_, arms) = &step.kind
        && let Some(first) = arms.first()
    {
        body = &first.body;
    }
    Span::new(body.span.end.saturating_sub(1), body.span.end)
}
