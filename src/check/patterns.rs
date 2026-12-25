//! `match` and patterns: the types of what each pattern binds, and which
//! arms can never match or are missing (see docs/02-adts.md).

use super::lints::{
    chain_irrefutable, irrefutable_let, mergeable, narrowable, unreachable_alt, unreachable_arm,
};
use super::meant::Meant;
use super::modules::ElseOf;
use super::{Checker, Local, plural, result_span};
use crate::ast::*;
use crate::error::{Error, Span};
use crate::exhaust::{self, Ctor, Ends, Pat, Redundant};
use crate::types::{IntTy, Region, Type, struct_fields, variant_fields};

impl Checker {
    //   Γ ⊢ e : T    pi : T ⊣ Δi    Γ, Δi ⊢ ei : R  (each arm i)    p1..pn cover T
    //  ---------------------------------------------------------------------------- (T-Match)
    //                    Γ ⊢ match e { p1 => e1, .., pn => en } : R
    //
    // `p : T ⊣ Δ` reads "pattern p matches values of type T and binds the
    // variables Δ" (see `pattern`). The last premise is exhaustiveness: every
    // value of type T matches some pi. Without it, a value matching no arm
    // would leave the program stuck, so it's as much a part of soundness as
    // any other premise. Arms that can never match get a warning: they aren't
    // unsound, but they're always a mistake.
    pub(super) fn match_expr(
        &mut self,
        e: &Expr,
        scrutinee: &Expr,
        arms: &[Arm],
        want: Option<&Type>,
    ) -> Result<Type, Error> {
        // What an `if let`, `while let` or `let .. else` means, if it is:
        // its second arm is made up (`modules::Rewrite::if_let`).
        let made = arms.get(1).and_then(|a| self.else_of(a.pat.span));
        // With no `else`, the `if let` is a `()`, whatever's wanted, as an
        // `if`'s is.
        let want = match made {
            Some(ElseOf::IfLet(false)) => None,
            _ => want,
        };
        let t = self.synth(scrutinee)?;
        let mut pats = Vec::new();
        let mut binds = Vec::new();
        for arm in arms {
            let mut b = Vec::new();
            let p = self.pattern(&arm.pat, &t, None, &mut b);
            pats.push(p.map_err(|e| self.slice_meant(e, &arm.pat, Some(scrutinee), &t))?);
            self.note_binds(&b, true);
            b.iter().for_each(|l| self.bind(l));
            binds.push(b);
        }
        // The patterns may have told us what the scrutinee is.
        let t = self.solved(&t);
        let written: Vec<Pattern> = arms.iter().map(|a| a.pat.clone()).collect();
        let guarded: Vec<bool> = arms.iter().map(|a| a.guard.is_some()).collect();
        if made.is_some() {
            self.unreached(&t, &pats, arms);
        }
        for r in exhaust::redundant(&self.adts, &t, &pats, &guarded) {
            self.warnings.push(match r {
                // A `let` of a chain that always matches is worth one only
                // between others, where it names something for them.
                Redundant::Arm(1)
                    if let Some(of) = made
                        && let Some(&at) = self.modules.chain_lets.get(&arms[1].pat.span) =>
                {
                    match chain_irrefutable(arms[0].pat.span, at, of) {
                        Some(w) => w,
                        None => continue,
                    }
                }
                Redundant::Arm(1) if let Some(of) = made => irrefutable_let(arms[0].pat.span, of),
                Redundant::Arm(i) => unreachable_arm(arms, i),
                Redundant::Alt(span) => unreachable_alt(span, &written),
                Redundant::Trim(span, lo, hi) => narrowable(span, lo, hi, &written),
            });
        }
        // An arm with a guard covers nothing: whether it matches is up to
        // its guard (lemma G3 of docs/129-guards.md).
        let unguarded: Vec<Pat> = (pats.iter().zip(&guarded))
            .filter(|(_, g)| !**g)
            .map(|(p, _)| p.clone())
            .collect();
        if let Some(missing) = exhaust::missing(&self.adts, &t, &unguarded) {
            // A `for`'s: its pattern is in the `Some` of the first arm, and
            // what it doesn't cover, a value the iterator may give.
            if self.modules.for_steps.contains(&e.id)
                && let PatternKind::Variant(.., written) = &arms[0].pat.kind
                && let (Pat::Ctor(_, of), Type::Adt(_, _, item)) = (&pats[0], &t)
                && let ([pat], [of], [item]) = (&written[..], &of[..], &item[..])
                && let Some(missing) = exhaust::missing(&self.adts, item, std::slice::from_ref(of))
            {
                return Err(Error::ty(
                    pat.span,
                    format!(
                        "refutable pattern in `for`: `{missing}` not covered; take a name, and \
                         `match` on it in the loop"
                    ),
                ));
            }
            let mut message = format!("non-exhaustive `match`: `{missing}` not covered");
            if guarded.contains(&true) && exhaust::missing(&self.adts, &t, &pats).is_none() {
                message.push_str(
                    ", as an arm with a guard covers nothing: whether it matches is up to its \
                     guard; make the last of them an arm without one",
                );
            }
            return Err(Error::ty(scrutinee.span, message));
        }

        // No arms: `match n {}`, on a value that can't exist, so it's
        // never run. It's a `!`, the type with no values, as it should be,
        // and diverges, as all of its arms do.
        let mut result = match arms.is_empty() {
            true => Some(Type::Never),
            false => want.cloned(),
        };
        let before = self.diverges.take();
        let mut all_diverge = true;
        for (arm, mut b) in arms.iter().zip(binds) {
            let scope = self.locals.len();
            match &arm.guard {
                // What the pattern binds is there in the guard to read, and
                // what the guard's `let`s bind is there in the arm too.
                Some(g) => {
                    self.locals.extend(b.iter().map(Local::in_guard));
                    let at = self.locals.len();
                    self.guard(g)?;
                    let lets = self.locals.split_off(at);
                    let seen = self.locals.split_off(scope);
                    for (l, v) in b.iter_mut().zip(seen) {
                        l.used |= v.used;
                    }
                    self.locals.extend(b);
                    self.locals.extend(lets);
                }
                None => self.locals.extend(b),
            }
            match (&result, want) {
                (Some(r), Some(_)) => self.check(&arm.body, &r.clone())?,
                (Some(r), None) => {
                    let r = r.clone();
                    let u = self.synth(&arm.body)?;
                    let joined = self.join(&r, &u, result_span(&arm.body), |r, u| match made {
                        Some(ElseOf::IfLet(false)) => {
                            format!("`if let` without `else` must have type `()`, found `{r}`")
                        }
                        Some(ElseOf::IfLet(true)) => {
                            format!("`if let` and `else` have different types: `{r}` and `{u}`")
                        }
                        _ => format!("`match` arms have different types: `{r}` and `{u}`"),
                    })?;
                    result = Some(joined);
                }
                (None, _) => result = Some(self.synth(&arm.body)?),
            }
            all_diverge &= self.diverges.take().is_some();
            self.end_scope(scope);
        }
        self.diverges = before.or(all_diverge.then_some(e.span));
        Ok(result.expect("an arm, or none and `!`"))
    }

