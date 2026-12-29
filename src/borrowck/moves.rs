//! Moves and mutability: that nothing is used after it's been moved out of,
//! that nothing is moved out from behind a reference, and that only what's
//! declared `mut`, or reached through a `&mut`, is changed.
//!
//! Whether a place may have been moved out of at a point depends on the
//! path taken to get there, so it's a *dataflow* problem: the set of places
//! that *may* be moved out of flows forward through the body, growing at
//! each move and shrinking at each assignment, and where two paths meet it's
//! what either brings (`moved`). A value that's moved out of on one path
//! but not another can't be used after they meet: types are checked once,
//! not per path.

use super::build::{Builder, project};
use super::describe;
use crate::ast::Capture;
use crate::error::{Edit, Error, Fix, Span};
use crate::mir::*;
use crate::traits::DISCARD;
use crate::types::{Type, struct_fields, variant_fields};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The places moved out of, each with where, in order.
type Moved = BTreeMap<Place, Span>;

/// The same, with the point of each move too, for saying whether it was in
/// an earlier time round a loop.
type MovedAt = BTreeMap<Place, (Span, Point)>;

/// The part of `place` that the body owns: up to the first `*` of a
/// reference. What's behind a reference belongs to someone else, so moving
/// out of it isn't allowed, and assigning to it doesn't make anything the
/// body owns hold a value again.
pub(super) fn owned(b: &Builder, place: &Place) -> (Place, bool) {
    let mut t = b.body.locals[place.local.0].ty.clone();
    for (i, p) in place.proj.iter().enumerate() {
        if let (Proj::Deref, Type::Ref(..)) = (p, &t) {
            let owned = Place {
                local: place.local,
                proj: place.proj[..i].to_vec(),
            };
            return (owned, true);
        }
        t = project(b.adts(), &t, *p);
    }
    (place.clone(), false)
}

/// That place `p`, of a variable a `match` arm's pattern binds, read
/// through the reference its guard has (`Builder::views`), can't be the
/// object of `act` there.
fn in_guard(b: &Builder, p: &Place, act: &str) -> String {
    format!(
        "cannot {act} `{}` in its arm's guard: what the pattern binds is only read there, as \
         it's bound once the guard holds",
        describe(b, p)
    )
}

