//! Source-level explanations of conservative proof failures. These only
//! observe the walk's state; they never add facts or change a proof.

use super::*;

#[derive(Debug, Clone)]
pub(in crate::check) struct ProofFailure {
    reason: Failure,
    condition: String,
    facts: Vec<String>,
    invalidated: Vec<(Span, String)>,
}

impl ProofFailure {
    /// Why it wasn't proved.
    pub(super) fn reason(&self) -> Failure {
        self.reason
    }

    /// What it says, a line each, without where: for a warning's notes.
    pub(super) fn notes(&self) -> Vec<String> {
        let mut notes = vec![
            format!("required condition: {}", self.condition),
            self.reason.explanation().to_string(),
        ];
        if !self.facts.is_empty() {
            notes.push(format!("known here: {}", self.facts.join("; ")));
        }
        notes.extend(self.invalidated.iter().map(|(_, note)| note.clone()));
        notes
    }

    pub(super) fn attach(&self, mut error: Error) -> Error {
        let span = error.span;
        error = error.with_note(span, format!("required condition: {}", self.condition));
        error = error.with_note(span, self.reason.explanation());
        if !self.facts.is_empty() {
            error = error.with_note(span, format!("known here: {}", self.facts.join("; ")));
        }
        for (at, note) in &self.invalidated {
            error = error.with_note(*at, note);
        }
        error
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Invalidation {
    place: Place,
    span: Span,
    cause: &'static str,
    /// A possible change collected before walking the loop, rather than
    /// an operation already evaluated on the current path.
    loop_span: Option<Span>,
    /// Of a change on the current path: the value it wrote over, if the
    /// place had one the logic has a variable for. A failed proof with
    /// nothing of that variable lost nothing to the change
    /// (`proof_failure`).
    over: Option<Var>,
}

impl Invalidation {
    pub(super) fn new(place: Place, span: Span, cause: &'static str) -> Self {
        Self {
            place,
            span,
            cause,
            loop_span: None,
            over: None,
        }
    }

    pub(super) fn place(&self) -> &Place {
        &self.place
    }

    /// Is it an assignment, not a `&mut` lent?
    pub(super) fn is_assignment(&self) -> bool {
        self.cause == "assignment"
    }
}

impl Checker {
    pub(in crate::check) fn explain_proof(&self, error: Error) -> Error {
        match self.proof_failures.get(&error.span) {
            Some(failure) => failure.attach(error),
            None => error,
        }
    }

    /// A closure's inferred `panic` may be rejected at the closure's
    /// bound rather than at an operator. Explain its first failed proof.
    pub(in crate::check) fn explain_closure_proof(&self, error: Error) -> Error {
        let failure = self
            .proof_failures
            .iter()
            .filter(|(span, _)| error.span.start <= span.start && span.end <= error.span.end)
            .min_by_key(|(span, _)| (span.start, span.end));
        match failure {
            Some((_, failure)) => failure.attach(error),
            None => error,
        }
    }
}

impl Walk<'_> {
    pub(super) fn invalidate(&mut self, place: &Place, span: Span, cause: &'static str) {
        let mut event = Invalidation::new(place.clone(), span, cause);
        event.over = self.cur.get(place).copied();
        self.record_invalidation(event);
    }

    pub(super) fn invalidate_loop(&mut self, change: &Invalidation, loop_span: Span) {
        let mut event = change.clone();
        event.loop_span = Some(loop_span);
        self.record_invalidation(event);
    }

    fn record_invalidation(&mut self, event: Invalidation) {
        if self
            .cur
            .keys()
            .chain(self.objs.keys())
            .any(|p| p.within(&event.place) || event.place.within(p))
        {
            self.invalidated.push(event);
        }
    }

    pub(super) fn operator_proof(
        &mut self,
        site: NodeId,
        goal: Option<Formula>,
        missing: Failure,
        fallback: &str,
    ) {
        // One that failed in the walk before this one fails here, as this
        // one knows no more (`Guesses::failed`): not in a closure, whose
        // body is walked at each call, with what each knows.
        let before = (self.closures == 0 && self.reachable)
            .then(|| self.guesses.failed.get(&site).copied())
            .flatten();
        let outcome = match (goal.as_ref(), before) {
            (None, _) if self.reachable => Err(missing),
            (_, Some(reason)) => {
                #[cfg(test)]
                self.retried(goal.as_ref());
                Err(reason)
            }
            (goal, None) => self.proves(goal),
        };
        match outcome {
            Ok(()) => {
                self.proved.insert(site);
            }
            Err(reason) => {
                // Not proved, but the function may panic where its own
                // condition held at the call: a panic here then is one it
                // says (lemma C2 of docs/90-conditional-effects.md). It's
                // still checked when it runs, so it's not `proved`.
                let mine = (self.closures == 0)
                    .then(|| self.own_conds.iter().find(|(a, _)| *a == Type::Panic))
                    .flatten()
                    .map(|(_, p)| p.clone());
                if let Some(p) = mine {
                    let goal = match goal.as_ref() {
                        Some(g) => Formula::or([g.clone(), p]),
                        None => p,
                    };
                    #[cfg(test)]
                    if before.is_some() {
                        self.retried(Some(&goal));
                    }
                    if before.is_none() && self.proves(Some(&goal)).is_ok() {
                        self.covered.entry(site).or_default().push(Type::Panic);
                        return;
                    }
                    self.kept.push((site, Type::Panic, true));
                }
                let failure = self.proof_failure(reason, goal.as_ref(), None, fallback);
                self.failures.insert(site, failure);
            }
        }
    }

    /// Place `p`'s name, as a predicate says it: `(*r).len()` has the
    /// parentheses, which `bare` takes off where the name stands alone.
    pub(super) fn place_name(&self, p: &Place) -> Option<String> {
        let bind = self.cx.typed.binds.get(&p.root)?;
        let mut name = bind.name.clone();
        let mut ty = self.cx.solved(&bind.ty);
        for proj in &p.path {
            match proj {
                Proj::Deref => {
                    name = format!("(*{name})");
                    ty = match ty {
                        Type::Ref(_, _, inner) | Type::Box(inner) => self.cx.solved(&inner),
                        _ => return None,
                    };
                }
                Proj::Field(i) => {
                    let fields = struct_fields(&self.cx.adts, &ty)?;
                    let (field, ft) = fields.get(*i)?;
                    name = format!("{name}.{field}");
                    ty = self.cx.solved(ft);
                }
            }
        }
        Some(name)
    }

    /// Names only the values that still belong to these places. Old SSA
    /// values deliberately have no current source name after a write.
    fn names(&self) -> (HashMap<Var, String>, HashMap<Var, Place>) {
        let (mut names, mut places) = (HashMap::new(), HashMap::new());
        let mut current: Vec<_> = self.cur.iter().collect();
        current.sort_by_key(|(p, _)| *p);
        for (p, v) in current {
            if let Some(name) = self.place_name(p) {
                names.insert(*v, name);
                places.insert(*v, p.clone());
            }
        }
        let mut objects: Vec<_> = self.objs.iter().collect();
        objects.sort_by_key(|(p, _)| *p);
        for (p, obj) in objects {
            let Some(name) = self.place_name(p) else {
                continue;
            };
            let mut measures: Vec<_> = self
                .measured
                .iter()
                .filter(|((o, _), _)| o == obj)
                .collect();
            measures.sort_by_key(|((_, symbol), _)| symbol.as_str());
            for ((_, symbol), value) in measures {
                if let Val::Int(l) = value
                    && let Some(v) = l.as_var()
                {
                    let method = &self.cx.measures[symbol].name;
                    names
                        .entry(v)
                        .or_insert_with(|| format!("{name}.{method}()"));
                    places.entry(v).or_insert_with(|| p.clone());
                }
            }
        }
        if let Some(v) = self.size {
            names.insert(v, "core::num::greatest::<isize>()".into());
        }
        for (p, (lo, hi)) in &self.bounds {
            for (bound, function) in [(lo, "least"), (hi, "greatest")] {
                if let Some(v) = bound.as_var() {
                    names.insert(v, format!("core::num::{function}::<{p}>()"));
                }
            }
        }
        for (name, val) in &self.consts {
            if let Val::Int(l) = val
                && let Some(v) = l.as_var()
            {
                names.insert(v, name.clone());
            }
        }
        // A product is named by its factors, once they all have names, and
        // a quotient by what it divides, in parentheses, so that `4 * (x /
        // 4)` reads as what it is. Variables are made in order, so one's
        // parts are named before it is.
        let mut quotients: Vec<_> = self.quotients.iter().map(|(k, &q)| (q, k)).collect();
        quotients.sort_by_key(|&(q, _)| q);
        let mut quotients = quotients.into_iter().peekable();
        for (p, kind) in self.kinds.iter().enumerate() {
            if let Kind::Product(u, v) = kind
                && let (Some(a), Some(b)) = (names.get(u), names.get(v))
            {
                names.insert(p as Var, format!("{a} * {b}"));
            }
            if let Some(&(q, (a, m))) = quotients.peek()
                && q == p as Var
            {
                quotients.next();
                if let Some(a) = a.text(&|v| names.get(&v).cloned()) {
                    names.insert(q, format!("({a} / {m})"));
                }
            }
        }
        (names, places)
    }

    pub(super) fn proof_failure(
        &self,
        reason: Failure,
        goal: Option<&Formula>,
        value: Option<&Val>,
        fallback: &str,
    ) -> ProofFailure {
        let (mut names, places) = self.names();
        if let Some(Val::Int(l)) = value
            && let Some(v) = l.as_var()
        {
            names.entry(v).or_insert_with(|| "the value".into());
        }
        // Shadowed bindings can both still occur in the facts. A source
        // name may describe only one value, preferably the goal's value.
        let mut goal_vars = Vec::new();
        if let Some(g) = goal {
            g.vars(&mut goal_vars);
        }
        let (mut counts, mut in_goal) = (HashMap::new(), HashMap::new());
        for (v, name) in &names {
            *counts.entry(name.clone()).or_insert(0) += 1;
            if goal_vars.contains(v) {
                *in_goal.entry(name.clone()).or_insert(0) += 1;
            }
        }
        names.retain(|v, name| {
            counts[name] == 1 || (goal_vars.contains(v) && in_goal.get(name) == Some(&1))
        });
        let name = |v| names.get(&v).cloned();
        let condition = goal
            .and_then(|g| g.text(&name))
            .unwrap_or_else(|| fallback.into());
        let all: Vec<_> = self.facts.iter().chain(&self.laws).cloned().collect();
        let relevant = goal
            .map(|g| logic::relevant(&all, g, &self.kinds))
            .unwrap_or_default();
        let mut vars = Vec::new();
        if let Some(g) = goal {
            g.vars(&mut vars);
        }
        for f in &relevant {
            f.vars(&mut vars);
        }
        vars.sort();
        vars.dedup();
        let mut facts = Vec::new();
        // A `for`'s iterator it gives no name has one no program can write,
        // which a message can't say.
        let unnamed = crate::check::modules::FOR_ITERATOR;
        let mut include = |text: String| {
            if text != "true"
                && text.len() <= 180
                && facts.len() < 6
                && !facts.contains(&text)
                && !text.contains(unnamed)
            {
                facts.push(text);
            }
        };
        for fact in &relevant {
            if let Some(text) = fact.text(&name) {
                include(text);
            }
        }
        // Type ranges are implicit solver facts, and often exactly what
        // makes a missing upper or lower bound clear to the programmer.
        for &v in &vars {
            if let Kind::Int(lo, hi) = &self.kinds[v as usize] {
                for bound in [Formula::le(lo, &Lin::var(v)), Formula::le(&Lin::var(v), hi)]
                    .into_iter()
                    .flatten()
                {
                    if let Some(text) = bound.text(&name) {
                        include(text);
                    }
                }
            }
        }
        let related = |event: &Invalidation| {
            (vars.iter())
                .filter_map(|v| places.get(v))
                .any(|p| p.within(&event.place) || event.place.within(p))
        };
        if !self.guesses.on {
            // Whether a guess may prove it: it's of a place a loop changes
            // (`guesses.rs`). Which places, for the guesses to be of.
            let looped: Vec<&Invalidation> = (self.invalidated.iter())
                .filter(|event| event.loop_span.is_some())
                .collect();
            // Which bound of each value it may take, `[lower, upper]`
            // (`logic::bounds_taken`): a one-way guess that the value only
            // goes up gives a lower bound, and down an upper one.
            let taken = goal.map(|g| logic::bounds_taken(g, &relevant, &self.kinds));
            let takes = |v: Var| -> [bool; 2] {
                match &taken {
                    Some(taken) => taken.get(&v).copied().unwrap_or([false, false]),
                    None => [true, true],
                }
            };
            let mut about = self.guesses.about.borrow_mut();
            for &v in &vars {
                let Some(p) = places.get(&v) else {
                    continue;
                };
                if !(looped.iter()).any(|e| p.within(&e.place) || e.place.within(p)) {
                    continue;
                }
                let ways = takes(v);
                match about.iter_mut().find(|(q, _)| q == p) {
                    Some((_, w)) => *w = [w[0] || ways[0], w[1] || ways[1]],
                    None => about.push((p.clone(), ways)),
                }
            }
        }
        let mut invalidated = Vec::new();
        let mut seen = HashSet::new();
        let mut loops = HashSet::new();
        let mut selected = 0;
        // The variables the facts are of, found if asked for.
        let mut known: Option<Vec<Var>> = None;
        for event in self.invalidated.iter().rev() {
            if !seen.insert(&event.place) {
                continue;
            }
            // A change on this path that wrote over a value nothing's
            // known of, and the proof isn't of, `j4 = j3` of a `j4` a
            // loop's head forgot, invalidated no fact: if it's one of a
            // loop's changes, collected before the loop's walk, it's said
            // as the loop's, with the loop's note. Every such value is
            // read at its loop's head, by a walk with guesses for what it
            // guesses of and by a body's first walk for `Walk::ahead`, so
            // that the path has read one doesn't say a fact is of it.
            let mut unknown = |over: Var| {
                let known = known.get_or_insert_with(|| {
                    let mut known = Vec::new();
                    for f in &all {
                        f.vars(&mut known);
                    }
                    known.sort_unstable();
                    known.dedup();
                    known
                });
                !vars.contains(&over) && known.binary_search(&over).is_err()
            };
            let event = match (event.loop_span, event.over) {
                (None, Some(over)) => (self.invalidated.iter().rev())
                    .find(|e| {
                        e.loop_span.is_some()
                            && e.place == event.place
                            && e.span == event.span
                            && e.cause == event.cause
                    })
                    .filter(|_| unknown(over))
                    .unwrap_or(event),
                _ => event,
            };
            if related(event)
                && let Some(name) = self.place_name(&event.place)
                && !name.contains(unnamed)
            {
                if let Some(span) = event.loop_span {
                    invalidated.push((
                        event.span,
                        format!("{} in this loop may change `{name}`", event.cause),
                    ));
                    if loops.insert(span) {
                        let (note, at) = self.counted(event, span, &name).unwrap_or_else(|| {
                            let note = "facts from before this loop are not assumed for every \
                                        iteration; an `invariant` on the loop can say what stays \
                                        true each time round";
                            (note.into(), None)
                        });
                        invalidated.push((span, note));
                        invalidated.extend(at);
                    }
                } else {
                    invalidated.push((
                        event.span,
                        format!(
                            "{} invalidated facts about the previous value of `{name}`",
                            event.cause
                        ),
                    ));
                }
                selected += 1;
                if selected == 2 {
                    break;
                }
            }
        }
        ProofFailure {
            reason,
            condition,
            facts,
            invalidated,
        }
    }
}

impl Walk<'_> {
    /// What to say of a count kept by hand in a `for` over a bounded
    /// iterator, `n += 1` in `for x in s.lines()`, which can't be proved
    /// not to overflow, if `event`, a change in the loop at `loop_span`, is
    /// its assignment to variable `name` (a place of no field), and one is
    /// being added or taken away: what was guessed of it (`guesses.rs`),
    /// and if it didn't hold, where; or, where nothing was guessed, what
    /// `count()` and `enumerate()` know of the iterator a count by hand
    /// doesn't, and the invariant that says it.
    fn counted(
        &self,
        event: &Invalidation,
        loop_span: Span,
        name: &str,
    ) -> Option<(String, Option<(Span, String)>)> {
        let (it, bounded) = self.for_loops.get(&loop_span)?;
        let up = self.counting?;
        if !*bounded || !event.is_assignment() || !event.place.path.is_empty() {
            return None;
        }
        let ty = self
            .cx
            .solved(&self.cx.typed.binds.get(&event.place.root)?.ty);
        let way = if up { "up" } else { "down" };
        let key = guesses::Key {
            span: loop_span,
            of: guesses::Of::Count(event.place.root),
            up,
        };
        let iter = match it.as_str() {
            crate::check::modules::FOR_ITERATOR => "the iterator".to_string(),
            it => format!("`{it}`"),
        };
        if let Some(at) = self.guesses.refuted.get(&key) {
            let note = format!(
                "`{name}` counts {way} in this `for`, but may go {way} by more than one with each \
                 value {iter} gives, so what {iter} has left doesn't bound it: an `invariant` on \
                 the loop can say what does"
            );
            let here =
                format!("here `{name}` may have gone {way} by more than one since the loop's head");
            return Some((note, Some((*at, here))));
        }
        if self.guesses.active.contains_key(&key) {
            let (side, by) = match up {
                true => ("at most", "plus"),
                false => ("at least", "less"),
            };
            let note = format!(
                "`{name}` goes {way} by at most one with each value of this `for`, so it's {side} \
                 what it was as the loop started {by} what {iter} had at most then, which isn't \
                 known to keep it in `{ty}`"
            );
            return Some((note, None));
        }
        if !up {
            return None;
        }
        let mut note = format!(
            "`{name}` counts in this `for`, but nothing ties the count to what the iterator has \
             left, as `count()` and `enumerate()` do: count with one of those"
        );
        if ty == Type::Int(crate::types::IntTy::Usize) {
            let bound = format!("invariant {name} + {{}}.most() <= core::num::greatest::<usize>()");
            note += &match it.as_str() {
                crate::check::modules::FOR_ITERATOR => format!(
                    ", or name the iterator and say it: `for .. in it: .. {}`",
                    bound.replace("{}", "it")
                ),
                it => format!(", or say it: `{}`", bound.replace("{}", it)),
            };
        }
        Some((note, None))
    }
}

/// A place's name where it stands alone in a message: `*r`, not the `(*r)`
/// a predicate needs before a field or method.
pub(super) fn bare(name: &str) -> &str {
    let Some(inner) = name.strip_prefix('(').and_then(|n| n.strip_suffix(')')) else {
        return name;
    };
    // The first `(` must close at the end: not `(*a).b + (*c)`.
    let mut depth = 0;
    for (i, c) in name.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 && i + 1 < name.len() {
            return name;
        }
    }
    inner
}
