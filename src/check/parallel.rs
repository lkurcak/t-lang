//! Checking a package's bodies at once, on several threads (see
//! docs/119-parallel-bodies.md).
//!
//! What checking a body finds is the same whichever thread checks it, and
//! whatever else that thread checked before: each body is checked against
//! what the passes before the bodies left (*the base*), and what the bodies
//! before it in the order `body_groups` gives say that it reads, which is
//! sent to every thread as it's known (`Update`). That's the effects worked
//! out for the groups it calls, and what checking a measure's, a const's or
//! an opaque type's body learned: with whether a proof has failed, those
//! are the only things one body's checking reads of another's (lemma P1 of
//! the doc). The rest of what it finds is its own, by its nodes, its
//! closures or its symbol, and so are the ids of the nodes it makes up
//! (`Checker::own_body`).
//!
//! So the main thread goes through the bodies in that order, as checking
//! them one at a time would (*the replay*): it takes in what each thread
//! found of each body, in order, where order matters (warnings, notes,
//! failed proofs, and what waits for inferred effects), checks the special
//! groups' bodies itself, and works out each group's effects once its
//! bodies are in. Everything else each thread found, by key, it takes in at
//! the end (`absorb`). What it then has is what checking the bodies one at
//! a time would have left.
//!
//! A body that doesn't check stops the replay there, as it stops checking
//! one at a time, with what's said of it and of those before it taken in;
//! a failed proof doesn't (docs/121-errors-at-once.md). Only a body that
//! makes up more nodes than it has ids of its own for, whose ids would then
//! hang on the order, has the bodies checked one at a time from the base
//! instead. And a thread that panics checking a body is never given
//! another: the replay panics with it as soon as it's said.

use super::Checker;
use super::infer::Group;
use super::scope::FnId;
use crate::ast::{FnDecl, MethodOf, Program};
use crate::error::{Error, Span, Warning};
use crate::types::Type;
use std::collections::{BinaryHeap, HashMap};
use std::sync::{Arc, mpsc};

/// What `bodies_at_once` checks: the package's groups of `prog`'s
/// functions `all`, in order, with the inferred functions of each
/// (`solving`), and the function each is nested in, all the way out
/// (`roots`, as `infer::root`).
pub(super) struct Jobs<'a> {
    pub(super) prog: &'a Program,
    pub(super) all: &'a [(&'a FnDecl, Option<usize>, Option<MethodOf>)],
    pub(super) roots: &'a [usize],
    pub(super) groups: &'a [Group],
    pub(super) solving: &'a [Vec<FnId>],
}

/// How many bytes of bodies are worth a thread of their own: 30 to 200 ms
/// of checking (core's 230 KB take 0.9 s, t-fmt's 240 KB 6 s), several
/// times what making its copy of the checker, and taking in what it found,
/// take.
const BYTES_PER_THREAD: usize = 1 << 13;

/// The stack of each thread that checks bodies: more than the one a
/// program's main thread has on any system, which checked them all before,
/// as checking a body recurses into its expressions. Only reserved: what
/// isn't used costs nothing.
const STACK: usize = 64 << 20;

/// The most threads, unless `T_LANG_THREADS` says: beyond, the bodies in
/// a group that take longest decide how long it takes.
const MOST_THREADS: usize = 16;

/// How many threads to check bodies of `bytes` bytes in all on: as many as
/// the machine has, up to `MOST_THREADS`, or `T_LANG_THREADS`, and no more
/// than are worth it.
fn threads(bytes: usize) -> usize {
    static MOST: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let most = *MOST.get_or_init(|| {
        let given = std::env::var("T_LANG_THREADS").ok();
        match given.and_then(|n| n.trim().parse::<usize>().ok()) {
            Some(n) => n.max(1),
            None => std::thread::available_parallelism()
                .map_or(1, std::num::NonZeroUsize::get)
                .min(MOST_THREADS),
        }
    });
    most.min(bytes / BYTES_PER_THREAD)
}

