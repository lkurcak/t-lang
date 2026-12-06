// T's own keywords, `with`, `ensures`, `invariant`, `law`, `effect`,
// `sealed`, `unsized`, `export` and `unless`, are names wherever a name can
// be (docs/125-keywords-as-names.md). Each is the keyword only where no name
// can be, or where the token after it says it's no name. Rust's keywords
// stay reserved.

// A module, a function and its parameters.
export mod sealed {
    export fn with(effect: u8, law: u8) -> u8 with {} {
        if effect < 100 && law < 100 { effect + law } else { 0 }
    }
}

use sealed::with;

// A field, written by its name alone, and one that's `export`, beside one
// named `export`.
export mod fields {
    #[derive(Copy, Discard)]
    export struct Settings { export ensures: u8, export export: u8, export invariant: u8 }

    impl Settings {
        /// An associated function named `with`, as t-libs' `Adam::with`
        /// wanted to be.
        export fn with(ensures: u8) -> Settings with {} {
            Settings { ensures, export: 2, invariant: 3 }
        }

        export fn sealed(&self) -> u8 with {} {
            if self.export < 10 && self.invariant < 10 { self.export + self.invariant } else { 0 }
        }
    }
}

use fields::Settings;

// A type and type parameters, lowercase where that's allowed. A variant
// starts with an uppercase letter, so it's never one of the words.
#[allow(non_camel_case_types)]
#[derive(Copy, Discard)]
enum law { Export, With(u8) }

#[allow(non_camel_case_types)]
fn first<effect: Copy, unsized>(e: effect, _u: &unsized) -> effect { e }

#[allow(non_camel_case_types)]
fn pick<T: Copy, ensures: Copy>(t: T, _e: ensures) -> T where T: Discard, ensures: Discard { t }

// An effect parameter named `with`, said by `with`.
fn apply<effect with, F: Fn() -> u8 with with + Discard>(f: F) -> u8 with with { f() }

// A trait's methods, and a sealed trait.
sealed trait Kind {
    fn effect(&self) -> u8;
    fn law(&self) -> u8 { self.effect() }
}

impl Kind for law {
    fn effect(&self) -> u8 {
        match self {
            law::Export => 1,
            law::With(n) => *n,
        }
    }
}

// A condition, and what a function ensures, naming parameters that are
// words.
fn div(n: u8, with: u8) -> u8 with panic if with == 0 { n / with }

fn grow(v: &mut Settings, unless: u8) ensures v.ensures == unless {
    v.ensures = unless;
}

// After a `,` in a `where`, `ensures` begins what's ensured when no `:`
// follows, beside a parameter named `ensures`. (Laid out by hand: `t fmt`
// leaves out the comma.)
fn set<T: Copy>(v: &mut Settings, _t: T, ensures: u8) where T: Discard, ensures v.ensures == ensures {
    v.ensures = ensures;
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&with(1, 2))?; // expect: 3
    let mut s = Settings::with(1);
    out.line(&s.sealed())?; // expect: 5
    grow(&mut s, 7);
    out.line(&s.ensures)?;            // expect: 7
    set(&mut s, 0u8, 8);
    out.line(&s.ensures)?;            // expect: 8
    out.line(&law::With(4).law())?;   // expect: 4
    out.line(&law::Export.effect())?; // expect: 1
    out.line(&first(6u8, &[1u8]))?;   // expect: 6
    out.line(&pick(8u8, 0u8))?;       // expect: 8
    out.line(&apply(|| 9))?;          // expect: 9
    out.line(&div(10, 5))?;           // expect: 2

    // Variables, and a loop's head and invariant.
    let mut invariant = 0u8;
    let effect = true;
    while effect && invariant < 3 invariant invariant <= 3 {
        invariant += 1;
    }
    out.line(&invariant)?; // expect: 3
    let mut unsized = 0u8;
    for with in 0u8..4 invariant unsized < 4 {
        unsized = with;
    }
    out.line(&unsized)?; // expect: 3
    let export = |sealed: u8| sealed + 1;
    out.line(&export(10))?; // expect: 11
    let law = Some(12u8);
    if let Some(ensures) = law {
        out.line(&ensures)?; // expect: 12
    }
    let unless = 13u8;
    out.line(&f"{unless} {invariant}")?; // expect: 13 3
    Ok(())
}
