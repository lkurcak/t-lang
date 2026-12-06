//! Effect inference (see docs/24-visibility.md): a function that isn't
//! exported and doesn't say `with` has the effects its body has, rather
//! than none. What's exported says its effects, as other packages count
//! on them; inside a package, whatever counts on a function's effects is
//! checked again whenever they change.
//!
//! Until its body is checked, such a function's effects are a placeholder,
//! `Type::Inferred`: what will have been inferred for it, at its type
//! arguments. Bodies are checked callees first (`body_groups`), so a call
//! of one already checked has its effects as if they were written, and
//! only a call within a recursive group, of a function whose body isn't
//! done yet, has a placeholder. Once all of a group's bodies are, its
//! effects are the least that hold for all of them (`solve_group`), and
//! what had to wait for them is checked: the `Within`s whose sets had a
//! placeholder, which `settle_effects` kept (`Deferred`).
//!
//! Soundness: the solution has, for each inferred function, every effect
//! of every site in its body, a call's being its callee's at its arguments,
//! so step 7's lemma (docs/07-effects.md) goes through with "the effects it
//! says" read as "says or was inferred to have": a function that has no
//! `panic` reaches none. A least one exists, and is found by going round
//! until nothing changes: each step only adds effects, each function's are
//! drawn from finitely many (`alloc`, `panic`, its own effect parameters
//! and its parameters' associated effects), and a set's union with more is
//! monotone. What's checked against it is checked at the least, which an
//! upper bound holds at if it holds at any. `unsafe` is never inferred: it
//! says its caller keeps obligations, which a body can't promise.
//!
//! No placeholder is left once the package is checked (`zonk_inferred`):
//! what's kept of it, and what monomorphising reads, has its functions'
//! effects as they are.

use super::Checker;
use super::Instance;
use super::effects::Site;
use super::modules::{Item, Modules};
use super::scope::FnId;
use crate::ast::*;
use crate::error::{Error, Span};
use crate::types::{Subst, Type};
use std::collections::{HashMap, HashSet};

/// More effects than any function's inferred ones can have, but by
/// calling itself at bigger and bigger types (see `solve_group`).
const MOST_EFFECTS: usize = 256;

/// Does `f`, a method of `method` if it's one, have the effects its body
/// has, rather than those it says? If it isn't exported, says no `with`,
/// and its effects are its own: not a trait's method, whose effects its
/// trait says for every impl, nor an intrinsic or a measure, which have
/// no body to infer them from, or must have none.
pub(super) fn infers(prog: &Program, f: &FnDecl, method: Option<MethodOf>) -> bool {
    f.effects.is_none()
        && !f.is_const()
        && !f.vis.is_export()
        && !f.bodiless()
        && f.measure.is_none()
        && match method {
            None => true,
            Some(MethodOf::Impl(k)) => prog.impls[k].trait_name.is_none(),
            Some(MethodOf::Trait(_)) => false,
        }
}

/// The function at `i` in `fns` (as `Program::all_fns`), or the one it's
/// nested in, all the way out.
pub(super) fn root(fns: &[(&FnDecl, Option<usize>, Option<MethodOf>)], mut i: usize) -> usize {
    while let Some(p) = fns[i].1 {
        i = p;
    }
    i
}

