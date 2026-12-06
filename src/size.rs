//! How many bytes a value of a type takes, as the C backend lays it out
//! (`cgen::Gen::define`), on a machine whose `usize` is 32 bits and on one
//! whose is 64, and which types' values would take more than that
//! machine's greatest `isize`: those are refused (lemma A7 of
//! docs/22-arrays.md). The checker asks of the program's own types
//! (`check/sizes.rs`), and lowering of every copy (`too_big`).
//!
//! The C is the same on both machines: a pointer is a word, as are a
//! `usize` and an `isize`, a slice's length is a `uint64_t`, and every
//! scalar is aligned to its size, as on every 64-bit machine the backend
//! builds for, and on 32-bit ARM and RISC-V. Where a machine aligns less
//! (x86's 32-bit `uint64_t`, to 4 in a struct), its values take no more.

use crate::error::{Error, Span};
use crate::intrinsic::IntrinsicType;
use crate::mono::Shape;
use crate::types::Type;
use std::collections::{HashMap, HashSet};

/// A hash of types quicker than the standard library's, which tens of
/// thousands of them would take milliseconds to: rustc's `FxHasher`, as a
/// type's hash needs to resist no one.
#[derive(Default)]
struct Fx(u64);

impl std::hash::Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for w in words {
            self.write_u64(u64::from_le_bytes(*w));
        }
        for &b in rest {
            self.write_u64(u64::from(b));
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn write_u8(&mut self, n: u8) {
        self.write_u64(u64::from(n));
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
}

type FxBuild = std::hash::BuildHasherDefault<Fx>;

/// The machines: a word of 4 bytes, and of 8.
const WORDS: [u128; 2] = [4, 8];

/// The most bytes a value takes on each machine: its greatest `isize`, as
/// C's `ptrdiff_t`, which an offset into it must fit.
const GREATEST: [u128; 2] = [i32::MAX as u128, i64::MAX as u128];

/// How many bytes a value takes on each machine, and what its address must
/// be a multiple of. Sizes saturate, past any machine's greatest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    size: [u128; 2],
    align: [u128; 2],
}

impl Layout {
    fn scalar(n: u128) -> Layout {
        Layout {
            size: [n, n],
            align: [n, n],
        }
    }

    fn word() -> Layout {
        Layout {
            size: WORDS,
            align: WORDS,
        }
    }

    /// A C struct of `fields`, in order, each at the first offset its
    /// alignment allows; one of none is given a byte (`uint8_t _`).
    fn of_struct(fields: &[Layout]) -> Layout {
        if fields.is_empty() {
            return Layout::scalar(1);
        }
        let mut out = Layout::scalar(1);
        for m in 0..2 {
            let mut at = 0u128;
            for f in fields {
                at = round_up(at, f.align[m]).saturating_add(f.size[m]);
                out.align[m] = out.align[m].max(f.align[m]);
            }
            out.size[m] = round_up(at, out.align[m]);
        }
        out
    }

    /// A C union of `members`: as big as the biggest, aligned as the most
    /// aligned.
    fn of_union(members: &[Layout]) -> Layout {
        let mut out = Layout::scalar(1);
        for m in 0..2 {
            out.align[m] = members.iter().map(|l| l.align[m]).fold(1, u128::max);
            let most = members.iter().map(|l| l.size[m]).fold(0, u128::max);
            out.size[m] = round_up(most, out.align[m]);
        }
        out
    }

    /// `n` of these one after another, as an array's C array holds them.
    fn times(self, n: u64) -> Layout {
        Layout {
            size: self.size.map(|s| s.saturating_mul(u128::from(n))),
            align: self.align,
        }
    }

    /// The first machine, by its index in `WORDS`, on which a value would
    /// take more than its greatest `isize`, if there's one.
    pub(crate) fn too_big(&self) -> Option<usize> {
        (0..2).find(|&m| self.size[m] > GREATEST[m])
    }
}

fn round_up(n: u128, to: u128) -> u128 {
    n.div_ceil(to).saturating_mul(to)
}

