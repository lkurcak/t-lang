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
/// the loop started; and where it is in the MIR, for the interpreter to
/// check if this walk is the one kept (`Kept`).
#[derive(Clone)]
pub(super) struct Active {
    iter: Place,
    most: (String, Option<Rc<Subst>>),
    start: Lin,
    kept: Option<Kept>,
}

/// A guess a walk assumed, as the MIR says it: in which body, of the loop
/// with which head, and what of (`mir::Body::guessed`). If the walk is the
/// one kept, it proved it wherever the loop goes round again, and the
/// interpreter checks that it holds at the head, each time round, as it
/// checks an invariant that's written.
#[derive(Clone)]
pub(in crate::check) struct Kept {
    pub(in crate::check) body: crate::mir::Key,
    pub(in crate::check) head: crate::mir::Bb,
    pub(in crate::check) span: Span,
    pub(in crate::check) guess: crate::mir::Guess,
}

/// Where a guess's variable is: in which body, of the loop with which
/// head, and the variable's place there.
pub(super) type Site = (crate::mir::Key, crate::mir::Bb, crate::mir::Place);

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
    /// Its variable's local.
    pub(super) local: crate::mir::Local,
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
    /// no earlier walk refuted. `site` says where a variable is in the
    /// loop's body, and the body and the loop's head, for `Kept`.
    pub(super) fn guesses_at(
        &mut self,
        span: Span,
        it: &ForIter,
        changed: &[Invalidation],
        site: impl Fn(&Self, NodeId) -> Option<Site>,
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
        let of_trait = m.symbol.clone();
        let most = self.resolve_measure(&of_trait, &ty);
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
            // A variable the walk reads whole, at one place, is at one in
            // the body: else the interpreter wouldn't check what's guessed
            // of it, and nothing would say.
            let at = site(self, var);
            debug_assert!(at.is_some(), "a guess of a variable at no place");
            for up in [true, false] {
                let key = Key { span, var, up };
                if self.guesses.refuted.contains_key(&key) {
                    continue;
                }
                let start = match up {
                    true => v0.add(&m0),
                    false => v0.sub(&m0),
                };
                // The trait's `most`, which monomorphisation makes the
                // iterator's type's in each copy.
                let kept = at.clone().map(|(body, head, place)| Kept {
                    body,
                    head,
                    span,
                    guess: crate::mir::Guess {
                        var: place,
                        name: self.place_name(&p).unwrap_or_else(|| "_".to_string()),
                        iter: it.local,
                        most: of_trait.clone(),
                        up,
                    },
                });
                if let Some(start) = start {
                    let iter = iter.clone();
                    let most = most.clone();
                    let active = Active {
                        iter,
                        most,
                        start,
                        kept,
                    };
                    out.push((key, active));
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

    /// The guesses this walk assumed, as the MIR says them, in the order
    /// of their loops: what the interpreter checks, if the walk is kept.
    pub(super) fn kept_guesses(&self) -> Vec<Kept> {
        let mut all: Vec<(&Key, &Active)> = self.guesses.active.iter().collect();
        all.sort_by_key(|(k, _)| k.order());
        (all.into_iter())
            .filter_map(|(_, a)| a.kept.clone())
            .collect()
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

#[cfg(test)]
mod tests {
    use crate::ast::BinOp;
    use crate::mir::{Const, Operand, Rvalue, StmtKind};
    use crate::mono::Executable;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    /// A program whose `count` is `count`, called with an array of 100.
    fn program(count: &str) -> Executable {
        let src = format!(
            "{count}\n\nfn main(os: std::Os) -> Result<(), std::io::Error> {{\n    let mut out = \
             os.stdout;\n    out.line(&count(&[2; 100]))?;\n    Ok(())\n}}\n"
        );
        let checked = crate::check_source(&src);
        match checked.result {
            Ok(program) => program.lower(),
            Err(e) => panic!("{}", e.render_in(&checked.sources)),
        }
    }

    /// What `exe` prints, run in the interpreter, or what the interpreter
    /// says is the checker's mistake.
    fn run(exe: &Executable) -> Result<String, String> {
        let run = catch_unwind(AssertUnwindSafe(|| {
            let mut terminal = crate::interp::Captured::default();
            let _ = crate::interp::run(exe, &mut terminal);
            String::from_utf8_lossy(&terminal.out)
                .trim_end()
                .to_string()
        }));
        run.map_err(|panic| {
            (panic.downcast_ref::<String>().cloned())
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default()
        })
    }

    /// Makes each `+ 1` and `- 1` in the program's own bodies that have
    /// guesses, not the libraries', a 2, as if the checker had kept its
    /// guesses of a count that moves by two; and says how many it found.
    fn by_two(exe: &mut Executable) -> usize {
        let mut found = 0;
        let library = |name: &str| {
            ["core::", "alloc::", "std::"]
                .iter()
                .any(|l| name.contains(l))
        };
        for (name, body) in exe.bodies_mut() {
            if body.guesses.is_empty() || library(name) {
                continue;
            }
            // What each `+` and `-` adds or takes is in a temporary, given
            // its constant just before.
            let by: Vec<crate::mir::Local> = (body.blocks.iter())
                .flat_map(|b| &b.stmts)
                .filter_map(|s| match &s.kind {
                    StmtKind::Assign {
                        value: Rvalue::Binary(BinOp::Add | BinOp::Sub, _, by, _),
                        ..
                    } => by.place().map(|p| p.local),
                    _ => None,
                })
                .collect();
            for s in body.blocks.iter_mut().flat_map(|b| &mut b.stmts) {
                if let StmtKind::Assign { place, value, .. } = &mut s.kind
                    && by.contains(&place.local)
                    && let Rvalue::Use(Operand::Const(Const::Int(n @ 1, _))) = value
                {
                    *n = 2;
                    found += 1;
                }
            }
        }
        found
    }

    /// Takes the statements that check guesses out of every body.
    fn unchecked(exe: &mut Executable) {
        for (_, body) in exe.bodies_mut() {
            for block in &mut body.blocks {
                (block.stmts)
                    .retain(|s| !matches!(s.kind, StmtKind::Starts(_) | StmtKind::Guessed(_)));
            }
        }
    }

    /// `count`, which the checker passes by its guesses, prints `honest`;
    /// with its count made to move by two, the interpreter stops it for
    /// the guess `stopped` says, at the loop's head; and but for that
    /// check it would print `by_two`, nothing else of what the checker
    /// proved having failed.
    fn stops(count: &str, honest: &str, stopped: &str, twice: &str) {
        let mut exe = program(count);
        assert_eq!(run(&exe).as_deref(), Ok(honest), "{count}");
        assert_eq!(by_two(&mut exe), 1, "{count}");
        let why = run(&exe).expect_err("a guess that doesn't hold");
        assert!(why.contains("type soundness violated"), "{count}\n{why}");
        assert!(why.contains(stopped), "{count}\n{why}");
        unchecked(&mut exe);
        assert_eq!(run(&exe).as_deref(), Ok(twice), "{count}");
    }

    /// The interpreter checks each guess the walk kept, at its loop's head
    /// (docs/123-counts-inferred.md, "What the interpreter checks"). A count
    /// the checker proved goes up by one with each value, made in the MIR
    /// to go up by two, as if the checker had kept a guess that doesn't
    /// hold, is stopped the second time at the head: though 200 fits a
    /// `u8`, so no operator the checker proved overflows, and the program
    /// would run to its end. And one that goes down, the same.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the same on every platform: run on Linux"
    )]
    fn a_guess_that_fails_stops_the_program() {
        let up = "that `n` goes up by at most one with each value";
        let down = "that `n` goes down by at most one with each value";
        stops(
            "fn count(a: &[u8; 100]) -> u8 with {} {\n    let mut n: u8 = 0;\n    for _x in a \
             {\n        n += 1;\n    }\n    n\n}",
            "100",
            up,
            "200",
        );
        stops(
            "fn count(a: &[u8; 100]) -> u8 with {} {\n    let mut n: u8 = 255;\n    for _x in \
             a {\n        n -= 1;\n    }\n    n\n}",
            "155",
            down,
            "55",
        );
    }

    /// A guess is checked wherever its variable is: one a closure borrows
    /// to change, and one it has a copy of, are read through the closure.
    /// And a count in an inner loop is checked against what it was as that
    /// loop last started, not first.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the same on every platform: run on Linux"
    )]
    fn a_guess_is_checked_wherever_its_variable_is() {
        let up = "that `n` goes up by at most one with each value";
        stops(
            "fn count(a: &[u8; 100]) -> u8 with {} {\n    let mut n: u8 = 0;\n    let mut f = \
             || {\n        n = 0;\n        for _x in a {\n            n += 1;\n        }\n    \
             };\n    f();\n    n\n}",
            "100",
            up,
            "200",
        );
        stops(
            "fn count(a: &[u8; 100]) -> u8 with {} {\n    let mut n: u8 = 0;\n    let mut f = \
             move || {\n        n = 0;\n        for _x in a {\n            n += 1;\n        \
             }\n        n\n    };\n    f()\n}",
            "100",
            up,
            "200",
        );
        // The inner loop starts from 0 the first time, and from 50 after.
        stops(
            "fn count(a: &[u8; 100]) -> u8 with {} {\n    let mut first = true;\n    let mut \
             last: u8 = 0;\n    for _x in a {\n        let mut n: u8 = if first { 0 } else { 50 \
             };\n        first = false;\n        for _y in a {\n            n += 1;\n        \
             }\n        last = n;\n    }\n    last\n}",
            "150",
            up,
            "250",
        );
    }
}