/// The order to check the bodies of the package's functions in, those in
/// `fns` from `from` on (as `Program::all_fns`): groups of top-level ones,
/// each with the ones nested in them, callees first. Each group is those
/// that may call each other: a strongly connected component of the graph
/// of which may call which, of which the groups after it are never
/// callees. Measures come first, as `bodies` needs; then each group with
/// a const in it as soon as what it calls has been, so that what the
/// refinement logic learns of its value is known to as many others as can
/// be, whether they name it in a body, a type or through what they call
/// (see `refine::Known`): that only adds facts, never removes any.
///
/// A function that returns an opaque type, one of `opaque`, comes before
/// its callers too: what its type stands for is known once its body is,
/// and the borrow checker of a body that has one of its values looks
/// through it (`moves::reaches_own_discard`). So no body's checking sees
/// it as unknown, or not, as the order happens to fall.
///
/// Which may call which is what the names in their bodies say, resolved as
/// far as they can be before the bodies are typed (`calls`): a plain name
/// or a path is the one function the checker will find for it, and a
/// method's name, whose type isn't known yet, is taken to be a call of
/// every such method with that name. That's never less than the calls,
/// which checking the bodies at once counts on (lemma P1 of
/// docs/119-parallel-bodies.md), and `solve_group` copes with less too, by
/// waiting; it may be more, by a method's name, which makes a group bigger
/// than it needs to be. In a group, a function's effects aren't known
/// where another of it uses it, so a type with it as a value in it has no
/// impl the checker can choose yet: `l.iter().map(half)` forgets what
/// `half` gives. So a group must not hang on what a variable happens to be
/// called, as it did until 0.132.3, when every name was a call of every
/// function with it, one nested in another function too.
///
/// Each group comes with the groups before it it calls, by where they are
/// in the order, which checking bodies at once waits for
/// (`check/parallel.rs`).
pub(super) fn body_groups(
    prog: &Program,
    modules: &Modules,
    fns: &[(&FnDecl, Option<usize>, Option<MethodOf>)],
    from: usize,
    opaque: &HashSet<usize>,
) -> Vec<Group> {
    let own: Vec<usize> = (from..fns.len()).collect();
    let tops: Vec<usize> = own
        .iter()
        .copied()
        .filter(|&i| fns[i].1.is_none())
        .collect();
    let index: HashMap<usize, usize> = tops.iter().enumerate().map(|(k, &i)| (i, k)).collect();
    // Those a body that uses one comes after: a const's users too, so that
    // what's known of its value is known where they're checked (see
    // `refine.rs`). Not the nested ones: only the function one is in can
    // name it, and that's in its own group already.
    let waited = |i: usize| {
        let (f, _, method) = fns[i];
        infers(prog, f, method) || f.is_const() || opaque.contains(&i)
    };
    let mut methods: HashMap<&str, Vec<usize>> = HashMap::new();
    for &i in tops.iter().filter(|&&i| fns[i].2.is_some() && waited(i)) {
        methods.entry(&fns[i].0.name.name).or_default().push(i);
    }
    let mut edges: Vec<Vec<usize>> = vec![Vec::new(); tops.len()];
    for (k, &i) in tops.iter().enumerate() {
        let called = calls(fns[i].0, modules, &methods).into_iter();
        // Another package's are checked already.
        edges[k].extend(called.filter_map(|j| index.get(&j).filter(|_| waited(j))));
    }
    // In an order of their own, not the sets': so are the groups below.
    for e in &mut edges {
        e.sort_unstable();
        e.dedup();
    }
    let components = sccs(&edges);
    let mut of = vec![0; tops.len()];
    for (c, g) in components.iter().enumerate() {
        for &k in g {
            of[k] = c;
        }
    }
    // What each component calls, other than itself: those before it.
    let mut needs: Vec<HashSet<usize>> = vec![HashSet::new(); components.len()];
    for (k, out) in edges.iter().enumerate() {
        needs[of[k]].extend(out.iter().map(|&j| of[j]).filter(|&c| c != of[k]));
    }
    let groups: Vec<Vec<usize>> = (components.into_iter())
        .map(|g| g.into_iter().map(|k| tops[k]).collect())
        .collect();
    let has = |g: &[usize], what: fn(&FnDecl) -> bool| g.iter().any(|&i| what(fns[i].0));
    // How far each is from one that calls nothing: one more than the
    // furthest of those it calls, which `sccs` gave before it.
    let mut depth = vec![0; groups.len()];
    for c in 0..groups.len() {
        depth[c] = needs[c].iter().map(|&d| depth[d] + 1).max().unwrap_or(0);
    }
    // Callees first, and of those that can be next, a measure's group, or
    // else a const's, or else the least deep, the first of those `sccs`
    // found: the same order every time, as what's found is in it. By depth,
    // as checking bodies at once goes through the order, and gives out a
    // group once it's past the last it calls (`parallel.rs`): so those that
    // call nothing are all checked at once, then those that call only
    // them. With each function's callees just before it, as `sccs` finds
    // them, what one function calls waited for all another does.
    let mut done = vec![false; groups.len()];
    let mut order = Vec::with_capacity(groups.len());
    while order.len() < groups.len() {
        let ready = |c: &usize| !done[*c] && needs[*c].iter().all(|&d| done[d]);
        let mut next = (0..groups.len()).filter(ready);
        let first = (next.clone().min_by_key(|&c| depth[c])).expect("components are acyclic");
        let c = (next
            .clone()
            .find(|&c| has(&groups[c], |f| f.measure.is_some())))
        .or_else(|| next.find(|&c| has(&groups[c], FnDecl::is_const)))
        .unwrap_or(first);
        done[c] = true;
        order.push(c);
    }
    let mut at = vec![0; groups.len()];
    for (k, &c) in order.iter().enumerate() {
        at[c] = k;
    }
    let mut groups: Vec<Option<Vec<usize>>> = groups.into_iter().map(Some).collect();
    (order.into_iter())
        .map(|c| {
            let members = groups[c].take().expect("each once");
            let mut callees: Vec<usize> = needs[c].iter().map(|&d| at[d]).collect();
            callees.sort_unstable();
            let special = members.iter().any(|&i| {
                let f = fns[i].0;
                f.measure.is_some() || f.is_const() || opaque.contains(&i)
            });
            Group {
                members,
                callees,
                special,
            }
        })
        .collect()
}