/// What a value of a type holds, and a length is, where that isn't the
/// type itself: the checker's, from what's declared, at the type's
/// arguments, as far as they're known; lowering's, from each copy's shape.
pub(crate) trait Held {
    /// What struct, enum or closure type `t` holds, if that's known.
    fn held(&self, t: &Type) -> Option<Shape>;

    /// Length `n`, if it's known: a `Nat`'s, or a const's whose value is.
    fn length(&self, n: &Type) -> Option<u64>;
}

/// The layouts of types, and which are too big, as `held` says what's in
/// them. Every type it keeps has its regions erased, which a layout doesn't
/// depend on.
pub(crate) struct Sizes<'h, H: Held> {
    held: &'h H,
    /// Each type's layout worked out so far, `None` where it isn't known.
    layouts: HashMap<Type, Option<Layout>, FxBuild>,
    /// What each struct, enum and closure type asked of `held` holds.
    shapes: HashMap<Type, Option<std::rc::Rc<Shape>>, FxBuild>,
    /// The types `too_big` has looked in, and every type in them.
    seen: HashSet<Type, FxBuild>,
}

impl<'h, H: Held> Sizes<'h, H> {
    pub(crate) fn new(held: &'h H) -> Sizes<'h, H> {
        Sizes {
            held,
            layouts: HashMap::default(),
            shapes: HashMap::default(),
            seen: HashSet::default(),
        }
    }

    /// A type in `t` whose values would take more than a machine's
    /// greatest `isize`, and its layout, innermost first: in its parts, the
    /// types its structs and enums hold, behind references too, as C has a
    /// struct for each, or `t` itself. `None` if each one it knows the
    /// layout of fits, or it's looked in `t` already.
    pub(crate) fn too_big(&mut self, t: &Type) -> Option<(Type, Layout)> {
        self.look(&t.erased())
    }

    /// `too_big`, of `t`, whose regions are erased.
    fn look(&mut self, t: &Type) -> Option<(Type, Layout)> {
        // A scalar holds nothing, and fits.
        if t.parts().next().is_none() && !matches!(t, Type::Adt(..)) {
            return None;
        }
        if self.seen.contains(t) {
            return None;
        }
        self.seen.insert(t.clone());
        for p in t.parts() {
            if let Some(found) = self.look(p) {
                return Some(found);
            }
        }
        if let Some(shape) = self.shape(t) {
            let held: Vec<&Type> = match &*shape {
                Shape::Struct(fs) | Shape::Closure(fs) => fs.iter().collect(),
                Shape::Enum(vs) => vs.iter().flat_map(|(_, fs)| fs).collect(),
                Shape::Intrinsic => Vec::new(),
            };
            for f in held {
                if let Some(found) = self.look(f) {
                    return Some(found);
                }
            }
        }
        let layout = self.layout(t)?;
        layout.too_big().map(|_| (t.clone(), layout))
    }

    /// What struct, enum or closure type `t` holds, its regions erased, as
    /// `held` says.
    fn shape(&mut self, t: &Type) -> Option<std::rc::Rc<Shape>> {
        if !matches!(t, Type::Adt(..)) {
            return None;
        }
        if let Some(known) = self.shapes.get(t) {
            return known.clone();
        }
        let erased = |fs: &[Type]| fs.iter().map(Type::erased).collect();
        let shape = self.held.held(t).map(|s| {
            std::rc::Rc::new(match s {
                Shape::Struct(fs) => Shape::Struct(erased(&fs)),
                Shape::Closure(fs) => Shape::Closure(erased(&fs)),
                Shape::Enum(vs) => {
                    Shape::Enum(vs.into_iter().map(|(n, fs)| (n, erased(&fs))).collect())
                }
                Shape::Intrinsic => Shape::Intrinsic,
            })
        });
        self.shapes.insert(t.clone(), shape.clone());
        shape
    }

    /// How a value of `t`, whose regions are erased, is laid out, if that's
    /// known: if every type it holds by value is known, and every length.
    fn layout(&mut self, t: &Type) -> Option<Layout> {
        if let Some(&known) = self.layouts.get(t) {
            return known;
        }
        let layout = self.work_out(t);
        self.layouts.insert(t.clone(), layout);
        layout
    }

    fn work_out(&mut self, t: &Type) -> Option<Layout> {
        Some(match t {
            Type::Int(i) => match i.bits() {
                Some(b) => Layout::scalar(u128::from(b / 8)),
                None => Layout::word(),
            },
            Type::Float(f) => Layout::scalar(match f {
                crate::types::FloatTy::F32 => 4,
                crate::types::FloatTy::F64 => 8,
            }),
            Type::Bool => Layout::scalar(1),
            Type::Char => Layout::scalar(4),
            // `t_unit`, a struct of a byte.
            Type::Unit | Type::Never => Layout::scalar(1),
            // An address and a `uint64_t` length.
            Type::Ref(_, _, inner) | Type::Box(inner)
                if matches!(**inner, Type::Slice(_) | Type::Str) =>
            {
                Layout::of_struct(&[Layout::word(), Layout::scalar(8)])
            }
            // A reference to an `unsized` parameter: one or the other.
            Type::Ref(_, _, inner) | Type::Box(inner) if inner.is_unsized() => return None,
            Type::Ref(..) | Type::Box(_) | Type::Fn(_) => Layout::word(),
            Type::Array(e, n) => match self.held.length(n)? {
                0 => Layout::scalar(1),
                n => self.layout(e)?.times(n),
            },
            Type::Tuple(ts) => self.of_struct(ts)?,
            Type::Adt(symbol, _, args) => match &*self.shape(t)? {
                Shape::Struct(fs) | Shape::Closure(fs) => self.of_struct(fs)?,
                // A `uint32_t` tag, and a union of a struct of each
                // variant's fields, of those that have any.
                Shape::Enum(vs) => {
                    let mut members = Vec::new();
                    for (_, fs) in vs.iter().filter(|(_, fs)| !fs.is_empty()) {
                        members.push(self.of_struct(fs)?);
                    }
                    let mut parts = vec![Layout::scalar(4)];
                    if !members.is_empty() {
                        parts.push(Layout::of_union(&members));
                    }
                    Layout::of_struct(&parts)
                }
                Shape::Intrinsic => intrinsic(symbol, args)?,
            },
            _ => return None,
        })
    }

    fn of_struct(&mut self, fields: &[Type]) -> Option<Layout> {
        let mut layouts = Vec::new();
        for f in fields {
            layouts.push(self.layout(f)?);
        }
        Some(Layout::of_struct(&layouts))
    }
}

/// How intrinsic type `symbol` at `args` is laid out: as the struct
/// `cgen::Gen::define` gives it.
fn intrinsic(symbol: &str, args: &[Type]) -> Option<Layout> {
    let u64_ = Layout::scalar(8);
    Some(match IntrinsicType::from_symbol(symbol)? {
        IntrinsicType::Ptr | IntrinsicType::JoinHandle | IntrinsicType::ReadFile => Layout::word(),
        IntrinsicType::Box => match args.first()? {
            Type::Slice(_) | Type::Str => Layout::of_struct(&[Layout::word(), u64_]),
            _ => Layout::word(),
        },
        IntrinsicType::RawBuf => Layout::of_struct(&[Layout::word(), u64_]),
        IntrinsicType::Slots => Layout::of_struct(&[Layout::word(), u64_, u64_]),
        IntrinsicType::Message
        | IntrinsicType::Stdin
        | IntrinsicType::Stdout
        | IntrinsicType::Stderr
        | IntrinsicType::Args
        | IntrinsicType::Env
        | IntrinsicType::Fs
        | IntrinsicType::Clock
        | IntrinsicType::Entropy
        | IntrinsicType::Threads => Layout::scalar(1),
    })
}

/// Is there a type too big in any of `types`, as `held` says what's in
/// them? Each is looked in once, so that it takes little where there's
/// none, as there almost never is; where there is, the one to say is found
/// by place.
pub(crate) fn any_too_big<'t, H: Held>(held: &H, types: impl Iterator<Item = &'t Type>) -> bool {
    let unique: HashSet<&Type, FxBuild> = types.collect();
    let mut sizes = Sizes::new(held);
    unique.into_iter().any(|t| sizes.too_big(t).is_some())
}