    /// Notes which alternatives of the made-up `else` pattern of an `if
    /// let`, its second arm, no value gets to: it was made with no types to
    /// go by, so it may have one too many, `Some(_)` after `Some([a, b])`,
    /// which matches every array of two but not every slice. Building that
    /// one would throw away what no value has (lemma E2 of
    /// docs/143-slice-patterns.md). Where none is got to, the `let` always
    /// matches, and they stay: that's a warning.
    fn unreached(&mut self, t: &Type, pats: &[Pat], arms: &[Arm]) {
        let ([first, Pat::Or(alts)], [Arm { guard: None, .. }, other]) = (pats, arms) else {
            return;
        };
        let PatternKind::Or(written) = &other.pat.kind else {
            return;
        };
        let reached = exhaust::reached(&self.adts, t, first, alts);
        if reached.contains(&true) {
            let not = written.iter().zip(reached).filter(|(_, reached)| !reached);
            self.typed.unreached.extend(not.map(|(p, _)| p.id));
        }
    }

    /// Checks guard `g` of a `match` arm, a chain of conditions, each a
    /// `bool` or a `let`, whose variables it adds to the scope for the
    /// conditions after it, and the arm (docs/129-guards.md).
    fn guard(&mut self, g: &Chain) -> Result<(), Error> {
        for cond in &g.conds {
            match cond {
                Cond::Bool(e) => self.check(e, &Type::Bool)?,
                Cond::Let(l) => {
                    let t = self.synth(&l.expr)?;
                    let mut b = Vec::new();
                    let p = (self.pattern(&l.pat, &t, None, &mut b))
                        .map_err(|e| self.slice_meant(e, &l.pat, Some(&l.expr), &t))?;
                    let t = self.solved(&t);
                    let pats = std::slice::from_ref(&l.pat);
                    for r in exhaust::redundant(&self.adts, &t, std::slice::from_ref(&p), &[]) {
                        match r {
                            Redundant::Alt(span) => self.warnings.push(unreachable_alt(span, pats)),
                            Redundant::Trim(span, lo, hi) => {
                                self.warnings.push(narrowable(span, lo, hi, pats))
                            }
                            Redundant::Arm(_) => {}
                        }
                    }
                    self.note_binds(&b, true);
                    b.iter().for_each(|l| self.bind(l));
                    self.locals.extend(b);
                }
            }
        }
        Ok(())
    }