/// A group of `body_groups`: functions that may call each other.
pub(super) struct Group {
    /// Its top-level functions, by index in `Program::all_fns`.
    pub(super) members: Vec<usize>,
    /// The groups before it that it may call, by where they are in the
    /// order.
    pub(super) callees: Vec<usize>,
    /// Whether what checking it learns is read by bodies that don't call
    /// it, or by its callers other than through its effects: it has a
    /// measure, whose body is in the logic, a const, whose value the logic
    /// learns, or a function that returns an opaque type.
    pub(super) special: bool,
}

/// The functions the body of top-level function `f` may call, and those
/// of the functions nested in it, by index in `Program::all_fns`; of
/// methods, only those in `methods`, by name. Each name is what the checker
/// will find for it (`Checker::lookup`):
///
/// - A plain name is the innermost variable or nested function by it, if
///   one's in scope (`Checker::binding`), which is none of another
///   function's: a nested function's body is walked here, with its own.
///   `Expr::each_scoped` says which names those are, as it does for what a
///   closure captures. Any other is its module's function by that name
///   (`Modules::fn_meant`), behind every local.
/// - A path, `a::f`, is what resolving it said (`Modules::paths`), by its
///   node.
/// - A method, `x.m(..)` or `T::m`, is found by the type it's of, which
///   only typing the body says: any method named `m`. Never a function
///   that isn't one, which no type has.
///
/// So what's given has every function a name in the body is found to be.
/// Nothing in an invariant or a refinement is a call of any of them: those
/// call only measures, which have their effects said.
fn calls(f: &FnDecl, modules: &Modules, methods: &HashMap<&str, Vec<usize>>) -> Vec<usize> {
    let mut out = Vec::new();
    let mut bound: Vec<String> = f.params.iter().map(|p| p.name.name.clone()).collect();
    (f.body).each_scoped(Walks::Calls, &mut bound, &mut |e, bound| match &e.kind {
        ExprKind::Var(name, _) if name.contains("::") => {
            if let Some(Item::Fn(j)) = modules.paths.get(&e.id) {
                out.push(*j);
            }
        }
        ExprKind::Var(name, _) if !bound.contains(name) => {
            out.extend(modules.fn_meant(f.module, name));
        }
        ExprKind::MethodCall(_, name, ..) | ExprKind::Variant(_, _, name, ..) => {
            out.extend(methods.get(name.name.as_str()).into_iter().flatten());
        }
        _ => {}
    });
    out
}

