//! Bounded, deterministic soundness checks against an independent finite
//! model. Incompleteness is allowed: only a successful proof is a promise.

use super::*;

const SEEDS: [u64; 2] = [0x7465_7374_5f54, 0xc0ff_ee12_3456_789a];
const CASES_PER_SEED: usize = 128;

struct Generator(u64);

impl Generator {
    fn pick(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((self.0 >> 32) % n as u64) as usize
    }

    fn formula(&mut self, depth: usize, large: bool) -> Formula {
        match if depth == 0 { 0 } else { self.pick(6) } {
            0 => {
                // With x,y in -2..=2 and b in 0..=1, evaluating even
                // three large terms plus the constant fits in i128.
                // Elimination's intermediate products need not fit.
                let big = i128::MAX / 64;
                let coefficients = if large {
                    [-big, -big + 1, -1, 0, 1, big - 1, big]
                } else {
                    [-3, -2, -1, 0, 1, 2, 3]
                };
                let mut terms = Vec::new();
                for v in 0..3 {
                    let c = coefficients[self.pick(coefficients.len())];
                    if c != 0 {
                        terms.push((v, c));
                    }
                }
                let lin = Lin {
                    terms,
                    k: coefficients[self.pick(coefficients.len())],
                };
                if self.pick(2) == 0 {
                    Formula::Le(lin)
                } else {
                    Formula::Eq(lin)
                }
            }
            1 => self.formula(depth - 1, large).not(),
            2 => Formula::and([
                self.formula(depth - 1, large),
                self.formula(depth - 1, large),
            ]),
            3 => Formula::or([
                self.formula(depth - 1, large),
                self.formula(depth - 1, large),
            ]),
            4 => Formula::iff(Formula::holds(2), self.formula(depth - 1, large)),
            _ => [Formula::True, Formula::False][self.pick(2)].clone(),
        }
    }
}

// Evaluate the syntax directly, without normalisation, substitution,
// rounding, or any of the solver's linear-arithmetic helpers.
fn eval(f: &Formula, values: [i128; 3]) -> bool {
    match f {
        Formula::True => true,
        Formula::False => false,
        Formula::Le(l) | Formula::Eq(l) => {
            let value = l
                .terms
                .iter()
                .fold(l.k, |sum, &(v, c)| sum + c * values[v as usize]);
            if matches!(f, Formula::Le(_)) {
                value <= 0
            } else {
                value == 0
            }
        }
        Formula::Not(f) => !eval(f, values),
        Formula::And(fs) => fs.iter().all(|f| eval(f, values)),
        Formula::Or(fs) => fs.iter().any(|f| eval(f, values)),
    }
}

fn counterexample(facts: &[Formula], goal: &Formula) -> Option<[i128; 3]> {
    for x in -2..=2 {
        for y in -2..=2 {
            for b in 0..=1 {
                let values = [x, y, b];
                if facts.iter().all(|f| eval(f, values)) && !eval(goal, values) {
                    return Some(values);
                }
            }
        }
    }
    None
}

