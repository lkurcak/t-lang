//! The invariants the checker guesses for a `for`'s loop
//! (docs/123-counts-inferred.md): of each variable of an integer type the
//! loop gives a new value, `v`, with the loop's iterator, `it`, a
//! `BoundedIterator`, that `v` moves by at most one with each value `it`
//! gives:
//!
//! - up, `v + it.most() <= v₀ + m₀`, and
//! - down, `v - it.most() >= v₀ - m₀`,
//!
//! where `v₀` and `m₀` are what `v` and `it.most()` were as the loop
//! started. It's Houdini's way (Flanagan and Leino): each guess is
//! assumed at the loop's head and proved at each edge back to it, and one
//! that isn't proved is dropped, and the body walked again without it, until
//! every one assumed is proved (`Checker::walk_mir_as`). What's left is an
//! invariant as one written is, checked by docs/54's rule (lemma I1): it
//! holds as the loop starts, where it's of the values then, and wherever
//! the loop goes round again. So a guess is never more than an invariant
//! the walk proved.
//!
//! A body is walked with guesses only if its first walk, with none, left a
//! proof undone that's of a variable such a loop changes (`wanted`); and
//! then with every guess of every such loop of the body, so what's proved
//! is the same whichever proof wanted them.

use super::*;
use std::rc::Rc;

/// How many walks with guesses a body gets after its first: each walk drops
/// at least one, and most bodies need one, or two when a guess holds only
/// while another does that doesn't. Past them, the first walk's is what's
/// known, as if none had been guessed.
pub(super) const GUESS_WALKS: usize = 4;

/// A guess: of the `for` at `span`, that variable `var` moves by at most
/// one with each value its iterator gives, up or down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Key {
    pub(super) span: Span,
    pub(super) var: NodeId,
    pub(super) up: bool,
}

impl Key {
    fn order(&self) -> (usize, usize, NodeId, bool) {
        (self.span.start, self.span.end, self.var, self.up)
    }
}

/// A guess assumed in this walk: the loop's iterator, its `most` (the
/// impl's, with its type arguments), and `v₀ + m₀`, or `v₀ - m₀`, from as
/// the loop started.
#[derive(Clone)]
pub(super) struct Active {
    iter: Place,
    most: (String, Option<Rc<Subst>>),
    start: Lin,
}

/// What a walk guesses, and what it found of its guesses.
#[derive(Default)]
pub(super) struct Guesses {
    /// Whether this walk guesses: not a body's first.
    pub(super) on: bool,
    /// The guesses an earlier walk found don't hold, each with where: not
    /// assumed in this one, and what a message says of a count.
    pub(super) refuted: HashMap<Key, Span>,
    /// The guesses this walk assumes, from where each loop last started.
    pub(super) active: HashMap<Key, Active>,
    /// The guesses this walk found don't hold, each with where.
    pub(super) found: Vec<(Key, Span)>,
    /// Whether a proof that failed was of a variable that a `for` over a
    /// bounded iterator gives a new value: whether guesses may help.
    pub(super) wanted: std::cell::Cell<bool>,
}

/// The iterator of a `for` (`Walk::for_iterator`).
pub(super) struct ForIter {
    /// Its variable's name.
    pub(super) name: String,
    /// Its variable.
    pub(super) id: NodeId,
    /// Whether it's a `BoundedIterator`.
    pub(super) bounded: bool,
    /// The variables the loop declares, which no guess is of.
    pub(super) declared: HashSet<NodeId>,
}