#[cfg(test)]
thread_local! {
    /// How many times checking bodies at once on this thread found one
    /// that didn't check, and checked them one at a time instead.
    static FELL_BACK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What checking one body on a thread found that order matters to, or
/// that the replay needs before the group it's in is solved.
struct Done {
    /// The function, by index in `Program::all_fns`.
    index: usize,
    /// The thread that checked it.
    worker: usize,
    result: Result<(), Error>,
    /// Whether it made up more nodes than it has ids of its own for, whose
    /// ids would hang on the order.
    minted: bool,
    warnings: Vec<Warning>,
    notes: Vec<super::info::Note>,
    proof_errors: Vec<Error>,
    /// Of `warnings`, by index, those said only if no proof failed before
    /// the body in the order (`Checker::unless_failed`).
    unless_failed: Vec<usize>,
    /// Why each operator it has could not be proved total, which an error
    /// about its effects says, made once its group's are worked out.
    proof_failures: HashMap<Span, super::refine::ProofFailure>,
    deferred: Vec<super::effects::Deferred>,
    infer_sites: Vec<(usize, Vec<super::effects::Site>)>,
    hole_sites: Vec<super::effects::Site>,
    descents: Vec<super::ends::Descent>,
    typed_only: Vec<usize>,
    untyped: Vec<usize>,
}

/// What a thread panicked with, which the replay panics with.
type Panic = Box<dyn std::any::Any + Send>;

/// What a thread is to do next.
enum Job {
    /// Check the body of function `.0`.
    Body(usize),
    /// Learn what a body before them in the order said.
    Update(Arc<Update>),
    /// Go on from this copy of the base instead, having learned these
    /// updates: a body that didn't check stopped halfway, and left the
    /// checker as it was then, which checking another would start from.
    Afresh(Box<Checker>, Vec<Arc<Update>>),
}

/// What the bodies before a body in the order say that its checking reads
/// (lemma P1 of docs/119-parallel-bodies.md).
enum Update {
    /// A group's effects, worked out: each function's, by index, what the
    /// inferring has of it, and why each has each of them, which an error
    /// in a caller says.
    Solved {
        effects: Vec<(usize, Type)>,
        inferred: Vec<(String, Type)>,
        witnesses: Vec<((String, Type), super::infer::Witness)>,
    },
    /// What checking a const's body learned: its value, as the logic
    /// knows it.
    Known {
        const_values: Vec<(String, super::refine::Known)>,
    },
    /// Check the bodies of functions `.0` too, a group with a measure,
    /// whose body is in the logic, with what's known of its nodes, or with
    /// a function that returns an opaque type, what that type stands for,
    /// and the closures that has in it, read wherever one of its values is
    /// borrow checked: each thread works them out as the replay did.
    Check(Vec<usize>),
}

/// How checking a package's bodies at once ended (`Checker::replay`).
enum Replayed {
    /// They all checked.
    Checked,
    /// The first in the order that doesn't check gave this error, or its
    /// group's effects couldn't be worked out: what's said of it, and of
    /// those before it, is taken in.
    Failed(Error),
    /// A body took ids from the counter, which hang on the order: they're
    /// to be checked one at a time.
    Again,
}

impl Checker {
    /// Checks the bodies of `jobs` at once, on as many threads as they're
    /// worth, as far as checking them one at a time in order would go. If
    /// they all check, it leaves what that would have, but for the effects
    /// of the last groups, if they wait (`solve_group`). If one doesn't, it
    /// gives its error, having taken in what's said of it and of the
    /// bodies before it, as that would have: their warnings, notes and
    /// failed proofs. Not what's kept of them by key, for lowering, which
    /// a program that doesn't check never is. `None` if they're worth one
    /// thread, or a body took ids from the counter: then it leaves things
    /// as they were, for them to be checked one at a time.
    pub(super) fn bodies_at_once(&mut self, jobs: &Jobs) -> Option<Result<(), Error>> {
        // What's only typed takes a tenth of the time or less.
        let bytes: usize = (jobs.groups.iter())
            .flat_map(|g| &g.members)
            .map(|&i| {
                let f = jobs.all[i].0;
                let bytes = f.body.span.end - f.body.span.start;
                match self.typing_libraries && self.only_typed(f, FnId(i)) {
                    true => bytes / 16,
                    false => bytes,
                }
            })
            .sum();
        let (threads, reversed) = match self.bodies {
            Some(super::Bodies::InOrder) => return None,
            Some(super::Bodies::AtOnce(n)) => (n, false),
            Some(super::Bodies::Reversed) => (1, true),
            None => (threads(bytes), false),
        };
        if threads < 2 && !reversed {
            return None;
        }
        // What the bodies only add to, which their checking never reads:
        // the threads' copies start without it, and each adds its own.
        let mut outputs = Outputs::take(self);
        let base = self.clone();
        let done = std::thread::scope(|s| {
            let (tx, rx) = mpsc::channel::<Result<Done, Panic>>();
            let mut workers = Vec::with_capacity(threads);
            let mut handles = Vec::with_capacity(threads);
            for w in 0..threads {
                let (job_tx, job_rx) = mpsc::channel::<Job>();
                let cx = base.clone();
                let tx = tx.clone();
                let thread = std::thread::Builder::new().stack_size(STACK);
                let work = move || cx.work(jobs, w, &job_rx, &tx);
                handles.push(thread.spawn_scoped(s, work).expect("a thread to check on"));
                workers.push(job_tx);
            }
            drop(tx);
            let replayed = self.replay(jobs, &base, &workers, &rx, reversed);
            // Each thread stops once it's done what it was given.
            drop(workers);
            let mut panicked = None;
            let mut copies = Vec::with_capacity(threads);
            for h in handles {
                match h.join() {
                    Ok((cx, done)) => copies.push((cx, done)),
                    Err(p) => panicked = Some(p),
                }
            }
            if let Some(p) = panicked {
                std::panic::resume_unwind(p);
            }
            match replayed {
                Ok(Replayed::Checked) => Some(Ok(copies)),
                Ok(Replayed::Failed(e)) => Some(Err(e)),
                Ok(Replayed::Again) => None,
                Err(p) => std::panic::resume_unwind(p),
            }
        });
        match done {
            Some(Ok(copies)) => {
                outputs.put(self);
                for (cx, done) in copies {
                    self.absorb(cx, &done, jobs);
                }
                Some(Ok(()))
            }
            Some(Err(e)) => {
                outputs.put(self);
                Some(Err(e))
            }
            None => {
                *self = base;
                outputs.put(self);
                #[cfg(test)]
                FELL_BACK.set(FELL_BACK.get() + 1);
                None
            }
        }
    }

    /// Goes through the bodies of `jobs` in order, as checking them one at
    /// a time would, with threads `workers` checking those that aren't
    /// special as soon as what they need is known, first in order first,
    /// or last first if `reversed` (for the tests: what a thread checks
    /// can't depend on what it checked before), and saying so on `done`.
    /// It stops at the first that doesn't check, as one at a time would,
    /// with what's in order of it taken in, or that took ids past its own,
    /// which leaves nothing of use. Or it gives what a thread panicked
    /// with, as soon as it's said. A thread whose body didn't check goes on
    /// from `base` again.
    fn replay(
        &mut self,
        jobs: &Jobs,
        base: &Checker,
        workers: &[mpsc::Sender<Job>],
        done: &mpsc::Receiver<Result<Done, Panic>>,
        reversed: bool,
    ) -> Result<Replayed, Panic> {
        let groups = jobs.groups;
        // From where in the order each group can be checked: once what it
        // calls is solved, and every special group before it is done.
        let mut ready_at = Vec::with_capacity(groups.len());
        let mut after_special = 0;
        for (k, g) in groups.iter().enumerate() {
            let calls = g.callees.iter().map(|&c| c + 1).max().unwrap_or(0);
            ready_at.push(calls.max(after_special));
            if g.special {
                after_special = k + 1;
            }
        }
        let mut waiting: Vec<usize> = (0..groups.len()).filter(|&k| !groups[k].special).collect();
        waiting.sort_by_key(|&k| std::cmp::Reverse(ready_at[k]));
        // Where each body is in the order, by its function.
        let place: HashMap<usize, (usize, usize)> = (groups.iter().enumerate())
            .flat_map(|(k, g)| g.members.iter().enumerate().map(move |(m, &i)| (i, (k, m))))
            .collect();
        // The bodies ready to check, first in order first.
        let mut ready: BinaryHeap<(std::cmp::Reverse<(usize, usize)>, usize)> = BinaryHeap::new();
        let mut idle: Vec<usize> = (0..workers.len()).rev().collect();
        let mut found: HashMap<usize, Done> = HashMap::new();
        // Where the first body found not to check is: what's after it is
        // never taken in, so not checked.
        let mut first_error: Option<(usize, usize)> = None;
        // Every update sent, for a thread that goes on afresh.
        let mut sent: Vec<Arc<Update>> = Vec::new();
        let send_all = |sent: &mut Vec<Arc<Update>>, u: Update| {
            let u = Arc::new(u);
            for w in workers {
                // A thread that's gone has panicked, which `done` says.
                let _ = w.send(Job::Update(Arc::clone(&u)));
            }
            sent.push(u);
        };
        let (mut at, mut member) = (0, 0);
        while at < groups.len() {
            while let Some(&k) = waiting.last()
                && ready_at[k] <= at
            {
                waiting.pop();
                for (m, &i) in groups[k].members.iter().enumerate() {
                    let at = match reversed {
                        true => (usize::MAX - k, usize::MAX - m),
                        false => (k, m),
                    };
                    ready.push((std::cmp::Reverse(at), i));
                }
            }
            while !idle.is_empty()
                && let Some((_, i)) = ready.pop()
            {
                if first_error.is_some_and(|e| place[&i] > e) {
                    continue;
                }
                let w = idle.pop().expect("one idle");
                let _ = workers[w].send(Job::Body(i));
            }
            let g = &groups[at];
            if g.special {
                for &i in &g.members {
                    let marks = Marks::of(self);
                    let result = self.own_body(jobs.prog, jobs.all[i], i);
                    // The threads check it again: ids past its own would
                    // be others there.
                    if self.next_id != marks.next_id {
                        return Ok(Replayed::Again);
                    }
                    if let Err(e) = result {
                        return Ok(Replayed::Failed(e));
                    }
                }
                send_all(&mut sent, self.known(g, jobs));
            } else {
                while let Some(&i) = g.members.get(member) {
                    let Some(mut d) = found.remove(&i) else {
                        break;
                    };
                    if d.minted {
                        return Ok(Replayed::Again);
                    }
                    // A failed proof is an error, but checking goes on,
                    // with what's after it in the order knowing: what
                    // that changes is what `take_in` drops.
                    let result = std::mem::replace(&mut d.result, Ok(()));
                    self.take_in(d);
                    if let Err(e) = result {
                        return Ok(Replayed::Failed(e));
                    }
                    member += 1;
                }
                if member < g.members.len() {
                    // Wait for a thread to be done with a body. One that
                    // panicked is gone, and a body given to it would never
                    // be checked, so its panic is said now (retrospective
                    // 26: the replay waited for one, for ever).
                    let d = match done.recv() {
                        Ok(Ok(d)) => d,
                        Ok(Err(p)) => return Err(p),
                        Err(_) => unreachable!(
                            "a thread stops only when told to, or panicking, which it says"
                        ),
                    };
                    if d.result.is_err() {
                        let at = place[&d.index];
                        first_error = Some(first_error.map_or(at, |e| e.min(at)));
                        let fresh = Box::new(base.clone());
                        let _ = workers[d.worker].send(Job::Afresh(fresh, sent.clone()));
                    }
                    idle.push(d.worker);
                    found.insert(d.index, d);
                    continue;
                }
            }
            match self.solve_group(jobs.solving[at].clone(), false) {
                Ok(solved) if !solved.is_empty() => {
                    send_all(&mut sent, self.solved_update(&solved));
                }
                Ok(_) => {}
                Err(e) => return Ok(Replayed::Failed(e)),
            }
            at += 1;
            member = 0;
        }
        Ok(Replayed::Checked)
    }

    /// Checks the bodies `jobs` says as they come, as thread `me`, saying
    /// what each found on `done`; then gives back what's left of the copy
    /// it checked them in, with the bodies it checked since it was last
    /// told to go on afresh. What's kept of those before is gone, but a
    /// thread is only told to when one of its bodies doesn't check, and
    /// then the program doesn't, and nothing's kept of what threads found.
    /// If it panics, checking a body or learning what's before it, it says
    /// so on `done` and stops: its copy is left halfway.
    fn work(
        mut self,
        jobs: &Jobs,
        me: usize,
        todo: &mpsc::Receiver<Job>,
        done: &mpsc::Sender<Result<Done, Panic>>,
    ) -> (Checker, Vec<usize>) {
        let mut checked = Vec::new();
        while let Ok(job) = todo.recv() {
            let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match job {
                Job::Update(u) => {
                    self.learn(jobs, &u);
                    None
                }
                Job::Afresh(base, learned) => {
                    self = *base;
                    for u in &learned {
                        self.learn(jobs, u);
                    }
                    checked.clear();
                    None
                }
                Job::Body(i) => Some(self.check_alone(jobs, i, me)),
            }));
            match found {
                Ok(None) => {}
                Ok(Some(d)) => {
                    checked.push(d.index);
                    if done.send(Ok(d)).is_err() {
                        break;
                    }
                }
                Err(p) => {
                    let _ = done.send(Err(p));
                    break;
                }
            }
        }
        (self, checked)
    }

    /// Checks the body of function `i` of `jobs`, as thread `me`: what it
    /// found that order matters to is taken out, for the replay.
    fn check_alone(&mut self, jobs: &Jobs, i: usize, me: usize) -> Done {
        let marks = Marks::of(self);
        // Each is at an operator of the body's, where no other body's
        // checking looks.
        let kept = std::mem::take(&mut self.proof_failures);
        let result = self.own_body(jobs.prog, jobs.all[i], i);
        let proof_failures = std::mem::replace(&mut self.proof_failures, kept);
        let unless_failed = (self
            .unless_failed
            .split_off(marks.unless_failed)
            .into_iter())
        .map(|w| w - marks.warnings)
        .collect();
        let infer_sites = (i..jobs.all.len())
            .filter(|&j| jobs.roots[j] == i)
            .filter_map(|j| Some((j, self.infer_sites.remove(&j)?)))
            .collect();
        Done {
            index: i,
            worker: me,
            result,
            minted: self.next_id != marks.next_id,
            warnings: self.warnings.split_off(marks.warnings),
            notes: self.info.own_notes.split_off(marks.notes),
            proof_errors: self.proof_errors.split_off(marks.proof_errors),
            unless_failed,
            proof_failures,
            deferred: self.deferred.split_off(marks.deferred),
            infer_sites,
            hole_sites: self.hole_sites.split_off(marks.hole_sites),
            descents: self.descents.split_off(marks.descents),
            typed_only: self.typed_only.split_off(marks.typed_only),
            untyped: self.untyped.split_off(marks.untyped),
        }
    }

    /// Takes in what a thread found of one body that order matters to,
    /// after what the bodies before it found: but for what it says only if
    /// no proof failed before it, if one did.
    fn take_in(&mut self, d: Done) {
        let failed = !self.proof_errors.is_empty();
        let mut unless_failed = d.unless_failed.into_iter().peekable();
        for (k, w) in d.warnings.into_iter().enumerate() {
            if unless_failed.next_if_eq(&k).is_some() && failed {
                continue;
            }
            self.warnings.push(w);
        }
        self.info.own_notes.extend(d.notes);
        self.proof_errors.extend(d.proof_errors);
        self.proof_failures.extend(d.proof_failures);
        self.deferred.extend(d.deferred);
        self.infer_sites.extend(d.infer_sites);
        self.hole_sites.extend(d.hole_sites);
        self.descents.extend(d.descents);
        self.typed_only.extend(d.typed_only);
        self.untyped.extend(d.untyped);
    }

    /// What checking special group `g` learned that the bodies after it
    /// read: a const's value, as the logic knows it; or, of a measure,
    /// whose body is in the logic, with what's known of its nodes, or of a
    /// function that returns an opaque type, the group itself, for each
    /// thread to check as the replay did. Those are small, and few.
    fn known(&self, g: &Group, jobs: &Jobs) -> Update {
        let checked = |i: usize| jobs.all[i].0.measure.is_some() || self.returns_opaque(FnId(i));
        match g.members.iter().any(|&i| checked(i)) {
            true => Update::Check(g.members.clone()),
            false => Update::Known {
                const_values: (g.members.iter())
                    .map(|&i| &self.fns[i].symbol)
                    .filter_map(|s| Some((s.clone(), *self.const_values.get(s)?)))
                    .collect(),
            },
        }
    }

    /// What `solve_group` worked out of the functions `solved`, by symbol.
    fn solved_update(&self, solved: &[String]) -> Update {
        let of: std::collections::HashSet<&String> = solved.iter().collect();
        let witnesses = (self.witnesses.iter())
            .filter(|((s, _), _)| of.contains(s))
            .map(|(k, w)| (k.clone(), w.clone()))
            .collect();
        let effects = (solved.iter())
            .filter_map(|s| {
                let i = *self.fn_index.get(s)?;
                let Type::Fn(sig) = &self.fns[i].scheme.ty else {
                    return None;
                };
                Some((i, (*sig.effects).clone()))
            })
            .collect();
        let inferred = (solved.iter())
            .filter_map(|s| Some((s.clone(), self.inferred.get(s)?.clone())))
            .collect();
        Update::Solved {
            effects,
            inferred,
            witnesses,
        }
    }

    /// Learns what an update says, as a thread checking bodies.
    fn learn(&mut self, jobs: &Jobs, u: &Update) {
        match u {
            Update::Solved {
                effects,
                inferred,
                witnesses,
            } => {
                for (i, t) in effects {
                    let f = std::sync::Arc::make_mut(&mut self.fns[*i]);
                    if let Type::Fn(sig) = &mut f.scheme.ty {
                        *sig.effects = t.clone();
                    }
                }
                self.inferred.extend(inferred.iter().cloned());
                self.witnesses.extend(witnesses.iter().cloned());
            }
            Update::Known { const_values } => {
                self.const_values.extend(const_values.iter().cloned());
            }
            Update::Check(members) => {
                for &i in members {
                    // What order matters to the replay has, of its own.
                    let marks = Marks::of(self);
                    let _ = self.own_body(jobs.prog, jobs.all[i], i);
                    for j in (i..jobs.all.len()).filter(|&j| jobs.roots[j] == i) {
                        self.infer_sites.remove(&j);
                    }
                    self.warnings.truncate(marks.warnings);
                    self.info.own_notes.truncate(marks.notes);
                    self.proof_errors.truncate(marks.proof_errors);
                    self.unless_failed.truncate(marks.unless_failed);
                    self.deferred.truncate(marks.deferred);
                    self.hole_sites.truncate(marks.hole_sites);
                    self.descents.truncate(marks.descents);
                    self.typed_only.truncate(marks.typed_only);
                    self.untyped.truncate(marks.untyped);
                }
            }
        }
    }

    /// Takes in what thread copy `cx` found of the bodies `checked` that
    /// isn't in order: what's kept by node, by closure or by symbol.
    fn absorb(&mut self, cx: Checker, checked: &[usize], jobs: &Jobs) {
        fn map<K: std::hash::Hash + Eq, V, S: std::hash::BuildHasher>(
            into: &mut HashMap<K, V, S>,
            from: HashMap<K, V, S>,
        ) {
            for (k, v) in from {
                into.entry(k).or_insert(v);
            }
        }
        let Checker {
            info,
            mir,
            instance_at,
            fn_params,
            refined_params,
            refined_lets,
            lambda_params,
            pred_names,
            pred_measures,
            pred_fields,
            closure_why,
            copied,
            alias_preds,
            pred_fixed,
            written_calls,
            proj_traits,
            compares,
            equalities,
            opaque_at,
            traits,
            adts,
            mut uses,
            modules,
            ..
        } = cx;
        map(self.mir.get_mut(), mir.into_inner());
        map(&mut self.instance_at, instance_at);
        map(&mut self.fn_params, fn_params);
        self.refined_params.extend(refined_params);
        map(&mut self.refined_lets, refined_lets);
        self.lambda_params.extend(lambda_params);
        map(&mut self.pred_names, pred_names);
        map(&mut self.pred_measures, pred_measures);
        map(&mut self.pred_fields, pred_fields);
        map(&mut self.closure_why, closure_why);
        map(&mut self.copied, copied);
        map(&mut self.alias_preds, alias_preds);
        map(&mut self.pred_fixed, pred_fixed);
        map(self.written_calls.get_mut(), written_calls.into_inner());
        map(self.proj_traits.get_mut(), proj_traits.into_inner());
        map(&mut self.compares, compares);
        map(&mut self.equalities, equalities);
        map(&mut self.opaque_at, opaque_at);
        map(&mut self.traits.closures, traits.closures);
        // A closure's type, which its body adds.
        let new: Vec<_> = (adts.iter())
            .filter(|(s, _)| !self.adts.contains_key(*s))
            .map(|(s, d)| (s.clone(), d.clone()))
            .collect();
        if !new.is_empty() {
            self.adts.extend(new);
        }
        map(&mut self.adts.proj.closures, adts.proj.closures);
        for &i in checked {
            for j in (i..jobs.all.len()).filter(|&j| jobs.roots[j] == i) {
                self.uses[j] = std::mem::take(&mut uses[j]);
            }
        }
        for (mine, theirs) in self.modules.imports.iter().zip(&modules.imports) {
            if theirs.used.get() {
                mine.used.set(true);
            }
        }
        let super::info::Info {
            proved,
            written,
            literals,
            instances,
            ord_calls,
            symbols,
            consts,
            coercions,
            methods,
            captures,
            calls,
            opaques,
            pred_consts,
            pred_bounds,
            unless,
            guards,
            measures,
            ..
        } = info;
        let own = &mut self.info;
        let m = &mut own.measures;
        map(&mut m.calls, measures.calls);
        map(&mut m.ways, measures.ways);
        map(&mut m.reach, measures.reach);
        m.behind_mut.extend(measures.behind_mut);
        m.values.extend(measures.values);
        map(&mut m.recv, measures.recv);
        own.proved.extend(proved);
        map(&mut own.written, written);
        map(&mut own.literals, literals);
        map(&mut own.instances, instances);
        own.ord_calls.extend(ord_calls);
        map(&mut own.symbols, symbols);
        map(&mut own.consts, consts);
        map(&mut own.coercions, coercions);
        map(&mut own.methods, methods);
        map(&mut own.captures, captures);
        map(&mut own.calls, calls);
        map(&mut own.opaques, opaques);
        map(&mut own.pred_consts, pred_consts);
        map(&mut own.pred_bounds, pred_bounds);
        map(&mut own.unless, unless);
        map(&mut own.guards, guards);
    }
}