/// The strongly connected components of the graph whose edges from each
/// node are `edges`, each after every component it has an edge to
/// (Tarjan's algorithm, which finds them in that order).
fn sccs(edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    struct State<'e> {
        edges: &'e [Vec<usize>],
        index: Vec<Option<usize>>,
        low: Vec<usize>,
        on_stack: Vec<bool>,
        stack: Vec<usize>,
        next: usize,
        out: Vec<Vec<usize>>,
    }
    fn visit(s: &mut State, v: usize) {
        s.index[v] = Some(s.next);
        s.low[v] = s.next;
        s.next += 1;
        s.stack.push(v);
        s.on_stack[v] = true;
        for k in 0..s.edges[v].len() {
            let w = s.edges[v][k];
            match s.index[w] {
                None => {
                    visit(s, w);
                    s.low[v] = s.low[v].min(s.low[w]);
                }
                Some(i) if s.on_stack[w] => s.low[v] = s.low[v].min(i),
                Some(_) => {}
            }
        }
        if Some(s.low[v]) == s.index[v] {
            let mut group = Vec::new();
            loop {
                let w = s.stack.pop().expect("on the stack");
                s.on_stack[w] = false;
                group.push(w);
                if w == v {
                    break;
                }
            }
            group.sort();
            s.out.push(group);
        }
    }
    let n = edges.len();
    let mut s = State {
        edges,
        index: vec![None; n],
        low: vec![0; n],
        on_stack: vec![false; n],
        stack: Vec::new(),
        next: 0,
        out: Vec::new(),
    };
    for v in 0..n {
        if s.index[v].is_none() {
            visit(&mut s, v);
        }
    }
    s.out
}

/// Does effect set `t`, or a set in it, have a placeholder in it?
pub(super) fn has_placeholder(t: &Type) -> bool {
    matches!(t, Type::Inferred(..)) || t.parts().any(has_placeholder)
}

/// Why function `.0` has an effect, if it's inferred: the first site in
/// its body that has it, and the function that site calls, if it's one
/// whose effects are inferred too, which has it for a reason of its own.
#[derive(Debug, Clone)]
pub(super) struct Witness {
    pub span: Span,
    pub what: String,
    pub callee: Option<String>,
}

impl Checker {
    /// The placeholder for the effects of `id`, inferred: at its own
    /// parameters, in its own signature.
    pub(super) fn placeholder(&self, symbol: &str, params: &crate::types::Params) -> Type {
        let args = params.as_slice().iter().map(|p| params.ty(p));
        Type::effects([Type::Inferred(symbol.to_string(), args.collect())])
    }

    /// `t` with each placeholder whose function's effects are known by
    /// now replaced with them, at its arguments, as `solution` (for those
    /// being worked out) or what's been inferred so far says.
    fn expand(&self, t: &Type, solution: &HashMap<String, Vec<Type>>) -> Type {
        if !has_placeholder(t) {
            return t.clone();
        }
        let t = t.map(|p| self.expand(p, solution));
        let Type::Effects(items) = &t else {
            return t;
        };
        let mut out = Vec::new();
        for e in items {
            let Type::Inferred(symbol, args) = e else {
                out.push(e.clone());
                continue;
            };
            let known = match solution.get(symbol) {
                Some(items) => Type::effects(items.iter().cloned()),
                None => match self.inferred.get(symbol) {
                    Some(t) => t.clone(),
                    None => {
                        out.push(e.clone());
                        continue;
                    }
                },
            };
            let def = self
                .fns
                .iter()
                .find(|f| f.symbol == *symbol)
                .expect("a function");
            let s = Subst::new(&def.scheme.params, args);
            out.push(self.solved(&s.apply(&known)));
        }
        Type::effects(out)
    }

    /// The effects of `t` with what's known of each placeholder in it put
    /// in: what a function's effects inferred so far say.
    pub(super) fn with_inferred(&self, t: &Type) -> Type {
        self.expand(t, &HashMap::new())
    }