    /// Checks that pattern `p` can match values of type `ty`, and adds the
    /// variables it binds to `binds`. This is the judgment `p : T ⊣ Δ` from
    /// T-Match, with `binds` as Δ.
    ///
    /// `by_ref` says how variables bind: by value, moving or copying what
    /// they're bound to (`None`), or by reference to it (`Some`, with whether
    /// it's `&mut`). They bind by value until the pattern looks through a
    /// reference: that's *match ergonomics*, as in Rust. In
    /// `match r { Option::Some(x) => .. }` with `r: &Option<i64>`, the
    /// variant pattern looks through the `&` to the `Option<i64>` behind it,
    /// and `x` is a `&i64`, borrowed from inside it.
    ///
    /// Returns the pattern in the reduced form the exhaustiveness checker
    /// uses.
    pub(super) fn pattern(
        &mut self,
        p: &Pattern,
        ty: &Type,
        mut by_ref: Option<bool>,
        binds: &mut Vec<Local>,
    ) -> Result<Pat, Error> {
        let looks_inside = !matches!(
            p.kind,
            PatternKind::Wild | PatternKind::Bind(..) | PatternKind::Or(_) | PatternKind::Ref(..)
        );
        let mut ty = ty.clone();
        // A const's type, which it's compared at.
        let konst = match &p.kind {
            PatternKind::Const(e) => Some(self.synth(e)?),
            _ => None,
        };
        // A string literal matches a `&str`: it looks through every `&`
        // but that last one. So does a const of one.
        let str_pattern = matches!(p.kind, PatternKind::Str(_))
            || konst.as_ref().is_some_and(
                |t| matches!(self.shallow(t), Type::Ref(_, false, inner) if *inner == Type::Str),
            );
        if looks_inside {
            let mut peeled = 0;
            while let Type::Ref(_, m, inner) = self.shallow(&ty) {
                if str_pattern && !matches!(self.shallow(&inner), Type::Ref(..)) {
                    break;
                }
                // Through a `&` to a `&mut`, it's still only shared.
                by_ref = Some(by_ref.unwrap_or(true) && m);
                ty = *inner;
                peeled += 1;
            }
            if peeled > 0 {
                self.typed.peels.insert(p.id, peeled);
            }
        }
        let ty = &ty;
        Ok(match &p.kind {
            PatternKind::Path(..) => unreachable!("resolved into a variant (`check::modules`)"),
            PatternKind::Rest(_) => {
                unreachable!("only among a tuple's, variant's, array's or slice's values")
            }
            PatternKind::Wild => Pat::Wild,
            // A const, compared with what it's matched against as a literal
            // of its value would be: of a type a literal can be, where `==`
            // is the language's own, so no code of the program's runs. Its
            // value isn't known while bodies are checked, so it covers
            // nothing (lemma P2 of docs/100-patterns.md).
            PatternKind::Const(e) => {
                let found = konst.expect("worked out above");
                let name = const_name(e);
                let scalar = match self.shallow(&found) {
                    Type::Int(_) | Type::Bool | Type::Char => true,
                    Type::Ref(_, false, inner) => *inner == Type::Str,
                    _ => false,
                };
                if !scalar {
                    return Err(Error::ty(
                        p.span,
                        format!(
                            "`{name}` is a const of type `{found}`: a pattern can name a const \
                             of an integer type, `bool`, `char` or `&str`; to compare with \
                             it, bind another name and use `if x == {name}`"
                        ),
                    ));
                }
                self.unify_or(&found, ty, p.span, |found, ty| {
                    format!(
                        "`{name}` is a const of type `{found}`, but the value matched is `{ty}`"
                    )
                })?;
                Pat::Opaque
            }
            PatternKind::Bind(name, mutable) => {
                if let Some(super::scope::Binding::Fn(f)) = self.binding(name)
                    && self.fns[f.0].konst
                {
                    return Err(self.const_pattern(name, p.span));
                }
                if binds.iter().any(|l| l.name == *name) {
                    return Err(Error::ty(
                        p.span,
                        format!("`{name}` is bound more than once in the same pattern"),
                    ));
                }
                if *mutable && by_ref.is_some() {
                    return Err(Error::ty(
                        p.span,
                        format!(
                            "`{name}` can't be `mut` here: it's bound by reference, as the \
                             pattern looks through a reference to get to it"
                        ),
                    ));
                }
                let t = match by_ref {
                    Some(m) => Type::Ref(Region::Erased, m, Box::new(ty.clone())),
                    None => ty.clone(),
                };
                let mut local = Local::new(name, t, p.name_span(), p.id);
                local.mutable = *mutable;
                local.mut_span = mutable.then(|| Span::new(p.span.start, p.name_span().start));
                local.by_ref = by_ref;
                binds.push(local);
                Pat::Wild
            }
            PatternKind::Int(n, lit) => {
                self.int_pattern(p, ty, &[*n], *lit)?;
                Pat::Ctor(Ctor::Int(*n, *n), Vec::new())
            }
            PatternKind::Range(lo, hi, _, lit) => {
                let values = [*lo, *hi].into_iter().flatten().collect::<Vec<_>>();
                let ends = self.int_pattern(p, ty, &values, *lit)?;
                let (lo, hi) = (lo.unwrap_or(ends.0), hi.unwrap_or(ends.1));
                if lo > hi {
                    return Err(Error::ty(
                        p.span,
                        "this range is empty, so it can never match",
                    ));
                }
                Pat::Range(lo, hi, p.span, ends)
            }
            PatternKind::Bool(b) => {
                self.pattern_is(p, ty, Type::Bool)?;
                Pat::Ctor(Ctor::Bool(*b), Vec::new())
            }
            PatternKind::Unit => {
                self.pattern_is(p, ty, Type::Unit)?;
                Pat::Ctor(Ctor::Unit, Vec::new())
            }
            // As the literal is typed as an expression: `&'static str`, a
            // subtype of every `&'a str`, so the pattern constrains no
            // region of what it's matched against.
            PatternKind::Str(s) => {
                let found = Type::Ref(Region::Static, false, Box::new(Type::Str));
                self.pattern_is(p, ty, found)?;
                Pat::Ctor(crate::exhaust::str_ctor(s), Vec::new())
            }
            PatternKind::Variant(name, targs, variant, args) => {
                let (t, i) = self.variant(name, targs, variant)?;
                let fields = variant_fields(&self.adts, &t, i);
                if let Type::Adt(symbol, ..) = &t {
                    self.uses().types.insert(symbol.clone());
                }
                self.pattern_is(p, ty, t)?;
                let Some(placed) = rest_fields(args, fields.len()) else {
                    let message = match has_rest(args) {
                        true => format!(
                            "`{}::{}` has {}, but this pattern names {} besides `..`",
                            name.name,
                            variant.name,
                            plural(fields.len(), "field"),
                            args.len() - 1,
                        ),
                        false => format!(
                            "`{}::{}` has {}, but this pattern has {}",
                            name.name,
                            variant.name,
                            plural(fields.len(), "field"),
                            args.len(),
                        ),
                    };
                    return Err(Error::ty(p.span, message));
                };
                // What `..` stands for, `_`s.
                let mut pats = vec![Pat::Wild; fields.len()];
                for (j, a) in placed {
                    pats[j] = self.pattern(a, &fields[j], by_ref, binds)?;
                }
                Pat::Ctor(Ctor::Variant(i), pats)
            }
            // Each alternative is checked separately, and they must all bind
            // the same Δ. Otherwise the arm's body could read a variable that
            // the alternative which actually matched never set.
            PatternKind::Or(alts) => {
                let outer = binds.len();
                let mut first: Option<Vec<Local>> = None;
                let mut pats = Vec::new();
                for alt in alts {
                    let mut b = binds.clone();
                    pats.push((self.pattern(alt, ty, by_ref, &mut b)?, alt.span));
                    let new = b.split_off(outer);
                    match &mut first {
                        None => first = Some(new),
                        Some(want) => {
                            if let Some(msg) = or_mismatch(want, &new) {
                                return Err(Error::ty(alt.span, msg));
                            }
                            // The same variable, bound in one more place, so
                            // with the same type.
                            for l in want.iter_mut() {
                                let m = new.iter().find(|m| m.name == l.name);
                                let m = m.expect("or_mismatch checked the names");
                                self.unify_or(&l.ty, &m.ty, alt.span, |t, u| {
                                    format!(
                                        "`{}` is `{t}` in the first alternative but `{u}` in this one",
                                        l.name
                                    )
                                })?;
                                l.sites.extend(m.sites.iter().copied());
                            }
                        }
                    }
                }
                self.warnings.extend(mergeable(p, alts));
                binds.extend(first.unwrap_or_default());
                Pat::Or(pats)
            }
            // A reference in the value's type, which `inner` matches what
            // it points to of: never one the pattern looks through, which
            // `looks_inside` leaves alone. What `inner` binds, it binds by
            // value, copied out from behind it (lemma R1 of
            // docs/129-guards.md).
            PatternKind::Ref(inner, mutable) => {
                let amp = if *mutable { "&mut" } else { "&" };
                let pointee = match self.shallow(ty) {
                    Type::Ref(_, m, pointee) if m == *mutable => *pointee,
                    Type::Ref(_, m, _) => {
                        let want = if m { "&mut" } else { "&" };
                        return Err(Error::ty(
                            p.span,
                            format!(
                                "this pattern matches a `{amp}` reference, but the value is \
                                 `{ty}`: write `{want}` for its `{amp}`"
                            ),
                        ));
                    }
                    Type::Var(_) => {
                        let what = "the type of what this reference points to".to_string();
                        let hint = "annotate the value's type".to_string();
                        let pointee = self.fresh(p.span, what, hint);
                        let t = Type::Ref(Region::Erased, *mutable, Box::new(pointee.clone()));
                        self.pattern_is(p, ty, t)?;
                        pointee
                    }
                    found => {
                        let mut message = format!(
                            "this pattern matches a `{amp}` reference, but the value is `{found}`"
                        );
                        if by_ref.is_some() {
                            message.push_str(
                                ": the pattern looks through a reference already, to get to \
                                 it, so what it binds there is a reference; leave out the `&`",
                            );
                        }
                        return Err(Error::ty(p.span, message));
                    }
                };
                self.pattern(inner, &pointee, None, binds)?
            }
            PatternKind::Struct(name, targs, field_pats, rest) => {
                let t = self.struct_type(name, targs)?;
                let fields = struct_fields(&self.adts, &t).expect("a struct");
                let Type::Adt(symbol, ..) = &t else {
                    unreachable!("a struct")
                };
                let symbol = symbol.clone();
                self.not_intrinsic(&symbol, name.span)?;
                self.uses().types.insert(symbol.clone());
                self.pattern_is(p, ty, t.clone())?;
                self.typed.struct_pats.insert(p.id, t);
                // Fields left out of the pattern match anything.
                let mut args = vec![Pat::Wild; fields.len()];
                let mut given = vec![false; fields.len()];
                for fp in field_pats {
                    let Some(i) = fields.iter().position(|(f, _)| *f == fp.name.name) else {
                        let e = Error::ty(
                            fp.name.span,
                            format!("`{}` has no field `{}`", name.name, fp.name.name),
                        );
                        let struct_ty = self.typed.struct_pats[&p.id].clone();
                        let meant = self.meant_name_of(&struct_ty, &fp.name, None);
                        return Err(Meant::or_not(meant, e));
                    };
                    if given[i] {
                        return Err(Error::ty(
                            fp.name.span,
                            format!("field `{}` is mentioned twice", fp.name.name),
                        ));
                    }
                    given[i] = true;
                    self.field_visible(&symbol, &fp.name)?;
                    self.note_field(&symbol, &fp.name, &fields[i].1);
                    args[i] = self.pattern(&fp.pat, &fields[i].1, by_ref, binds)?;
                    // `P { x }` or `P { mut x }`: the parser made the pattern
                    // out of the field's name, so it ends where the name does.
                    if fp.pat.span.end == fp.name.span.end
                        && let Some(site) = binds.last_mut().and_then(|l| l.sites.first_mut())
                    {
                        site.shorthand = Some(fp.pat.span.start);
                    }
                }
                if let Some(i) = given.iter().position(|g| !g)
                    && !rest
                {
                    return Err(Error::ty(
                        p.span,
                        format!(
                            "pattern does not mention field `{}`; add it, or `..` to ignore the rest",
                            fields[i].0
                        ),
                    ));
                }
                Pat::Ctor(Ctor::Struct, args)
            }
            // An array of exactly as many values as there are patterns: a
            // length that's a const parameter isn't one (lemma A6 of
            // docs/22-arrays.md).
            // A tuple's fields, each by the pattern in its place: a struct
            // pattern of the struct it's taken for, every field mentioned
            // (lemma T1 of docs/58-tuples.md).
            // With `..`, the tuple's type says how many values it stands
            // for, so it must be known here.
            PatternKind::Tuple(pats) if has_rest(pats) => {
                let k = pats.len() - 1;
                let elems = match self.shallow(ty) {
                    Type::Tuple(ts) => ts,
                    Type::Var(_) => {
                        return Err(Error::ty(
                            p.span,
                            "the type of this tuple isn't known here, so neither is how many \
                             values `..` stands for; say what it is",
                        ));
                    }
                    _ => Vec::new(),
                };
                let Some(placed) = rest_fields(pats, elems.len()).filter(|_| elems.len() >= 2)
                else {
                    return Err(Error::ty(
                        p.span,
                        format!(
                            "this pattern is for a tuple of at least {} values, but the value \
                             is `{}`",
                            k.max(2),
                            self.solved(ty)
                        ),
                    ));
                };
                let mut args = vec![Pat::Wild; elems.len()];
                for (j, q) in placed {
                    args[j] = self.pattern(q, &elems[j], by_ref, binds)?;
                }
                Pat::Ctor(Ctor::Struct, args)
            }
            // A slice, always behind a reference: of exactly as many values
            // as there are patterns, or, with a `..` among them, of at least
            // as many (docs/143-slice-patterns.md).
            PatternKind::Array(pats) if let Type::Slice(elem) = self.shallow(ty) => {
                let (front, rest) = slice_parts(pats);
                let mut args = Vec::new();
                for q in front {
                    args.push(self.pattern(q, &elem, by_ref, binds)?);
                }
                let Some((name, back)) = rest else {
                    return Ok(Pat::Ctor(Ctor::Len(args.len()), args));
                };
                if let Some(name) = name {
                    if by_ref.is_none() {
                        return Err(Error::ty(
                            name.span,
                            format!(
                                "what `..` stands for here is a `{}`, which can only be behind a \
                                 reference: leave out the `&` before the `[`, and what the \
                                 pattern binds is borrowed",
                                self.solved(ty)
                            ),
                        ));
                    }
                    self.pattern(name, ty, by_ref, binds)?;
                }
                for q in back {
                    args.push(self.pattern(q, &elem, by_ref, binds)?);
                }
                Pat::Ctor(Ctor::AtLeast(front.len(), back.len()), args)
            }
            // The same of an array's, whose length must be a number (lemma
            // A6 of docs/22-arrays.md).
            PatternKind::Array(pats) if has_rest(pats) => {
                let k = pats.len() - 1;
                let (elem, len) = match self.shallow(ty) {
                    Type::Array(elem, len) => match self.shallow(&len) {
                        Type::Nat(n) => (*elem, usize::try_from(n).ok()),
                        _ => (*elem, None),
                    },
                    Type::Var(_) => {
                        return Err(Error::ty(
                            p.span,
                            "the type of this array or slice isn't known here, so neither is how \
                             many values `..` stands for; say what it is",
                        ));
                    }
                    _ => (Type::Unit, None),
                };
                let Some(placed) = len.and_then(|n| rest_fields(pats, n)) else {
                    let message = array_wanted(&format!("at least {k}"), &self.solved(ty));
                    return Err(Error::ty(p.span, message));
                };
                if let (_, Some((Some(name), _))) = slice_parts(pats) {
                    return Err(Error::ty(
                        name.span,
                        "only what's left of a slice can have a name, not of an array: match on \
                         the array's `as_slice()`, whose `..` is a slice",
                    ));
                }
                let mut args = vec![Pat::Wild; len.expect("a length")];
                for (j, q) in placed {
                    args[j] = self.pattern(q, &elem, by_ref, binds)?;
                }
                Pat::Ctor(Ctor::Struct, args)
            }
            PatternKind::Tuple(pats) => {
                let k = pats.len();
                let elems = match self.shallow(ty) {
                    Type::Tuple(ts) if ts.len() == k => ts,
                    _ => {
                        let elems: Vec<Type> = (0..k)
                            .map(|_| {
                                self.fresh(
                                    p.span,
                                    "the type of this tuple's value".into(),
                                    "say what it is".into(),
                                )
                            })
                            .collect();
                        let found = Type::Tuple(elems.clone());
                        self.unify_or(&found, ty, p.span, |_, ty| {
                            format!(
                                "this pattern is for a tuple of {k} values, but the value is `{ty}`"
                            )
                        })?;
                        elems
                    }
                };
                let mut args = Vec::new();
                for (q, t) in pats.iter().zip(&elems) {
                    args.push(self.pattern(q, t, by_ref, binds)?);
                }
                Pat::Ctor(Ctor::Struct, args)
            }
            PatternKind::Array(pats) => {
                let k = pats.len();
                let elem = self.fresh(
                    p.span,
                    "the type of this array's values".into(),
                    "say what it is".into(),
                );
                let found = Type::Array(Box::new(elem.clone()), Box::new(Type::Nat(k as u64)));
                let k = k.to_string();
                self.unify_or(&found, ty, p.span, |_, ty| array_wanted(&k, ty))?;
                let mut args = Vec::new();
                for q in pats {
                    args.push(self.pattern(q, &elem, by_ref, binds)?);
                }
                Pat::Ctor(Ctor::Struct, args)
            }
        })
    }