/// Where a thread's lists of what order matters to are, before a body.
struct Marks {
    warnings: usize,
    notes: usize,
    proof_errors: usize,
    unless_failed: usize,
    deferred: usize,
    hole_sites: usize,
    descents: usize,
    typed_only: usize,
    untyped: usize,
    next_id: u32,
}

impl Marks {
    fn of(cx: &Checker) -> Marks {
        Marks {
            warnings: cx.warnings.len(),
            notes: cx.info.own_notes.len(),
            proof_errors: cx.proof_errors.len(),
            unless_failed: cx.unless_failed.len(),
            deferred: cx.deferred.len(),
            hole_sites: cx.hole_sites.len(),
            descents: cx.descents.len(),
            typed_only: cx.typed_only.len(),
            untyped: cx.untyped.len(),
            next_id: cx.next_id,
        }
    }
}

/// What the bodies only add to, which their checking never reads: the
/// MIR, where each use of something generic is, and what `Info` keeps of
/// each node for later.
struct Outputs {
    mir: HashMap<crate::mir::Key, Arc<crate::mir::Body>>,
    instance_at: HashMap<crate::ast::NodeId, crate::error::Span>,
    info: super::info::Info,
}

impl Outputs {
    /// Takes them out of `cx`, which is left with none.
    fn take(cx: &mut Checker) -> Outputs {
        let i = &mut cx.info;
        let info = super::info::Info {
            proved: std::mem::take(&mut i.proved),
            literals: std::mem::take(&mut i.literals),
            instances: std::mem::take(&mut i.instances),
            ord_calls: std::mem::take(&mut i.ord_calls),
            symbols: std::mem::take(&mut i.symbols),
            consts: std::mem::take(&mut i.consts),
            coercions: std::mem::take(&mut i.coercions),
            methods: std::mem::take(&mut i.methods),
            captures: std::mem::take(&mut i.captures),
            calls: std::mem::take(&mut i.calls),
            opaques: std::mem::take(&mut i.opaques),
            unless: std::mem::take(&mut i.unless),
            ..Default::default()
        };
        Outputs {
            mir: std::mem::take(cx.mir.get_mut()),
            instance_at: std::mem::take(&mut cx.instance_at),
            info,
        }
    }