    /// Works out the effects of the functions in `group`, whose bodies are
    /// all checked by now, and those of the groups before it, if any had
    /// to wait: the least that holds for every site in each body. Then
    /// checks what waited for them, and gives each its effects in its
    /// type, so calls of it from here on have them as if written.
    ///
    /// A group whose sites have a placeholder of a function not in it nor
    /// done waits for it: that's only for a call the names didn't show
    /// (see `body_groups`), and every body's done at the end.
    ///
    /// Gives the symbols of the functions whose effects it worked out.
    pub(super) fn solve_group(
        &mut self,
        group: Vec<FnId>,
        last: bool,
    ) -> Result<Vec<String>, Error> {
        self.waiting.extend(group);
        let members: HashSet<String> = (self.waiting.iter())
            .map(|f| self.fns[f.0].symbol.clone())
            .collect();
        let open = |t: &Type| -> bool {
            fn go(t: &Type, members: &HashSet<String>, done: &HashMap<String, Type>) -> bool {
                match t {
                    Type::Inferred(s, _) if !members.contains(s) && !done.contains_key(s) => true,
                    t => t.parts().any(|p| go(p, members, done)),
                }
            }
            go(t, &members, &self.inferred)
        };
        let sites: Vec<(FnId, &Site)> = (self.waiting.iter())
            .flat_map(|f| self.infer_sites[&f.0].iter().map(move |s| (*f, s)))
            .collect();
        if !last && sites.iter().any(|(_, s)| open(&s.effects)) {
            return Ok(Vec::new());
        }
        let mut solution: HashMap<String, Vec<Type>> =
            members.iter().map(|s| (s.clone(), Vec::new())).collect();
        let mut witness: HashMap<(String, Type), Witness> = HashMap::new();
        loop {
            let mut changed = false;
            for (f, site) in &sites {
                let symbol = &self.fns[f.0].symbol;
                let effects = self.expand(&site.effects, &solution);
                for e in effects.effect_items() {
                    let have = &solution[symbol];
                    if have.contains(e) {
                        continue;
                    }
                    // The function it calls, if that has `e` for a reason of its
                    // own: an inferred one, done or in this group.
                    let callee = (site.callee.clone())
                        .filter(|c| self.inferred.contains_key(c) || members.contains(c))
                        .or_else(|| callee_of(&site.effects, e, |t| self.expand(t, &solution)));
                    witness.insert(
                        (symbol.clone(), e.clone()),
                        Witness {
                            span: site.span,
                            what: site.what.clone(),
                            callee,
                        },
                    );
                    let have = solution.get_mut(symbol).expect("a member");
                    have.push(e.clone());
                    changed = true;
                    // Only a call of itself at bigger types, round the
                    // group, which isn't allowed (docs/04-generics.md, checked
                    // once all bodies are), makes them grow without end: end
                    // that here, as nothing else would.
                    if have.len() > MOST_EFFECTS {
                        let name = &self.fns[f.0].name;
                        return Err(Error::ty(
                            name.span,
                            format!(
                                "the effects of `{}` grow without end: it's called at bigger \
                                 and bigger types by the functions it calls; say them with `with`",
                                name.name
                            ),
                        ));
                    }
                }
            }
            if !changed {
                break;
            }
        }
        // What's never inferred: whichever of the group has it first.
        for f in &self.waiting {
            let def = &self.fns[f.0];
            if !solution[&def.symbol].contains(&Type::Unsafe) {
                continue;
            }
            let w = &witness[&(def.symbol.clone(), Type::Unsafe)];
            let name = &def.name.name;
            let message = format!(
                "{} is unsafe, but it isn't in an `unsafe` block, and `{name}` doesn't say `with \
                 unsafe`",
                w.what
            );
            let note = format!(
                "`{name}`'s effects are inferred, as it doesn't say `with` and isn't exported, \
                 but never `unsafe`: that its callers keep obligations is a promise only its \
                 signature can make"
            );
            return Err(Error::ty(w.span, message).with_note(def.name.span, note));
        }
        for (symbol, items) in &solution {
            let def = self
                .fns
                .iter()
                .position(|f| f.symbol == *symbol)
                .expect("a function");
            let t = Type::effects(
                items
                    .iter()
                    .filter(|e| !matches!(e, Type::Inferred(..)))
                    .cloned(),
            );
            self.inferred.insert(symbol.clone(), t.clone());
            if let Type::Fn(sig) = &mut self.fns[def].scheme.ty {
                *sig.effects = t;
            }
        }
        self.witnesses.extend(witness);
        let waiting = std::mem::take(&mut self.waiting);
        for f in &waiting {
            self.infer_sites.remove(&f.0);
        }
        // What waited for these, and is known now.
        let deferred = std::mem::take(&mut self.deferred);
        for mut d in deferred {
            d.sub = self.with_inferred(&d.sub);
            d.sup = self.with_inferred(&d.sup);
            if !last && (has_placeholder(&d.sub) || has_placeholder(&d.sup)) {
                self.deferred.push(d);
                continue;
            }
            self.check_deferred(&d)?;
        }
        Ok(solution.into_keys().collect())
    }

