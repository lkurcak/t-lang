//! The invariants the checker guesses for a loop. Two kinds:
//!
//! - Of a `for` over a `BoundedIterator`, `it` (docs/123-counts-inferred.md):
//!   of each variable of an integer type the loop gives a new value, `v`,
//!   that it moves by at most one with each value `it` gives: up,
//!   `v + it.most() <= v₀ + m₀`, and down, `v - it.most() >= v₀ - m₀`, where
//!   `v₀` and `m₀` are what `v` and `it.most()` were as the loop started.
//! - Of any loop (docs/130-one-way.md): of each integer the loop changes
//!   that was known as it started, a *term*, the value at a place or a
//!   measure of one, `t`, that it only goes up, `t >= t₀`, and only down,
//!   `t <= t₀`, where `t₀` is what it was then. So what was known of `t₀`
//!   as the loop started bounds `t` in it: `last < values.len()` before a
//!   loop that only pushes onto `values` is known in it.
//!
//! It's Houdini's way (Flanagan and Leino): each guess is assumed at the
//! loop's head and proved at each edge back to it, and one that isn't
//! proved is dropped, and the body walked again without it, until every one
//! assumed is proved (`Checker::walk_mir_as`). What's left is an invariant
//! as one written is, checked by docs/54's rule (lemma I1): it holds as the
//! loop starts, where it's of the values then, and wherever the loop goes
//! round again. So a guess is never more than an invariant the walk proved.
//!
//! A body is walked with guesses only if its first walk, with none, left a
//! proof undone that's of a place a loop changes (`Guesses::about`); and
//! then with every guess of every loop of the body that the proofs it left
//! undone take, so what's proved is the same whichever proof wanted them.
//! But not with those the first walk found fall the first time round,
//! of what it read at each loop's head and each edge back to one
//! (`Walk::ahead`), as a walk with them would find they do (lemma O4 of
//! docs/130-one-way.md); and not at all if none is left, and no count can
//! be guessed.

use super::*;
use std::rc::Rc;

/// How many walks with guesses a body gets after its first: each walk drops
/// at least one, and most bodies need one, or two when a guess holds only
/// while another does that doesn't. Past them, the first walk's is what's
/// known, as if none had been guessed.
pub(super) const GUESS_WALKS: usize = 4;

/// A guess: of the loop at `span`, that what `of` says moves only up, or
/// only down (`up`), as `Of` says.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Key {
    pub(super) span: Span,
    pub(super) of: Of,
    pub(super) up: bool,
}

/// What a guess is of.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Of {
    /// A count, in a `for` over a bounded iterator: that the variable moves
    /// by at most one with each value the iterator gives.
    Count(NodeId),
    /// That the integer at the place only goes up, or only down.
    Value(Place),
    /// That measure `.1` of the value at place `.0` only goes up, or only
    /// down.
    Measure(Place, String),
}

impl Of {
    /// The place a one-way guess is of, or what's at which it's of.
    fn place(&self) -> &Place {
        match self {
            Of::Value(q) | Of::Measure(q, _) => q,
            Of::Count(_) => unreachable!("a term is a place's"),
        }
    }
}

impl Key {
    fn order(&self) -> (usize, usize, &Of, bool) {
        (self.span.start, self.span.end, &self.of, self.up)
    }
}

/// A measure at a type: the impl's symbol, with its type arguments.
type Resolved = (String, Option<Rc<Subst>>);

/// A guess assumed in this walk: of a count, the loop's iterator and its
/// `most` (the impl's, with its type arguments); `v₀ + m₀`, or `v₀ - m₀`,
/// or `t₀`, from as the loop started; and where it is in the MIR, for the
/// interpreter to check if this walk is the one kept (`Kept`).
#[derive(Clone)]
pub(super) struct Active {
    count: Option<(Place, Resolved)>,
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

/// What a walk that guesses is asked to guess: not those an earlier walk
/// found don't hold; one-way, only of what the first walk's proofs left
/// undone were of (`Guesses::about`), and of a variable a `for` counts
/// with only the ones of `counted`; and of the others, which ways to find
/// the `steps` of.
#[derive(Clone, Copy)]
pub(super) struct Wanted<'a> {
    pub(super) refuted: &'a HashMap<Key, Span>,
    pub(super) about: &'a [(Place, [bool; 2])],
    pub(super) counted: &'a [Counted],
    pub(super) steps: &'a HashSet<(NodeId, bool)>,
}