    /// Unifies the type `ty` a pattern should match with the type `found` it
    /// does match.
    /// Requires `ty`, what pattern `p` matches, to be an integer type, as
    /// the integers `values` it's written with must fit in. Gives its
    /// least and greatest values, which an end of a range left open runs
    /// to. If the type isn't known yet, or is a type parameter, they're
    /// all an integer type can have, from the least `i64` to the greatest
    /// `u64`, as nothing narrower is sure to be covered.
    /// A literal pattern of `values`, written as `lit`s, matching a `ty`:
    /// the least and greatest values of its type.
    fn int_pattern(
        &mut self,
        p: &Pattern,
        ty: &Type,
        values: &[i128],
        lit: Lit,
    ) -> Result<Ends, Error> {
        // A character is one, and needs no checking: the lexer did.
        if lit == Lit::Char {
            self.pattern_is(p, ty, Type::Char)?;
            return Ok((0, 0x10FFFF));
        }
        if lit == Lit::Byte {
            self.pattern_is(p, ty, Type::Int(IntTy::U8))?;
        }
        let int = self.fresh_int(p.span, String::new(), String::new());
        self.unify_or(&int, ty, p.span, |found, ty| {
            format!("expected `{ty}`, found `{found}`")
        })?;
        for &value in values {
            self.literals.push(super::Literal {
                float: None,
                node: p.id,
                span: p.span,
                value,
                ty: ty.clone(),
            });
        }
        Ok(match self.solved(ty) {
            Type::Int(t) => t.range_64(),
            _ => (IntTy::I64.range_64().0, IntTy::U64.range_64().1),
        })
    }