/// Checks that nothing is moved out from behind a reference.
pub(crate) fn behind_references(b: &Builder) -> Result<(), Error> {
    for block in &b.body.blocks {
        for s in &block.stmts {
            let StmtKind::Assign { value, .. } = &s.kind else {
                continue;
            };
            for o in value.operands() {
                if let Operand::Move(p) = o
                    && owned(b, p).1
                {
                    let t = b.place_ty(p);
                    if b.views.contains_key(&p.local) {
                        return Err(Error::ty(s.span, in_guard(b, p, "move")));
                    }
                    // What a reference a call gave points to, as `s[i]` is
                    // `*s.index(i)`, has no name of its own.
                    let decl = &b.body.locals[p.local.0];
                    let what = match decl.name {
                        None if decl.of_static.is_some() => {
                            return Err(Error::ty(
                                s.span,
                                format!(
                                    "cannot move out of `{}`: it's in a static, which is there \
                                     for the whole run, and a `{t}` isn't `Copy`",
                                    describe(b, p)
                                ),
                            ));
                        }
                        None if p.proj.first() == Some(&Proj::Deref) => "this value".to_string(),
                        _ => format!("`{}`", describe(b, p)),
                    };
                    return Err(Error::ty(
                        s.span,
                        format!(
                            "cannot move out of {what}, which is behind a reference: a `{t}` \
                             isn't `Copy`, and the reference doesn't own it"
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Checks that nothing here takes apart a struct it can't see all the
/// fields of, unless it's `Discard` (lemma M2 of docs/06d-modules.md).
/// Outside its module, such a struct is *abstract*: its module made every
/// value of it, and whoever holds one can move it, borrow it, read its pub
/// fields through a place, and hand it back. Taking it apart, by moving a
/// field out or matching it by value, would end a value that isn't
/// `Discard` without its module's say, throwing the private rest away: a
/// file handle closed by nobody. `Discard` is the module saying that's fine.
pub(crate) fn abstraction(b: &Builder) -> Result<(), Error> {
    for s in b.body.blocks.iter().flat_map(|block| &block.stmts) {
        let places: Vec<(&Place, bool)> = match &s.kind {
            StmtKind::Assign { value, .. } => value
                .operands()
                .into_iter()
                .filter_map(|o| match o {
                    Operand::Move(p) => Some((p, false)),
                    _ => None,
                })
                .collect(),
            StmtKind::Consume(p, None) => vec![(p, true)],
            _ => Vec::new(),
        };
        for (place, whole) in places {
            let mut t = b.body.locals[place.local.0].ty.clone();
            let mut parts = Vec::new();
            for p in &place.proj {
                parts.push((t.clone(), matches!(p, Proj::Field(_))));
                t = project(b.adts(), &t, *p);
            }
            if whole {
                parts.push((t, true));
            }
            for (t, taken) in parts {
                if let Type::Adt(symbol, ..) = &t
                    && taken
                    && b.cx.traits().own_discard(symbol)
                    && !b.cx.within_module_of(symbol)
                {
                    return Err(Error::ty(
                        s.span,
                        format!(
                            "can't take `{t}` apart here: it has a `discard` of its own, which \
                             only {} may skip",
                            b.cx.module_of(symbol)
                        ),
                    ));
                }
                if let Type::Adt(symbol, ..) = &t
                    && taken
                    && b.cx.is_abstract(symbol)
                    && !b.cx.is_discard(&t)
                {
                    return Err(Error::ty(
                        s.span,
                        format!(
                            "can't take `{t}` apart here: it has private fields and isn't \
                             `Discard`, so only {} can",
                            b.cx.module_of(symbol)
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Checks that whatever's assigned to or borrowed `&mut` may be changed,
/// and returns the locals that had to be `mut` for that.
///
/// In a closure's body, what it captured by value may be changed if the
/// variable is `mut` where the closure is, which then needs it to be: those
/// are the second list, by id.
pub(crate) fn mutability(b: &Builder) -> Result<(Vec<Local>, Vec<crate::ast::NodeId>), Error> {
    let mut needed = Vec::new();
    let mut captured = Vec::new();
    let changes = b
        .body
        .blocks
        .iter()
        .flat_map(|block| &block.stmts)
        .flat_map(|s| {
            let mut out = Vec::new();
            if let StmtKind::Assign {
                place,
                value,
                declare,
            } = &s.kind
            {
                if let Rvalue::Ref(_, true, place) = value {
                    out.push((s, place, true));
                }
                if !declare && !first_value(b, place) {
                    out.push((s, place, false));
                }
            }
            out
        });
    {
        for (s, place, borrow) in changes {
            let act = |target: &str| match borrow {
                true => format!("cannot borrow `{target}` as mutable"),
                false => format!("cannot assign to `{target}`"),
            };
            if borrow && b.body.unique_by_closures.contains(&s.span) {
                continue;
            }
            // It may be changed if each reference on the way to it is a
            // `&mut`, whatever holds the first; behind a `&` anywhere it may
            // not, as what the `&` points to is shared, and so is every
            // `&mut` in it (lemma B1 of docs/68-fail-closed.md): `**a`, of
            // an `a: &&mut T`, is behind `a`. Otherwise, it's up to the
            // local.
            // In a closure's body, the reference to the closure doesn't
            // count: what it owns is as changeable as the variable was.
            let mut t = b.body.locals[place.local.0].ty.clone();
            let own = match env_var(b, place) {
                Some(_) => usize::from(matches!(t, Type::Ref(..))) + 1,
                None => 0,
            };
            let mut behind = None;
            for (i, p) in place.proj.iter().enumerate() {
                if let (Proj::Deref, Type::Ref(_, m, _)) = (p, &t)
                    && i >= own
                    && !matches!(behind, Some((false, _)))
                {
                    behind = Some((*m, i));
                }
                t = project(b.adts(), &t, *p);
            }
            match behind {
                Some((true, _)) => continue,
                // What's in a static is only ever shared (lemma Y4 of
                // docs/38-statics.md).
                Some((false, 0)) if b.body.locals[place.local.0].of_static.is_some() => {
                    return Err(Error::ty(
                        s.span,
                        format!(
                            "{}: it's in a static, which is only ever shared, so it changes \
                             only through what's in it, like an atomic",
                            act(&describe(b, place)),
                        ),
                    ));
                }
                Some((false, 0)) if b.views.contains_key(&place.local) => {
                    let act = if borrow {
                        "borrow as mutable"
                    } else {
                        "assign to"
                    };
                    return Err(Error::ty(s.span, in_guard(b, place, act)));
                }
                Some((false, i)) => {
                    let through = Place {
                        local: place.local,
                        proj: place.proj[..i].to_vec(),
                    };
                    return Err(Error::ty(
                        s.span,
                        format!(
                            "{}: it's behind a `&` reference, `{}`, and only what's behind a \
                             `&mut` can be changed",
                            act(&describe(b, place)),
                            describe(b, &through)
                        ),
                    ));
                }
                None => {}
            }
            // What a closure owns may change if the variable may, which then
            // needs to be `mut` where the closure is, and if the closure's
            // call has it by `&mut` or by value, not by `&`.
            if let Some(v) = env_var(b, place)
                && v.capture == Capture::Value
            {
                if let Type::Ref(_, false, _) = b.body.locals[place.local.0].ty {
                    return Err(Error::ty(
                        s.span,
                        format!(
                            "{}: this closure is `Fn`, called through a `&`",
                            act(&describe(b, place))
                        ),
                    ));
                }
                if v.mutable {
                    captured.push(v.id);
                    continue;
                }
                let name = &v.name;
                return Err(Error::ty(
                    s.span,
                    format!(
                        "{}, as `{name}` isn't declared `mut`",
                        act(&describe(b, place))
                    ),
                )
                .with_note(v.span, format!("`{name}` is declared here"))
                .with_fix(Fix::new(
                    format!("make `{name}` mutable"),
                    vec![Edit::insert(v.span.start, "mut ")],
                )));
            }
            let decl = &b.body.locals[place.local.0];
            if decl.mutable {
                needed.push(place.local);
                continue;
            }
            let name = decl.name.clone().unwrap_or_default();
            let target = describe(b, place);
            let e = match decl.kind {
                _ if borrow && b.body.changed_by_closures.contains(&s.span) => Error::ty(
                    s.span,
                    format!(
                        "this closure changes `{target}`, so it borrows it mutably, and `{name}` \
                         isn't declared `mut`"
                    ),
                )
                .with_note(decl.span, format!("`{name}` is declared here"))
                .with_fix(Fix::new(
                    format!("make `{name}` mutable"),
                    vec![Edit::insert(decl.span.start, "mut ")],
                )),
                _ => {
                    let by_ref = decl.by_ref;
                    let e = Error::ty(
                        s.span,
                        format!("{}, as `{name}` isn't declared `mut`", act(&target)),
                    )
                    .with_note(decl.span, format!("`{name}` is declared here"));
                    match by_ref {
                        Some(_) => e,
                        None => e.with_fix(Fix::new(
                            format!("make `{name}` mutable"),
                            vec![Edit::insert(decl.span.start, "mut ")],
                        )),
                    }
                }
            };
            return Err(e);
        }
    }
    deferred(b, &mut needed)?;
    Ok((needed, captured))
}

/// The variable a closure captured that `place`, in its body, is in, if
/// it's in one: the field of the closure it's in, or what that points to.
pub(crate) fn env_var<'b>(b: &'b Builder, place: &Place) -> Option<&'b EnvVar> {
    let decl = &b.body.locals[place.local.0];
    if decl.kind != LocalKind::Env {
        return None;
    }
    let skip = usize::from(matches!(decl.ty, Type::Ref(..)));
    match place.proj.get(skip)? {
        Proj::Field(i) => b.body.env.get(*i),
        _ => None,
    }
}

/// Is assigning to `place` maybe giving a variable declared with no value,
/// `let x;`, its first one? `deferred` checks it is.
fn first_value(b: &Builder, place: &Place) -> bool {
    place.proj.is_empty() && b.body.locals[place.local.0].deferred
}

/// Checks that what's assigned to a variable declared with no value, and
/// not `mut`, doesn't have one already, and adds those that are `mut` to
/// `needed` where they may.
///
/// Which may have a value depends on the path taken, so it's another
/// forward dataflow problem: where each variable may have been given one
/// flows forward, and where paths meet, it's what either brings.
fn deferred(b: &Builder, needed: &mut Vec<Local>) -> Result<(), Error> {
    let body = &b.body;
    if !body.locals.iter().any(|l| l.deferred) {
        return Ok(());
    }
    type Given = Vec<Option<Span>>;
    let step = |state: &mut Given, s: &Statement| match &s.kind {
        StmtKind::Assign { place, .. } if first_value(b, place) => {
            state[place.local.0].get_or_insert(s.span);
        }
        StmtKind::Dead(l) => state[l.0] = None,
        _ => {}
    };
    let mut ins: Vec<Option<Given>> = vec![None; body.blocks.len()];
    ins[0] = Some(vec![None; body.locals.len()]);
    let mut todo = vec![0];
    while let Some(bb) = todo.pop() {
        let mut state = ins[bb].clone().expect("reached");
        body.blocks[bb]
            .stmts
            .iter()
            .for_each(|s| step(&mut state, s));
        for succ in body.successors(Bb(bb)) {
            let new = match &ins[succ.0] {
                None => state.clone(),
                Some(old) => old.iter().zip(&state).map(|(a, b)| a.or(*b)).collect(),
            };
            if ins[succ.0].as_ref() != Some(&new) {
                ins[succ.0] = Some(new);
                todo.push(succ.0);
            }
        }
    }
    let mut first: Option<Error> = None;
    for (bb, block) in body.blocks.iter().enumerate() {
        let Some(mut state) = ins[bb].clone() else {
            continue;
        };
        for s in &block.stmts {
            if let StmtKind::Assign { place, .. } = &s.kind
                && first_value(b, place)
                && let Some(given) = state[place.local.0]
            {
                let decl = &body.locals[place.local.0];
                if decl.mutable {
                    needed.push(place.local);
                } else if first.as_ref().is_none_or(|f| s.span.start < f.span.start) {
                    let name = decl.name.clone().unwrap_or_default();
                    let note = match given.start >= s.span.start {
                        true => "given a value here, in an earlier time round the loop",
                        false => "given a value here",
                    };
                    first = Some(
                        Error::ty(
                            s.span,
                            format!(
                                "cannot assign twice to `{name}`, as it isn't declared `mut`: it \
                                 may have a value already"
                            ),
                        )
                        .with_note(given, note)
                        .with_fix(Fix::new(
                            format!("make `{name}` mutable"),
                            vec![Edit::insert(decl.span.start, "mut ")],
                        )),
                    );
                }
            }
            step(&mut state, s);
        }
    }
    match first {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Checks that nothing is used while it may have been moved out of.
pub(crate) fn moves(b: &Builder) -> Result<(), Error> {
    // Which places may have been moved out of is decided without where
    // each was, which only an error says: so that's worked out again for
    // it, which finds an error where this does, as what's moved is the
    // same, and the same error as before, as it's the same search.
    let found = flow::<Places>(b);
    if found.is_ok() && !cfg!(debug_assertions) {
        return Ok(());
    }
    let said = flow::<MovedAt>(b);
    debug_assert_eq!(
        found.is_ok(),
        said.is_ok(),
        "what may be moved differs with where each was"
    );
    said
}

/// What may have been moved out of before a point, by the dataflow
/// `moves` describes: each place with where it was (`MovedAt`), to say
/// why a use isn't allowed, or which places only (`Places`). Either way
/// the same places: a place is in it if it, or what it's part of, was
/// moved out of on some path to here, and hasn't been given a value since.
trait MayMoved: Clone + PartialEq {
    /// At the start, with each local but the parameters and captured
    /// variables, which have values, there since its declaration, `at`.
    fn start(b: &Builder, at: impl Fn(Local) -> (Span, Point)) -> Self;

    /// What either has, where paths meet: of a place both have, where it
    /// was as `self` has it.
    fn join(&mut self, other: &Self);

    /// `p` is moved out of at `at`, and its parts with it.
    fn moved(&mut self, p: &Place, at: (Span, Point));

    /// `p` and its parts are given values: what it's part of keeps what it
    /// had.
    fn given(&mut self, p: &Place);

    /// The first place, in order, that `p` is part of (or is), or if
    /// `whole`, that's part of `p`, with where it was moved out of.
    fn of(&self, b: &Builder, p: &Place, whole: bool) -> Option<(Place, (Span, Point))>;

    /// The first place, in order, that `p` is part of, but isn't `p`, with
    /// where.
    fn holding(&self, b: &Builder, p: &Place) -> Option<(Place, (Span, Point))>;
}

/// Where a local with no value yet has been, for a set that says only
/// which places: its declaration, at the start, as `MovedAt` says.
fn declared(b: &Builder, l: Local) -> (Span, Point) {
    let entry = Point {
        block: Bb(0),
        index: 0,
    };
    (b.body.locals[l.0].span, entry)
}

impl MayMoved for MovedAt {
    fn start(b: &Builder, at: impl Fn(Local) -> (Span, Point)) -> Self {
        let mut start = MovedAt::new();
        for (i, l) in b.body.locals.iter().enumerate() {
            if !matches!(l.kind, LocalKind::Param | LocalKind::Env) {
                start.insert(Place::local(Local(i)), at(Local(i)));
            }
        }
        start
    }

    fn join(&mut self, other: &Self) {
        for (p, at) in other {
            self.entry(p.clone()).or_insert(*at);
        }
    }

    fn moved(&mut self, p: &Place, at: (Span, Point)) {
        forget_within(self, p);
        self.insert(p.clone(), at);
    }

    fn given(&mut self, p: &Place) {
        forget_within(self, p);
    }

    // What `p` is part of comes before it, the shortest first, then what's
    // part of it, as places are ordered; no other place is either.
    fn of(&self, b: &Builder, p: &Place, whole: bool) -> Option<(Place, (Span, Point))> {
        if let Some(found) = self.holding(b, p) {
            return Some(found);
        }
        let mut within = (self.range(p.clone()..)).take_while(|(m, _)| m.within(p));
        let first = match whole {
            true => within.next(),
            false => within.next().filter(|(m, _)| *m == p),
        };
        first.map(|(m, at)| (m.clone(), *at))
    }

    fn holding(&self, _: &Builder, p: &Place) -> Option<(Place, (Span, Point))> {
        (0..p.proj.len()).find_map(|n| {
            let m = Place {
                local: p.local,
                proj: p.proj[..n].to_vec(),
            };
            self.get(&m).map(|at| (m, *at))
        })
    }
}

impl MayMoved for Places {
    fn start(b: &Builder, _: impl Fn(Local) -> (Span, Point)) -> Self {
        let mut start = Places::new(b.body.locals.len());
        for (i, l) in b.body.locals.iter().enumerate() {
            if !matches!(l.kind, LocalKind::Param | LocalKind::Env) {
                start.add(Place::local(Local(i)));
            }
        }
        start
    }

    fn join(&mut self, other: &Self) {
        Places::join(self, other);
    }

    fn moved(&mut self, p: &Place, _: (Span, Point)) {
        self.add(p.clone());
    }

    fn given(&mut self, p: &Place) {
        self.remove(p);
    }

    // Where isn't kept: it's said to be the local's declaration, which only
    // the message, never made of this, reads.
    fn of(&self, b: &Builder, p: &Place, whole: bool) -> Option<(Place, (Span, Point))> {
        let at = declared(b, p.local);
        if self.whole(p.local) {
            return Some((Place::local(p.local), at));
        }
        let held = (1..=p.proj.len()).find_map(|n| {
            let m = Place {
                local: p.local,
                proj: p.proj[..n].to_vec(),
            };
            self.parts.contains(&m).then_some(m)
        });
        // Nor is `p` in it, then: so the first of `within` is part of it.
        let part = || whole.then(|| self.within(p).next().cloned()).flatten();
        held.or_else(part).map(|m| (m, at))
    }

    fn holding(&self, b: &Builder, p: &Place) -> Option<(Place, (Span, Point))> {
        let m = match self.whole(p.local) {
            true => Place::local(p.local),
            false => (1..p.proj.len()).find_map(|n| {
                let m = Place {
                    local: p.local,
                    proj: p.proj[..n].to_vec(),
                };
                self.parts.contains(&m).then_some(m)
            })?,
        };
        (m != *p).then(|| (m, declared(b, p.local)))
    }
}

/// `moves`, keeping what may be moved out of as `S` does.
fn flow<S: MayMoved>(b: &Builder) -> Result<(), Error> {
    let body = &b.body;
    // At the start, only the parameters and captured variables have values.
    let start = S::start(b, |l| declared(b, l));
    let mut ins: Vec<Option<S>> = vec![None; body.blocks.len()];
    ins[0] = Some(start);
    let mut todo = vec![0];
    while let Some(bb) = todo.pop() {
        let mut state = ins[bb].clone().expect("reached");
        for (index, s) in body.blocks[bb].stmts.iter().enumerate() {
            let point = Point {
                block: Bb(bb),
                index,
            };
            step(b, &mut state, s, point).map_err(|e| e.0)?;
        }
        for succ in body.successors(Bb(bb)) {
            let new = match &ins[succ.0] {
                None => state.clone(),
                Some(old) => {
                    let mut new = old.clone();
                    new.join(&state);
                    new
                }
            };
            if ins[succ.0].as_ref() != Some(&new) {
                ins[succ.0] = Some(new);
                todo.push(succ.0);
            }
        }
    }
    Ok(())
}

/// Not an error yet: one found while looking.
struct Found(Error);

/// What statement `s`, at `point`, does to `state`, the places that may be
/// moved out of before it, or the error if it uses one.
fn step<S: MayMoved>(b: &Builder, state: &mut S, s: &Statement, point: Point) -> Result<(), Found> {
    let here = (s.span, point);
    match &s.kind {
        StmtKind::Assign { place, value, .. } => {
            for o in value.operands() {
                match o {
                    Operand::Copy(p) => used(b, state, p, true, here)?,
                    Operand::Move(p) => {
                        used(b, state, p, true, here)?;
                        state.moved(&owned(b, p).0, here);
                    }
                    Operand::Const(_) => {}
                }
            }
            if let Rvalue::Ref(_, _, p) = value {
                used(b, state, p, true, here)?;
            }
            let (owned, behind) = owned(b, place);
            if behind {
                // Through a reference: the reference itself must be there.
                used(b, state, &owned, false, here)?;
            } else {
                if let Some((m, (at, _))) = state.holding(b, &owned) {
                    let decl = &b.body.locals[m.local.0];
                    let why = match m == Place::local(m.local) && at == decl.span {
                        true => "which has no value here".to_string(),
                        false => "which was moved out of".to_string(),
                    };
                    return Err(Found(Error::ty(
                        s.span,
                        format!(
                            "cannot assign to `{}`, part of `{}`, {why}",
                            describe(b, place),
                            describe(b, &m)
                        ),
                    )));
                }
                state.given(&owned);
            }
        }
        StmtKind::Inspect(p) => used(b, state, p, false, here)?,
        // What the pattern moved out of it is gone already, so it's the
        // rest that has to be there.
        StmtKind::Consume(p, _) => {
            used(b, state, p, false, here)?;
            state.moved(p, here);
        }
        StmtKind::Dead(l) => state.moved(&Place::local(*l), here),
        StmtKind::Refine(..)
        | StmtKind::Holds(_)
        | StmtKind::Starts(_)
        | StmtKind::Guessed(_)
        | StmtKind::Enters(_)
        | StmtKind::Down(_)
        | StmtKind::Kept(_)
        | StmtKind::By(_)
        | StmtKind::Done(_)
        | StmtKind::Drop(..)
        | StmtKind::Free(_) => {}
    }
    Ok(())
}

/// Checks that `place` can be used where `at` says, a span and a point:
/// that nothing it's part of may have been moved out of, nor, if `whole`,
/// any part of it.
fn used<S: MayMoved>(
    b: &Builder,
    state: &S,
    place: &Place,
    whole: bool,
    at: (Span, Point),
) -> Result<(), Found> {
    let (span, point) = at;
    let (owned, _) = owned(b, place);
    if let Some((m, (moved_at, moved_point))) = state.of(b, &owned, whole) {
        let (m, moved_at, moved_point) = (&m, &moved_at, &moved_point);
        let partly = whole && m.within(&owned) && *m != owned;
        let decl = &b.body.locals[m.local.0];
        // A variable that's out of scope, or not given a value yet: the
        // checker wouldn't let either be named, so it's a temporary, or a
        // variable from an earlier time round a loop.
        let target = describe(b, place);
        let message = match partly {
            true => format!(
                "use of partly moved value `{target}`: `{}` was moved out of it",
                describe(b, m)
            ),
            false if *m == Place::local(m.local) && *moved_at == decl.span => {
                format!("use of `{target}`, which has no value here")
            }
            false if owned == *m => format!("use of moved value `{target}`"),
            false => format!("use of moved value `{}`", describe(b, m)),
        };
        let mut e = Error::ty(span, message);
        if *moved_at != decl.span {
            // A move written after the use can still come first: a call's
            // borrows are taken after its arguments.
            let note = match b.body.same_round(*moved_point, point) {
                false => "moved here, in an earlier time round the loop".to_string(),
                true => format!("`{}` was moved here", describe(b, m)),
            };
            e = e.with_note(*moved_at, note);
        }
        if decl.kind != LocalKind::Temp && *moved_at != decl.span {
            let t = b.place_ty(m);
            e = e.with_note(
                decl.span,
                format!(
                    "`{}` is a `{t}`, which isn't `Copy`, so using it moves it",
                    describe(b, m)
                ),
            );
        }
        return Err(Found(e));
    }
    Ok(())
}

/// The variables declared `mut` that didn't need to be: nothing assigns
/// to them or borrows them `&mut`. Each with where the `mut` is.
pub(crate) fn unused_mut(b: &Builder, needed: &[Local]) -> Vec<(String, Span)> {
    let mut out = Vec::new();
    for (i, l) in b.body.locals.iter().enumerate() {
        if let (Some(span), Some(name)) = (l.mut_span, &l.name)
            && l.mutable
            && !needed.contains(&Local(i))
        {
            out.push((name.clone(), span));
        }
    }
    out
}

//   Γ ⊢ e : U
//  ------------------ (Weaken)   if T: Discard
//   Γ, x : T ⊢ e : U
//
//   Γ, x : T, x : T ⊢ e : U
//  ------------------------- (Contract)   if T: Copy
//   Γ, x : T ⊢ e : U
//
// Without the two, each variable in the context is used exactly once: a
// *linear* type system. Moves give `Contract` up for what isn't `Copy`,
// and this, `Weaken` for what isn't `Discard`: a value of such a type must
// be *used up* on every path that goes on, moved somewhere or taken apart
// by a pattern, rather than dropped where its owner goes out of scope, or
// thrown away by giving its place a new value. `trait Copy: Discard`, as
// a value that can be copied can't be used up exactly once.
//
// A path that never goes on is exempt: a call that returns `!` ends its
// block, with nothing after it, as a panic aborts the program, and nothing
// is dropped on the way.

/// What may have been used up or moved out of, each with where, as in
/// `moves`, and what *definitely* has, on every path to here. Where each
/// may have been is kept only to say why a value isn't used up (`may`,
/// `Some` then): what's gone is decided without it (`linear`).
#[derive(Clone, PartialEq)]
pub(super) struct Gone {
    may: Option<Moved>,
    must: Places,
}

/// A set of places, each with its parts: the locals that are in it whole,
/// by a bit each, and parts of the others, none part of another, in
/// order. It has what a set of places has that's added to by adding a
/// place unless what it's part of is there, and dropping its parts, as
/// `must` was: the same places, asked of in the same order. Asking of a
/// place looks only at its local's, and a copy of it, which each block
/// has, takes a bit for each local, which in a long body is most of them
/// (none has a value before it's given one, nor once it's out of scope).
#[derive(Clone, PartialEq, Eq)]
struct Places {
    whole: Vec<u64>,
    parts: BTreeSet<Place>,
}

impl Places {
    /// No places, of a body with `locals` locals.
    fn new(locals: usize) -> Places {
        Places {
            whole: vec![0; locals.div_ceil(64)],
            parts: BTreeSet::new(),
        }
    }

    fn whole(&self, l: Local) -> bool {
        self.whole[l.0 / 64] & (1 << (l.0 % 64)) != 0
    }

    fn set_whole(&mut self, l: Local, to: bool) {
        match to {
            true => self.whole[l.0 / 64] |= 1 << (l.0 % 64),
            false => self.whole[l.0 / 64] &= !(1 << (l.0 % 64)),
        }
    }

    /// The parts it has that are part of `p`, `p` too, in order: they're
    /// together in it, from `p` on.
    fn within<'a>(&'a self, p: &'a Place) -> impl Iterator<Item = &'a Place> + 'a {
        (self.parts.range(p.clone()..)).take_while(move |m| m.within(p))
    }

    /// Is `p`, or what it's part of, in it?
    fn covered(&self, p: &Place) -> bool {
        self.whole(p.local)
            || (1..=p.proj.len()).any(|n| {
                self.parts.contains(&Place {
                    local: p.local,
                    proj: p.proj[..n].to_vec(),
                })
            })
    }

    /// Adds `p`, unless it's covered already, and drops its parts, which
    /// it covers.
    fn add(&mut self, p: Place) {
        if self.covered(&p) {
            return;
        }
        let parts: Vec<Place> = self.within(&p).cloned().collect();
        for m in parts {
            self.parts.remove(&m);
        }
        match p.proj.is_empty() {
            true => self.set_whole(p.local, true),
            false => {
                self.parts.insert(p);
            }
        }
    }

    /// Takes `p` out, and its parts: what it's part of stays.
    fn remove(&mut self, p: &Place) {
        if p.proj.is_empty() {
            self.set_whole(p.local, false);
        }
        let parts: Vec<Place> = self.within(p).cloned().collect();
        for m in parts {
            self.parts.remove(&m);
        }
    }

    /// What's in both, where paths meet: what one has that the other
    /// covers.
    fn meet(&self, other: &Places) -> Places {
        let whole = (self.whole.iter().zip(&other.whole))
            .map(|(a, b)| a & b)
            .collect();
        let mut out = Places {
            whole,
            parts: BTreeSet::new(),
        };
        for (x, y) in [(self, other), (other, self)] {
            for p in x.parts.iter().filter(|p| y.covered(p)) {
                out.add(p.clone());
            }
        }
        out
    }

    /// What's in either, where paths meet.
    fn join(&mut self, other: &Places) {
        for (a, b) in self.whole.iter_mut().zip(&other.whole) {
            *a |= b;
        }
        let parts: Vec<Place> = (self.parts.iter())
            .filter(|p| self.whole(p.local))
            .cloned()
            .collect();
        for p in parts {
            self.parts.remove(&p);
        }
        for p in &other.parts {
            self.add(p.clone());
        }
    }
}

/// Takes `p` and its parts out of `map`: they're together in it, from `p`
/// on, as no other place is part of `p`.
fn forget_within<V>(map: &mut BTreeMap<Place, V>, p: &Place) {
    let parts: Vec<Place> = (map.range(p.clone()..))
        .take_while(|(m, _)| m.within(p))
        .map(|(m, _)| m.clone())
        .collect();
    for m in parts {
        map.remove(&m);
    }
}

/// Why a value is thrown away, for saying so.
#[derive(Clone, Copy)]
enum Dropped {
    /// It goes out of scope.
    Dead,
    /// Its place is given a new value.
    Assign,
    /// A pattern takes it apart, of this variant if it's an enum, and
    /// doesn't move out the rest.
    Consume(Option<usize>),
}

/// Checks that every value that isn't `Discard` is used up on every path
/// that goes on: never dropped while some part of it may still hold one.
///
/// Invariant: a value is dropped only at a `Dead` (a scope's or
/// statement's end, or a jump out of them), at an `Assign` (what the place
/// held), and at a `Consume` (what the pattern didn't move out), where drop
/// elaboration puts the `Drop`s of what's there (`drops::elaborate`); and
/// moved only by a `Move` operand. The interpreter checks each drop for a
/// leak (`Interp::drop`), so a program this lets through that throws away a
/// linear value fails there. Where the value's type has a `discard` of its
/// own, its drop glue calls it, unless the value's been taken apart, as
/// here, which elaboration drops part by part; `drop_uses` makes such a
/// drop a use of the value.
///
/// Whether it's been used up depends on the path, so it's a dataflow
/// problem, like `moves`, but asking what *must* be gone: where paths meet,
/// what's gone on both. Then each statement that drops a value is checked
/// against what's gone before it.
///
/// Whether a type is `Discard` is up to `Traits::implements`, with the
/// bounds in scope. Monomorphisation's copy has to agree, at every type
/// argument, or a value this lets be dropped would leak there. For a rigid
/// projection, `T::Out`, that holds as it's `Discard` only by a bound of
/// the function's, which each caller proved of what it stands for, or by
/// the trait's declaration, `type Out: Discard;`, which each impl was
/// checked against (`Checker::assoc_bounds`).
///
/// A closure is `Discard` if what it captured is, and one that owns what
/// isn't is `FnOnce` only, called by value: then its body has it as a
/// parameter, whose fields it must use up, each said by name (`leftover`).
/// So every closure called by `&` or `&mut` may be dropped, which a call of
/// it as `FnOnce` does, after.
///
/// A part whose type isn't `Discard`, but has an impl of `Discard` for a
/// refined type (`DiscardWhen`), may be dropped where that refinement
/// holds of it: what's returned, by statement, is each such part, which
/// the refinement checker proves it of there (lemma W1 of
/// docs/80-discard-when.md). Drop elaboration drops it by that impl's
/// `discard`, whose `self` the refinement is of.
pub(crate) fn linear(
    b: &Builder,
    ins: &[Option<Gone>],
) -> Result<HashMap<Point, Vec<Place>>, Error> {
    let found = used_up(b, ins);
    // What's gone on every path is decided without where each part may
    // have gone, which only an error says: so it's worked out again for
    // that, which finds the same error, as what must be gone is the same.
    let said = match found {
        Ok(_) if !cfg!(debug_assertions) => return found,
        _ => used_up(b, &gone_states(b, true)),
    };
    // Not what it says: without where each part may have gone, it can't
    // say it was used up on some paths.
    debug_assert_eq!(
        found.as_ref().map_err(|e| e.span),
        said.as_ref().map_err(|e| e.span),
        "what must be gone differs with where each may have"
    );
    said
}

/// `linear`'s check, from `ins`, what's gone at the start of each block.
fn used_up(b: &Builder, ins: &[Option<Gone>]) -> Result<HashMap<Point, Vec<Place>>, Error> {
    let body = &b.body;
    let mut first: Option<Error> = None;
    let mut when: HashMap<Point, Vec<Place>> = HashMap::new();
    for (bb, block) in body.blocks.iter().enumerate() {
        let Some(mut state) = ins[bb].clone() else {
            continue;
        };
        for (index, s) in block.stmts.iter().enumerate() {
            let mut parts = Vec::new();
            if let Err(e) = gone(b, &mut state, s, Some(&mut parts))
                && first.as_ref().is_none_or(|f| e.span.start < f.span.start)
            {
                first = Some(e);
            }
            if !parts.is_empty() {
                let at = Point {
                    block: Bb(bb),
                    index,
                };
                when.insert(at, parts);
            }
        }
    }
    match first {
        Some(e) => Err(e),
        None => Ok(when),
    }
}

/// What's gone at the start of each block, by the dataflow `linear`
/// describes: `None` for a block nothing reaches. With where each place
/// may have gone if `say`, which only saying an error needs.
pub(super) fn gone_states(b: &Builder, say: bool) -> Vec<Option<Gone>> {
    let body = &b.body;
    let mut start = Gone {
        may: say.then(Moved::new),
        must: Places::new(body.locals.len()),
    };
    for (i, l) in body.locals.iter().enumerate() {
        if !matches!(l.kind, LocalKind::Param | LocalKind::Env) {
            if let Some(may) = &mut start.may {
                may.insert(Place::local(Local(i)), l.span);
            }
            start.must.add(Place::local(Local(i)));
        }
    }
    let mut ins: Vec<Option<Gone>> = vec![None; body.blocks.len()];
    ins[0] = Some(start);
    let mut todo = vec![0];
    while let Some(bb) = todo.pop() {
        let mut state = ins[bb].clone().expect("reached");
        for s in &body.blocks[bb].stmts {
            let _ = gone(b, &mut state, s, None);
        }
        for succ in body.successors(Bb(bb)) {
            let new = match &ins[succ.0] {
                None => state.clone(),
                Some(old) => {
                    let may = (old.may.as_ref().zip(state.may.as_ref())).map(|(old, now)| {
                        let mut may = old.clone();
                        for (p, span) in now {
                            may.entry(p.clone()).or_insert(*span);
                        }
                        may
                    });
                    let must = old.must.meet(&state.must);
                    Gone { may, must }
                }
            };
            if ins[succ.0].as_ref() != Some(&new) {
                ins[succ.0] = Some(new);
                todo.push(succ.0);
            }
        }
    }
    ins
}

/// Where a drop uses what it drops (lemma D1 of docs/20-destructors.md):
/// the `Dead`s and `Assign`s to a whole local that drop a value that isn't
/// definitely gone, whose type may reach a `discard` of its own. That's
/// called on the value, and may read through any reference in it, so what
/// those point to must still be there: the local is live at the drop, and
/// the regions in its type hold it. Dropping one whose type can't reach
/// one only frees memory, and never looks at the references in it.
///
/// Conservative: a type parameter or a projection may be one that does,
/// and a list's `discard` doesn't read what its values borrow, but nothing
/// says so (Rust's `#[may_dangle]` would).
pub(crate) fn drop_uses(b: &Builder, ins: &[Option<Gone>]) -> HashSet<Point> {
    let body = &b.body;
    let mut out = HashSet::new();
    for (bb, block) in body.blocks.iter().enumerate() {
        let Some(mut state) = ins[bb].clone() else {
            continue;
        };
        for (index, s) in block.stmts.iter().enumerate() {
            let point = Point {
                block: Bb(bb),
                index,
            };
            let dropped = match &s.kind {
                StmtKind::Dead(l) => Some(*l),
                StmtKind::Assign { place, .. } if place.proj.is_empty() => Some(place.local),
                _ => None,
            };
            if let Some(l) = dropped {
                // What the statement moves out of goes first: `x = f(x)`
                // drops nothing. Only a whole local, gone already or moved
                // out of here, covers the whole local.
                let moved = |o: &Operand| match o {
                    Operand::Move(p) => owned(b, p).0 == Place::local(l),
                    _ => false,
                };
                let gone = state.must.whole(l)
                    || matches!(&s.kind, StmtKind::Assign { value, .. }
                        if value.operands().into_iter().any(moved));
                if !gone && reaches_own_discard(b, &body.locals[l.0].ty, &mut Vec::new()) {
                    out.insert(point);
                }
            }
            let _ = gone(b, &mut state, s, None);
        }
    }
    out
}

/// May dropping a value of type `t` call a `discard` of its own: is it, or
/// does it own, a struct or enum with one, or what might be one? `seen`,
/// the structs, enums and opaque types looked in already, as a type can
/// hold itself.
fn reaches_own_discard(b: &Builder, t: &Type, seen: &mut Vec<Type>) -> bool {
    match t {
        Type::Adt(symbol, ..)
            if b.cx.traits().own_discard(symbol) || b.cx.traits().when_discard(symbol) =>
        {
            true
        }
        Type::Adt(symbol, ..) if crate::types::is_closure(symbol) => {
            let c = &b.cx.traits().closures;
            c.get(symbol).is_some_and(|c| {
                c.fields_at(t)
                    .iter()
                    .any(|f| reaches_own_discard(b, f, seen))
            })
        }
        // An intrinsic type has no fields to say what it holds, but it
        // holds values of its type arguments, which dropping it drops: an
        // `Arena<T>` its `T`s (lemma R4 of docs/23-arenas.md).
        Type::Adt(symbol, _, args) if crate::intrinsic::is_intrinsic_type(symbol) => {
            (crate::intrinsic::held(symbol, args).iter()).any(|a| reaches_own_discard(b, a, seen))
        }
        Type::Adt(..) => {
            let erased = t.erased();
            if seen.contains(&erased) {
                return false;
            }
            seen.push(erased);
            crate::types::all_fields(b.adts(), t)
                .iter()
                .any(|f| reaches_own_discard(b, f, seen))
        }
        Type::Box(inner) => reaches_own_discard(b, inner, seen),
        // An opaque type is the type it stands for, which is what's dropped:
        // so whether that has one shows through, as whether it's `Discard`
        // doesn't. Unknown yet, it might. So might one that holds itself,
        // an error found later (`Checker::opaque_cycles`), which may be at
        // bigger types each time round, never `seen`.
        Type::Opaque(symbol, ..) => {
            let d = &b.cx.traits().opaques[symbol];
            let erased = t.erased();
            if seen.contains(&erased) {
                return false;
            }
            seen.push(erased);
            d.hidden.is_none()
                || b.cx.holds_itself(symbol).is_some()
                || reaches_own_discard(b, &d.hidden_at(t), seen)
        }
        Type::Param(_, _) | Type::Proj(..) => true,
        t => (t.inline().iter()).any(|t| reaches_own_discard(b, t, seen)),
    }
}

/// What statement `s` does to `state`, and if `check`, the error if it
/// throws away what it can't, and in it, the parts it drops that a
/// refinement must hold of (see `linear`). Moving out of a place comes
/// before giving it a new value: `x = f(x)` throws nothing away.
fn gone(
    b: &Builder,
    state: &mut Gone,
    s: &Statement,
    check: Option<&mut Vec<Place>>,
) -> Result<(), Error> {
    let away = |state: &mut Gone, p: Place| {
        if let Some(may) = &mut state.may {
            forget_within(may, &p);
            may.insert(p.clone(), s.span);
        }
        state.must.add(p);
    };
    match &s.kind {
        StmtKind::Assign { place, value, .. } => {
            for o in value.operands() {
                if let Operand::Move(p) = o {
                    away(state, owned(b, p).0);
                }
            }
            if let Some(when) = check {
                dropped(b, state, place, Dropped::Assign, s.span, when)?;
            }
            let (owned, behind) = owned(b, place);
            if !behind {
                if let Some(may) = &mut state.may {
                    forget_within(may, &owned);
                }
                state.must.remove(&owned);
            }
        }
        StmtKind::Consume(p, variant) => {
            if let Some(when) = check {
                dropped(b, state, p, Dropped::Consume(*variant), s.span, when)?;
            }
            away(state, p.clone());
        }
        StmtKind::Dead(l) => {
            if let Some(when) = check {
                dropped(b, state, &Place::local(*l), Dropped::Dead, s.span, when)?;
            }
            away(state, Place::local(*l));
        }
        StmtKind::Inspect(_)
        | StmtKind::Refine(..)
        | StmtKind::Holds(_)
        | StmtKind::Starts(_)
        | StmtKind::Guessed(_)
        | StmtKind::Enters(_)
        | StmtKind::Down(_)
        | StmtKind::Kept(_)
        | StmtKind::By(_)
        | StmtKind::Done(_)
        | StmtKind::Drop(..)
        | StmtKind::Free(_) => {}
    }
    Ok(())
}

/// The part of the value at `place` that holds one that isn't `Discard`,
/// and isn't gone, if there is one: what dropping it would throw away. A
/// value that's been taken apart, by moving out of some of it, or by
/// `consumed`, a pattern, of the variant it says if it's an enum, has only
/// its parts left to check. A part of a type with an impl of `Discard`
/// for a refined type goes in `when`, as it may be dropped if that holds.
fn leftover(
    b: &Builder,
    must: &Places,
    place: &Place,
    consumed: Option<Option<usize>>,
    when: &mut Vec<Place>,
) -> Option<Place> {
    if must.covered(place) {
        return None;
    }
    let t = b.place_ty(place);
    // In its own `discard`, `self` is dropped part by part: that's what's
    // running (lemma D3 of docs/20-destructors.md).
    let own = b.cx.in_discard
        && !b.closure
        && place == &Place::local(Local(1))
        && b.body.locals[1].name.as_deref() == Some("self");
    if b.cx.is_discard(&t) && !own {
        return None;
    }
    // A whole value, not taken apart, of a type that may be thrown away
    // where a refinement holds of it: if it does, there.
    let whole = consumed.is_none() && !must.within(place).any(|m| m != place);
    if whole && !own && b.cx.is_discard_when(&t) {
        when.push(place.clone());
        return None;
    }
    let consumed = match own {
        true => Some(consumed.flatten()),
        false => consumed,
    };
    let partly = must.within(place).any(|m| m != place);
    // A closure's body says which of what it owns it didn't use up.
    let env = place.proj.is_empty() && b.body.locals[place.local.0].kind == LocalKind::Env;
    let variant = match consumed {
        Some(v) => v,
        None if partly || env => None,
        None => return Some(place.clone()),
    };
    let parts: Vec<Place> = match &t {
        Type::Box(_) => vec![place.project(Proj::Deref)],
        Type::Array(_, n) => match **n {
            Type::Nat(k) => (0..k as usize)
                .map(|i| place.project(Proj::Field(i)))
                .collect(),
            _ => return Some(place.clone()),
        },
        Type::Adt(..) | Type::Tuple(_) => match struct_fields(b.adts(), &t) {
            Some(fields) => (0..fields.len())
                .map(|i| place.project(Proj::Field(i)))
                .collect(),
            None => {
                // Which variant it is, if a pattern doesn't say: the one
                // that was moved out of.
                let moved = must
                    .within(place)
                    .find_map(|m| match m.proj.get(place.proj.len()) {
                        Some(Proj::Variant(v, _)) => Some(*v),
                        _ => None,
                    });
                let Some(v) = variant.or(moved) else {
                    return Some(place.clone());
                };
                (0..variant_fields(b.adts(), &t, v).len())
                    .map(|i| place.project(Proj::Variant(v, i)))
                    .collect()
            }
        },
        _ => return Some(place.clone()),
    };
    let mut found = None;
    for p in &parts {
        let mut inner = Vec::new();
        if let Some(q) = leftover(b, must, p, None, &mut inner) {
            found = found.or(Some(q));
        }
        when.extend(inner);
    }
    found
}

/// Checks that dropping the value at `place`, at `span`, for `why`,
/// throws away nothing that isn't `Discard`.
fn dropped(
    b: &Builder,
    state: &Gone,
    place: &Place,
    why: Dropped,
    span: Span,
    when: &mut Vec<Place>,
) -> Result<(), Error> {
    let consumed = match why {
        Dropped::Consume(v) => Some(v),
        _ => None,
    };
    let Some(q) = leftover(b, &state.must, place, consumed, when) else {
        return Ok(());
    };
    let t = b.place_ty(&q);
    let decl = &b.body.locals[q.local.0];
    let what = describe(b, &q);
    let hint = match b.cx.missing_discard(&t) {
        Some(Type::Param(p, _)) if p == "Self" => {
            format!("; to let it be thrown away, make `{DISCARD}` a supertrait of the trait")
        }
        Some(Type::Param(p, _)) => {
            format!("; to let it be thrown away, add a bound: `{p}: {DISCARD}`")
        }
        // A function's bound can say it of a projection on its parameter;
        // otherwise only the trait can.
        Some(Type::Proj(s, tr, a)) => match *s {
            Type::Param(p, _) if p != "Self" => {
                format!("; to let it be thrown away, add a bound: `{p}: {tr}<{a}: {DISCARD}>`")
            }
            _ => format!(
                "; to let it be thrown away, declare it in the trait as `type {a}: {DISCARD};`"
            ),
        },
        // A library's type is what it is: `RawBuf` is used up by `free`.
        Some(u) if b.cx.is_library_type(&u) => String::new(),
        Some(u) => format!(
            "; to let it be thrown away, add `#[derive({DISCARD})]` to `{}`",
            crate::check::source_name(&u.to_string())
        ),
        None => String::new(),
    };
    let isnt = format!("its type, `{t}`, isn't `{DISCARD}`{hint}");
    // Where it, or part of it, was used up on some paths, but not all.
    let some_paths = (state.may.iter().flatten())
        .find(|(m, at)| (q.within(m) || m.within(&q)) && **at != decl.span)
        .map(|(_, at)| *at);
    let e = match why {
        // What a closure that's called by value owns, its body must use up.
        Dropped::Dead if decl.kind == LocalKind::Env => Error::ty(
            decl.span,
            format!(
                "`{what}` is never used up: this closure owns it, so it can only be called once, \
                 and that call must use it up, as {isnt}"
            ),
        )
        .with_note(span, "the call ends here"),
        // A `for` loop's iterator (see `modules::Rewrite::for_loop`), which
        // the checker usually says this of first.
        Dropped::Dead if b.for_iterator(q.local) => Error::ty(
            decl.span,
            format!(
                "a `for` throws its iterator away when it ends, and `{t}` isn't `{DISCARD}`; to \
                 keep it, iterate over a mutable reference to it: `for x in &mut it`"
            ),
        ),
        Dropped::Dead => {
            let temp = decl.kind == LocalKind::Temp;
            let subject = match (temp, q.proj.is_empty()) {
                (true, true) => "this value".to_string(),
                (true, false) => "part of this value".to_string(),
                (false, _) => format!("`{what}`"),
            };
            let never = match some_paths {
                Some(_) => "isn't used up on every path",
                None => "is never used up",
            };
            let e = Error::ty(decl.span, format!("{subject} {never}, and {isnt}"));
            let e = match some_paths {
                Some(at) => e.with_note(at, "it's used up here, on some paths".to_string()),
                None => e,
            };
            // A `?` returns early there (`modules::Rewrite::try_expr`).
            let early = b.cx.is_try(Span::new(span.start, span.start));
            let gone = match (temp, decl.kind) {
                (true, _) => "it's dropped here, at the end of the statement".to_string(),
                (_, _) if early => format!(
                    "`{}` goes out of scope here, if this `?` returns early",
                    decl.name.clone().unwrap_or_default()
                ),
                (_, LocalKind::Param) => format!(
                    "`{}` is dropped here, when the function returns",
                    decl.name.clone().unwrap_or_default()
                ),
                _ => format!(
                    "`{}` goes out of scope here",
                    decl.name.clone().unwrap_or_default()
                ),
            };
            e.with_note(span, gone)
        }
        Dropped::Assign => {
            let replace = format!(
                "; to get it back instead, use `core::mem::replace(&mut {}, ..)`",
                describe(b, place)
            );
            let held = match q == *place {
                true => format!("the value `{what}` holds"),
                false => format!("`{what}`"),
            };
            Error::ty(
                span,
                format!("this assignment would throw away {held}, and {isnt}{replace}"),
            )
        }
        Dropped::Consume(_) => {
            let part = match decl.kind {
                LocalKind::Temp => "part of the value it matches".to_string(),
                _ => format!("`{what}`"),
            };
            match b.cx.else_of(span) {
                // The `else` of an `if let` (`modules::Rewrite::if_let`).
                Some(of) => Error::ty(
                    span,
                    format!(
                        "if the pattern of this {} doesn't match, it throws away {part}, and \
                         {isnt}; match it with a `match` instead, binding it in an arm, and use \
                         that up",
                        of.what()
                    ),
                ),
                None => Error::ty(
                    span,
                    format!(
                        "this pattern throws away {part}, and {isnt}; bind it to a variable \
                         instead, and use that up"
                    ),
                ),
            }
        }
    };
    Err(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A set of places as `must` was, before `Places`: added to by `add`,
    /// asked of by `covered`, met by `meet`.
    #[derive(Clone, Default)]
    struct Plain(BTreeSet<Place>);

    impl Plain {
        fn covered(&self, p: &Place) -> bool {
            self.0.iter().any(|m| p.within(m))
        }

        fn add(&mut self, p: Place) {
            if !self.covered(&p) {
                self.0.retain(|m| !m.within(&p));
                self.0.insert(p);
            }
        }

        fn remove(&mut self, p: &Place) {
            self.0.retain(|m| !m.within(p));
        }

        fn meet(&self, other: &Plain) -> Plain {
            let mut out = Plain::default();
            for (x, y) in [(self, other), (other, self)] {
                for p in x.0.iter().filter(|p| y.covered(p)) {
                    out.add(p.clone());
                }
            }
            out
        }

        fn join(&mut self, other: &Plain) {
            for p in &other.0 {
                self.add(p.clone());
            }
        }
    }

    /// What `places` has, as a plain set: its whole locals, then its parts.
    fn plain(places: &Places, locals: usize) -> BTreeSet<Place> {
        let whole = (0..locals).filter(|&l| places.whole(Local(l)));
        (whole.map(|l| Place::local(Local(l))))
            .chain(places.parts.iter().cloned())
            .collect()
    }

    /// Places of three locals, a field or two deep, or into a variant.
    fn place(r: &mut impl FnMut() -> u64) -> Place {
        let projs = [
            Proj::Deref,
            Proj::Field(0),
            Proj::Field(1),
            Proj::Variant(1, 0),
        ];
        let depth = r() % 3;
        Place {
            local: Local((r() % 3) as usize),
            proj: (0..depth).map(|_| projs[(r() % 4) as usize]).collect(),
        }
    }

    #[test]
    fn places_have_what_a_set_of_places_has() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut r = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..2000 {
            let (mut a, mut b) = (Places::new(3), Places::new(3));
            let (mut pa, mut pb) = (Plain::default(), Plain::default());
            for _ in 0..12 {
                let p = place(&mut r);
                let (x, px) = match r() % 2 {
                    0 => (&mut a, &mut pa),
                    _ => (&mut b, &mut pb),
                };
                match r() % 3 {
                    0 | 1 => {
                        x.add(p.clone());
                        px.add(p);
                    }
                    _ => {
                        x.remove(&p);
                        px.remove(&p);
                    }
                }
                assert_eq!(plain(&a, 3), pa.0);
                assert_eq!(plain(&b, 3), pb.0);
                let q = place(&mut r);
                assert_eq!(a.covered(&q), pa.covered(&q), "{q:?} in {:?}", pa.0);
                let within: Vec<&Place> = a.within(&q).collect();
                let plain_within: Vec<&Place> = (pa.0.iter())
                    .filter(|m| m.within(&q) && !m.proj.is_empty())
                    .collect();
                assert_eq!(within, plain_within);
            }
            assert_eq!(plain(&a.meet(&b), 3), pa.meet(&pb).0);
            let mut joined = a.clone();
            joined.join(&b);
            pa.join(&pb);
            assert_eq!(plain(&joined, 3), pa.0);
        }
    }
}