    /// Puts them back into `cx`, with what's been added to it since.
    fn put(&mut self, cx: &mut Checker) {
        fn back<K: std::hash::Hash + Eq, V>(into: &mut HashMap<K, V>, kept: &mut HashMap<K, V>) {
            let added = std::mem::replace(into, std::mem::take(kept));
            into.extend(added);
        }
        fn back_set<K: std::hash::Hash + Eq>(
            into: &mut std::collections::HashSet<K>,
            kept: &mut std::collections::HashSet<K>,
        ) {
            let added = std::mem::replace(into, std::mem::take(kept));
            into.extend(added);
        }
        back(cx.mir.get_mut(), &mut self.mir);
        back(&mut cx.instance_at, &mut self.instance_at);
        let (i, k) = (&mut cx.info, &mut self.info);
        back_set(&mut i.proved, &mut k.proved);
        back(&mut i.literals, &mut k.literals);
        back(&mut i.instances, &mut k.instances);
        back_set(&mut i.ord_calls, &mut k.ord_calls);
        back(&mut i.symbols, &mut k.symbols);
        back(&mut i.consts, &mut k.consts);
        back(&mut i.coercions, &mut k.coercions);
        back(&mut i.methods, &mut k.methods);
        back(&mut i.captures, &mut k.captures);
        back(&mut i.calls, &mut k.calls);
        back(&mut i.opaques, &mut k.opaques);
        back(&mut i.unless, &mut k.unless);
    }
}