    /// Replaces every placeholder left in what's kept of the package being
    /// checked with what was inferred, once it all is: in the notes, the
    /// instances, and the types of closures and of what opaque types
    /// stand for, which monomorphising and the tools read.
    pub(super) fn zonk_inferred(&mut self) {
        let z = |cx: &Checker, t: &Type| cx.with_inferred(t);
        let mut notes = std::mem::take(&mut self.info.own_notes);
        for n in &mut notes {
            n.ty = n.ty.as_ref().map(|t| z(self, t));
            n.args = n.args.iter().map(|t| z(self, t)).collect();
        }
        self.info.own_notes = notes;
        let mut instances = std::mem::take(&mut self.info.instances);
        for i in instances.values_mut() {
            match i {
                Instance::Fn(_, args) | Instance::Adt(_, args) => {
                    *args = args.iter().map(|t| z(self, t)).collect();
                }
            }
        }
        self.info.instances = instances;
        let mut closures = std::mem::take(&mut self.traits.closures);
        for c in closures.values_mut() {
            if let Type::Fn(sig) = z(self, &Type::Fn(c.sig.clone())) {
                c.sig = sig;
            }
            for (_, t) in &mut c.fields {
                *t = z(self, t);
            }
        }
        self.traits.closures = closures;
        let mut opaques = std::mem::take(&mut self.traits.opaques);
        for o in opaques.values_mut() {
            o.hidden = o.hidden.as_ref().map(|t| z(self, t));
        }
        self.traits.opaques = opaques;
        let mut opaques = std::mem::take(&mut self.adts.proj.opaques);
        for o in opaques.values_mut() {
            o.hidden = o.hidden.as_ref().map(|t| z(self, t));
        }
        self.adts.proj.opaques = opaques;
        self.info.inferred = self.inferred.clone();
    }

    /// Why inferred function `symbol` has effect `e`, call by call, as
    /// notes: each where it has it, and what's there.
    pub(super) fn why_inferred(&self, symbol: &str, e: &Type) -> Vec<(Span, String)> {
        let mut notes = Vec::new();
        let mut at = symbol.to_string();
        let mut seen = HashSet::new();
        while seen.insert(at.clone())
            && let Some(w) = self.witnesses.get(&(at.clone(), e.clone()))
        {
            let name = super::scope::source_name(&at);
            let does = super::effects::does(&Type::effects([e.clone()]));
            let does = does.trim_start_matches("may ");
            notes.push((w.span, format!("`{name}` may {does} here: {} may", w.what)));
            match &w.callee {
                Some(next) => at = next.clone(),
                None => break,
            }
        }
        notes
    }
}

/// Of the placeholders in `site`, a site's effects, the function of the
/// first whose effects, as `expand` has them, have `e`, if any does.
fn callee_of(site: &Type, e: &Type, expand: impl Fn(&Type) -> Type) -> Option<String> {
    site.effect_items().iter().find_map(|i| match i {
        Type::Inferred(symbol, _)
            if expand(&Type::effects([i.clone()]))
                .effect_items()
                .contains(e) =>
        {
            Some(symbol.clone())
        }
        _ => None,
    })
}
