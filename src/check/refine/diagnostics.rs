//! Source-level explanations of conservative proof failures. These only
//! observe the walk's state; they never add facts or change a proof, but
//! for the places a failed one is of, which say what's guessed for the next
//! walk (`guesses::Guesses::about`): so those don't go by what has a name.

use super::logic::text::Names;
use super::*;

#[derive(Debug, Clone)]
pub(in crate::check) struct ProofFailure {
    reason: Failure,
    condition: String,
    /// What's said in place of why it wasn't proved, if it's false whenever
    /// the program gets there: that it wasn't proved doesn't show that, but
    /// something else does.
    never: Option<String>,
    facts: Vec<String>,
    invalidated: Vec<(Span, String)>,
}

impl ProofFailure {
    /// Why it wasn't proved.
    pub(super) fn reason(&self) -> Failure {
        self.reason
    }

    /// It, of a condition that's more than what was asked for: that it's
    /// false whenever the program gets there isn't said.
    pub(super) fn unproved(mut self) -> ProofFailure {
        self.never = None;
        self
    }

    fn why(&self) -> &str {
        match &self.never {
            Some(never) => never,
            None => self.reason.explanation(),
        }
    }

    /// What it says, a line each, without where: for a warning's notes.
    pub(super) fn notes(&self) -> Vec<String> {
        let mut notes = vec![
            format!("required condition: {}", self.condition),
            self.why().to_string(),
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
        error = error.with_note(span, self.why());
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
    /// Of such a change: does the loop have an `invariant`?
    invariant: bool,
    /// Of a change on the current path: what it wrote over, which a failed
    /// proof may have lost facts about (`lost`).
    over: Option<Rc<Over>>,
}

/// The values a change wrote over, the changed place's and those of the
/// places in it and around it, before it.
#[derive(PartialEq, Eq)]
struct Over {
    cur: Vec<(Place, Var)>,
    objs: Vec<(Place, Obj)>,
}

impl Invalidation {
    pub(super) fn new(place: Place, span: Span, cause: &'static str) -> Self {
        Self {
            place,
            span,
            cause,
            loop_span: None,
            invariant: false,
            over: None,
        }
    }

    pub(super) fn place(&self) -> &Place {
        &self.place
    }

    /// The value it wrote over, if the place had one the logic has a
    /// variable for. A failed proof with nothing of that variable lost
    /// nothing to the change (`proof_failure`).
    fn wrote_over(&self) -> Option<Var> {
        let cur = &self.over.as_ref()?.cur;
        cur.iter().find(|(p, _)| *p == self.place).map(|&(_, v)| v)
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
        let of = |p: &Place| p.within(place) || place.within(p);
        let cur: Vec<_> = (self.cur.iter())
            .filter(|(p, _)| of(p))
            .map(|(p, v)| (p.clone(), *v))
            .collect();
        let objs: Vec<_> = (self.objs.iter())
            .filter(|(p, _)| of(p))
            .map(|(p, o)| (p.clone(), *o))
            .collect();
        if cur.is_empty() && objs.is_empty() {
            return;
        }
        let mut event = Invalidation::new(place.clone(), span, cause);
        event.over = Some(Rc::new(Over { cur, objs }));
        self.invalidated.push(event);
    }

    /// `change`, which the loop at `loop_span` may make, was, for each time
    /// round it; `invariant` if the loop has one.
    pub(super) fn invalidate_loop(
        &mut self,
        change: &Invalidation,
        loop_span: Span,
        invariant: bool,
    ) {
        let mut event = change.clone();
        event.loop_span = Some(loop_span);
        event.invariant = invariant;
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
                let failure = match self.never_panics && self.closures == 0 {
                    true => self.refused(reason, goal.as_ref(), None, fallback),
                    false => self.proof_failure(reason, goal.as_ref(), None, fallback),
                };
                self.failures.insert(site, failure);
            }
        }
    }