#[cfg(test)]
mod tests {
    use super::super::info::Info;
    use super::super::{BODIES, Bodies, GRAPHS, Libraries, MINTS, PANICS, RETRIED, check_against};
    use super::FELL_BACK;
    use crate::size::LOWERED;
    use std::collections::{HashMap, HashSet};
    use std::fmt::Debug;
    use std::hash::Hash;
    use std::path::Path;

    /// The ways bodies are checked that are compared with checking them
    /// one at a time, in order.
    const AT_ONCE: [Bodies; 2] = [Bodies::AtOnce(3), Bodies::Reversed];

    /// `f`, on a thread of its own, on which bodies are checked `way`; and
    /// whether checking them at once fell back to one at a time.
    fn checking<T: Send>(way: Bodies, f: impl FnOnce() -> T + Send) -> (T, bool) {
        std::thread::scope(|s| {
            s.spawn(|| {
                BODIES.set(Some(way));
                let found = f();
                (found, FELL_BACK.get() > 0)
            })
            .join()
            .unwrap()
        })
    }

    /// What checking `fn main() {}` against `libraries` finds (all of it,
    /// in `full` or as `t check` does), with what the checker keeps of them
    /// (`library_part`), as text, the same for the same whatever order the
    /// maps in it keep.
    fn empty_program(libraries: &Libraries, full: bool) -> String {
        let read = &crate::no_files;
        let (_, prog) = crate::load::load_for(
            Path::new("main.t"),
            "fn main() {}",
            read,
            crate::Target::Hosted,
        );
        let mut prog = prog.unwrap();
        let mut warnings = Vec::new();
        // And what the checker keeps of them that isn't in `Info`.
        let kept = match full {
            true => libraries.full(),
            false => libraries.typed(),
        };
        let kept = {
            let cx = kept.lock().unwrap();
            cx.library_part(&cx).join("\n")
        };
        let bodies = match full {
            true => super::super::LibraryBodies::All,
            false => super::super::LibraryBodies::Typed,
        };
        let (info, result) = check_against(libraries, &mut prog, &mut warnings, bodies);
        let result = result.map_err(|e| e.message);
        format!(
            "{kept}\n{}",
            canonical(&format!("{:#?}", (info, warnings, result)))
        )
    }