/// A one-way guess of a variable a `for` counts with: of the loop at the
/// span, of the variable, and whether that it only goes up.
pub(super) type Counted = (Span, NodeId, bool);

/// Of a variable a `for` counts with, that a walk doesn't guess of one way
/// (`Guesses::steps`): the variable the loop's head gives it, and whether
/// each time round it went up, or stayed, and whether down, or stayed.
#[derive(Clone, Copy)]
pub(super) struct Step {
    head: Var,
    up: bool,
    down: bool,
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
    /// Of a body's first walk, the places of the proofs that failed that a
    /// loop changes, where guesses may help, each with whether one may
    /// take a lower bound of it, and an upper one; of a walk that guesses,
    /// those of the first walk, which its one-way guesses are of
    /// (`one_way_at`): that it only goes up, or down, as they take.
    pub(super) about: std::cell::RefCell<Vec<(Place, [bool; 2])>>,
    /// Of a walk that guesses, which ways of the variables a `for` counts
    /// with its `steps` are of.
    pub(super) asked: HashSet<(NodeId, bool)>,
    /// The variables a `for` over a bounded iterator gives a new value,
    /// which a count's guesses are of, that a proof that failed was of,
    /// each with whether it may take a lower bound of it (`true`), or an
    /// upper one: a one-way guess of it that goes up, or down, gives one.
    pub(super) needs: std::cell::RefCell<HashSet<(NodeId, bool)>>,
    /// The one-way guesses this walk makes of a variable a `for` counts
    /// with: none but these.
    pub(super) counted: Vec<Counted>,
    /// Of each loop and variable it counts with that this walk could guess
    /// of one way and doesn't, which way it went each time round. A walk
    /// that guesses that it only goes that way, where a proof that failed
    /// takes that bound of it, assumes no more than this one and the
    /// guess, so finds each of this one's guesses holds, and that one.
    pub(super) steps: HashMap<(Span, NodeId), Step>,
    /// Of a body's first walk, what it found at each loop's head and each
    /// edge back to one, to try the one-way guesses a walk with them would
    /// make, the first time round, with no walk (`Walk::ahead`).
    pub(super) ahead: Ahead,
}

/// What a body's first walk keeps of its loops for `Walk::ahead`.
#[derive(Default)]
pub(super) struct Ahead {
    /// Each loop head the walk got to, in the order it did.
    heads: Vec<Head>,
    /// Each edge back to one of those it got to, in the order it did.
    edges: Vec<Edge>,
    /// Whether a walk with guesses would guess a count: a `for` over a
    /// bounded iterator assigns a variable of an integer type.
    counts: bool,
}

/// A loop's head, in a body's first walk: what a walk with guesses would
/// guess of there, what it would assume of its counts, `pins`, and what's
/// known there, as the head has forgotten what the loop changes.
struct Head {
    span: Span,
    terms: Vec<Term>,
    pins: Vec<Formula>,
    facts: super::facts::Facts,
}

/// An integer known as a loop starts that its head forgot: what it's of,
/// `t₀`, what it was then, `t_head`, what it is at the head, read there as
/// a walk with guesses reads what it guesses of; and whether it's a
/// variable the `for` counts with, which a first-stage walk with guesses
/// doesn't guess one way.
struct Term {
    of: Of,
    start: Lin,
    head: Lin,
    count: bool,
}

/// An edge back to a loop's head, in a body's first walk: which of
/// `Ahead::heads` it goes back to, how many heads the walk had got to, and
/// where; what's known there, and each of the head's terms here, if it's an
/// integer, as a walk with guesses reads one to prove its guess.
struct Edge {
    head: usize,
    heads: usize,
    at: Span,
    values: Vec<Option<Lin>>,
    facts: super::facts::Facts,
}

/// What `Walk::ahead` found: the one-way guesses that don't hold the first
/// time round, each with where; and whether a walk with guesses would
/// still guess anything.
pub(super) type Found = (HashMap<Key, Span>, bool);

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

/// What the counts of a `for` over a bounded iterator are guessed from,
/// as the loop starts (`Walk::counting`): the iterator, `BoundedIterator`'s
/// `most` and the impl's, with its type arguments, what that was, `m₀`; and
/// each variable a count is guessed of, with what it was, `v₀`.
pub(super) struct Counting {
    iter: Place,
    of_trait: String,
    most: Resolved,
    m0: Lin,
    vars: Vec<(NodeId, Lin)>,
}