impl Walk<'_> {
    /// As the loop at `span` starts, of iterator `it`, which changes
    /// `changed`: the guesses of it, with `v₀ ± m₀`, if this walk guesses
    /// and `it` is bounded. Of each variable of an integer type an
    /// assignment in the loop changes that it doesn't declare, and that
    /// no earlier walk refuted.
    pub(super) fn guesses_at(
        &mut self,
        span: Span,
        it: &ForIter,
        changed: &[Invalidation],
    ) -> Vec<(Key, Active)> {
        if !self.guesses.on || !it.bounded {
            return Vec::new();
        }
        let iter = Place::local(it.id);
        let ty = self.place_ty(&iter);
        // `BoundedIterator`'s measure, what an iterator has left at most.
        let Some(m) = self
            .cx
            .traits
            .method(super::items::BOUNDED_ITERATOR, "most")
        else {
            return Vec::new();
        };
        let most = self.resolve_measure(&m.symbol.clone(), &ty);
        let Some(m0) = self.most_of(&iter, &most) else {
            return Vec::new();
        };
        let mut vars: Vec<NodeId> = (changed.iter())
            .filter(|c| c.is_assignment() && c.place().path.is_empty())
            .map(|c| c.place().root)
            .filter(|v| *v != it.id && !it.declared.contains(v))
            .collect();
        vars.sort();
        vars.dedup();
        let mut out = Vec::new();
        for var in vars {
            let p = Place::local(var);
            if !matches!(self.place_ty(&p), Type::Int(_)) {
                continue;
            }
            let Val::Int(v0) = self.read_place(&p) else {
                continue;
            };
            for up in [true, false] {
                let key = Key { span, var, up };
                if self.guesses.refuted.contains_key(&key) {
                    continue;
                }
                let start = match up {
                    true => v0.add(&m0),
                    false => v0.sub(&m0),
                };
                if let Some(start) = start {
                    let iter = iter.clone();
                    let most = most.clone();
                    out.push((key, Active { iter, most, start }));
                }
            }
        }
        out
    }

    /// At the loop's head, once what it changes is forgotten: each guess
    /// of `starts` is assumed, of the values there.
    pub(super) fn assume_guesses(&mut self, starts: Vec<(Key, Active)>) {
        for (key, a) in starts {
            let Some(f) = self.guess(&key, &a) else {
                continue;
            };
            self.fact(f);
            self.guesses.active.insert(key, a);
        }
    }

    /// Along an edge back to the head of the loop at `span`, at `at`: each
    /// guess of it this walk assumes must hold, or it's refuted, and the
    /// walk isn't the last.
    pub(super) fn check_guesses(&mut self, span: Span, at: Span) {
        let mut keys: Vec<Key> = (self.guesses.active.keys())
            .filter(|k| k.span == span)
            .copied()
            .collect();
        keys.sort_by_key(Key::order);
        for key in keys {
            if self.guesses.found.iter().any(|(k, _)| *k == key) {
                continue;
            }
            let a = self.guesses.active[&key].clone();
            let goal = self.guess(&key, &a);
            if self.proves(goal.as_ref()).is_err() {
                self.guesses.found.push((key, at));
            }
        }
    }

    /// Guess `key` of the values here: `v + it.most() <= v₀ + m₀`, or
    /// `v - it.most() >= v₀ - m₀`.
    fn guess(&mut self, key: &Key, a: &Active) -> Option<Formula> {
        let Val::Int(v) = self.read_place(&Place::local(key.var)) else {
            return None;
        };
        let m = self.most_of(&a.iter, &a.most)?;
        match key.up {
            true => Formula::le(&v.add(&m)?, &a.start),
            false => Formula::le(&a.start, &v.sub(&m)?),
        }
    }

    /// What iterator `iter` has left at most here, by `most`, the impl's.
    fn most_of(&mut self, iter: &Place, most: &(String, Option<Rc<Subst>>)) -> Option<Lin> {
        let recv = Val::Ref(self.new_obj(), Pointee::Place(iter.clone()));
        match self.measure_with(&most.0, recv, most.1.clone()) {
            Val::Int(l) => Some(l),
            _ => None,
        }
    }
}

impl Walked {
    /// Is a walk with guesses, `self`, no worse than the first, `first`,
    /// with none? Each is sound alone, as each proved every invariant it
    /// assumed; and more facts prove no less, but for what the logic gives
    /// up on (a number too big for it), so the first is kept where it did
    /// better anywhere: what it proved, which effects it ruled out, and how
    /// few proofs failed.
    pub(super) fn no_worse_than(&self, first: &Walked) -> bool {
        let covers = |a: &HashMap<NodeId, Vec<Type>>, b: &HashMap<NodeId, Vec<Type>>| {
            (b.iter()).all(|(n, atoms)| {
                let mine = a.get(n);
                atoms.iter().all(|t| mine.is_some_and(|m| m.contains(t)))
            })
        };
        self.result.is_ok()
            && self.failed.len() <= first.failed.len()
            && first.proved.is_subset(&self.proved)
            && covers(&self.cut.excused, &first.cut.excused)
            && covers(&self.cut.covered, &first.cut.covered)
    }
}