#[test]
fn generated_proofs_agree_with_finite_models() {
    let kinds = [
        Kind::Int(Lin::constant(-2), Lin::constant(2)),
        Kind::Bound(-2, 2),
        Kind::Bool,
    ];
    let mut proved = [0; 2];
    let mut disproved = [0; 2];
    let mut arithmetic_limits = 0;
    for (mode, large) in [false, true].into_iter().enumerate() {
        for seed in SEEDS {
            let mut generator = Generator(seed);
            for n in 0..CASES_PER_SEED {
                let mut facts: Vec<_> = (0..generator.pick(4))
                    .map(|_| generator.formula(2, large))
                    .collect();
                let goal = generator.formula(2, large);
                let witness = counterexample(&facts, &goal);
                if witness.is_some() {
                    disproved[mode] += 1;
                }
                // Reverse assumptions as well: the finite model is the
                // same, even when a different elimination path gives up.
                for reversed in [false, true] {
                    if reversed {
                        facts.reverse();
                    }
                    let context = format!(
                        "seed {seed:#x}, case {n}, large {large}, reversed {reversed}\n\
                         facts: {facts:?}\ngoal: {goal:?}\ncounterexample: {witness:?}"
                    );
                    let result = std::panic::catch_unwind(|| valid(&facts, &goal, &kinds))
                        .unwrap_or_else(|panic| {
                            let why = panic
                                .downcast_ref::<String>()
                                .map(String::as_str)
                                .or_else(|| panic.downcast_ref::<&str>().copied())
                                .unwrap_or("non-string panic");
                            panic!("{context}\nsolver panicked: {why}");
                        });
                    if result.is_ok() {
                        assert!(witness.is_none(), "{context}\nproved a false implication");
                        proved[mode] += 1;
                    }
                    if result == Err(Failure::ArithmeticLimit) {
                        arithmetic_limits += 1;
                    }
                }
            }
        }
    }
    // Guard against an accidentally vacuous generator or one that never
    // reaches the checked-arithmetic fallback.
    assert!(proved.into_iter().all(|n| n >= 20), "{proved:?}");
    assert!(disproved.into_iter().all(|n| n >= 20), "{disproved:?}");
    assert!(arithmetic_limits >= 20, "{arithmetic_limits}");
}

#[test]
fn generated_extreme_atoms_never_prove_a_false_implication() {
    // x is 0 or 1, so each atom can be evaluated exactly even at MIN/MAX.
    // Generate both extreme coefficients and extreme constant offsets.
    let kinds = [Kind::Bound(0, 1)];
    let edges = [i128::MIN, i128::MIN + 1, -1, 0, 1, i128::MAX - 1, i128::MAX];
    for edge in edges {
        for (coefficient, constant) in [(edge, 0), (0, edge)] {
            for equality in [false, true] {
                let lin = Lin {
                    terms: if coefficient == 0 {
                        vec![]
                    } else {
                        vec![(0, coefficient)]
                    },
                    k: constant,
                };
                let atom = if equality {
                    Formula::Eq(lin)
                } else {
                    Formula::Le(lin)
                };
                for negated in [false, true] {
                    let fact = if negated {
                        atom.clone().not()
                    } else {
                        atom.clone()
                    };
                    for target in 0..=1 {
                        let goal = Formula::eq(&Lin::var(0), &Lin::constant(target)).unwrap();
                        // A fact satisfying the other x value is a concrete
                        // counterexample to x == target.
                        if eval(&fact, [1 - target, 0, 0]) {
                            assert!(
                                valid(std::slice::from_ref(&fact), &goal, &kinds).is_err(),
                                "fact: {fact:?}, goal: {goal:?}"
                            );
                        }
                        // Exercise extreme atoms in the goal's negation too.
                        if !eval(&fact, [target, 0, 0]) {
                            assert!(
                                valid(&[goal], &fact, &kinds).is_err(),
                                "false goal: {fact:?}, x = {target}"
                            );
                        }
                    }
                }
            }
        }
    }
}