    fn pattern_is(&mut self, p: &Pattern, ty: &Type, found: Type) -> Result<(), Error> {
        self.unify_or(&found, ty, p.span, |found, ty| {
            format!("expected `{ty}`, found `{found}`")
        })
    }
}

/// That a pattern in `[..]`, of `values` of them, can't match a `found`.
fn array_wanted(values: &str, found: &Type) -> String {
    let what = match found {
        Type::Array(..) => "an array",
        _ => "an array or a slice",
    };
    format!("this pattern is for {what} of {values}, but the value is `{found}`")
}

/// Why an or-pattern alternative's bindings `b` don't have the same names as
/// the first alternative's `a`, if they don't.
fn or_mismatch(a: &[Local], b: &[Local]) -> Option<String> {
    for Local { name, .. } in a {
        if !b.iter().any(|l| l.name == *name) {
            return Some(format!("`{name}` is not bound in this alternative"));
        }
    }
    let extra = b.iter().find(|l| !a.iter().any(|m| m.name == l.name))?;
    Some(format!(
        "`{}` is bound in this alternative but not in the first",
        extra.name
    ))
}

/// How a const pattern's value is written, for messages: `N`, `m::N`.
fn const_name(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Var(name, _) => name.clone(),
        ExprKind::Variant(ty, _, name, ..) => format!("{}::{}", ty.name, name.name),
        _ => "the const".to_string(),
    }
}