/// The integers known as a loop starts, before what it changes is
/// forgotten (`Walk::terms_before`): each place's, and each measure's of
/// the value at a place, with what it was.
pub(super) struct Before {
    values: Vec<(Place, Var, Lin)>,
    measures: Vec<(Place, Obj, String, Lin)>,
}

impl Walk<'_> {
    /// `BoundedIterator`'s measure `most`, what an iterator has left at
    /// most, and the impl's of `it`'s type, with its type arguments, if `it`
    /// is bounded.
    pub(super) fn most_measure(&self, it: &ForIter) -> Option<(String, Resolved)> {
        if !it.bounded {
            return None;
        }
        let ty = self.place_ty(&Place::local(it.id));
        let m = (self.cx.traits).method(super::items::BOUNDED_ITERATOR, "most")?;
        let of_trait = m.symbol.clone();
        let most = self.resolve_measure(&of_trait, &ty);
        Some((of_trait, most))
    }

    /// As a `for` over iterator `it`, which changes `changed`, starts, if
    /// `it` is bounded: what a count is guessed from (`Counting`), read
    /// before the loop's head forgets what it changes.
    pub(super) fn counting(&mut self, it: &ForIter, changed: &[Invalidation]) -> Option<Counting> {
        let (of_trait, most) = self.most_measure(it)?;
        let iter = Place::local(it.id);
        let m0 = self.most_of(&iter, &most)?;
        let mut vars = Vec::new();
        for var in self.counted_vars(it, changed) {
            if let Val::Int(v0) = self.read_place(&Place::local(var)) {
                vars.push((var, v0));
            }
        }
        Some(Counting {
            iter,
            of_trait,
            most,
            m0,
            vars,
        })
    }

    /// As the loop at `span` starts, of iterator `it`, if this walk
    /// guesses: the guesses of it, with `v₀ ± m₀`, of what `counting` read.
    /// Of each variable of an integer type an assignment in the loop
    /// changes that it doesn't declare, and that no earlier walk refuted.
    /// `site` says where a variable is in the loop's body, and the body and
    /// the loop's head, for `Kept`.
    pub(super) fn guesses_at(
        &mut self,
        span: Span,
        it: &ForIter,
        counting: &Counting,
        site: impl Fn(&Self, NodeId) -> Option<Site>,
    ) -> Vec<(Key, Active)> {
        if !self.guesses.on {
            return Vec::new();
        }
        let Counting {
            iter,
            of_trait,
            most,
            m0,
            vars,
        } = counting;
        let mut out = Vec::new();
        for (var, v0) in vars {
            let (var, p) = (*var, Place::local(*var));
            // A variable the walk reads whole, at one place, is at one in
            // the body: else the interpreter wouldn't check what's guessed
            // of it, and nothing would say.
            let at = site(self, var);
            debug_assert!(at.is_some(), "a guess of a variable at no place");
            for up in [true, false] {
                let key = Key {
                    span,
                    of: Of::Count(var),
                    up,
                };
                if self.guesses.refuted.contains_key(&key) {
                    continue;
                }
                let start = match up {
                    true => v0.add(m0),
                    false => v0.sub(m0),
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
                        of: crate::mir::GuessOf::Count {
                            iter: it.local,
                            most: of_trait.clone(),
                        },
                        up,
                    },
                });
                if let Some(start) = start {
                    let active = Active {
                        count: Some((iter.clone(), most.clone())),
                        start,
                        kept,
                    };
                    out.push((key, active));
                }
            }
        }
        out
    }

    /// The variables of a `for` over iterator `it`, which changes
    /// `changed`, that a count is guessed of (`guesses_at`): each of an
    /// integer type an assignment in the loop changes that it doesn't
    /// declare, if `it` is bounded.
    pub(super) fn counted_vars(&self, it: &ForIter, changed: &[Invalidation]) -> Vec<NodeId> {
        if !it.bounded {
            return Vec::new();
        }
        let mut vars: Vec<NodeId> = (changed.iter())
            .filter(|c| c.is_assignment() && c.place().path.is_empty())
            .map(|c| c.place().root)
            .filter(|v| *v != it.id && !it.declared.contains(v))
            .filter(|v| matches!(self.place_ty(&Place::local(*v)), Type::Int(_)))
            .collect();
        vars.sort();
        vars.dedup();
        vars
    }

    /// The integers known as a loop that changes `changed` starts: each at
    /// a place in, or around, a place it changes, as those are what the
    /// loop's head forgets (`Walk::kill`); and each measure of a value at
    /// one. Taken before they're forgotten, for `one_way_at`, or in a
    /// body's first walk, `ahead_head`.
    pub(super) fn terms_before(&mut self, changed: &[Invalidation]) -> Before {
        // Of what an invariant written here could say: not of a field it
        // can't see.
        let near = |q: &Place| {
            (changed.iter()).any(|c| q.within(c.place()) || c.place().within(q))
                && self.fields_seen(q)
        };
        let near_cur: Vec<(Place, Var)> = (self.cur.iter())
            .filter(|(q, _)| near(q))
            .map(|(q, &v)| (q.clone(), v))
            .collect();
        let mut values: Vec<(Place, Var, Lin)> = Vec::new();
        for (q, v) in near_cur {
            if matches!(self.place_ty(&q), Type::Int(_)) {
                values.push((q, v, Lin::var(v)));
            }
        }
        let objs: HashMap<Obj, Place> = (self.objs.iter())
            .filter(|(q, _)| near(q))
            .map(|(q, &o)| (o, q.clone()))
            .collect();
        let mut measures = Vec::new();
        for ((o, m), v) in &self.measured {
            if let (Some(q), Val::Int(l)) = (objs.get(o), v) {
                measures.push((q.clone(), *o, m.clone(), l.clone()));
            }
        }
        values.sort_by(|a, b| a.0.cmp(&b.0));
        measures.sort_by(|a, b| (&a.0, &a.2).cmp(&(&b.0, &b.2)));
        Before { values, measures }
    }

    /// At the head of the loop at `span`, once what it changes is
    /// forgotten: the one-way guesses of it, of each integer `before` has
    /// that the head forgot, and that something known as the loop started
    /// was of (else what it was then says nothing); but for a measure the
    /// loop's frame keeps (`frames`), which is what it was; and only of
    /// what a proof the first walk left undone was of (`Guesses::about`).
    /// Each that no earlier walk refuted, and that `site` says where it is
    /// in the MIR (a guess the interpreter can't check isn't made).
    pub(super) fn one_way_at(
        &mut self,
        span: Span,
        before: Before,
        frames: &[(Place, Vec<String>)],
        site: impl Fn(&Self, &Place) -> Option<Site>,
    ) -> Vec<(Key, Active)> {
        let mut known: HashSet<Var> = HashSet::new();
        let mut vars = Vec::new();
        for f in self.facts.iter() {
            vars.clear();
            f.vars(&mut vars);
            known.extend(vars.iter().copied());
        }
        let said = |l: &Lin| l.as_constant().is_some() || l.vars().any(|v| known.contains(&v));
        let about = self.guesses.about.borrow().clone();
        let asked = |q: &Place| {
            (about.iter())
                .filter(|(p, _)| q.within(p) || p.within(q))
                .fold([false, false], |w, (_, ways)| {
                    [w[0] || ways[0], w[1] || ways[1]]
                })
        };
        // Of a variable the loop counts with, as well as a count, only
        // where an earlier walk found the way it guesses was the way the
        // variable went, and a proof that failed takes the bound it gives.
        let count = |q: &Place| {
            q.path.is_empty()
                && (self
                    .guesses
                    .active
                    .keys()
                    .chain(self.guesses.refuted.keys()))
                .any(|k| k.span == span && k.of == Of::Count(q.root))
        };
        let mut steps = Vec::new();
        let mut terms: Vec<(Of, Lin, [bool; 2])> = Vec::new();
        for (q, v, start) in before.values {
            let ways = asked(&q);
            if self.cur.get(&q) == Some(&v) || !said(&start) || ways == [false, false] {
                continue;
            }
            if !count(&q) {
                terms.push((Of::Value(q), start, ways));
                continue;
            }
            let ways = [true, false].map(|up| self.guesses.counted.contains(&(span, q.root, up)));
            if ways.contains(&true) {
                terms.push((Of::Value(q), start, ways));
            } else if let Some(&head) = self.cur.get(&q) {
                steps.push((q.root, head));
            }
        }
        for (root, head) in steps {
            let [up, down] = [true, false].map(|up| self.guesses.asked.contains(&(root, up)));
            if up || down {
                let step =
                    (self.guesses.steps.entry((span, root))).or_insert(Step { head, up, down });
                step.head = head;
            }
        }
        for (q, o, m, start) in before.measures {
            let kept = (frames.iter()).any(|(p, ms)| *p == q && ms.contains(&m));
            let ways = asked(&q);
            if self.objs.get(&q) != Some(&o) && !kept && said(&start) && ways != [false, false] {
                terms.push((Of::Measure(q, m), start, ways));
            }
        }
        let mut out = Vec::new();
        for (of, start, ways) in terms {
            let (q, measure) = match &of {
                Of::Value(q) => (q.clone(), None),
                Of::Measure(q, m) => (q.clone(), Some(m.clone())),
                Of::Count(_) => unreachable!("a term is a place's"),
            };
            let Some((body, head, place)) = site(self, &q) else {
                continue;
            };
            let name = self.place_name(&q).unwrap_or_else(|| "_".to_string());
            let (name, of_mir) = match &measure {
                None => (
                    super::diagnostics::bare(&name).to_string(),
                    crate::mir::GuessOf::Value,
                ),
                Some(m) => {
                    let method = &self.cx.measures[m].name;
                    let symbol = self.trait_measure(m);
                    (
                        format!("{name}.{method}()"),
                        crate::mir::GuessOf::Measure(symbol),
                    )
                }
            };
            for (up, way) in [true, false].into_iter().zip(ways) {
                let key = Key {
                    span,
                    of: of.clone(),
                    up,
                };
                if !way {
                    continue;
                }
                if self.guesses.refuted.contains_key(&key) {
                    continue;
                }
                let kept = Kept {
                    body: body.clone(),
                    head,
                    span,
                    guess: crate::mir::Guess {
                        var: place.clone(),
                        name: name.clone(),
                        of: of_mir.clone(),
                        up,
                    },
                };
                let active = Active {
                    count: None,
                    start: start.clone(),
                    kept: Some(kept),
                };
                out.push((key, active));
            }
        }
        out
    }

    /// In a body's first walk, at the head of the loop at `span`, once
    /// what it changes is forgotten: what a walk with guesses would guess
    /// of there, as `one_way_at` would, of `before`, with what's known
    /// here (`Head`). And of a `for` that counts with `counted`, over the
    /// iterator at `iter`, `most` its impl's: that each of those is what it
    /// was as the loop started, and that the iterator has no more than it
    /// had, of those known then (`Head::pins`). The walk reads nothing
    /// before the loop that it wouldn't have read: `counting`'s reads, a
    /// walk with guesses's, can change what it proves.
    pub(super) fn ahead_head(
        &mut self,
        span: Span,
        before: Before,
        frames: &[(Place, Vec<String>)],
        counted: &[NodeId],
        most: Option<Of>,
        site: impl Fn(&Self, &Place) -> Option<Site>,
    ) {
        if !counted.is_empty() {
            self.guesses.ahead.counts = true;
        }
        let mut terms: Vec<(Of, Lin, bool)> = Vec::new();
        for (q, v, start) in before.values {
            if self.cur.get(&q) == Some(&v) {
                continue;
            }
            let count = q.path.is_empty() && counted.contains(&q.root);
            if count || site(self, &q).is_some() {
                terms.push((Of::Value(q), start, count));
            }
        }
        for (q, o, m, start) in before.measures {
            let kept = (frames.iter()).any(|(p, ms)| *p == q && ms.contains(&m));
            if self.objs.get(&q) != Some(&o) && !kept && site(self, &q).is_some() {
                terms.push((Of::Measure(q, m), start, false));
            }
        }
        // What's known before the head's terms are read, as `one_way_at`
        // asks what's said there before it reads them.
        let facts = match terms.is_empty() {
            true => super::facts::Facts::default(),
            false => {
                self.facts.share();
                self.facts.clone()
            }
        };
        let mut read = Vec::new();
        let mut pins = Vec::new();
        for (of, start, count) in terms {
            let Some(head) = self.term_now(&of) else {
                continue;
            };
            if count {
                pins.extend(Formula::eq(&head, &start));
            }
            if !counted.is_empty() && most.as_ref() == Some(&of) {
                pins.extend(Formula::le(&head, &start));
            }
            read.push(Term {
                of,
                start,
                head,
                count,
            });
        }
        self.guesses.ahead.heads.push(Head {
            span,
            terms: read,
            pins,
            facts,
        });
    }

    /// In a body's first walk, along an edge back to the head of the loop
    /// at `span`, at `at`: each term of the loop's head, here, and what's
    /// known here, as `check_guesses` would prove a guess of it.
    pub(super) fn ahead_edge(&mut self, span: Span, at: Span) {
        if !self.reachable {
            return;
        }
        let ahead = &self.guesses.ahead;
        let Some(head) = (ahead.heads.iter()).rposition(|h| h.span == span) else {
            return;
        };
        let heads = ahead.heads.len();
        let ofs: Vec<Of> = (ahead.heads[head].terms.iter())
            .map(|t| t.of.clone())
            .collect();
        if ofs.is_empty() {
            return;
        }
        let values = ofs.iter().map(|of| self.term_now(of)).collect();
        self.facts.share();
        let facts = self.facts.clone();
        self.guesses.ahead.edges.push(Edge {
            head,
            heads,
            at,
            values,
            facts,
        });
    }

    /// At the end of a body's first walk: the one-way guesses a walk with
    /// guesses would make that don't hold the first time round its loops,
    /// each with where, and whether that walk would still guess anything,
    /// of what the walk found at its loops (`Guesses::ahead`) and what its
    /// proofs left undone took (`Guesses::about`).
    ///
    /// The guesses are those `one_way_at` makes, but that a term is said as
    /// the loop starts is asked of what's known there and of the guesses of
    /// the heads before, made or not, as a walk with guesses knows those
    /// that are, and of its counts. Each is assumed at its head, and at each
    /// edge back to it must hold of the facts there, those assumed at each
    /// head the walk had got to, and what's pinned there of each count
    /// (`Head::pins`), which says more than its guesses; one that doesn't is
    /// dropped, and those left tried again, until none falls. Each that
    /// falls would fall in a walk with guesses: its facts are these, but for
    /// the guesses, which here say as much or more (lemma O4 of
    /// docs/130-one-way.md).
    pub(super) fn ahead(&self) -> Found {
        let ahead = &self.guesses.ahead;
        let about = self.guesses.about.borrow();
        let asked = |q: &Place| {
            (about.iter())
                .filter(|(p, _)| q.within(p) || p.within(q))
                .fold([false, false], |w, (_, ways)| {
                    [w[0] || ways[0], w[1] || ways[1]]
                })
        };
        // Each guess, as which head, which of its terms and which way, and
        // what it assumes there; and each count's variable, pinned.
        let mut made: Vec<(usize, usize, bool, Formula)> = Vec::new();
        let mut pins: Vec<(usize, &Formula)> = Vec::new();
        let mut guessed: HashSet<Var> = HashSet::new();
        let mut vars = Vec::new();
        for (k, h) in ahead.heads.iter().enumerate() {
            for f in &h.pins {
                vars.clear();
                f.vars(&mut vars);
                guessed.extend(vars.iter().copied());
                pins.push((k, f));
            }
            let mut known: Option<HashSet<Var>> = None;
            let mut here = Vec::new();
            for (i, t) in h.terms.iter().enumerate() {
                let ways = asked(t.of.place());
                if t.count || ways == [false, false] {
                    continue;
                }
                let known = known.get_or_insert_with(|| {
                    let mut known = guessed.clone();
                    for f in h.facts.iter() {
                        vars.clear();
                        f.vars(&mut vars);
                        known.extend(vars.iter().copied());
                    }
                    known
                });
                let said =
                    t.start.as_constant().is_some() || t.start.vars().any(|v| known.contains(&v));
                if !said {
                    continue;
                }
                for (up, way) in [true, false].into_iter().zip(ways) {
                    if let (true, Some(f)) = (way, self.one_way(up, &t.head, &t.start)) {
                        here.push((k, i, up, f));
                    }
                }
            }
            for &(_, i, _, _) in &here {
                guessed.extend(h.terms[i].head.vars().chain(h.terms[i].start.vars()));
            }
            made.extend(here);
        }
        let key = |&(k, i, up, _): &(usize, usize, bool, Formula)| Key {
            span: ahead.heads[k].span,
            of: ahead.heads[k].terms[i].of.clone(),
            up,
        };
        let mut refuted: HashMap<Key, Span> = HashMap::new();
        let known = &mut self.contradictions.borrow_mut();
        loop {
            let fell = refuted.len();
            for e in &ahead.edges {
                let left: Vec<&(usize, usize, bool, Formula)> = (made.iter())
                    .filter(|m| m.0 == e.head && !refuted.contains_key(&key(m)))
                    .collect();
                if left.is_empty() {
                    continue;
                }
                let assumed = (made.iter())
                    .filter(|m| m.0 < e.heads && !refuted.contains_key(&key(m)))
                    .map(|m| &m.3)
                    .chain(pins.iter().filter(|p| p.0 < e.heads).map(|p| p.1));
                let all: Vec<&Formula> =
                    (e.facts.iter()).chain(assumed).chain(&self.laws).collect();
                for m in left {
                    let t = &ahead.heads[m.0].terms[m.1];
                    let goal =
                        (e.values[m.1].as_ref()).and_then(|now| self.one_way(m.2, now, &t.start));
                    let holds =
                        goal.is_some_and(|g| logic::valid_in(&all, &g, &self.kinds, known).is_ok());
                    if !holds {
                        refuted.entry(key(m)).or_insert(e.at);
                    }
                }
            }
            if refuted.len() == fell {
                break;
            }
        }
        let left = (made.iter()).any(|m| !refuted.contains_key(&key(m)));
        (refuted, left || ahead.counts)
    }

    /// The integer `of` says, here, if it's one: a place's, or a measure's
    /// of the value at a place.
    fn term_now(&mut self, of: &Of) -> Option<Lin> {
        match of {
            Of::Value(q) => match self.read_place(q) {
                Val::Int(t) => Some(t),
                _ => None,
            },
            Of::Measure(q, m) => self.measure_at(q, m),
            Of::Count(_) => unreachable!("a term is a place's"),
        }
    }

    /// The trait's measure an impl's measure `symbol` is, if it's one, as
    /// monomorphisation makes a trait's the impl's of each copy's type
    /// (`Mono::measure_copy`); or `symbol`.
    fn trait_measure(&self, symbol: &str) -> String {
        for d in &self.cx.traits.impls {
            let Some(tr) = &d.trait_name else {
                continue;
            };
            if let Some((name, _)) = d.methods.iter().find(|(_, s)| s == symbol)
                && let Some(m) = self.cx.traits.method(tr, name)
            {
                return m.symbol.clone();
            }
        }
        symbol.to_string()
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
            .cloned()
            .collect();
        keys.sort_by(|a, b| a.order().cmp(&b.order()));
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
        let mut steps: Vec<((Span, NodeId), Step)> = (self.guesses.steps.iter())
            .filter(|((s, _), _)| *s == span)
            .map(|(k, step)| (*k, *step))
            .collect();
        steps.sort_by_key(|(k, _)| k.1);
        for ((_, root), mut step) in steps {
            let Val::Int(now) = self.read_place(&Place::local(root)) else {
                step.up = false;
                step.down = false;
                self.guesses.steps.insert((span, root), step);
                continue;
            };
            let head = Lin::var(step.head);
            if step.up {
                step.up = self.proves(Formula::le(&head, &now).as_ref()).is_ok();
            }
            if step.down {
                step.down = self.proves(Formula::le(&now, &head).as_ref()).is_ok();
            }
            self.guesses.steps.insert((span, root), step);
        }
    }

    /// Of the variables a `for` counts with that this walk found the steps
    /// of, each way one went each time round its loop.
    pub(super) fn went(&self) -> Vec<Counted> {
        let mut out = Vec::new();
        for (&(span, root), step) in &self.guesses.steps {
            for (up, went) in [(true, step.up), (false, step.down)] {
                if went {
                    out.push((span, root, up));
                }
            }
        }
        out.sort_by_key(|&(s, v, up)| (s.start, s.end, v, up));
        out
    }

    /// The guesses this walk assumed, as the MIR says them, in the order
    /// of their loops: what the interpreter checks, if the walk is kept.
    pub(super) fn kept_guesses(&self) -> Vec<Kept> {
        let mut all: Vec<(&Key, &Active)> = self.guesses.active.iter().collect();
        all.sort_by(|a, b| a.0.order().cmp(&b.0.order()));
        (all.into_iter())
            .filter_map(|(_, a)| a.kept.clone())
            .collect()
    }

    /// Guess `key` of the values here: `v + it.most() <= v₀ + m₀`, or
    /// `v - it.most() >= v₀ - m₀`; or `t >= t₀`, or `t <= t₀`.
    fn guess(&mut self, key: &Key, a: &Active) -> Option<Formula> {
        match &key.of {
            Of::Count(var) => {
                let Val::Int(v) = self.read_place(&Place::local(*var)) else {
                    return None;
                };
                let (iter, most) = a.count.as_ref()?;
                let m = self.most_of(iter, most)?;
                match key.up {
                    true => Formula::le(&v.add(&m)?, &a.start),
                    false => Formula::le(&a.start, &v.sub(&m)?),
                }
            }
            Of::Value(_) | Of::Measure(..) => {
                let t = self.term_now(&key.of)?;
                self.one_way(key.up, &t, &a.start)
            }
        }
    }

    /// `t >= t₀` if `up`, else `t <= t₀`.
    fn one_way(&self, up: bool, t: &Lin, t0: &Lin) -> Option<Formula> {
        match up {
            true => Formula::le(t0, t),
            false => Formula::le(t, t0),
        }
    }

    /// Measure `m` of the value at place `q`, here: of the reference
    /// there, for a slice's or a string's, which is of the reference.
    fn measure_at(&mut self, q: &Place, m: &str) -> Option<Lin> {
        let recv = match self.cx.measures[m].unsized_self {
            true => self.read_place(q),
            false => Val::Ref(self.new_obj(), Pointee::Place(q.clone())),
        };
        match self.measure(m, recv) {
            Val::Int(l) => Some(l),
            _ => None,
        }
    }

    /// What iterator `iter` has left at most here, by `most`, the impl's.
    fn most_of(&mut self, iter: &Place, most: &Resolved) -> Option<Lin> {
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

    /// Makes each `+` in the program's own bodies that have guesses a `-`,
    /// as if the checker had kept its guess that a value only goes up of
    /// one that goes down; and says how many it found.
    fn flipped(exe: &mut Executable) -> usize {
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
            for s in body.blocks.iter_mut().flat_map(|b| &mut b.stmts) {
                if let StmtKind::Assign {
                    value: Rvalue::Binary(op @ BinOp::Add, ..),
                    ..
                } = &mut s.kind
                {
                    *op = BinOp::Sub;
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

    /// A guess that a value only goes up is checked at its loop's head too
    /// (docs/130-one-way.md, "What the interpreter checks"). A value the
    /// checker proved only goes up from 1, so `100 / r` can't divide by 0,
    /// made in the MIR to go down, is stopped at the head the first time
    /// it's below 1: but for that check, the next time round divides by 0.
    /// Of a variable a `for` counts with, and of a field through a
    /// reference.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the same on every platform: run on Linux"
    )]
    fn a_one_way_guess_that_fails_stops_the_program() {
        for (count, name) in [
            (
                "fn count(a: &[u8; 100]) -> u8 with {} {\n    let mut r: u8 = 1;\n    let mut q: \
                 u8 = 0;\n    for _x in a {\n        q = 100 / r;\n        if r < 100 {\n          \
                   r = r + 1;\n        }\n    }\n    q\n}",
                "r",
            ),
            (
                "#[derive(Discard)]\nstruct T {\n    r: u8,\n}\n\nfn up(t: &mut T, a: &[u8; \
                 100]) -> u8 with {} {\n    if t.r == 0 {\n        return 0;\n    }\n    let mut \
                 q: u8 = 0;\n    for _x in a {\n        q = 100 / t.r;\n        if t.r < 100 {\n  \
                           t.r = t.r + 1;\n        }\n    }\n    q\n}\n\nfn count(a: &[u8; \
                 100]) -> u8 with {} {\n    let mut t = T { r: 1 };\n    up(&mut t, a)\n}",
                "(*t).r",
            ),
        ] {
            let mut exe = program(count);
            assert_eq!(run(&exe).as_deref(), Ok("1"), "{count}");
            assert!(flipped(&mut exe) >= 1, "{count}");
            let why = run(&exe).expect_err("a guess that doesn't hold");
            assert!(why.contains("type soundness violated"), "{count}\n{why}");
            let stopped = format!("that `{name}` only goes up, doesn't hold at the loop's head");
            assert!(why.contains(&stopped), "{count}\n{why}");
            assert!(
                why.contains("it was 1 as the loop started, and is 0"),
                "{count}\n{why}"
            );
            unchecked(&mut exe);
            let why = run(&exe).expect_err("a division by 0");
            assert!(!why.contains("only goes up"), "{count}\n{why}");
        }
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