/// Products of four integers in -2..=2, each the variable `product`
/// makes, evaluated as its factors' product: random equations between
/// atoms and products, as chains of equal factors and factors that are
/// products, and goals about products. Whatever the procedure proves,
/// the finite model must have no counterexample to (docs/109).
#[test]
fn generated_products_agree_with_finite_models() {
    const ATOMS: u32 = 4;
    let mut kinds: Vec<Kind> = (0..ATOMS)
        .map(|_| Kind::Int(Lin::constant(-2), Lin::constant(2)))
        .collect();
    let mut products = Vec::new();
    for u in 0..ATOMS {
        for v in u..ATOMS {
            products.push((product(&mut kinds, u, v), u, v));
        }
    }
    let value = |v: Var, x: [i128; 4]| -> i128 {
        match products.iter().find(|&&(p, ..)| p == v) {
            Some(&(_, a, b)) => x[a as usize] * x[b as usize],
            None => x[v as usize],
        }
    };
    let eval = |f: &Formula, x: [i128; 4]| -> bool {
        fn go(f: &Formula, val: &dyn Fn(Var) -> i128) -> bool {
            match f {
                Formula::True => true,
                Formula::False => false,
                Formula::Le(l) | Formula::Eq(l) => {
                    let s = l.terms.iter().fold(l.k, |s, &(v, c)| s + c * val(v));
                    if matches!(f, Formula::Le(_)) {
                        s <= 0
                    } else {
                        s == 0
                    }
                }
                Formula::Not(f) => !go(f, val),
                Formula::And(fs) => fs.iter().all(|f| go(f, val)),
                Formula::Or(fs) => fs.iter().any(|f| go(f, val)),
            }
        }
        go(f, &|v| value(v, x))
    };
    let mut generator = Generator(0x7072_6f64_7563_7473);
    let var = |g: &mut Generator| -> Var {
        match g.pick(2) {
            0 => g.pick(ATOMS as usize) as Var,
            _ => products[g.pick(products.len())].0,
        }
    };
    let atom = |g: &mut Generator| -> Formula {
        let (a, b) = (var(g), var(g));
        match g.pick(4) {
            0 | 1 => Formula::eq(&Lin::var(a), &Lin::var(b)).expect("small"),
            2 => Formula::le(&Lin::var(a), &Lin::var(b)).expect("small"),
            _ => Formula::eq(&Lin::var(a), &Lin::var(b).plus(1).expect("small")).expect("small"),
        }
    };
    let (mut proved, mut product_goals) = (0, 0);
    for n in 0..2048 {
        let facts: Vec<Formula> = (0..1 + generator.pick(4))
            .map(|_| match generator.pick(6) {
                0 => atom(&mut generator).not(),
                1 => Formula::or([atom(&mut generator), atom(&mut generator)]),
                _ => atom(&mut generator),
            })
            .collect();
        let goal = atom(&mut generator);
        let mut witness = None;
        'search: for a in -2..=2 {
            for b in -2..=2 {
                for c in -2..=2 {
                    for d in -2..=2 {
                        let x = [a, b, c, d];
                        if facts.iter().all(|f| eval(f, x)) && !eval(&goal, x) {
                            witness = Some(x);
                            break 'search;
                        }
                    }
                }
            }
        }
        if valid(&facts, &goal, &kinds).is_ok() {
            assert!(
                witness.is_none(),
                "case {n}: proved a false implication\nfacts: {facts:?}\ngoal: {goal:?}\n\
                 counterexample: {witness:?}"
            );
            proved += 1;
            let mut vs = Vec::new();
            goal.vars(&mut vs);
            if vs.iter().filter(|&&v| v >= ATOMS).count() >= 2 {
                product_goals += 1;
            }
        }
    }
    assert!(proved >= 100, "{proved}");
    assert!(product_goals >= 20, "{product_goals}");
}