    /// The libraries check the same whichever way their bodies are: all
    /// that checking `fn main() {}` against them finds, which is all of
    /// what checking them left that a program's checking gives on, in
    /// full and as `t check` checks them.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "checking is the same everywhere, and this takes a while"
    )]
    fn libraries_check_the_same_every_way() {
        let found: Vec<(Bodies, [String; 2])> = std::thread::scope(|s| {
            let handles: Vec<_> = (std::iter::once(Bodies::InOrder).chain(AT_ONCE))
                .map(|way| {
                    s.spawn(move || {
                        let found = [false, true].map(|full| {
                            let libraries = || empty_program(&Libraries::read(!full), full);
                            let (found, fell_back) = checking(way, libraries);
                            assert!(!fell_back, "{way:?}, full {full}: fell back");
                            found
                        });
                        (way, found)
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let (_, in_order) = &found[0];
        for (way, at_once) in &found[1..] {
            for (full, (a, b)) in [false, true].iter().zip(in_order.iter().zip(at_once)) {
                assert!(a == b, "{way:?}, full {full}: {}", first_difference(a, b));
            }
        }
    }

    /// Every program of the tests checks the same whichever way its bodies
    /// are: the same errors and warnings, in the same order, and all else
    /// it finds of its own. Of one that doesn't check, all that's said, to
    /// the editor's notes; what's kept by key, which nothing reads of it,
    /// checking at once keeps less of, and nothing else. And `check_typed`
    /// finds the same errors and warnings as `check_lowered` does, but for a
    /// type too big that only lowering finds (`size::LOWERED`), with its bodies
    /// checked at once too. Each program's bodies are checked at once one
    /// of the ways, by turns, and never one at a time instead. And as it's
    /// checked that way, the checks against polymorphic recursion find what
    /// they find of the whole graph, of which they go through only the part
    /// the program's uses reach, with the libraries' kept: whose uses are
    /// those of the libraries in it (`check::GRAPHS`).
    ///
    /// Of the programs at every other place in the order of their names,
    /// from the first, as `programs_check_the_same_every_way_odd` is of the
    /// rest: CI gives each a job, and the two in one took 4.1 to 4.3
    /// minutes, about as long as Windows's (21 Dec 2026).
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "checking is the same everywhere, and this takes a while"
    )]
    fn programs_check_the_same_every_way_even() {
        programs_check_the_same_every_way(0);
    }

    /// `programs_check_the_same_every_way_even`, of the other programs.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "checking is the same everywhere, and this takes a while"
    )]
    fn programs_check_the_same_every_way_odd() {
        programs_check_the_same_every_way(1);
    }

    /// The programs at every other place in the order of their names,
    /// from `first`, check the same whichever way their bodies are: each
    /// checked at once the way its place in the whole order says.
    fn programs_check_the_same_every_way(first: usize) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/t");
        let mut paths: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "t"))
            .collect();
        paths.sort();
        // Each with its place in the whole order.
        let paths: Vec<(usize, _)> = paths
            .into_iter()
            .enumerate()
            .skip(first)
            .step_by(2)
            .collect();
        let (base, _) = checking(Bodies::InOrder, || crate::check_source("fn main() {}"));
        let shown = |c: &crate::Checked| {
            let mut out = crate::error::Warning::render_all_in(&c.warnings, &c.sources);
            if let Err(e) = &c.result {
                out.push(e.render_in(&c.sources));
            }
            out
        };
        // Of the proofs a walk with guesses didn't try, as one before it
        // failed them (`Guesses::failed`), how many were tried, one at a
        // time, and how many of those were proved: none should be.
        let tried = std::sync::atomic::AtomicUsize::new(0);
        let proved = std::sync::atomic::AtomicUsize::new(0);
        let graphs = std::sync::Mutex::new(Vec::new());
        let compared = std::sync::atomic::AtomicUsize::new(0);
        let check = |path: &Path, way: Bodies, full: bool| {
            let src = std::fs::read_to_string(path).unwrap();
            let read = &crate::load::read_file;
            checking(way, || {
                RETRIED.set(Some((0, 0)));
                GRAPHS.set((!full).then(|| (0, Vec::new())));
                let checked = match full {
                    true => crate::check_files(path, &src, read),
                    false => crate::check_only_files(path, &src, read),
                };
                let (t, p) = RETRIED.get().unwrap_or_default();
                tried.fetch_add(t, std::sync::atomic::Ordering::Relaxed);
                proved.fetch_add(p, std::sync::atomic::Ordering::Relaxed);
                let name = path.file_name().unwrap().to_string_lossy();
                let (n, differences) = GRAPHS.take().unwrap_or_default();
                compared.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
                let mut graphs = graphs.lock().unwrap();
                graphs.extend(differences.into_iter().map(|d| format!("{name}: {d}")));
                checked
            })
        };
        let next = std::sync::atomic::AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let failures: Vec<String> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    s.spawn(|| {
                        let mut failures = Vec::new();
                        loop {
                            let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some((i, path)) = paths.get(k) else {
                                return failures;
                            };
                            let name = path.file_name().unwrap().to_string_lossy();
                            let way = AT_ONCE[i % AT_ONCE.len()];
                            let (full, _) = check(path, Bodies::InOrder, true);
                            let (keyed, ordered) = own(&full.info, &base.info);
                            let mut in_order = shown(&full);
                            in_order.extend(ordered);
                            let (at_once, fell_back) = check(path, way, true);
                            let (found_keyed, ordered) = own(&at_once.info, &base.info);
                            let mut found = shown(&at_once);
                            found.extend(ordered);
                            if full.result.is_ok() {
                                found.extend(found_keyed);
                                in_order.extend(keyed);
                            } else {
                                let keyed: HashSet<&String> = keyed.iter().collect();
                                let more = found_keyed.iter().find(|k| !keyed.contains(k));
                                if let Some(more) = more {
                                    failures.push(format!(
                                        "{name}, {way:?}: keeps what one at a time doesn't: {more}"
                                    ));
                                }
                            }
                            if found != in_order {
                                let (a, b) = (in_order.join("\n"), found.join("\n"));
                                failures
                                    .push(format!("{name}, {way:?}: {}", first_difference(&a, &b)));
                            }
                            // Which it does only for a body that takes ids
                            // from the counter, which no test's does.
                            let (typed, typed_fell_back) = check(path, way, false);
                            if fell_back || typed_fell_back {
                                failures.push(format!("{name}, {way:?}: fell back"));
                            }
                            // A type too big for memory at a copy's
                            // types, which lowering alone finds (lemma A7
                            // of docs/22-arrays.md), `t check` doesn't.
                            let lowering = (full.result.as_ref().err())
                                .is_some_and(|e| e.render_in(&full.sources).contains(LOWERED));
                            let (mut full, typed) = (shown(&full), shown(&typed));
                            if lowering && typed.len() + 1 == full.len() {
                                full.pop();
                            }
                            if typed != full {
                                failures.push(format!(
                                    "{name}:\n--- check:\n{}\n--- check_typed, {way:?}:\n{}",
                                    full.join("\n"),
                                    typed.join("\n")
                                ));
                            }
                        }
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        });
        assert!(failures.is_empty(), "{}", failures.join("\n\n"));
        let graphs = graphs.into_inner().unwrap();
        assert!(graphs.is_empty(), "{}", graphs.join("\n"));
        // Both graphs of each package of each program, but of one that
        // doesn't get as far.
        let compared = compared.into_inner();
        assert!(
            compared > paths.len(),
            "the graphs were compared {compared} times"
        );
        let (tried, proved) = (tried.into_inner(), proved.into_inner());
        assert!(
            proved == 0,
            "{proved} of {tried} proofs not tried again were proved"
        );
        // 43 of the two halves at 0.145.0, of the bodies checked one at a
        // time, as one that checks them at once does on threads that don't
        // try them, and 44 at 0.148.0. How many are in each half is chance,
        // 21 and 22 then and 34 and 10 now: a new program puts all those
        // after it by name in the other.
        assert!(tried > 0, "no proof that wasn't tried again was looked at");
    }

    /// A thread that panics checking a body is never given another, which
    /// it would never check while the replay waited for it: its panic is
    /// said. `slow`, first in the order, takes longest, and `quick` panics
    /// as it's checked, on the other thread; `a` and `b`, which call
    /// `slow`, are given out once it's checked, one to each thread, the one
    /// that panicked too (retrospective 26: it waited for ever).
    #[test]
    fn a_thread_that_panics_is_given_nothing_more() {
        let lets: String = (0..150)
            .map(|i| format!("    let _a{i} = x % 1000 + {i};\n"))
            .collect();
        let source = format!(
            "fn slow(x: u64) -> u64 {{\n{lets}    x\n}}\n\n\
             fn a(x: u64) -> u64 {{ slow(x) % 7 }}\n\n\
             fn b(x: u64) -> u64 {{ slow(x) % 9 }}\n\n\
             fn {PANICS}(x: u64) -> u64 {{ x }}\n\n\
             fn main() {{\n    let _ = a(1) + b(2) + {PANICS}(3);\n}}\n"
        );
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let checked = std::panic::catch_unwind(|| {
                checking(Bodies::AtOnce(2), || crate::check_source(&source))
            });
            let _ = tx.send(checked.is_err());
        });
        let panicked = rx.recv_timeout(std::time::Duration::from_secs(600));
        assert_eq!(panicked, Ok(true), "checking at once didn't say the panic");
    }

    /// A body that takes ids from the counter, which hang on the order,
    /// has the package's bodies checked one at a time instead, from what
    /// was there before them: which finds what checking them one at a time
    /// does, of everything. No program of the tests does it, as each body
    /// has 4,096 ids of its own, so this one's body has none.
    #[test]
    fn a_body_out_of_ids_has_them_checked_one_at_a_time() {
        let source = format!(
            "type Small = {{ x: u8 | x < 10 }};\n\n\
             fn first(x: u8) -> u8 {{ x / 2 }}\n\n\
             fn {MINTS}(x: Small) -> u8 {{\n    let y: Small = x;\n    first(y) + 1\n}}\n\n\
             fn last(x: Small) -> u8 {{ {MINTS}(x) }}\n\n\
             fn main() {{\n    let _ = last(3);\n}}\n"
        );
        let (base, _) = checking(Bodies::InOrder, || crate::check_source("fn main() {}"));
        let found = |c: &crate::Checked| {
            let (keyed, ordered) = own(&c.info, &base.info);
            let shown = crate::error::Warning::render_all_in(&c.warnings, &c.sources);
            let error = c.result.as_ref().err().map(|e| e.render_in(&c.sources));
            (shown, error, ordered, keyed)
        };
        let (in_order, _) = checking(Bodies::InOrder, || crate::check_source(&source));
        assert!(
            in_order.result.is_ok(),
            "{:?}",
            in_order.result.as_ref().err()
        );
        for way in AT_ONCE {
            let (at_once, fell_back) = checking(way, || crate::check_source(&source));
            assert!(fell_back, "{way:?}: no body took ids from the counter");
            assert!(
                found(&at_once) == found(&in_order),
                "{way:?}: found something else"
            );
        }
    }

    /// What `info` has that `base`, what checking `fn main() {}` found,
    /// hasn't: each entry of a map or a set that's new, as a line, in an
    /// order of their own; then what's in order as it is. Every field is
    /// named, for one added to be added here too.
    fn own(info: &Info, base: &Info) -> (Vec<String>, Vec<String>) {
        let mut out = Vec::new();
        let Info {
            proved,
            measures,
            written,
            intrinsics,
            literals,
            own_notes,
            library_notes: _,
            instances,
            ord_calls,
            symbols,
            consts,
            types,
            coercions,
            traits,
            methods,
            projections,
            written_calls,
            captures,
            calls,
            opaques,
            library_symbols,
            mir,
            main_error,
            tests,
            inferred,
            inferred_fixes,
            const_values,
            lengths,
            pred_consts,
            pred_bounds,
            unless,
            guards,
        } = info;
        macro_rules! maps {
            ($($e:ident).+ = $($b:ident).+) => {
                map(&mut out, stringify!($($e).+), &$($e).+, &$($b).+)
            };
        }
        macro_rules! sets {
            ($($e:ident).+ = $($b:ident).+) => {
                set(&mut out, stringify!($($e).+), &$($e).+, &$($b).+)
            };
        }
        maps!(written = base.written);
        maps!(intrinsics = base.intrinsics);
        maps!(literals = base.literals);
        maps!(instances = base.instances);
        maps!(symbols = base.symbols);
        maps!(consts = base.consts);
        maps!(types = base.types);
        maps!(coercions = base.coercions);
        maps!(methods = base.methods);
        maps!(projections = base.projections);
        maps!(written_calls = base.written_calls);
        maps!(captures = base.captures);
        maps!(calls = base.calls);
        maps!(opaques = base.opaques);
        maps!(mir = base.mir);
        maps!(inferred = base.inferred);
        maps!(const_values = base.const_values);
        maps!(lengths = base.lengths);
        maps!(pred_consts = base.pred_consts);
        maps!(pred_bounds = base.pred_bounds);
        maps!(unless = base.unless);
        maps!(guards = base.guards);
        sets!(proved = base.proved);
        sets!(ord_calls = base.ord_calls);
        sets!(library_symbols = base.library_symbols);
        let crate::ast::Measures {
            calls: m_calls,
            bodies,
            ways,
            reach,
            free,
            behind_mut,
            values,
            recv,
            of_trait,
            typed,
        } = measures;
        let b = &base.measures;
        maps!(m_calls = b.calls);
        maps!(bodies = b.bodies);
        maps!(ways = b.ways);
        maps!(reach = b.reach);
        maps!(free = b.free);
        sets!(behind_mut = b.behind_mut);
        sets!(values = b.values);
        maps!(recv = b.recv);
        maps!(of_trait = b.of_trait);
        sets!(typed = b.typed);
        let crate::traits::Traits {
            traits: t_traits,
            impls,
            closures,
            opaques: t_opaques,
            sealed,
        } = traits;
        let b = &base.traits;
        maps!(t_traits = b.traits);
        maps!(closures = b.closures);
        maps!(t_opaques = b.opaques);
        sets!(sealed = b.sealed);
        out.extend((impls.iter().skip(b.impls.len())).map(|d| format!("impl {d:?}")));
        out.sort();
        let ordered = vec![
            format!("own_notes {own_notes:?}"),
            format!("main_error {main_error:?}"),
            format!("tests {tests:?}"),
            format!("inferred_fixes {inferred_fixes:?}"),
        ];
        (out, ordered)
    }

    /// Each entry of `map` whose key `base` hasn't, as a line.
    fn map<K: Hash + Eq + Debug, V: Debug, S: std::hash::BuildHasher>(
        out: &mut Vec<String>,
        name: &str,
        map: &HashMap<K, V, S>,
        base: &HashMap<K, V, S>,
    ) {
        let new = map.iter().filter(|(k, _)| !base.contains_key(k));
        out.extend(new.map(|(k, v)| format!("{name} {k:?}: {v:?}")));
    }

    /// Each element of `set` that `base` hasn't, as a line.
    fn set<K: Hash + Eq + Debug, S: std::hash::BuildHasher>(
        out: &mut Vec<String>,
        name: &str,
        set: &HashSet<K, S>,
        base: &HashSet<K, S>,
    ) {
        out.extend((set.iter().filter(|k| !base.contains(k))).map(|k| format!("{name} {k:?}")));
    }

    /// `text`, the `{:#?}` of something, with what's in each `{ .. }`
    /// sorted: the same for maps and sets that are, in whatever order they
    /// keep what's in them. And a struct's fields, which is no matter.
    fn canonical(text: &str) -> String {
        let lines: Vec<&str> = text.lines().collect();
        let (mut at, mut out) = (0, String::new());
        while at < lines.len() {
            out += &node(&lines, &mut at);
        }
        out
    }

    /// The node of `canonical` that starts at line `at` of `lines`, with
    /// what's in it; moves `at` past it.
    fn node(lines: &[&str], at: &mut usize) -> String {
        let indent = |l: &str| l.len() - l.trim_start().len();
        let first = lines[*at];
        *at += 1;
        let mut inside = Vec::new();
        while *at < lines.len() && indent(lines[*at]) > indent(first) {
            inside.push(node(lines, at));
        }
        if first.ends_with('{') {
            inside.sort();
        }
        let mut out = format!("{first}\n");
        out.extend(inside);
        if let Some(last) = lines.get(*at)
            && indent(last) == indent(first)
            && last.trim_start().starts_with(['}', ']', ')'])
        {
            out += &format!("{last}\n");
            *at += 1;
        }
        out
    }

    /// Where `a` and `b` first differ, by line, with a few lines around.
    fn first_difference(a: &str, b: &str) -> String {
        let (a, b): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
        let at = (0..a.len().max(b.len()))
            .find(|&i| a.get(i) != b.get(i))
            .unwrap_or(0);
        let around =
            |l: &[&str]| l[at.saturating_sub(3).min(l.len())..(at + 4).min(l.len())].join("\n");
        // The lines it's inside of, outermost first.
        let indent = |l: &str| l.len() - l.trim_start().len();
        let mut inside = Vec::new();
        let mut least = a.get(at).map_or(0, |l| indent(l));
        for l in a[..at.min(a.len())].iter().rev() {
            if indent(l) < least {
                least = indent(l);
                inside.push(l.trim());
            }
        }
        inside.reverse();
        format!(
            "at line {at}, in {}:\n--- one at a time:\n{}\n--- at once:\n{}",
            inside.join(" / "),
            around(&a),
            around(&b)
        )
    }
}