    /// Place `p`'s name, as a predicate says it: `(*r)` has parentheses,
    /// which `bare` takes off where the name stands alone. A field of what
    /// a reference points to is the reference's, `r.x`, as one writes it.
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
                    name = format!("{}.{field}", through(&name));
                    ty = self.cx.solved(ft);
                }
            }
        }
        Some(name)
    }

    /// Is place `p` a field that another package has and doesn't export, or in
    /// one, as a `List`'s `buf` is? Whoever reads a message about their own
    /// code can neither say it nor look it up.
    fn another_packages(&self, p: &Place) -> bool {
        let Some(bind) = self.cx.typed.binds.get(&p.root) else {
            return false;
        };
        let mut ty = self.cx.solved(&bind.ty);
        for proj in &p.path {
            let inner = match (proj, &ty) {
                (Proj::Deref, Type::Ref(_, _, inner) | Type::Box(inner)) => (**inner).clone(),
                (Proj::Field(i), _) => {
                    let fields = struct_fields(&self.cx.adts, &ty);
                    let Some((name, field)) = fields.and_then(|fs| fs.into_iter().nth(*i)) else {
                        return false;
                    };
                    if let Type::Adt(symbol, ..) = &ty
                        && self.cx.not_exported_to(self.module, symbol, &name)
                    {
                        return true;
                    }
                    field
                }
                _ => return false,
            };
            ty = self.cx.solved(&inner);
        }
        false
    }

    /// Names only the values that still belong to these places, `cur` and
    /// `objs`. Old SSA values deliberately have no current source name after
    /// a write. A `for`'s iterator it gives no name has one that no program
    /// can write, so a message can't either: it's left out, but not from the
    /// places, each value's with a name or without.
    fn names(
        &self,
        cur: &HashMap<Place, Var>,
        objs: &HashMap<Place, Obj>,
    ) -> (Names<'_>, HashMap<Var, Place>) {
        let mut names = Names::new(self.size, &self.kinds);
        let mut places = HashMap::new();
        let sayable = |p: &Place, name: &str| {
            !name.contains(crate::check::modules::FOR_ITERATOR) && !self.another_packages(p)
        };
        let mut current: Vec<_> = cur.iter().collect();
        current.sort_by_key(|(p, _)| *p);
        for (p, v) in current {
            if let Some(name) = self.place_name(p) {
                places.insert(*v, p.clone());
                if sayable(p, &name) {
                    names.insert(*v, name);
                }
            }
        }
        let mut objects: Vec<_> = objs.iter().collect();
        objects.sort_by_key(|(p, _)| *p);
        for (p, obj) in objects {
            let Some(name) = self.place_name(p) else {
                continue;
            };
            let said = sayable(p, &name);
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
                    if said {
                        names.or_insert(v, || format!("{}.{method}()", through(&name)));
                    }
                    places.entry(v).or_insert_with(|| p.clone());
                }
            }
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
        // a quotient by what it divides. Variables are made in order, so
        // one's parts are named before it is.
        let mut quotients: Vec<_> = self.quotients.iter().map(|(k, &q)| (q, k)).collect();
        quotients.sort_by_key(|&(q, _)| q);
        let mut quotients = quotients.into_iter().peekable();
        for (p, kind) in self.kinds.iter().enumerate() {
            if let Kind::Product(u, v) = kind {
                names.product(p as Var, *u, *v);
            }
            if let Some(&(q, (a, m))) = quotients.peek()
                && q == p as Var
            {
                quotients.next();
                names.quotient(q, a, *m);
            }
        }
        (names, places)
    }

    /// As `proof_failure`, of a proof whose failure is an error, whatever
    /// else is found out: so it's worth asking whether the condition is
    /// never true here, which is another thing to be told than that it
    /// couldn't be proved.
    pub(super) fn refused(
        &self,
        reason: Failure,
        goal: Option<&Formula>,
        value: Option<&Val>,
        fallback: &str,
    ) -> ProofFailure {
        let mut failure = self.proof_failure(reason, goal, value, fallback);
        if failure.never.is_none()
            && reason == Failure::Unproved
            && let Some(g) = goal
            && self.proves(Some(&g.clone().not())).is_ok()
        {
            failure.never = Some(never(None, fallback));
        }
        failure
    }

    /// As `refused`, of `value`, one that a type has at some position: a
    /// list or an `Option` may have none there, and a value joined of
    /// several may be another, so that `goal` is false of it doesn't say
    /// what's so whenever the program gets here.
    pub(super) fn refused_there(
        &self,
        reason: Failure,
        goal: Option<&Formula>,
        value: &Val,
        fallback: &str,
    ) -> ProofFailure {
        let mut failure = self.refused(reason, goal, Some(value), fallback);
        if failure.never.is_some() {
            let is = constant(Some(value)).map(|k| format!(": {k}"));
            failure.never = Some(format!(
                "this is false of a value that may be there{}",
                is.unwrap_or_default()
            ));
        }
        failure
    }

    /// What a message says is known, of `relevant`, the facts that bear on
    /// `goal`, and of the ranges of the types of `vars`, the variables of
    /// all of them: where there's more than it has room for, what's of the
    /// goal's own values, in the order it was learned.
    fn said_facts(
        &self,
        names: &Names,
        goal: Option<&Formula>,
        relevant: &[&Formula],
        vars: &[Var],
    ) -> Vec<String> {
        const ROOM: usize = 6;
        let mut asked = Vec::new();
        if let Some(g) = goal {
            names.vars(g, &mut asked);
        }
        // The values known to be at least some number, or at most: more than
        // the ranges of their types say.
        let mut bounded = Vec::new();
        // How soon each goes without room, and what it says.
        let mut said: Vec<(usize, String)> = Vec::new();
        let mut include = |rank, text: Option<String>| {
            if let Some(text) = text
                && text != "true"
                && text.len() <= 180
                && !said.iter().any(|(_, t)| *t == text)
            {
                said.push((rank, text));
            }
        };
        // How `/` rounds by the sign of what's divided says nothing of these
        // values: that it's within one of them, where the sign is known, may.
        let quotients: HashSet<Var> = self.quotients.values().copied().collect();
        let rounds = |f: &Formula| {
            let mut vars = Vec::new();
            f.vars(&mut vars);
            matches!(f, Formula::Or(_))
                && vars.iter().any(|v| quotients.contains(v))
                && self.laws.iter().any(|l| l.parts().contains(f))
        };
        let of_them = (relevant.iter().flat_map(|f| f.parts())).filter(|f| !rounds(f));
        for fact in &names.known(of_them, &asked) {
            let mut of = Vec::new();
            names.vars(fact, &mut of);
            let rank = if of.iter().any(|v| asked.contains(v)) {
                0
            } else {
                2
            };
            include(rank, fact.text(names));
            names.bounded(fact, &mut bounded);
        }
        // Type ranges are implicit solver facts, and often exactly what
        // makes a missing upper or lower bound clear to the programmer.
        for &v in vars {
            if names.get(v).is_some()
                && let Kind::Int(lo, hi) = &self.kinds[v as usize]
            {
                let of_goal = asked.contains(&v);
                let v_is = Lin::var(v);
                for (upper, bound) in [Formula::le(lo, &v_is), Formula::le(&v_is, hi)]
                    .into_iter()
                    .enumerate()
                {
                    if !bounded.contains(&(v, upper == 1)) {
                        // That a value of the goal's isn't negative goes
                        // last of these, how big it may be with the facts
                        // about other values, after them.
                        let rank = match (of_goal, upper) {
                            (true, 0) => 1,
                            (true, _) => 2,
                            (false, _) => 3,
                        };
                        include(rank, bound.and_then(|b| b.text(names)));
                    }
                }
            }
        }
        while said.len() > ROOM {
            let last = (said.iter().enumerate())
                .max_by_key(|(i, (rank, _))| (*rank, *i))
                .map(|(i, _)| i)
                .expect("some");
            said.remove(last);
        }
        said.into_iter().map(|(_, text)| text).collect()
    }

    pub(super) fn proof_failure(
        &self,
        reason: Failure,
        goal: Option<&Formula>,
        value: Option<&Val>,
        fallback: &str,
    ) -> ProofFailure {
        let (mut names, places) = self.names(&self.cur, &self.objs);
        // The value asked about, which may have no name.
        if let Some(v) = value.and_then(|v| scalar(v, &self.kinds)) {
            names.or_insert(v, || VALUE.into());
        }
        let mut goal_vars = Vec::new();
        if let Some(g) = goal {
            g.vars(&mut goal_vars);
        }
        names.keep_one_each(&goal_vars);
        let all: Vec<_> = self.facts.iter().chain(&self.laws).cloned().collect();
        let relevant = goal
            .map(|g| logic::relevant(&all, g, &self.kinds))
            .unwrap_or_default();
        names.solve(relevant.iter().copied());
        let condition = goal.and_then(|g| g.text(&names));
        // Known false, by what it's of and the equations of that.
        let never = (condition.as_deref() == Some("false")).then(|| never(value, fallback));
        let condition = match condition.as_deref() {
            None | Some("false" | "true") => fallback.to_string(),
            // A `bool`, which has no name: that it's true, or false.
            Some(VALUE) => format!("{VALUE} is true"),
            Some(c) if c.strip_prefix('!') == Some(VALUE) => format!("{VALUE} is false"),
            Some(c) => c.to_string(),
        };
        let mut vars = goal_vars;
        for f in &relevant {
            f.vars(&mut vars);
        }
        vars.sort();
        vars.dedup();
        let facts = self.said_facts(&names, goal, &relevant, &vars);
        let unnamed = crate::check::modules::FOR_ITERATOR;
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
        for (i, event) in self.invalidated.iter().enumerate().rev() {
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
            let event = match (event.loop_span, event.wrote_over()) {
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
                let name = bare(&name);
                if let Some(span) = event.loop_span {
                    invalidated.push((
                        event.span,
                        format!("{} in this loop may change `{name}`", event.cause),
                    ));
                    if loops.insert(span) {
                        let (note, at) = self.counted(event, span, name).unwrap_or_else(|| {
                            let note = match event.invariant {
                                true => {
                                    "facts from before this loop are not assumed for every \
                                     iteration, only its `invariant`, which can say more of what \
                                     stays true each time round"
                                }
                                false => {
                                    "facts from before this loop are not assumed for every \
                                     iteration; an `invariant` on the loop can say what stays \
                                     true each time round"
                                }
                            };
                            (note.into(), None)
                        });
                        invalidated.push((span, note));
                        invalidated.extend(at);
                    }
                } else {
                    let mut note = format!(
                        "{} invalidated facts about the previous value of `{name}`",
                        event.cause
                    );
                    let lost = self.lost(i, &names, &all[..self.facts.len()]);
                    if !lost.is_empty() {
                        note += &format!(": {}", lost.join("; "));
                    }
                    invalidated.push((event.span, note));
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
            never,
            facts,
            invalidated,
        }
    }
}

impl Walk<'_> {
    /// The facts that the change `self.invalidated[at]` lost, a few, as they
    /// were said before it: of `all` that's known, those that nothing says of
    /// what's there now, as `names` calls it.
    fn lost(&self, at: usize, names: &Names, all: &[Formula]) -> Vec<String> {
        const ROOM: usize = 3;
        let Some(over) = &self.invalidated[at].over else {
            return Vec::new();
        };
        // What was where before it: each change since is undone, the last
        // first. What a loop changed isn't known before it.
        let (mut cur, mut objs) = (self.cur.clone(), self.objs.clone());
        for event in self.invalidated[at..].iter().rev() {
            let of = |p: &Place| p.within(&event.place) || event.place.within(p);
            cur.retain(|p, _| !of(p));
            objs.retain(|p, _| !of(p));
            if let Some(over) = &event.over {
                cur.extend(over.cur.iter().cloned());
                objs.extend(over.objs.iter().cloned());
            }
        }
        let (mut then, places) = self.names(&cur, &objs);
        then.keep_one_each(&[]);
        then.solve(all);
        let wrote_over = |p: &Place| {
            let (mut cur, mut objs) = (over.cur.iter(), over.objs.iter());
            cur.any(|(q, _)| q == p) || objs.any(|(q, _)| q == p)
        };
        let was = |v: &Var| places.get(v).is_some_and(wrote_over);
        let mut lost: Vec<String> = Vec::new();
        for f in all.iter().flat_map(Formula::parts) {
            let mut of = Vec::new();
            then.vars(f, &mut of);
            if of.iter().any(was)
                && f.text(names).is_none()
                && let Some(text) = f.text(&then)
                && text != "true"
                && text.len() <= 120
                && !lost.contains(&text)
            {
                lost.push(text);
                if lost.len() == ROOM {
                    break;
                }
            }
        }
        lost
    }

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

/// What a field or a method of the place named `name` is said of: `r`, of
/// `(*r)`, as `.` goes through references and boxes.
fn through(name: &str) -> &str {
    let mut name = name;
    while let Some(inner) = name.strip_prefix("(*").and_then(|n| n.strip_suffix(')')) {
        name = inner;
    }
    name
}

/// The variable that `v` is, a value of an integer or `bool` type, if it's
/// one.
fn scalar(v: &Val, kinds: &[Kind]) -> Option<Var> {
    match v {
        Val::Int(l) => l.as_var(),
        Val::Bool(f) => f.as_holds(kinds),
        _ => None,
    }
}

/// The number that `v` is, if it's known.
fn constant(v: Option<&Val>) -> Option<i128> {
    match v {
        Some(Val::Int(l)) => l.as_constant(),
        _ => None,
    }
}

/// What a value asked about is called, if it has no name.
const VALUE: &str = "the value";

/// What's said of a condition, written `said`, that's false of `value`
/// whenever the program gets to it.
fn never(value: Option<&Val>, said: &str) -> String {
    if said == "false" {
        return "this is never true, so the program must never get here, and what's known doesn't \
                show that it doesn't"
            .into();
    }
    let is = constant(value).map(|k| format!(": the value is {k}"));
    format!(
        "this is false whenever the program gets here{}",
        is.unwrap_or_default()
    )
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