/// What a lemma follows from, under splits: random disjunctions of the
/// bounds, signs and equations lemmas are made of, of four integers in
/// -2..=2 and their products, with goals that compare a product with a
/// sum. A proof refutes a case with a lemma that holds only by the
/// alternatives its case took; if the lemma said it depended on fewer
/// splits than it does, the case's siblings would be skipped as refuted,
/// and a sibling that can hold would be missed: the finite model has a
/// counterexample to every goal proved that way (lemma L4 of
/// docs/61-proof-search.md).
#[test]
fn generated_lemmas_say_what_they_follow_from() {
    const ATOMS: u32 = 4;
    let mut kinds: Vec<Kind> = (0..ATOMS)
        .map(|_| Kind::Int(Lin::constant(-2), Lin::constant(2)))
        .collect();
    let mut products = Vec::new();
    for u in 0..ATOMS {
        for v in u..ATOMS {
            products.push((product(&mut kinds, u, v), u, v));
        }
    }
    let value = |v: Var, x: [i128; 4]| -> i128 {
        match products.iter().find(|&&(p, ..)| p == v) {
            Some(&(_, a, b)) => x[a as usize] * x[b as usize],
            None => x[v as usize],
        }
    };
    let holds = |f: &Formula, x: [i128; 4]| -> bool {
        fn go(f: &Formula, val: &dyn Fn(Var) -> i128) -> bool {
            match f {
                Formula::True => true,
                Formula::False => false,
                Formula::Le(l) | Formula::Eq(l) => {
                    let s = l.terms.iter().fold(l.k, |s, &(v, c)| s + c * val(v));
                    if matches!(f, Formula::Le(_)) {
                        s <= 0
                    } else {
                        s == 0
                    }
                }
                Formula::Not(f) => !go(f, val),
                Formula::And(fs) => fs.iter().all(|f| go(f, val)),
                Formula::Or(fs) => fs.iter().any(|f| go(f, val)),
            }
        }
        go(f, &|v| value(v, x))
    };
    let mut g = Generator(0x6465_7073_6f66_6c65);
    let x = |g: &mut Generator| Lin::var(g.pick(ATOMS as usize) as Var);
    let k = |g: &mut Generator| Lin::constant(g.pick(5) as i128 - 2);
    // What a lemma is made of: a factor's bound, its sign, or its being
    // equal to another variable, or another plus one.
    let fact = |g: &mut Generator| -> Formula {
        let (a, b) = (x(g), x(g));
        let f = match g.pick(7) {
            0 => Formula::le(&a, &k(g)),
            1 => Formula::le(&k(g), &a),
            2 => Formula::eq(&a, &k(g)),
            3 => Formula::le(&Lin::constant(0), &a),
            4 => Formula::le(&a, &Lin::constant(0)),
            5 => Formula::eq(&a, &b),
            _ => Formula::eq(&a, &b.plus(1).expect("small")),
        };
        f.expect("small")
    };
    let p = |g: &mut Generator| Lin::var(products[g.pick(products.len())].0);
    let (mut proved, mut split) = (0, 0);
    for n in 0..4096 {
        let mut facts = Vec::new();
        for _ in 0..1 + g.pick(3) {
            facts.push(match g.pick(3) {
                0 => fact(&mut g),
                1 => Formula::or([fact(&mut g), fact(&mut g)]),
                _ => Formula::or([
                    Formula::and([fact(&mut g), fact(&mut g)]),
                    Formula::and([fact(&mut g), fact(&mut g)]),
                ]),
            });
        }
        let (a, b) = (p(&mut g), x(&mut g));
        let goal = match g.pick(5) {
            0 => Formula::le(&a, &b),
            1 => Formula::le(&b, &a),
            2 => Formula::le(&a, &b.scale(2).expect("small")),
            3 => Formula::eq(&a, &p(&mut g)),
            _ => Formula::le(&a, &k(&mut g)),
        }
        .expect("small");
        let mut witness = None;
        'search: for a in -2..=2 {
            for b in -2..=2 {
                for c in -2..=2 {
                    for d in -2..=2 {
                        let x = [a, b, c, d];
                        if facts.iter().all(|f| holds(f, x)) && !holds(&goal, x) {
                            witness = Some(x);
                            break 'search;
                        }
                    }
                }
            }
        }
        if valid(&facts, &goal, &kinds).is_ok() {
            assert!(
                witness.is_none(),
                "case {n}: proved a false implication\nfacts: {facts:?}\ngoal: {goal:?}\n\
                 counterexample: {witness:?}"
            );
            proved += 1;
            if facts.iter().any(|f| matches!(f, Formula::Or(_))) {
                split += 1;
            }
        }
    }
    assert!(proved >= 300, "{proved}");
    assert!(split >= 150, "{split}");
}