/// A length that's a `Nat`: what each copy's are.
pub(crate) fn nat(n: &Type) -> Option<u64> {
    match n {
        Type::Nat(n) => Some(*n),
        _ => None,
    }
}

/// The error for type `t`, found too big at `span`, laid out as `layout`.
pub(crate) fn error(span: Span, t: &Type, layout: &Layout) -> Error {
    let m = layout.too_big().expect("a type too big");
    let bits = WORDS[m] * 8;
    let size = match layout.size[m] {
        u128::MAX => "more bytes than a `u128` holds".to_string(),
        n => format!("{n} bytes"),
    };
    Error::ty(
        span,
        format!(
            "values of `{t}` would take {size} on a {bits}-bit machine, more than its greatest \
             `isize`, {}",
            GREATEST[m]
        ),
    )
}

/// What an error lowering finds says, as `t check`, which doesn't lower,
/// doesn't find it.
pub(crate) const LOWERED: &str = "as the program is lowered";

/// Lowering's: what each copy's struct, enum and closure types hold.
impl Held for crate::mono::Executable {
    fn held(&self, t: &Type) -> Option<Shape> {
        self.shape(t).cloned()
    }

    fn length(&self, n: &Type) -> Option<u64> {
        nat(n)
    }
}

/// The first type too big in what `exe` lowered: in its copies' locals,
/// what they make, and the types their intrinsics are called at; at the
/// local or statement, and named the copy it's in (`LOWERED`). Looked for
/// first in the types lowering found the copies use, once each
/// (`Executable::types`); only if there's one, the program's own copies
/// first, in source order, then the libraries', so that it's said where
/// the program has it, if it does.
pub(crate) fn too_big(exe: &crate::mono::Executable) -> Result<(), Error> {
    let mut sizes = Sizes::new(exe);
    if !exe.types().iter().any(|t| sizes.too_big(t).is_some()) {
        return Ok(());
    }
    let libraries = crate::check::libraries().sources.text().len();
    // Where its first local with a place is: the result's has none.
    let in_library = |body: &crate::mir::Body| {
        (body.locals.iter().map(|l| l.span))
            .find(|s| *s != Span::new(0, 0))
            .is_none_or(|s| s.start < libraries)
    };
    let fns = exe.program().fns.iter().map(|f| &f.name.name);
    let mut names: Vec<&String> = fns.filter(|n| exe.body(n).is_some()).collect();
    let mut closures: Vec<&String> = exe.body_names().filter(|n| !names.contains(n)).collect();
    closures.sort();
    names.extend(closures);
    names.sort_by_key(|n| in_library(exe.body(n).expect("a body by its name")));
    let mut sizes = Sizes::new(exe);
    for name in names {
        let body = exe.body(name).expect("a body by its name");
        let mut types: Vec<(Span, &Type)> = body.locals.iter().map(|l| (l.span, &l.ty)).collect();
        for st in body.blocks.iter().flat_map(|b| &b.stmts) {
            let named = crate::mir::named_types(st, |f| exe.intrinsic_targs(f));
            types.extend(named.into_iter().map(|t| (st.span, t)));
        }
        for (span, t) in types {
            if span == Span::new(0, 0) {
                continue;
            }
            if let Some((t, layout)) = sizes.too_big(t) {
                let name = crate::check::source_name(name);
                let note = format!("in `{name}`, {LOWERED}");
                return Err(error(span, &t, &layout).with_note(span, note));
            }
        }
    }
    unreachable!("a type too big is somewhere")
}
