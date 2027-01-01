//! The C backend: turns the program the interpreter runs into one C11
//! file, which a C compiler makes a native program of (`t build`). See
//! docs/33-c-backend.md.
//!
//! What it translates is exactly what the interpreter runs: the copies of
//! each function's MIR that monomorphisation made, with the drops drop
//! elaboration worked out and the glue monomorphisation wrote (B1 of the
//! backend design). Each statement becomes the C that does what the
//! interpreter does for it, in the same order; nothing is lowered a second
//! way. So where the two could disagree is only in what one statement
//! does, which the differential tests check, by running every program of
//! the test corpus both ways (`tests/compiled.rs`).
//!
//! The C it writes has no undefined behaviour, whatever the program does
//! (C2): integers are computed in 64-bit types and checked before they
//! could overflow, or for what the checker proved can't, computed so that
//! they wrap, as a proof that's wrong must not become undefined behaviour
//! (C3); a union's member is read only once its tag says it's there;
//! pointers are only ever to the type they point to; every local starts
//! zeroed, so nothing reads what was never written. What only the
//! interpreter checks, refinements, effects, leaks and what the checker
//! promises can't happen, the checker proved, and isn't compiled (C4).
//! Breaking an `unsafe` block's obligations is undefined behaviour here,
//! as it is what `unsafe` means: `t run` is the checking mode.
//!
//! How values are laid out is unspecified (decided with the backend
//! design): for now, a struct is a C struct of its fields, in order, an
//! enum a tag and a union of its variants' fields, a reference or box a
//! pointer, a slice or `&str` a pointer and a length, and a type that
//! holds nothing a byte. `size.rs` counts a type's bytes as `define` lays
//! it out, to refuse one too big (lemma A7 of docs/22-arrays.md): a change
//! to one is a change to the other.

mod cache;

use crate::ast::{BinOp, FnDecl, UnOp};
use crate::error::{Error, Span};
use crate::intrinsic::FloatOp;
use crate::intrinsic::{
    ArgsOp, ArrayOp, AtomicOp, ClockOp, EnvOp, FsOp, Intrinsic, IntrinsicType, MessageOp, Output,
    OutputOp, PtrOp, RawBufOp, ReadDirOp, ReadFileOp, SliceOp, SlotsOp, StdinOp, VolatileOp,
};
use crate::mir::*;
use crate::mono::{Executable, Shape, glue_name};
use crate::source::Sources;
use crate::types::{FloatTy, IntTy, Region, Type};
pub use cache::keep_in;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::path::Path;

/// The runtime every compiled program starts with, which needs no C
/// library.
const SHIM: &str = include_str!("cgen/shim.h");

/// What a program for the hosted target has after it: the platform's
/// functions from the C library, and std's streams.
const HOSTED: &str = include_str!("cgen/hosted.h");

/// What a program for the freestanding target has after the runtime: the
/// one thing of the platform's that isn't a hook.
const FREESTANDING: &str = "\
/* Tells the processor the thread is waiting, if it can be told. */
static void t_spin(void) {
#if defined(__x86_64__)
    __builtin_ia32_pause();
#elif defined(__aarch64__)
    __asm__ volatile(\"yield\");
#endif
}

/* With no system to sleep in, a thread that waits looks again. */
static void t_sleep(uint32_t *at, uint32_t value, uint32_t looks) {
    (void)at;
    (void)value;
    (void)looks;
    t_spin();
}
static void t_wake(uint32_t *at, bool all) {
    (void)at;
    (void)all;
}
";

/// What a program for the GPU has after the runtime (docs/114-kernels.md):
/// a platform with nothing to write to, no memory to give and nothing to
/// wait for, as a kernel has no effects. What would stop it, a check the
/// checker proved holds, stops the kernel, and its launch fails.
const DEVICE: &str = "\
void t_platform_write(uint8_t byte) { (void)byte; }
_Noreturn void t_platform_halt(void) { __builtin_trap(); }
void *t_platform_alloc(size_t size, size_t align) {
    (void)size;
    (void)align;
    return NULL;
}
void *t_platform_realloc(void *p, size_t size, size_t align, size_t new_size) {
    (void)p;
    (void)size;
    (void)align;
    (void)new_size;
    return NULL;
}
void t_platform_free(void *p, size_t size, size_t align) {
    (void)p;
    (void)size;
    (void)align;
}
static void t_spin(void) {}
static void t_sleep(uint32_t *at, uint32_t value, uint32_t looks) {
    (void)at;
    (void)value;
    (void)looks;
}
static void t_wake(uint32_t *at, bool all) {
    (void)at;
    (void)all;
}

/* The index of the thread running: of its block, times how many threads a
 * block has, plus its own in the block. */
static inline uint64_t t_thread(void) {
    return (uint64_t)__nvvm_read_ptx_sreg_ctaid_x() * (uint64_t)__nvvm_read_ptx_sreg_ntid_x() +
           (uint64_t)__nvvm_read_ptx_sreg_tid_x();
}
";

/// How to write the C.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// With `#line` directives, so that a debugger and the C compiler's
    /// messages show the T source each statement comes from.
    pub lines: bool,
    /// What it's for: with a C library, or with only the platform's
    /// functions (see docs/39-freestanding.md).
    pub target: crate::Target,
    /// A release build, `--release`: what the checker proved of a slice's
    /// index, or of the lengths of a split or a copy, isn't checked again,
    /// as a debug build checks it, so that a loop over computed indices can
    /// be vectorised (docs/105-float-speed.md, D3). A program the checker
    /// is right about does the same either way; one it's wrong about is
    /// an "internal error" in a debug build and undefined behaviour in a
    /// release one. An `unsafe` block's obligations, promised rather than
    /// proved, are checked in both.
    pub release: bool,
}

/// The C program for `exe`, whose files are `sources`.
/// `ptx` has the PTX of each package's kernels the program uses, by the
/// package's root module, and a 0 after it (`crate::gpu`).
pub fn emit(exe: &Executable, sources: &Sources, options: Options, ptx: &Ptx) -> String {
    let mut g = Gen::new(exe, sources, options);
    g.ptx = ptx.clone();
    g.run();
    g.finish()
}

/// The PTX of each package's kernels, by its root module, and a 0 after
/// it: what `core::gpu::ptx()`, called in the package, gives.
pub type Ptx = HashMap<usize, Vec<u8>>;

/// The C program of `kernels` of `exe`, by symbol, for the GPU, which clang
/// compiles to PTX (`compile_ptx`): for each, a function the GPU calls by
/// the kernel's own name, which runs it for the thread's index, if each
/// buffer it's given an element of has one there (docs/114-kernels.md).
pub fn emit_kernels(
    exe: &Executable,
    sources: &Sources,
    options: Options,
    kernels: &[String],
) -> String {
    let mut g = Gen::new(exe, sources, options);
    // Their names are the PTX's, which no other C name may be.
    for k in kernels {
        let name = c_name(k);
        assert!(
            g.taken.insert(name.to_string()),
            "kernel `{k}` named as the runtime's"
        );
    }
    g.kernels = kernels.to_vec();
    g.run();
    g.finish()
}

/// The C program that runs test `tests[i]` of `exe`, by its symbol, when
/// its only argument is `i`, as `t test` runs each: as a program of its
/// own, which ends as `main` would if it were the test (docs/31-tests.md,
/// docs/44-runs-and-holes.md). Hosted only, whatever the program is for:
/// its exports aren't C's, so it can write the platform's functions.
pub fn emit_tests(
    exe: &Executable,
    sources: &Sources,
    options: Options,
    tests: &[String],
    ptx: &Ptx,
) -> String {
    assert!(options.target == crate::Target::Hosted, "tests run hosted");
    let mut g = Gen::new(exe, sources, options);
    g.tests = tests.to_vec();
    g.ptx = ptx.clone();
    g.run();
    g.finish()
}

/// Program `c`, for `t run` to become: it removes its file, `exe`, and the
/// directory that's in as it starts, once the system has what it needs of
/// them (`t_start` in `cgen/hosted.h`).
#[cfg(unix)]
pub fn removes_itself(c: &str, exe: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let text = |p: &Path| c_str(p.as_os_str().as_bytes());
    let dir = exe.parent().expect("a file is in a directory");
    format!(
        "#define T_RUN_FILE {}\n#define T_RUN_DIR {}\n{c}",
        text(exe),
        text(dir)
    )
}

/// Program `c`, for `t test` to run and wait for: it's stopped when `t` is,
/// however that is, on Linux (`t_start` in `cgen/hosted.h`).
pub(crate) fn ends_with_t(c: &str) -> String {
    format!("#define T_ENDS_WITH_T 1\n{c}")
}

/// The C name of each integer type, and the suffix of the runtime's
/// helpers for it.
fn c_int(t: IntTy) -> &'static str {
    match t {
        IntTy::I8 => "int8_t",
        IntTy::I16 => "int16_t",
        IntTy::I32 => "int32_t",
        IntTy::I64 | IntTy::Isize => "int64_t",
        IntTy::U8 => "uint8_t",
        IntTy::U16 => "uint16_t",
        IntTy::U32 => "uint32_t",
        IntTy::U64 | IntTy::Usize => "uint64_t",
    }
}

/// The C type of floating-point type `f`.
fn c_float(f: FloatTy) -> &'static str {
    match f {
        FloatTy::F32 => "float",
        FloatTy::F64 => "double",
    }
}

/// Float `bits`, of type `f`, as a C expression that's a constant, and so
/// may be a static's initializer: exactly that value, however C reads a
/// literal (lemma F7 of docs/101-floats.md). A finite one as `S` times 2
/// to the power `E`, in hexadecimal, `S` fitting in `f`'s significand, so
/// read exactly; an infinity or NaN by the compiler's builtins, a NaN's
/// sign, quiet bit and payload as they are.
fn float_lit(bits: u64, f: FloatTy) -> String {
    let (sign_bit, mant_bits, bias, suffix) = match f {
        FloatTy::F32 => (31, 23, 127, "f"),
        FloatTy::F64 => (63, 52, 1023, ""),
    };
    let sign = if bits >> sign_bit & 1 == 1 { "-" } else { "" };
    let exp = (bits >> mant_bits) & ((1 << (sign_bit - mant_bits)) - 1);
    let mant = bits & ((1 << mant_bits) - 1);
    let all_ones = (1 << (sign_bit - mant_bits)) - 1;
    if exp == all_ones {
        let f = if suffix.is_empty() { "" } else { "f" };
        if mant == 0 {
            return format!("({sign}__builtin_inf{f}())");
        }
        let quiet = mant >> (mant_bits - 1) & 1 == 1;
        let payload = mant & ((1 << (mant_bits - 1)) - 1);
        let which = if quiet { "nan" } else { "nans" };
        return format!("({sign}__builtin_{which}{f}(\"{payload:#x}\"))");
    }
    let (s, e) = match exp {
        0 => (mant, 1 - bias - mant_bits as i64),
        _ => (mant | 1 << mant_bits, exp as i64 - bias - mant_bits as i64),
    };
    format!("({sign}{s:#x}p{e}{suffix})")
}

/// The C type of a value of type `t`, as an `extern fn` takes or gives
/// one: a scalar as C's (lemma E3 of docs/40-extern.md), and an address,
/// whether a `Ptr`, a reference, a slice's first value or a C string's, as
/// a `void *` (lemmas F1 and F2 of docs/112-ffi.md), which every C pointer
/// to data is passed as.
fn c_scalar(t: &Type) -> &'static str {
    match t {
        Type::Int(IntTy::Isize) => "intptr_t",
        Type::Int(IntTy::Usize) => "uintptr_t",
        Type::Int(i) => c_int(*i),
        Type::Float(f) => c_float(*f),
        Type::Bool => "bool",
        Type::Ref(..) => "void *",
        Type::Adt(n, ..) if n == crate::check::PTR || n == crate::check::CSTR => "void *",
        t => panic!("`{t}` isn't one of C's scalars"),
    }
}

/// What C is given of `a`, an argument of an `extern fn` of type `t`: the
/// argument, or the address it is or holds. A reference to a slice holds
/// the address of its first value; a reference to anything else, a
/// `Ptr`'s struct of one `void *` or an array's struct of a C array, is
/// the address of its first byte, which the address of the first value is.
fn c_arg(t: &Type, a: &str) -> String {
    match t {
        Type::Ref(_, _, inner) if matches!(&**inner, Type::Slice(_)) => format!("(void *){a}.ptr"),
        Type::Ref(..) => format!("(void *){a}"),
        Type::Adt(n, ..) if n == crate::check::PTR => format!("{a}.p"),
        Type::Adt(n, ..) if n == crate::check::CSTR => format!("(void *){a}.f0.ptr"),
        _ => a.to_string(),
    }
}

/// The C name of `extern fn` `item`, by its path: its own name, wherever
/// it's declared, as a C name is one for the whole program (lemma E4 of
/// docs/40-extern.md). A copy of a generic import, `put::<f32>`, is of the
/// one C function its every copy calls (G1 of docs/113-plain.md).
pub(crate) fn c_name(item: &str) -> &str {
    let item = item.split_once("::<").map_or(item, |(path, _)| path);
    item.rsplit("::").next().unwrap_or(item)
}

/// The C result type of an `extern fn` that gives back a `t`.
fn c_result(t: &Type) -> &'static str {
    match t {
        Type::Unit => "void",
        Type::Never => "_Noreturn void",
        t => c_scalar(t),
    }
}

/// The C prototype of `extern fn` `c`, of parameters `params` and result
/// `ret`.
fn c_prototype(c: &str, params: &[Type], ret: &Type) -> String {
    let ps: Vec<&str> = params.iter().map(c_scalar).collect();
    let ps = match ps.is_empty() {
        true => "void".to_string(),
        false => ps.join(", "),
    };
    format!("{} {c}({ps})", c_result(ret))
}

fn suffix(t: IntTy) -> &'static str {
    match t {
        IntTy::Isize => "i64",
        IntTy::Usize => "u64",
        t => t.name(),
    }
}

/// `n`, of type `t`, as a C expression of `t`'s C type.
fn int_lit(n: i128, t: IntTy) -> String {
    let ty = c_int(t);
    match t.signed() {
        true if n == i128::from(i64::MIN) => format!("(({ty})INT64_MIN)"),
        true => format!("(({ty})INT64_C({n}))"),
        false => format!("(({ty})UINT64_C({n}))"),
    }
}

/// `s` as a C string literal.
fn c_str(s: &[u8]) -> String {
    let mut out = String::from("\"");
    for &b in s {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'?' => out.push_str("\\?"),
            0x20..=0x7e => out.push(b as char),
            b => {
                let _ = write!(out, "\\{b:03o}");
            }
        }
    }
    out.push('"');
    out
}

/// A C identifier for what's called `name` in T: its words, without the
/// modules of its paths, `<core::option::Option::<i64>>::unwrap` as
/// `Option_i64_unwrap`.
fn sanitize(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut words: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !(chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
            i += 1;
        }
        let word: String = chars[start..i].iter().collect();
        // A module on a path, followed by `::` and more of the path.
        let module = chars.get(i) == Some(&':')
            && chars.get(i + 1) == Some(&':')
            && chars
                .get(i + 2)
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_');
        if !module {
            words.push(word);
        }
    }
    let mut s = words.join("_");
    s.truncate(48);
    s
}

/// How the body of a closure takes the closure: `Some(m)` by reference,
/// `&mut` if `m`; `None` by value.
fn env_by(body: &Body) -> Option<bool> {
    let env = (body.locals.get(1))
        .filter(|l| l.kind == LocalKind::Env)
        .expect("a closure's body takes the closure");
    match &env.ty {
        Type::Ref(_, m, _) => Some(*m),
        _ => None,
    }
}

/// What tells C structs apart: a type's symbols, which leave out its
/// regions, and for a slice, that it's the reference to one.
fn key(t: &Type) -> String {
    match t {
        Type::Slice(e) => format!("&[{}]", e.symbols()),
        t => t.symbols(),
    }
}

fn unsized_ty(t: &Type) -> bool {
    matches!(t, Type::Slice(_) | Type::Str)
}

/// A reference to `t`.
fn ref_to(t: Type) -> Type {
    Type::Ref(Region::Erased, false, Box::new(t))
}

struct Gen<'e> {
    exe: &'e Executable,
    sources: &'e Sources,
    options: Options,
    /// The tests to run, by their symbols, for a program of tests
    /// (`emit_tests`); none for one that runs `main`.
    tests: Vec<String>,
    /// The kernels to write, by their symbols, for a program for the GPU
    /// (`emit_kernels`); none for one that runs `main`.
    kernels: Vec<String>,
    /// The PTX `core::gpu::ptx()` gives, of each package that calls it.
    ptx: Ptx,
    decls: HashMap<&'e str, &'e FnDecl>,
    /// The C name of each type that's a C struct, by its type's symbols
    /// (`key`), which leave out its regions (a slice's is the pointer and
    /// length a reference to one is).
    tys: HashMap<String, String>,
    ty_order: Vec<Type>,
    /// Function pointer types, by their C signature.
    fn_ptrs: HashMap<String, String>,
    fn_ptr_defs: String,
    /// Every C identifier at file scope taken so far.
    taken: HashSet<String>,
    /// The C name of each function, closure and glue body, and of each
    /// intrinsic's wrapper, by its name in T.
    fn_names: HashMap<String, String>,
    /// Bodies still to write.
    todo: Vec<String>,
    protos: String,
    defs: String,
    /// The C functions of the exports (see `Gen::exports`).
    exported: String,
    lits: HashMap<Vec<u8>, String>,
    lit_defs: String,
    /// Each static used, by symbol, and the C name of its global.
    statics: Vec<(String, String)>,
    /// The definitions of the statics' globals, each with its value.
    static_defs: String,
    sites: HashMap<Span, usize>,
    site_texts: Vec<String>,
    /// Whether the body being written blames its caller: then what aborts
    /// in it is shown at its `site_` parameter, the site of its call.
    blaming: bool,
    /// Where the statement being written is.
    at: Span,
}

/// The body being written: its MIR.
struct Cx<'b> {
    body: &'b Body,
}

impl<'e> Gen<'e> {
    fn new(exe: &'e Executable, sources: &'e Sources, options: Options) -> Gen<'e> {
        let decls = (exe.program().fns.iter())
            .map(|f| (f.name.name.as_str(), f))
            .collect();
        // The runtime's names are taken.
        let taken = (SHIM.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')))
            .chain(HOSTED.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')))
            .filter(|w| w.starts_with("t_") || w.starts_with("T_"))
            .map(str::to_string)
            .collect();
        Gen {
            exe,
            sources,
            options,
            tests: Vec::new(),
            kernels: Vec::new(),
            ptx: Ptx::new(),
            decls,
            tys: HashMap::new(),
            ty_order: Vec::new(),
            fn_ptrs: HashMap::new(),
            fn_ptr_defs: String::new(),
            taken,
            fn_names: HashMap::new(),
            todo: Vec::new(),
            protos: String::new(),
            defs: String::new(),
            exported: String::new(),
            lits: HashMap::new(),
            lit_defs: String::new(),
            statics: Vec::new(),
            static_defs: String::new(),
            sites: HashMap::new(),
            site_texts: Vec::new(),
            blaming: false,
            at: Span::new(0, 0),
        }
    }

    /// A C identifier at file scope like `base`, not taken yet.
    fn fresh(&mut self, base: &str) -> String {
        let base = match base.is_empty() {
            true => "x".to_string(),
            false => base.to_string(),
        };
        let mut name = base.clone();
        let mut n = 1;
        while !self.taken.insert(name.clone()) {
            n += 1;
            name = format!("{base}_{n}");
        }
        name
    }

    // Types.

    /// How many bytes a value of `t`, a `Plain` type, takes, as a C
    /// expression: an integer's or a float's C size, and an array's length
    /// times its values', which lie one after another in its struct's C
    /// array, with nothing between. An array of none is 0, though C gives
    /// its struct a byte, which holds no value (lemma S of
    /// docs/113-plain.md).
    fn plain_size(&mut self, t: &Type) -> String {
        match t {
            Type::Int(_) | Type::Float(_) => format!("sizeof({})", self.cty(t)),
            Type::Array(_, n) if **n == Type::Nat(0) => "UINT64_C(0)".to_string(),
            Type::Array(e, n) => match **n {
                Type::Nat(n) => format!("UINT64_C({n}) * {}", self.plain_size(e)),
                ref n => panic!("an array of length `{n}`"),
            },
            t => panic!("the size of `{t}`, which isn't `Plain`"),
        }
    }

    /// The C type of a value of `t`.
    fn cty(&mut self, t: &Type) -> String {
        let t = t.erased();
        match &t {
            Type::Int(i) => c_int(*i).to_string(),
            Type::Float(f) => c_float(*f).to_string(),
            Type::Bool => "bool".to_string(),
            Type::Char => "uint32_t".to_string(),
            Type::Unit | Type::Never => "t_unit".to_string(),
            Type::Ref(_, _, inner) | Type::Box(inner) => match &**inner {
                Type::Slice(_) => self.named(&inner.erased()),
                Type::Str => self.named(&Type::Slice(Box::new(Type::Int(IntTy::U8)))),
                inner => format!("{}*", self.cty(inner)),
            },
            Type::Fn(sig) => {
                let ret = self.cty(&sig.ret);
                let params: Vec<String> = sig.params.iter().map(|p| self.cty(p)).collect();
                let params = match params.is_empty() {
                    true => "void".to_string(),
                    false => params.join(", "),
                };
                let key = format!("{ret} (*)({params})");
                if let Some(name) = self.fn_ptrs.get(&key) {
                    return name.clone();
                }
                let name = self.fresh(&format!("t_fn{}", self.fn_ptrs.len()));
                let _ = writeln!(self.fn_ptr_defs, "typedef {ret} (*{name})({params});");
                self.fn_ptrs.insert(key, name.clone());
                name
            }
            Type::Array(..) | Type::Adt(..) | Type::Tuple(_) => self.named(&t),
            t => panic!("no C type for `{t}`"),
        }
    }

    /// The C struct for `t`: an ADT, closure, array or (as what a
    /// reference to one is) slice.
    fn named(&mut self, t: &Type) -> String {
        if let Some(name) = self.tys.get(&key(t)) {
            return name.clone();
        }
        let base = match t {
            Type::Slice(e) => format!("T_slice_{}", sanitize(&e.symbols())),
            t => format!("T_{}", sanitize(&t.symbols())),
        };
        let name = self.fresh(&base);
        self.tys.insert(key(t), name.clone());
        self.ty_order.push(t.clone());
        name
    }

    fn shape(&self, t: &Type) -> &'e Shape {
        let exe: &'e Executable = self.exe;
        (exe.shape(t)).unwrap_or_else(|| panic!("no shape for `{t}`"))
    }

    /// The types of the fields of struct, closure or tuple `t`.
    fn fields(&self, t: &Type) -> Vec<Type> {
        if let Type::Tuple(ts) = t {
            return ts.iter().map(Type::erased).collect();
        }
        match self.shape(t) {
            Shape::Struct(fs) | Shape::Closure(fs) => fs.iter().map(Type::erased).collect(),
            s => panic!("fields of `{t}`, a {s:?}"),
        }
    }

    /// The variants of enum `t`: each one's name and its fields' types.
    fn variants(&self, t: &Type) -> Vec<(String, Vec<Type>)> {
        match self.shape(t) {
            Shape::Enum(vs) => (vs.iter())
                .map(|(n, fs)| (n.clone(), fs.iter().map(Type::erased).collect()))
                .collect(),
            s => panic!("variants of `{t}`, a {s:?}"),
        }
    }

    /// The index of variant `name` of enum `t`.
    fn variant(&self, t: &Type, name: &str) -> usize {
        let vs = self.variants(t);
        (vs.iter().position(|(n, _)| n == name))
            .unwrap_or_else(|| panic!("no variant `{name}` of `{t}`"))
    }

    /// The definition of C struct `t` (see `named`), and the types it
    /// holds by value, which must be defined first.
    fn define(&mut self, t: &Type) -> (String, Vec<Type>) {
        let name = self.tys[&key(t)].clone();
        let mut deps = Vec::new();
        let mut members = String::new();
        let mut member = |g: &mut Gen, ty: &Type, field: &str, out: &mut String| {
            let c = g.cty(ty);
            deps.push(held(ty));
            let _ = write!(out, " {c} {field};");
        };
        match t {
            Type::Slice(e) => {
                let e = self.cty(e);
                let _ = write!(members, " {e} *ptr; uint64_t len;");
            }
            Type::Array(e, n) => match **n {
                Type::Nat(0) => members.push_str(" uint8_t _;"),
                Type::Nat(n) => {
                    let c = self.cty(e);
                    deps.push(held(e));
                    let _ = write!(members, " {c} a[{n}];");
                }
                ref n => panic!("an array of length `{n}`"),
            },
            // A struct, its fields `f0`, `f1`, .. in order (lemma T7 of
            // docs/58-tuples.md).
            Type::Tuple(ts) => {
                for (i, f) in ts.iter().enumerate() {
                    member(self, &f.erased(), &format!("f{i}"), &mut members);
                }
            }
            Type::Adt(symbol, _, args) => match self.shape(t) {
                Shape::Struct(_) | Shape::Closure(_) => {
                    let fs = self.fields(t);
                    if fs.is_empty() {
                        members.push_str(" uint8_t _;");
                    }
                    for (i, f) in fs.iter().enumerate() {
                        member(self, f, &format!("f{i}"), &mut members);
                    }
                }
                Shape::Enum(_) => {
                    members.push_str(" uint32_t tag;");
                    let vs = self.variants(t);
                    let mut union = String::new();
                    for (v, (_, fs)) in vs.iter().enumerate() {
                        if fs.is_empty() {
                            continue;
                        }
                        let mut inner = String::new();
                        for (i, f) in fs.iter().enumerate() {
                            member(self, f, &format!("f{i}"), &mut inner);
                        }
                        let _ = write!(union, " struct {{{inner} }} v{v};");
                    }
                    if !union.is_empty() {
                        let _ = write!(members, " union {{{union} }} u;");
                    }
                }
                Shape::Intrinsic => match IntrinsicType::from_symbol(symbol) {
                    // An address, whose struct is laid out as C's `void *`
                    // (lemma F2 of docs/112-ffi.md), so an array of them is
                    // C's array of pointers.
                    Some(IntrinsicType::Ptr) => members.push_str(" void *p;"),
                    Some(IntrinsicType::RawBuf) => {
                        let e = self.cty(&args[0]);
                        let _ = write!(members, " {e} *ptr; uint64_t cap;");
                    }
                    Some(IntrinsicType::Slots) => {
                        members.push_str(" void **items; uint64_t len; uint64_t cap;");
                    }
                    // Where the thread's packet is: see `start`; where the
                    // file's `struct t_file` is; where the directory's
                    // `struct t_dir` is.
                    Some(
                        IntrinsicType::JoinHandle
                        | IntrinsicType::ReadFile
                        | IntrinsicType::ReadDir,
                    ) => members.push_str(" void *p;"),
                    // Nothing: the stream or capability is the machine's.
                    Some(
                        IntrinsicType::Message
                        | IntrinsicType::Stdin
                        | IntrinsicType::Stdout
                        | IntrinsicType::Stderr
                        | IntrinsicType::Args
                        | IntrinsicType::Env
                        | IntrinsicType::Fs
                        | IntrinsicType::Clock
                        | IntrinsicType::Entropy
                        | IntrinsicType::Threads,
                    ) => members.push_str(" uint8_t _;"),
                    Some(IntrinsicType::Box) | None => panic!("no C struct for `{t}`"),
                },
            },
            t => panic!("no C struct for `{t}`"),
        }
        let t_name = t.to_string().replace("*/", "* /");
        (
            format!("struct {name} {{{members} }}; /* {t_name} */\n"),
            deps,
        )
    }

    // Places and operands.

    fn local_ty(cx: &Cx, l: Local) -> Type {
        cx.body.locals[l.0].ty.erased()
    }

    /// The C lvalue of `place`, and its type. A place behind a reference
    /// to a slice or `str` is the reference, as that's how C holds it.
    fn place(&mut self, cx: &Cx, place: &Place) -> (String, Type) {
        let mut e = format!("_{}", place.local.0);
        let mut t = Self::local_ty(cx, place.local);
        for p in &place.proj {
            (e, t) = match (p, &t) {
                (Proj::Deref, Type::Ref(_, _, inner) | Type::Box(inner)) => {
                    let inner = inner.erased();
                    match unsized_ty(&inner) {
                        true => (e, inner),
                        false => (format!("(*{e})"), inner),
                    }
                }
                (Proj::Field(i), Type::Array(elem, _)) => (format!("{e}.a[{i}]"), elem.erased()),
                // A slice is the reference to it, above.
                (Proj::Front(i), Type::Slice(elem)) => (format!("{e}.ptr[{i}]"), elem.erased()),
                (Proj::Back(i, _), Type::Slice(elem)) => {
                    (format!("{e}.ptr[{e}.len - {}]", i + 1), elem.erased())
                }
                (Proj::Rest(front, back), t @ Type::Slice(_)) => {
                    let c = self.cty(&ref_to(t.clone()));
                    let ptr = match front {
                        0 => format!("{e}.ptr"),
                        _ => format!("{e}.ptr + {front}"),
                    };
                    (
                        format!("(({c}){{{ptr}, {e}.len - {}}})", front + back),
                        t.clone(),
                    )
                }
                (Proj::Field(i), _) => {
                    let f = self.fields(&t)[*i].clone();
                    (format!("{e}.f{i}"), f)
                }
                (Proj::Variant(v, i), _) => {
                    let f = self.variants(&t)[*v].1[*i].clone();
                    (format!("{e}.u.v{v}.f{i}"), f)
                }
                (p, t) => panic!("{p:?} of `{t}`"),
            };
        }
        (e, t)
    }

    fn place_ty(&mut self, cx: &Cx, place: &Place) -> Type {
        self.place(cx, place).1
    }

    /// The type of what operand `o` gives.
    fn operand_ty(&mut self, cx: &Cx, o: &Operand) -> Type {
        match o {
            Operand::Copy(p) | Operand::Move(p) => self.place_ty(cx, p),
            Operand::Const(c) => match c {
                Const::Int(_, t) | Const::Float(_, t) => t.erased(),
                Const::Bool(_) => Type::Bool,
                Const::Char(_) => Type::Char,
                Const::Unit => Type::Unit,
                Const::Str(_) => ref_to(Type::Str),
                Const::Bytes(_) | Const::Ptx(_) => {
                    ref_to(Type::Slice(Box::new(Type::Int(IntTy::U8))))
                }
                Const::Static(s) => ref_to(self.static_ty(s)),
                c => panic!("the type of `{c:?}`"),
            },
        }
    }

    /// The C expression of what operand `o` gives: a copy of what's at
    /// its place (moving leaves the bytes there, which nothing reads).
    fn operand(&mut self, cx: &Cx, o: &Operand) -> String {
        match o {
            Operand::Copy(p) | Operand::Move(p) => self.place(cx, p).0,
            Operand::Const(c) => match c {
                Const::Int(n, Type::Int(t)) => int_lit(*n, *t),
                Const::Int(_, t) => panic!("an integer of type `{t}`"),
                Const::Float(x, Type::Float(f)) => float_lit(x.bits(*f), *f),
                Const::Float(_, t) => panic!("a float of type `{t}`"),
                Const::Bool(b) => b.to_string(),
                Const::Char(c) => format!("UINT32_C({})", u32::from(*c)),
                Const::Unit => "(t_unit){0}".to_string(),
                Const::Str(s) => self.literal(s.as_bytes()),
                Const::Bytes(b) => self.literal(b),
                Const::Ptx(p) => {
                    let text = (self.ptx.get(p))
                        .unwrap_or_else(|| panic!("no PTX for package {p}"))
                        .clone();
                    self.literal(&text)
                }
                Const::Fn(name, _) => self.fn_value(name, self.at),
                Const::Static(s) => format!("(&{})", self.static_name(s)),
                Const::Param(_) | Const::Receiver(_) => panic!("`{c:?}` as a value"),
            },
        }
    }

    /// The type of static `symbol`: what its body, which makes its value,
    /// gives.
    fn static_ty(&self, symbol: &str) -> Type {
        let body =
            (self.exe.body(symbol)).unwrap_or_else(|| panic!("static `{symbol}` has no body"));
        body.locals[0].ty.erased()
    }

    /// The C global static `symbol` is: in the program's data, its value
    /// worked out while compiling (lemma Y6 of docs/38-statics.md), so
    /// it's there before anything runs (lemma F3 of
    /// docs/39-freestanding.md). Atomics in it are changed by the
    /// compiler's builtins.
    fn static_name(&mut self, symbol: &str) -> String {
        if let Some((_, c)) = self.statics.iter().find(|(s, _)| s == symbol) {
            return c.clone();
        }
        let c = self.fresh(&format!("s_{}", sanitize(symbol)));
        let t = self.static_ty(symbol);
        let ct = self.cty(&t);
        self.statics.push((symbol.to_string(), c.clone()));
        let init = self.static_init(symbol);
        let _ = writeln!(self.static_defs, "static {ct} {c} = {init};");
        c
    }

    /// The value of static `symbol`, as a C initializer: what its body,
    /// which builds the value worked out while compiling, its parts first
    /// (see `consts::value_body`), builds, as a constant expression.
    fn static_init(&mut self, symbol: &str) -> String {
        let exe: &'e Executable = self.exe;
        let body = (exe.body(symbol)).unwrap_or_else(|| panic!("static `{symbol}` has no body"));
        let mut vals: HashMap<usize, String> = HashMap::new();
        let block = &body.blocks[0];
        for s in &block.stmts {
            let StmtKind::Assign { place, value, .. } = &s.kind else {
                continue;
            };
            assert!(
                place.proj.is_empty(),
                "a static's value built in `{place:?}`"
            );
            let part = |g: &mut Gen, o: &Operand| match o {
                Operand::Copy(p) | Operand::Move(p) => vals[&p.local.0].clone(),
                Operand::Const(c) => match c {
                    Const::Int(n, Type::Int(t)) => int_lit(*n, *t),
                    Const::Bool(b) => b.to_string(),
                    Const::Char(c) => format!("UINT32_C({})", u32::from(*c)),
                    Const::Unit => "{0}".to_string(),
                    Const::Str(s) => g.literal_init(s.as_bytes()),
                    Const::Bytes(b) => g.literal_init(b),
                    Const::Float(crate::mir::FloatLit::Bits(x), Type::Float(f)) => {
                        float_lit(*x, *f)
                    }
                    c => panic!("`{c:?}` in a static's value"),
                },
            };
            let v = match value {
                Rvalue::Use(o) => part(self, o),
                Rvalue::Aggregate(k, _, os) => {
                    let parts: Vec<String> = os.iter().map(|o| part(self, o)).collect();
                    let parts = parts.join(", ");
                    match (k, os.is_empty()) {
                        (Agg::Struct | Agg::Array, true) => "{0}".to_string(),
                        (Agg::Struct, false) => format!("{{{parts}}}"),
                        (Agg::Array, false) => format!("{{{{{parts}}}}}"),
                        (Agg::Variant(v), true) => format!("{{.tag = {v}}}"),
                        (Agg::Variant(v), false) => {
                            format!("{{.tag = {v}, .u.v{v} = {{{parts}}}}}")
                        }
                        (k, _) => panic!("`{k:?}` in a static's value"),
                    }
                }
                _ => panic!("a static's value isn't only parts"),
            };
            vals.insert(place.local.0, v);
        }
        vals.remove(&crate::mir::RETURN.0)
            .expect("a static's value")
    }

    /// A string or byte string literal, as a reference to its bytes.
    fn literal(&mut self, bytes: &[u8]) -> String {
        let sl = self.cty(&ref_to(Type::Str));
        format!("(({sl}){})", self.literal_init(bytes))
    }

    /// A string or byte string literal, as the initializer of a reference
    /// to its bytes: a constant expression.
    fn literal_init(&mut self, bytes: &[u8]) -> String {
        if bytes.is_empty() {
            return "{(uint8_t *)T_NOWHERE, 0}".to_string();
        }
        let name = match self.lits.get(bytes) {
            Some(n) => n.clone(),
            None => {
                let n = self.fresh(&format!("t_lit{}", self.lits.len()));
                let _ = writeln!(
                    self.lit_defs,
                    "static uint8_t {n}[{}] = {};",
                    bytes.len() + 1,
                    c_str(bytes)
                );
                self.lits.insert(bytes.to_vec(), n.clone());
                n
            }
        };
        format!("{{{name}, {}}}", bytes.len())
    }

    // Functions.

    /// The C name of the function, closure or glue body called `name`,
    /// which is then written.
    fn body_name(&mut self, name: &str) -> String {
        if let Some(c) = self.fn_names.get(name) {
            return c.clone();
        }
        let c = self.fresh(&format!("f_{}", sanitize(name)));
        self.fn_names.insert(name.to_string(), c.clone());
        self.todo.push(name.to_string());
        c
    }

    /// Is `name` an intrinsic, or an import: a function with no body in T,
    /// called through a wrapper that takes the site of its call?
    fn is_intrinsic(&self, name: &str) -> bool {
        self.decls.get(name).is_some_and(|d| d.bodiless())
    }

    /// The types of the parameters and result of intrinsic copy `name`.
    fn intrinsic_sig(&self, name: &str) -> (Vec<Type>, Type) {
        (self.exe.intrinsic_sig(name).cloned())
            .unwrap_or_else(|| panic!("no signature for intrinsic `{name}`"))
    }

    /// Whether body `name` blames its caller: it takes the site of its
    /// call, as its last parameter, `site_`.
    fn blames(&self, name: &str) -> bool {
        (self.decls.get(name)).is_some_and(|d| d.blame_caller.is_some())
    }

    /// Function `name` as a value, made at `span`: a pointer to its C
    /// function. One that takes the site of its call, an intrinsic or one
    /// that blames its caller, is called through a wrapper that gives it
    /// `span`'s: wherever it's called through the value, that's its
    /// caller (docs/34-blame-caller.md, B3).
    fn fn_value(&mut self, name: &str, span: Span) -> String {
        let intrinsic = self.is_intrinsic(name);
        if !intrinsic && !self.blames(name) {
            if self.exe.body(name).is_none() {
                panic!("`{name}` has no body");
            }
            return self.body_name(name);
        }
        let site = self.site_id(span);
        let key = format!("{name} as a value at {site}");
        if let Some(c) = self.fn_names.get(&key) {
            return c.clone();
        }
        let (w, params, ret) = match intrinsic {
            true => {
                let (params, ret) = self.intrinsic_sig(name);
                (self.intrinsic(name), params, ret)
            }
            false => {
                let exe: &'e Executable = self.exe;
                let body = exe
                    .body(name)
                    .unwrap_or_else(|| panic!("`{name}` has no body"));
                let params = (1..=body.params)
                    .map(|i| body.locals[i].ty.clone())
                    .collect();
                (self.body_name(name), params, body.locals[0].ty.clone())
            }
        };
        let c = self.fresh(&format!("{w}_at{site}"));
        self.fn_names.insert(key, c.clone());
        let r = self.cty(&ret);
        let ps: Vec<String> = (params.iter().enumerate())
            .map(|(i, p)| format!("{} a{i}", self.cty(p)))
            .collect();
        let args: Vec<String> = (0..params.len()).map(|i| format!("a{i}")).collect();
        let ps = match ps.is_empty() {
            true => "void".to_string(),
            false => ps.join(", "),
        };
        let call = format!(
            "{w}({})",
            args.into_iter()
                .chain([site.to_string()])
                .collect::<Vec<_>>()
                .join(", ")
        );
        let body = match ret {
            Type::Never => format!("    {call};\n    t_unreachable();\n"),
            _ => format!("    return {call};\n"),
        };
        let sig = format!("static {r} {c}({ps})");
        let _ = writeln!(self.protos, "{sig};");
        let _ = writeln!(self.defs, "{sig} {{\n{body}}}\n");
        c
    }

    /// The site of `span`, as a C expression: where an abort there is
    /// shown. In a body that blames its caller, that's its call's site
    /// (docs/34-blame-caller.md, B2).
    fn site(&mut self, span: Span) -> String {
        match self.blaming {
            true => "site_".to_string(),
            false => self.site_id(span).to_string(),
        }
    }

    fn site_id(&mut self, span: Span) -> usize {
        if let Some(&i) = self.sites.get(&span) {
            return i;
        }
        let text = Error::runtime(span, "").render_in(self.sources);
        let text = match text.split_once('\n') {
            Some((_, rest)) => format!("{rest}\n"),
            None => String::new(),
        };
        self.site_texts.push(text);
        let i = self.site_texts.len() - 1;
        self.sites.insert(span, i);
        i
    }

    /// The prototype of body `name`, its C name `c`.
    fn signature(&mut self, name: &str, c: &str, body: &Body) -> String {
        let ret = self.cty(&body.locals[0].ty);
        let mut params: Vec<String> = (1..=body.params)
            .map(|i| format!("{} _{i}", self.cty(&body.locals[i].ty)))
            .collect();
        if self.blames(name) {
            params.push("uint32_t site_".to_string());
        }
        let params = match params.is_empty() {
            true => "void".to_string(),
            false => params.join(", "),
        };
        format!("static {ret} {c}({params})")
    }

    fn run(&mut self) {
        let entries: Vec<String> = match self.tests.is_empty() {
            _ if !self.kernels.is_empty() => self.kernels.clone(),
            true => (self.exe.body("main").is_some())
                .then(|| "main".to_string())
                .into_iter()
                .collect(),
            false => self.tests.clone(),
        };
        for entry in &entries {
            self.body_name(entry);
            if let Some(r) = self.exe.report(entry) {
                self.body_name(r);
            }
            if let Some(g) = self.exe.entry_drop(entry) {
                self.body_name(g);
            }
        }
        // A test is a hosted program whose platform is the C library's:
        // its exports are T functions, written if a test calls one, and
        // C's names are left to it (docs/71-t-metal-findings.md).
        if self.tests.is_empty() && self.kernels.is_empty() {
            self.exports();
        }
        while let Some(name) = self.todo.pop() {
            let exe: &'e Executable = self.exe;
            let (name, body) = exe.body_named(&name).expect("a body");
            self.function(name, body);
        }
    }

    /// Writes the C function of body `name`.
    fn function(&mut self, name: &str, body: &Body) {
        let c = self.fn_names[name].clone();
        let sig = self.signature(name, &c, body);
        let _ = writeln!(self.protos, "{sig};");
        self.blaming = self.blames(name);
        let cx = Cx { body };
        let mut out = String::new();
        let t_name = name.replace("*/", "* /");
        let _ = writeln!(out, "/* {t_name} */\n{sig} {{");
        // Every local but the parameters, zeroed, so that nothing reads
        // what was never written (C2).
        for i in (0..body.locals.len()).filter(|i| *i == 0 || *i > body.params) {
            let ty = self.cty(&body.locals[i].ty);
            let _ = writeln!(out, "    {ty} _{i} = {{0}};");
        }
        let mut line = None;
        for (b, block) in body.blocks.iter().enumerate() {
            let Some(term) = &block.term else { continue };
            let _ = writeln!(out, "bb{b}:;");
            for s in &block.stmts {
                self.line(&mut out, &mut line, s.span);
                self.statement(&cx, s, &mut out);
            }
            self.terminator(&cx, term, &mut out);
        }
        out.push_str("}\n\n");
        self.defs.push_str(&out);
    }

    fn line(&mut self, out: &mut String, last: &mut Option<(String, usize)>, span: Span) {
        if !self.options.lines {
            return;
        }
        let (file, local) = self.sources.local(span);
        let src = self.sources.src(file);
        let n = 1 + src[..local.start.min(src.len())].matches('\n').count();
        let path = self.sources.shown(file);
        if last.as_ref() != Some(&(path.clone(), n)) {
            let _ = writeln!(out, "#line {n} {}", c_str(path.as_bytes()));
            *last = Some((path, n));
        }
    }

    fn statement(&mut self, cx: &Cx, s: &Statement, out: &mut String) {
        self.at = s.span;
        match &s.kind {
            StmtKind::Assign { place, value, .. } => self.assign(cx, place, value, s.span, out),
            StmtKind::Drop(p, t) => {
                let (e, _) = self.place(cx, p);
                let glue = self.drop_glue(&t.erased());
                let _ = writeln!(out, "    {glue}({e});");
            }
            StmtKind::Free(p) => {
                let (e, t) = self.place(cx, p);
                let Type::Box(inner) = t.erased() else {
                    panic!("freeing a `{t}`")
                };
                let inner = self.cty(&inner);
                let _ = writeln!(out, "    t_free({e}, sizeof({inner}), _Alignof({inner}));");
            }
            // What only the borrow checker and the interpreter look at.
            StmtKind::Inspect(_)
            | StmtKind::Dead(_)
            | StmtKind::Consume(..)
            | StmtKind::Refine(..)
            | StmtKind::Holds(_)
            | StmtKind::Starts(_)
            | StmtKind::Guessed(_)
            | StmtKind::Enters(_)
            | StmtKind::Down(_)
            | StmtKind::Kept(_) => {}
            StmtKind::By(_) | StmtKind::Done(_) => {
                unreachable!("lowered without what's never run")
            }
        }
    }

    /// The C name of the drop glue of `t`.
    fn drop_glue(&mut self, t: &Type) -> String {
        let name = glue_name("{drop}", t);
        if self.exe.body(&name).is_some() {
            return self.body_name(&name);
        }
        let Type::Adt(symbol, _, args) = t else {
            panic!("no drop glue for `{t}`")
        };
        assert_eq!(symbol, crate::check::ARENA_SLOTS, "no drop glue for `{t}`");
        if let Some(c) = self.fn_names.get(&name) {
            return c.clone();
        }
        // An arena's values, each by its box's glue, in the order they
        // were put in, as the interpreter drops them; then the arena.
        let c = self.fresh(&format!("f_{}", sanitize(&name)));
        self.fn_names.insert(name, c.clone());
        let a = self.cty(t);
        let elem = args[0].erased();
        let e = self.cty(&elem);
        let boxed = self.drop_glue(&Type::Box(Box::new(elem)));
        let sig = format!("static t_unit {c}({a} x)");
        let _ = writeln!(self.protos, "{sig};");
        let _ = writeln!(
            self.defs,
            "{sig} {{\n    for (uint64_t i = 0; i < x.len; i++) {boxed}(({e} *)x.items[i]);\n    \
             if (x.cap) t_free(x.items, x.cap * sizeof(void *), _Alignof(void *));\n    \
             return (t_unit){{0}};\n}}\n"
        );
        c
    }

    fn assign(&mut self, cx: &Cx, place: &Place, value: &Rvalue, span: Span, out: &mut String) {
        let (dest, _) = self.place(cx, place);
        // There's no value of `!`: what reads one can't run, and the C
        // types wouldn't fit, as the place may be of any type.
        let never = |g: &mut Gen, o: &Operand| match o.place() {
            Some(p) => g.place_ty(cx, p) == Type::Never,
            None => false,
        };
        if value.operands().into_iter().any(|o| never(self, o)) {
            out.push_str("    t_unreachable();\n");
            return;
        }
        let e = match value {
            Rvalue::Use(o) => self.operand(cx, o),
            Rvalue::Ref(_, _, p) => {
                let (e, t) = self.place(cx, p);
                match unsized_ty(&t) {
                    true => e,
                    false => format!("&{e}"),
                }
            }
            Rvalue::Unary(op, o, id) => {
                let t = self.operand_ty(cx, o);
                let x = self.operand(cx, o);
                match (op, &t) {
                    // IEEE's negation, which flips the sign: C's.
                    (UnOp::Neg, Type::Float(_)) => format!("(-{x})"),
                    (UnOp::Neg, Type::Int(i)) => match self.proved(*id) {
                        true => format!("t_wneg_{}({x})", suffix(*i)),
                        false => format!("t_neg_{}({x}, {})", suffix(*i), self.site(span)),
                    },
                    (UnOp::Not, Type::Int(i)) => format!("(({})~{x})", c_int(*i)),
                    (UnOp::Not, _) => format!("(!{x})"),
                    (op, t) => panic!("`{op}` of `{t}`"),
                }
            }
            Rvalue::Binary(op, l, r, id) => self.binary(cx, *op, l, r, *id, span),
            Rvalue::Cast(o, to, id) => self.cast(cx, o, &to.erased(), *id, span),
            Rvalue::Aggregate(k, t, os) => {
                let t = t.erased();
                let vals: Vec<String> = os.iter().map(|o| self.operand(cx, o)).collect();
                match k {
                    Agg::Box => {
                        let Type::Box(inner) = &t else {
                            panic!("a box of type `{t}`")
                        };
                        let inner = self.cty(inner);
                        let site = self.site(span);
                        let _ = writeln!(
                            out,
                            "    {{ {inner} *p_ = t_alloc(sizeof({inner}), _Alignof({inner}), {site}); *p_ = {}; {dest} = p_; }}",
                            vals[0]
                        );
                        return;
                    }
                    Agg::Repeat => {
                        let Type::Array(elem, n) = &t else {
                            panic!("a repeat of type `{t}`")
                        };
                        let Type::Nat(n) = **n else {
                            panic!("an array of no length")
                        };
                        let a = self.cty(&t);
                        if n == 0 {
                            let _ = writeln!(out, "    {dest} = ({a}){{0}};");
                            return;
                        }
                        let e = self.cty(elem);
                        let _ = writeln!(
                            out,
                            "    {{ {e} v_ = {}; {a} r_; for (uint64_t i_ = 0; i_ < {n}; i_++) r_.a[i_] = v_; {dest} = r_; }}",
                            vals[0]
                        );
                        return;
                    }
                    Agg::Array => {
                        let a = self.cty(&t);
                        match vals.is_empty() {
                            true => format!("(({a}){{0}})"),
                            false => format!("(({a}){{{{{}}}}})", vals.join(", ")),
                        }
                    }
                    Agg::Struct => {
                        let c = self.cty(&t);
                        match vals.is_empty() {
                            true => format!("(({c}){{0}})"),
                            false => format!("(({c}){{{}}})", vals.join(", ")),
                        }
                    }
                    Agg::Variant(v) => {
                        let c = self.cty(&t);
                        match vals.is_empty() {
                            true => format!("(({c}){{.tag = {v}}})"),
                            false => {
                                format!("(({c}){{.tag = {v}, .u.v{v} = {{{}}}}})", vals.join(", "))
                            }
                        }
                    }
                    Agg::Closure(_) => {
                        let c = self.cty(&t);
                        match vals.is_empty() {
                            true => format!("(({c}){{0}})"),
                            false => format!("(({c}){{{}}})", vals.join(", ")),
                        }
                    }
                }
            }
            Rvalue::Call(f, args) => {
                let (call, never) = self.call(cx, f, args, span);
                // What never returns gives nothing to write: its place may
                // be of any type.
                let _ = match never {
                    true => writeln!(out, "    {call};"),
                    false => writeln!(out, "    {dest} = {call};"),
                };
                return;
            }
        };
        let _ = writeln!(out, "    {dest} = {e};");
    }

    fn proved(&self, id: crate::ast::NodeId) -> bool {
        self.exe.program().proved.contains(&id)
    }

    /// The check, as a line of C, that what the checker proved of an
    /// intrinsic's arguments holds, `broken` being when it doesn't: a bug
    /// of the checker's, `what`, if it does. Left out of a release build,
    /// which trusts the proof (D3 of docs/105-float-speed.md); never a
    /// `__builtin_unreachable`, as gcc keeps that as control flow too.
    fn proved_check(&self, broken: &str, what: &str) -> String {
        match self.options.release {
            true => String::new(),
            false => format!("    if ({broken}) t_bug(\"{what}\");\n"),
        }
    }

    fn binary(
        &mut self,
        cx: &Cx,
        op: BinOp,
        l: &Operand,
        r: &Operand,
        id: crate::ast::NodeId,
        span: Span,
    ) -> String {
        let t = self.operand_ty(cx, l);
        let (a, b) = (self.operand(cx, l), self.operand(cx, r));
        let int = match &t {
            Type::Int(i) => Some(*i),
            _ => None,
        };
        match (op, int) {
            (BinOp::Eq, _) if t == Type::Unit => "true".to_string(),
            (BinOp::Ne, _) if t == Type::Unit => "false".to_string(),
            (BinOp::Eq, _) => format!("({a} == {b})"),
            (BinOp::Ne, _) => format!("({a} != {b})"),
            (BinOp::Lt, _) => format!("({a} < {b})"),
            (BinOp::Le, _) => format!("({a} <= {b})"),
            (BinOp::Gt, _) => format!("({a} > {b})"),
            (BinOp::Ge, _) => format!("({a} >= {b})"),
            (BinOp::BitAnd, Some(i)) => format!("(({})({a} & {b}))", c_int(i)),
            (BinOp::BitOr, Some(i)) => format!("(({})({a} | {b}))", c_int(i)),
            (BinOp::BitXor, Some(i)) => format!("(({})({a} ^ {b}))", c_int(i)),
            (BinOp::Shr, Some(i)) => format!("t_shr_{}({a}, {b})", suffix(i)),
            (op, Some(i)) => {
                let f = match op {
                    BinOp::Add => "add",
                    BinOp::Sub => "sub",
                    BinOp::Mul => "mul",
                    BinOp::Div => "div",
                    BinOp::Rem => "rem",
                    BinOp::Shl => "shl",
                    op => panic!("`{op}` of integers"),
                };
                match self.proved(id) {
                    true => format!("t_w{f}_{}({a}, {b})", suffix(i)),
                    false => format!("t_{f}_{}({a}, {b}, {})", suffix(i), self.site(span)),
                }
            }
            // IEEE's, which C's are (`float_lit`'s lemma).
            (BinOp::Add, None) if matches!(t, Type::Float(_)) => format!("({a} + {b})"),
            (BinOp::Sub, None) if matches!(t, Type::Float(_)) => format!("({a} - {b})"),
            (BinOp::Mul, None) if matches!(t, Type::Float(_)) => format!("({a} * {b})"),
            (BinOp::Div, None) if matches!(t, Type::Float(_)) => format!("({a} / {b})"),
            (op, _) => panic!("`{op}` of `{t}`"),
        }
    }

    /// `o as to`: the same number, or character, if it's one of `to`'s.
    fn cast(
        &mut self,
        cx: &Cx,
        o: &Operand,
        to: &Type,
        id: crate::ast::NodeId,
        span: Span,
    ) -> String {
        let from = self.operand_ty(cx, o);
        let x = self.operand(cx, o);
        if let Some(c) = self.float_cast(&from, &x, to, id, span) {
            return c;
        }
        let (signed, lo, hi) = match &from {
            Type::Int(i) => {
                let (lo, hi) = i.range_64();
                (i.signed(), lo, hi)
            }
            Type::Char => (false, 0, 0x10FFFF),
            t => panic!("`as` from `{t}`"),
        };
        let wide = match signed {
            true => format!("((int64_t){x})"),
            false => format!("((uint64_t){x})"),
        };
        let proved = self.proved(id);
        match to {
            Type::Char => {
                if proved {
                    return format!("((uint32_t){wide})");
                }
                let site = self.site(span);
                match signed {
                    true => format!(
                        "({wide} >= 0 && t_is_char((uint64_t){wide}) ? (uint32_t){wide} : (t_char_fail_i({wide}, {site}), 0u))"
                    ),
                    false => format!(
                        "(t_is_char({wide}) ? (uint32_t){wide} : (t_char_fail_u({wide}, {site}), 0u))"
                    ),
                }
            }
            Type::Int(t) => {
                let c = c_int(*t);
                if proved {
                    return format!("t_wrap_{}((uint64_t){wide})", suffix(*t));
                }
                let (tlo, thi) = t.range_64();
                let mut conds = Vec::new();
                if lo < tlo {
                    conds.push(format!("{wide} >= INT64_C({tlo})"));
                }
                if hi > thi {
                    conds.push(match signed {
                        true => format!("{wide} <= INT64_C({thi})"),
                        false => format!("{wide} <= UINT64_C({thi})"),
                    });
                }
                if conds.is_empty() {
                    return format!("(({c}){wide})");
                }
                let site = self.site(span);
                let what = c_str(t.a().as_bytes());
                let fail = match signed {
                    true => format!("t_as_fail_i({wide}, {what}, {site})"),
                    false => format!("t_as_fail_u({wide}, {what}, {site})"),
                };
                format!("({} ? ({c}){wide} : ({fail}, ({c})0))", conds.join(" && "))
            }
            t => panic!("`as` to `{t}`"),
        }
    }

    /// `x as to`, of type `from`, if one of them is a float: the same
    /// number, or a panic, which the shim's helpers check before C
    /// converts, as C's conversion of a float out of an integer type's
    /// range is undefined (lemma F9 of docs/101-floats.md).
    fn float_cast(
        &mut self,
        from: &Type,
        x: &str,
        to: &Type,
        id: crate::ast::NodeId,
        span: Span,
    ) -> Option<String> {
        let proved = self.proved(id);
        Some(match (from, to) {
            (Type::Float(a), Type::Float(b)) if a == b => x.to_string(),
            (Type::Float(FloatTy::F32), Type::Float(FloatTy::F64)) => format!("((double){x})"),
            (Type::Float(FloatTy::F64), Type::Float(FloatTy::F32)) => {
                format!("t_f64_to_f32({x}, {})", self.site(span))
            }
            (Type::Float(f), Type::Int(t)) => {
                let site = self.site(span);
                let from = c_str(format!("`{}`", f.name()).as_bytes());
                let what = c_str(t.a().as_bytes());
                let bits = t.bits().unwrap_or(64);
                let c = c_int(*t);
                match t.signed() {
                    true => format!(
                        "(({c})t_f_to_i((double){x}, -0x1p{}, 0x1p{}, {from}, {what}, {site}))",
                        bits - 1,
                        bits - 1
                    ),
                    false => {
                        format!("(({c})t_f_to_u((double){x}, 0x1p{bits}, {from}, {what}, {site}))")
                    }
                }
            }
            (Type::Int(i), Type::Float(f)) => {
                let (wide, s) = match i.signed() {
                    true => (format!("((int64_t){x})"), "i"),
                    false => (format!("((uint64_t){x})"), "u"),
                };
                match proved {
                    true => format!("(({}){wide})", c_float(*f)),
                    false => format!("t_{s}_to_{}({wide}, {})", f.name(), self.site(span)),
                }
            }
            _ => return None,
        })
    }

    /// The C call of `f` with `args`, whether it calls a
    /// body (not an intrinsic), and whether what it calls never returns.
    /// The C call of `f` with `args`, at `span`, and whether it never
    /// returns. An intrinsic, and a body that blames its caller, are
    /// given the site of the call (docs/34-blame-caller.md, B2).
    fn call(&mut self, cx: &Cx, f: &Operand, args: &[Operand], span: Span) -> (String, bool) {
        match f {
            Operand::Const(Const::Fn(name, _)) if self.is_intrinsic(name) => {
                let never = self.intrinsic_sig(name).1 == Type::Never;
                let w = self.intrinsic(name);
                let mut vals: Vec<String> = args.iter().map(|a| self.operand(cx, a)).collect();
                vals.push(self.site(span));
                (format!("{w}({})", vals.join(", ")), never)
            }
            Operand::Const(Const::Fn(name, _)) => {
                let exe: &'e Executable = self.exe;
                let body = exe
                    .body(name)
                    .unwrap_or_else(|| panic!("`{name}` has no body"));
                let c = self.body_name(name);
                let never = body.locals[0].ty == Type::Never;
                let mut vals: Vec<String> = args.iter().map(|a| self.operand(cx, a)).collect();
                if self.blames(name) {
                    vals.push(self.site(span));
                }
                (format!("{c}({})", vals.join(", ")), never)
            }
            Operand::Const(Const::Receiver(_)) => {
                let (recv, rest) = args.split_first().expect("a receiver");
                let t = self.operand_ty(cx, recv);
                let e = self.operand(cx, recv);
                let vals: Vec<String> = rest.iter().map(|a| self.operand(cx, a)).collect();
                let never = self.returns_never(&t);
                (self.call_value(&e, &t, vals), never)
            }
            f => {
                let t = self.operand_ty(cx, f);
                let e = self.operand(cx, f);
                let vals: Vec<String> = args.iter().map(|a| self.operand(cx, a)).collect();
                let never = self.returns_never(&t);
                (self.call_value(&e, &t, vals), never)
            }
        }
    }

    /// Does calling what's of type `t` never return?
    fn returns_never(&self, t: &Type) -> bool {
        match t {
            Type::Fn(sig) => *sig.ret == Type::Never,
            Type::Ref(_, _, inner) => self.returns_never(inner),
            Type::Adt(..) => (self.exe.closure_body(t))
                .and_then(|c| self.exe.body(c))
                .is_some_and(|b| b.locals[0].ty == Type::Never),
            _ => false,
        }
    }

    /// The C call of what `e`, of type `t`, is: a function, a closure, or
    /// a reference to one, as the interpreter's `call` sees it.
    fn call_value(&mut self, e: &str, t: &Type, args: Vec<String>) -> String {
        let join = |first: Option<String>, args: Vec<String>| -> String {
            first.into_iter().chain(args).collect::<Vec<_>>().join(", ")
        };
        match t {
            Type::Fn(_) => format!("({e})({})", join(None, args)),
            Type::Ref(_, _, inner) => match &**inner {
                Type::Fn(_) => format!("(*{e})({})", join(None, args)),
                Type::Ref(..) => self.call_value(&format!("(*{e})"), inner, args),
                Type::Adt(..) => {
                    let (c, by) = self.closure_fn(inner);
                    match by {
                        Some(_) => format!("{c}({})", join(Some(e.to_string()), args)),
                        None => panic!("a closure taken by value called through a reference"),
                    }
                }
                t => panic!("a call of a `&{t}`"),
            },
            Type::Adt(..) => {
                let (c, by) = self.closure_fn(t);
                match by {
                    None => format!("{c}({})", join(Some(e.to_string()), args)),
                    Some(_) => panic!("a closure taken by reference called by value"),
                }
            }
            t => panic!("a call of a `{t}`"),
        }
    }

    /// The C function closure type `t` runs, and how it takes the closure.
    fn closure_fn(&mut self, t: &Type) -> (String, Option<bool>) {
        let exe: &'e Executable = self.exe;
        let code = (exe.closure_body(&t.erased()))
            .unwrap_or_else(|| panic!("no body for closure type `{t}`"));
        let body = exe.body(code).expect("a closure's body");
        (self.body_name(code), env_by(body))
    }

    fn terminator(&mut self, cx: &Cx, term: &Term, out: &mut String) {
        match term {
            Term::Goto(t) => {
                let _ = writeln!(out, "    goto bb{};", t.0);
            }
            Term::Branch(o, t, e) => {
                let c = self.operand(cx, o);
                let _ = writeln!(out, "    if ({c}) goto bb{}; else goto bb{};", t.0, e.0);
            }
            Term::Match(p, pats, targets) => {
                let (e, t) = self.place(cx, p);
                for (pat, target) in pats.iter().zip(targets) {
                    // In parentheses once: clang warns of `if ((a == b))`.
                    let c = match self.pat(pat, &e, &t) {
                        c if parenthesized(&c) => c,
                        c => format!("({c})"),
                    };
                    let _ = writeln!(out, "    if {c} goto bb{};", target.0);
                }
                out.push_str("    t_unreachable();\n");
            }
            Term::Return => out.push_str("    return _0;\n"),
            Term::Unreachable => out.push_str("    t_unreachable();\n"),
        }
    }

    /// The C condition that the value `e`, of type `t`, matches `pat`.
    fn pat(&mut self, pat: &Pat, e: &str, t: &Type) -> String {
        let all = |conds: Vec<String>| match conds.as_slice() {
            [] => "1".to_string(),
            [c] if parenthesized(c) => c.clone(),
            _ => format!("({})", conds.join(" && ")),
        };
        match pat {
            Pat::Any => "1".to_string(),
            Pat::Bool(true) => format!("({e})"),
            Pat::Bool(false) => format!("(!{e})"),
            Pat::Str(s) => {
                let lit = self.literal(s.as_bytes());
                format!(
                    "t_bytes_eq({e}.ptr, {e}.len, {lit}.ptr, UINT64_C({}))",
                    s.len()
                )
            }
            // A const's value, in a local of the type matched: a `&str` by
            // its bytes, as a literal's, anything else by C's `==`.
            Pat::Eq(l) => match t {
                Type::Ref(_, _, inner) if **inner == Type::Str => {
                    format!("t_bytes_eq({e}.ptr, {e}.len, _{0}.ptr, _{0}.len)", l.0)
                }
                _ => format!("({e} == _{})", l.0),
            },
            Pat::Range(lo, hi) => {
                let lit = |n: i128| match t {
                    Type::Int(i) if i.signed() => format!("INT64_C({n})"),
                    _ => format!("UINT64_C({n})"),
                };
                let mut conds = Vec::new();
                if let Some(lo) = lo {
                    conds.push(format!("{e} >= {}", lit(*lo)));
                }
                if let Some(hi) = hi {
                    conds.push(format!("{e} <= {}", lit(*hi)));
                }
                all(conds)
            }
            Pat::Variant(v, pats) => {
                let fields = self.variants(t)[*v].1.clone();
                let mut conds = vec![format!("{e}.tag == {v}")];
                for (i, p) in pats.iter().enumerate() {
                    if !matches!(p, Pat::Any) {
                        conds.push(self.pat(p, &format!("{e}.u.v{v}.f{i}"), &fields[i]));
                    }
                }
                all(conds)
            }
            Pat::Struct(fs) => {
                let fields = self.fields(t);
                let conds = (fs.iter())
                    .filter(|(_, p)| !matches!(p, Pat::Any))
                    .map(|(i, p)| self.pat(p, &format!("{e}.f{i}"), &fields[*i]))
                    .collect();
                all(conds)
            }
            Pat::Array(pats) => {
                let Type::Array(elem, _) = t else {
                    panic!("an array pattern of `{t}`")
                };
                let conds = (pats.iter().enumerate())
                    .filter(|(_, p)| !matches!(p, Pat::Any))
                    .map(|(i, p)| self.pat(p, &format!("{e}.a[{i}]"), elem))
                    .collect();
                all(conds)
            }
            // `e` is the reference to it (`place`).
            Pat::Slice(front, back) => {
                let Type::Slice(elem) = t else {
                    panic!("a slice's pattern of `{t}`")
                };
                let mut conds = match (front.len(), back) {
                    (n, None) => vec![format!("{e}.len == {n}")],
                    (n, Some(back)) if n + back.len() > 0 => {
                        vec![format!("{e}.len >= {}", n + back.len())]
                    }
                    _ => Vec::new(),
                };
                let last = back.iter().flat_map(|back| {
                    (back.iter().enumerate())
                        .map(|(i, p)| (format!("{e}.ptr[{e}.len - {}]", back.len() - i), p))
                });
                let values: Vec<(String, &Pat)> = (front.iter().enumerate())
                    .map(|(i, p)| (format!("{e}.ptr[{i}]"), p))
                    .chain(last)
                    .collect();
                for (at, p) in values {
                    if !matches!(p, Pat::Any) {
                        conds.push(self.pat(p, &at, elem));
                    }
                }
                all(conds)
            }
            Pat::Or(alts) => {
                let alts: Vec<String> = alts.iter().map(|p| self.pat(p, e, t)).collect();
                format!("({})", alts.join(" || "))
            }
            Pat::Deref(p) => {
                let Type::Ref(_, _, inner) = t else {
                    panic!("a `&` pattern of `{t}`")
                };
                let inner = inner.erased();
                match unsized_ty(&inner) {
                    true => self.pat(p, e, &inner),
                    false => self.pat(p, &format!("(*{e})"), &inner),
                }
            }
        }
    }

    // Intrinsics.

    /// The C function for intrinsic copy `copy`, taking its parameters,
    /// and then a site, where it may stop the program.
    fn intrinsic(&mut self, copy: &str) -> String {
        if let Some(c) = self.fn_names.get(copy) {
            return c.clone();
        }
        let (params, ret) = self.intrinsic_sig(copy);
        let (params, ret) = (&params[..], &ret);
        let c = self.fresh(&format!("f_{}", sanitize(copy)));
        self.fn_names.insert(copy.to_string(), c.clone());
        let r = self.cty(ret);
        let mut ps: Vec<String> = (params.iter().enumerate())
            .map(|(i, p)| format!("{} a{i}", self.cty(p)))
            .collect();
        ps.push("uint32_t s".to_string());
        let sig = format!("static {r} {c}({})", ps.join(", "));
        let body = self.intrinsic_body(copy, params, ret);
        let _ = writeln!(self.protos, "{sig};");
        let t_name = copy.replace("*/", "* /");
        let _ = writeln!(
            self.defs,
            "/* {t_name} */\n{sig} {{\n    (void)s;\n{body}}}\n"
        );
        c
    }

    fn intrinsic_body(&mut self, copy: &str, params: &[Type], ret: &Type) -> String {
        if self.decls.get(copy).is_some_and(|d| d.is_import()) {
            return self.import_body(copy, params, ret);
        }
        let which =
            (self.exe.intrinsic(copy)).unwrap_or_else(|| panic!("`{copy}` is no intrinsic"));
        let r = self.cty(ret);
        let unit = "    return (t_unit){0};\n".to_string();
        let int = |t: &Type| match t {
            Type::Int(i) => *i,
            t => panic!("`{copy}` of `{t}`"),
        };
        // The element type of what a reference to a slice, array, buffer
        // or arena points to, or that a buffer is.
        let elem = |t: &Type| -> Type {
            let t = match t {
                Type::Ref(_, _, inner) => &**inner,
                t => t,
            };
            match t {
                Type::Slice(e) | Type::Array(e, _) => e.erased(),
                Type::Adt(_, _, args) => args[0].erased(),
                Type::Str => Type::Int(IntTy::U8),
                t => panic!("the element type of `{t}`"),
            }
        };
        let some_none = |g: &mut Gen| (g.variant(ret, "Some"), g.variant(ret, "None"));
        let float = |t: &Type| match t {
            Type::Float(f) => *f,
            t => panic!("`{copy}` of `{t}`"),
        };
        match which {
            Intrinsic::GpuPtx => panic!("`core::gpu::ptx` called, not lowered to its PTX"),
            Intrinsic::SizeOf => {
                let exe: &'e Executable = self.exe;
                let t = (exe.intrinsic_targs(copy).first())
                    .unwrap_or_else(|| panic!("`{copy}` of no type"));
                format!("    return {};\n", self.plain_size(t))
            }
            Intrinsic::WrappingMul => {
                format!("    return t_wmul_{}(a0, a1);\n", suffix(int(&params[0])))
            }
            Intrinsic::Float(op) => match op {
                FloatOp::ToBits(true) => "    return t_f64_to_bits(a0);\n".to_string(),
                FloatOp::ToBits(false) => "    return t_f32_to_bits(a0);\n".to_string(),
                FloatOp::FromBits(true) => "    return t_f64_from_bits(a0);\n".to_string(),
                FloatOp::FromBits(false) => "    return t_f32_from_bits(a0);\n".to_string(),
                // IEEE's square root, which `-fno-math-errno` lets the
                // compiler make the machine's instruction, never a call.
                FloatOp::Sqrt => match float(ret) {
                    FloatTy::F64 => "    return __builtin_sqrt(a0);\n".to_string(),
                    FloatTy::F32 => "    return __builtin_sqrtf(a0);\n".to_string(),
                },
                // The shim's: the machine's instruction where it has one,
                // else worked out exactly (docs/106-math-speed.md).
                FloatOp::MulAdd => match float(ret) {
                    FloatTy::F64 => "    return t_fma_f64(a0, a1, a2);\n".to_string(),
                    FloatTy::F32 => "    return t_fma_f32(a0, a1, a2);\n".to_string(),
                },
                FloatOp::Fused => "    return t_fma_fast();\n".to_string(),
                // C's conversion of an integer, or a `double`, to a float
                // rounds to the nearest, ties to even, as IEEE 754 does.
                FloatOp::Nearest => {
                    let wide = match int(&params[0]).signed() {
                        true => "int64_t",
                        false => "uint64_t",
                    };
                    format!("    return ({r})({wide})a0;\n")
                }
                FloatOp::NearestF64 => format!("    return ({r})a0;\n"),
            },
            Intrinsic::Wrap => {
                let from = int(&params[0]);
                let wide = if from.signed() { "int64_t" } else { "uint64_t" };
                format!(
                    "    return t_wrap_{}((uint64_t)({wide})a0);\n",
                    suffix(int(ret))
                )
            }
            Intrinsic::Least | Intrinsic::Greatest => {
                let i = int(ret);
                let (lo, hi) = i.range_64();
                let n = if which == Intrinsic::Least { lo } else { hi };
                format!("    return {};\n", int_lit(n, i))
            }
            Intrinsic::Panic => "    t_panic(a0.ptr, a0.len, s);\n".to_string(),
            Intrinsic::Spin => format!("    t_spin();\n{unit}"),
            Intrinsic::Sleep => format!("    t_sleep(&a0->f0.f0, a1, a2);\n{unit}"),
            Intrinsic::Wake { all } => format!("    t_wake(&a0->f0.f0, {all});\n{unit}"),
            // A thread's *packet*, on the heap: the thread, how big the
            // packet is, what its closure gives back, then the closure and
            // what runs it, and what a signal's handler runs on when the
            // thread's stack has run out. `join` sees the first four, the
            // same in every packet whose result is the same type, and frees
            // it.
            Intrinsic::ThreadStart => {
                let rt = self.cty(&elem(ret));
                let (f, run) = (self.cty(&params[0]), self.cty(&params[1]));
                let k = self.fresh("t_thread");
                let call = self.call_value("k->run", &params[1], vec!["k->f".to_string()]);
                let _ = writeln!(
                    self.defs,
                    "struct {k} {{ pthread_t th; size_t size; size_t align; {rt} r; {f} f; {run} \
                     run; uint8_t spare[T_SPARE_STACK]; }};\nstatic void *{k}_go(void *p) \
                     {{\n    struct {k} *k = p;\n    t_stack_known(T_STACK, k->spare);\n    \
                     k->r = {call};\n    return NULL;\n}}\n"
                );
                format!(
                    "    struct {k} *k = t_alloc(sizeof(struct {k}), _Alignof(struct {k}), s);\n    \
                     k->size = sizeof(struct {k});\n    k->align = _Alignof(struct {k});\n    \
                     k->f = a0;\n    k->run = a1;\n    t_thread_start(&k->th, {k}_go, k, s);\n    \
                     return ({r}){{k}};\n"
                )
            }
            Intrinsic::ThreadJoin => {
                let rt = self.cty(ret);
                format!(
                    "    struct {{ pthread_t th; size_t size; size_t align; {rt} r; }} *k = a0.p;\n    \
                     t_thread_join(k->th);\n    {rt} r = k->r;\n    \
                     t_free(k, k->size, k->align);\n    return r;\n"
                )
            }
            Intrinsic::ThreadsAvailable => "    return t_threads_available();\n".to_string(),
            Intrinsic::OutOfMemory => "    t_fail(\"out of memory\", s);\n".to_string(),
            Intrinsic::FromUtf8Unchecked => "    return a0;\n".to_string(),
            Intrinsic::Swap => {
                let Type::Ref(_, _, inner) = &params[0] else {
                    panic!("`swap` of `{}`", params[0])
                };
                let t = self.cty(inner);
                format!("    {t} t = *a0;\n    *a0 = *a1;\n    *a1 = t;\n{unit}")
            }
            Intrinsic::EmptySlice { .. } => {
                let e = self.cty(&elem(ret));
                format!("    return ({r}){{({e} *)T_NOWHERE, 0}};\n")
            }
            Intrinsic::ArrayFromFn => {
                let Type::Array(_, n) = ret else {
                    panic!("`from_fn` of `{ret}`")
                };
                let Type::Nat(n) = **n else {
                    panic!("an array of no length")
                };
                if n == 0 {
                    return format!("    (void)a0;\n    return ({r}){{0}};\n");
                }
                let call = self.call_value("a0", &params[0], vec!["i".to_string()]);
                format!(
                    "    {r} r = {{0}};\n    for (uint64_t i = 0; i < {n}; i++) r.a[i] = {call};\n    return r;\n"
                )
            }
            Intrinsic::StrAsBytes => "    return a0;\n".to_string(),
            Intrinsic::StrLen => "    return a0.len;\n".to_string(),
            Intrinsic::Message(op) => match op {
                MessageOp::New => format!("    t_msg_new();\n    return ({r}){{0}};\n"),
                MessageOp::PushStr => format!("    t_msg_push(a1.ptr, a1.len);\n{unit}"),
                MessageOp::PushChar => format!("    t_msg_char(a1);\n{unit}"),
                MessageOp::Abort => "    t_end(s);\n".to_string(),
            },
            Intrinsic::Stdin(op) => match op {
                StdinOp::Read => "    return t_stdin_read(a1.ptr, a1.len);\n".to_string(),
                StdinOp::IsTerminal => "    return isatty(0) == 1;\n".to_string(),
                StdinOp::RawEnter => "    return t_raw_enter();\n".to_string(),
                StdinOp::RawLeave => format!("    t_raw_leave();\n{unit}"),
                StdinOp::Wait => "    return t_stdin_wait(a1);\n".to_string(),
            },
            Intrinsic::Output(out, op) => {
                let (f, fd) = match out {
                    Output::Stdout => ("stdout", 1),
                    Output::Stderr => ("stderr", 2),
                };
                match op {
                    OutputOp::Write => format!("    return t_out_write({f}, a1.ptr, a1.len);\n"),
                    OutputOp::Flush => format!("    return t_out_flush({f});\n"),
                    OutputOp::IsTerminal => format!("    return isatty({fd}) == 1;\n"),
                    OutputOp::Size => format!("    return t_term_size({fd});\n"),
                }
            }
            // What the program was started with, as `t_start_os` kept it:
            // its name at 0, then its arguments.
            Intrinsic::Args(op) => match op {
                ArgsOp::Program => format!(
                    "    {r} r;\n    r.ptr = (void *)t_argv[0];\n    r.len = strlen(t_argv[0]);\n    return r;\n"
                ),
                ArgsOp::Len => "    return t_argc - 1;\n".to_string(),
                ArgsOp::Index => format!(
                    "    char *a = t_argv[a1 + 1];\n    {r} r;\n    r.ptr = (void *)a;\n    r.len = strlen(a);\n    return r;\n"
                ),
            },
            // A variable is `NAME=value`: its name is before the `=`.
            Intrinsic::Env(op) => match op {
                EnvOp::Len => "    return t_envc;\n".to_string(),
                EnvOp::Index => format!(
                    "    char *v = t_envp[a1];\n    size_t eq = t_env_eq[a1];\n    {r} r;\n    \
                     r.f0.ptr = (void *)v;\n    r.f0.len = eq;\n    \
                     r.f1.ptr = (void *)(v + eq + 1);\n    r.f1.len = strlen(v + eq + 1);\n    return r;\n"
                ),
            },
            Intrinsic::Fs(op) => match op {
                FsOp::Open => {
                    let (ok, err) = (self.variant(ret, "Ok"), self.variant(ret, "Err"));
                    let file = self.variants(ret)[ok].1[0].clone();
                    let f = self.cty(&file);
                    format!(
                        "    struct t_file *p = NULL;\n    \
                         uint64_t e = t_file_open(a1.ptr, a1.len, &p, s);\n    \
                         if (e != 0) return ({r}){{.tag = {err}, .u.v{err} = {{e}}}};\n    \
                         return ({r}){{.tag = {ok}, .u.v{ok} = {{({f}){{p}}}}}};\n"
                    )
                }
                FsOp::Write => {
                    "    return t_file_write(a1.ptr, a1.len, a2.ptr, a2.len, a3);\n".to_string()
                }
                FsOp::Remove => "    return t_file_remove(a1.ptr, a1.len);\n".to_string(),
                FsOp::ReadDir => {
                    let (ok, err) = (self.variant(ret, "Ok"), self.variant(ret, "Err"));
                    let dir = self.variants(ret)[ok].1[0].clone();
                    let d = self.cty(&dir);
                    format!(
                        "    struct t_dir *p = NULL;\n    \
                         uint64_t e = t_dir_open(a1.ptr, a1.len, &p, s);\n    \
                         if (e != 0) return ({r}){{.tag = {err}, .u.v{err} = {{e}}}};\n    \
                         return ({r}){{.tag = {ok}, .u.v{ok} = {{({d}){{p}}}}}};\n"
                    )
                }
                FsOp::Metadata => "    return t_metadata(a1.ptr, a1.len, a2, a3);\n".to_string(),
            },
            Intrinsic::Clock(op) => match op {
                ClockOp::Now => "    return t_clock_now();\n".to_string(),
                ClockOp::SleepUntil => format!("    t_clock_sleep_until(a1);\n{unit}"),
                ClockOp::UnixTime => "    return t_unix_time();\n".to_string(),
            },
            Intrinsic::EntropyFill => "    return t_entropy_fill(a1.ptr, a1.len);\n".to_string(),
            Intrinsic::ReadFile(op) => match op {
                ReadFileOp::Read => "    return t_file_read(a0->p, a1.ptr, a1.len);\n".to_string(),
                ReadFileOp::Close => format!("    t_file_close(a0.p);\n{unit}"),
            },
            Intrinsic::ReadDir(op) => match op {
                ReadDirOp::Next => "    return t_dir_next(a0->p);\n".to_string(),
                ReadDirOp::Name => format!("    t_dir_name(a0->p, a1.ptr, a1.len);\n{unit}"),
                ReadDirOp::Close => format!("    t_dir_close(a0.p);\n{unit}"),
            },
            // An `Unsafe` is a struct of what's in it (lemma U5 of
            // docs/46-unsafe-cell.md).
            Intrinsic::UnsafeAsMut | Intrinsic::UnsafeAsRef => "    return &a0->f0;\n".to_string(),
            // An atomic is a struct of an `Unsafe` of what's in it, which
            // the compiler's builtins change, each sequentially consistent
            // (lemma Y7 of docs/38-statics.md). Adding to a signed integer wraps there.
            // A `bool` has no `fetch_and` and the like in every compiler,
            // so it's a loop of compare-and-swaps.
            Intrinsic::Atomic(op) => {
                let sc = "__ATOMIC_SEQ_CST";
                let fetch = |f: &str, c: &str| match *ret == Type::Bool {
                    false => format!("    return __atomic_{f}(&a0->f0.f0, a1, {sc});\n"),
                    true => format!(
                        "    {r} e = __atomic_load_n(&a0->f0.f0, {sc});\n    \
                         while (!__atomic_compare_exchange_n(&a0->f0.f0, &e, e {c} a1, 0, {sc}, \
                         {sc})) {{}}\n    return e;\n"
                    ),
                };
                match op {
                    AtomicOp::Load => format!("    return __atomic_load_n(&a0->f0.f0, {sc});\n"),
                    AtomicOp::Swap => {
                        format!("    return __atomic_exchange_n(&a0->f0.f0, a1, {sc});\n")
                    }
                    AtomicOp::CompareSwap => format!(
                        "    {r} e = a1;\n    \
                         __atomic_compare_exchange_n(&a0->f0.f0, &e, a2, 0, {sc}, {sc});\n    \
                         return e;\n"
                    ),
                    AtomicOp::FetchAnd => fetch("fetch_and", "&"),
                    AtomicOp::FetchOr => fetch("fetch_or", "|"),
                    AtomicOp::FetchXor => fetch("fetch_xor", "^"),
                    AtomicOp::FetchAdd => fetch("fetch_add", "+"),
                    AtomicOp::FetchSub => fetch("fetch_sub", "-"),
                }
            }
            // A volatile value is a struct of an `Unsafe` of what's at its
            // address, which is where the `&` to it points: each read and write is one
            // volatile access of it (lemma V of docs/40-extern.md).
            Intrinsic::Volatile(op) => {
                let e = self.cty(&elem(match op {
                    VolatileOp::At => ret,
                    _ => &params[0],
                }));
                match op {
                    VolatileOp::At => format!("    return ({r})(uintptr_t)a0;\n"),
                    VolatileOp::Read => format!("    return *(volatile {e} *)&a0->f0.f0;\n"),
                    VolatileOp::Write => format!("    *(volatile {e} *)&a0->f0.f0 = a1;\n{unit}"),
                }
            }
            // An address, whose accesses check what's cheap to check of
            // their obligations, a null or misaligned one, as a `RawBuf`'s
            // check their index. A value is copied in and out by
            // `memcpy`, which C defines whatever was written there, rather
            // than a load through a pointer of the type.
            Intrinsic::Ptr(op) => {
                let e = |g: &mut Gen, t: &Type| -> String {
                    let t = match t.erased() {
                        Type::Ref(_, _, inner) => *inner,
                        t => t,
                    };
                    match t {
                        Type::Slice(e) => g.cty(&e),
                        Type::Adt(_, _, args) => g.cty(&args[0]),
                        t => panic!("`{copy}` of `{t}`"),
                    }
                };
                let broken = "t_fail(\"unsafe code broke its obligation\", s)";
                let bad = |e: &str| format!("!a0.p || (uintptr_t)a0.p % _Alignof({e})");
                match op {
                    PtrOp::Null => format!("    return ({r}){{0}};\n"),
                    PtrOp::IsNull => "    return a0.p == 0;\n".to_string(),
                    PtrOp::To => format!("    return ({r}){{(void *)a0}};\n"),
                    PtrOp::ToFirst => format!("    return ({r}){{(void *)a0.ptr}};\n"),
                    PtrOp::Cast => format!("    return ({r}){{a0.p}};\n"),
                    // More values than the greatest `isize` of bytes can
                    // hold are more than are there.
                    PtrOp::Slice | PtrOp::SliceMut => {
                        let e = e(self, ret);
                        format!(
                            "    if (a1 == 0) return ({r}){{({e} *)T_NOWHERE, 0}};\n    \
                             if ({} || a1 > (uint64_t)PTRDIFF_MAX / sizeof({e})) {broken};\n    \
                             return ({r}){{({e} *)a0.p, a1}};\n",
                            bad(&e)
                        )
                    }
                    PtrOp::Read => {
                        let e = e(self, &params[0]);
                        format!(
                            "    if ({}) {broken};\n    {e} v;\n    \
                             __builtin_memcpy(&v, a0.p, sizeof v);\n    return v;\n",
                            bad(&e)
                        )
                    }
                    PtrOp::Write => {
                        let e = e(self, &params[0]);
                        format!(
                            "    if ({}) {broken};\n    \
                             __builtin_memcpy(a0.p, &a1, sizeof a1);\n{unit}",
                            bad(&e)
                        )
                    }
                }
            }
            // The bytes up to and with the first 0, as C's `strlen` counts
            // them, which the freestanding target hasn't got.
            Intrinsic::CStrFromPtr => format!(
                "    if (!a0.p) t_fail(\"unsafe code broke its obligation\", s);\n    \
                 const uint8_t *b = a0.p;\n    uint64_t n = 0;\n    while (b[n]) n++;\n    \
                 return ({r}){{{{(uint8_t *)b, n + 1}}}};\n"
            ),
            Intrinsic::Slots(op) => {
                let e = self.cty(&elem(&params.first().cloned().unwrap_or(ret.clone())));
                match op {
                    SlotsOp::New => format!("    return ({r}){{0}};\n"),
                    SlotsOp::Alloc => format!(
                        "    {e} *p = t_alloc(sizeof({e}), _Alignof({e}), s);\n    *p = a1;\n    \
                         t_grow_ptrs(&a0->items, &a0->cap, a0->len, s);\n    \
                         a0->items[a0->len++] = p;\n    return p;\n"
                    ),
                    SlotsOp::Len => "    return a0->len;\n".to_string(),
                }
            }
            Intrinsic::RawBuf(op) => {
                let buf = match op {
                    RawBufOp::New | RawBufOp::Empty => ret.clone(),
                    _ => params[0].clone(),
                };
                let e = self.cty(&elem(&buf));
                let broken = "t_fail(\"unsafe code broke its obligation\", s)";
                match op {
                    RawBufOp::New => format!(
                        "    if (a0 == 0) return ({r}){{({e} *)T_NOWHERE, 0}};\n    \
                         if (a0 > (uint64_t)PTRDIFF_MAX / sizeof({e})) t_oom_slots(a0, s);\n    \
                         {e} *p = t_platform_alloc(a0 * sizeof({e}), _Alignof({e}));\n    \
                         if (!p) t_oom_slots(a0, s);\n    \
                         return ({r}){{p, a0}};\n"
                    ),
                    RawBufOp::Empty => format!("    return ({r}){{({e} *)T_NOWHERE, 0}};\n"),
                    RawBufOp::Cap => "    return a0->cap;\n".to_string(),
                    RawBufOp::Grow => format!(
                        "    uint64_t n = a0->cap + a1;\n    \
                         if (n < a0->cap || n > (uint64_t)PTRDIFF_MAX / sizeof({e})) t_oom_slots(n, s);\n    \
                         if (n == 0) return (t_unit){{0}};\n    \
                         {e} *p = a0->cap\n        \
                         ? t_platform_realloc(a0->ptr, a0->cap * sizeof({e}), _Alignof({e}), n * sizeof({e}))\n        \
                         : t_platform_alloc(n * sizeof({e}), _Alignof({e}));\n    \
                         if (!p) t_oom_slots(n, s);\n    a0->ptr = p;\n    a0->cap = n;\n{unit}"
                    ),
                    RawBufOp::Slice | RawBufOp::SliceMut => format!(
                        "    if (!(a1 <= a2 && a2 <= a0->cap)) {broken};\n    \
                         return ({r}){{a1 ? a0->ptr + a1 : a0->ptr, a2 - a1}};\n"
                    ),
                    RawBufOp::Write => {
                        format!("    if (a1 >= a0->cap) {broken};\n    a0->ptr[a1] = a2;\n{unit}")
                    }
                    RawBufOp::Read => {
                        format!("    if (a1 >= a0->cap) {broken};\n    return a0->ptr[a1];\n")
                    }
                    // Its slots and the slice's values are apart: the slice
                    // is a `&` and the buffer lent `&mut`, alive at once.
                    RawBufOp::CopyIn => format!(
                        "    if (a1 > a0->cap || a2.len > a0->cap - a1) {broken};\n    \
                         if (a2.len) __builtin_memcpy(a0->ptr + a1, a2.ptr, a2.len * sizeof({e}));\n{unit}"
                    ),
                    RawBufOp::Free => format!(
                        "    if (a0.cap) t_platform_free(a0.ptr, a0.cap * sizeof({e}), _Alignof({e}));\n{unit}"
                    ),
                }
            }
            // An array's, by reference.
            Intrinsic::Array(op) => {
                let Type::Ref(_, _, inner) = &params[0] else {
                    panic!("`{copy}` of `{}`", params[0])
                };
                let Type::Array(e, n) = &**inner else {
                    panic!("`{copy}` of `{inner}`")
                };
                let Type::Nat(n) = **n else {
                    panic!("an array of no length")
                };
                let e = self.cty(e);
                match op {
                    ArrayOp::Len => format!("    (void)a0;\n    return UINT64_C({n});\n"),
                    ArrayOp::AsSlice | ArrayOp::AsMutSlice if n == 0 => {
                        format!("    (void)a0;\n    return ({r}){{({e} *)T_NOWHERE, 0}};\n")
                    }
                    ArrayOp::AsSlice | ArrayOp::AsMutSlice => {
                        format!("    return ({r}){{a0->a, {n}}};\n")
                    }
                }
            }
            // What the checker proved, each `t_bug`'s condition, is checked
            // again in a debug build only (`proved`, D3 of docs/105).
            Intrinsic::Slice(op) => match op {
                SliceOp::Len => "    return a0.len;\n".to_string(),
                SliceOp::ByteLen => {
                    let Type::Ref(_, _, inner) = &params[0] else {
                        panic!("`{copy}` of `{}`", params[0])
                    };
                    let Type::Slice(e) = &**inner else {
                        panic!("`{copy}` of `{inner}`")
                    };
                    format!("    return a0.len * {};\n", self.plain_size(e))
                }
                SliceOp::Index | SliceOp::IndexMut => format!(
                    "{}    return a0.ptr + a1;\n",
                    self.proved_check("a1 >= a0.len", "index out of range")
                ),
                SliceOp::Get | SliceOp::GetMut => {
                    let (some, none) = some_none(self);
                    format!(
                        "    if (a1 < a0.len) return ({r}){{.tag = {some}, .u.v{some} = {{a0.ptr + a1}}}};\n    \
                         return ({r}){{.tag = {none}}};\n"
                    )
                }
                // The two are a `&mut` and a `&` alive at once, so they share
                // no values: one copy of the memory, all at once.
                SliceOp::CopyFrom => format!(
                    "{}    if (a0.len) __builtin_memcpy(a0.ptr, a1.ptr, a0.len * sizeof *a0.ptr);\n{unit}",
                    self.proved_check(
                        "a0.len != a1.len",
                        "copy between slices of different lengths"
                    )
                ),
                SliceOp::Cut | SliceOp::CutMut => {
                    let sl = self.cty(&params[0]);
                    format!(
                        "{}    return ({r}){{({sl}){{a0.ptr, a1}}, ({sl}){{a1 ? a0.ptr + a1 : a0.ptr, a0.len - a1}}}};\n",
                        self.proved_check("a1 > a0.len", "split out of range")
                    )
                }
            },
        }
    }

    // The program.

    /// The body of the wrapper of import `copy`, an `extern fn` with no
    /// body, of parameters `params` and result `ret`: it calls the C
    /// function, declared under a name of its own, with the symbol of the
    /// import's, so that no name of C's, nor any header's declaration of
    /// it, can clash (lemma E4 of docs/40-extern.md).
    fn import_body(&mut self, copy: &str, params: &[Type], ret: &Type) -> String {
        let name = c_name(&self.decls[copy].name.name);
        let c = self.fresh(&format!("c_{name}"));
        let args: Vec<String> = (params.iter().enumerate())
            .map(|(i, p)| c_arg(&p.erased(), &format!("a{i}")))
            .collect();
        let proto = c_prototype(&c, params, ret);
        let _ = writeln!(self.protos, "extern {proto} __asm__(T_SYMBOL(\"{name}\"));");
        let call = format!("{c}({})", args.join(", "));
        match ret {
            Type::Never => format!("    {call};\n    t_unreachable();\n"),
            Type::Unit => format!("    {call};\n    return (t_unit){{0}};\n"),
            Type::Adt(n, ..) if n == crate::check::PTR => {
                format!("    return ({}){{{call}}};\n", self.cty(ret))
            }
            _ => format!("    return {call};\n"),
        }
    }

    /// Writes the C function of each export, an `extern fn` with a body: one
    /// with the export's symbol, and C's types, which calls the function
    /// the body is. The platform's are written under their own names, as
    /// the runtime declares them (lemma P of docs/40-extern.md).
    fn exports(&mut self) {
        let exe: &'e Executable = self.exe;
        let mut exports: Vec<(&'e str, &'e FnDecl)> = (self.decls.iter())
            .filter(|(_, d)| d.ext.is_some_and(|e| !e.import))
            .map(|(n, d)| (*n, *d))
            .collect();
        exports.sort_by_key(|(n, _)| *n);
        for (copy, d) in exports {
            let body = exe
                .body(copy)
                .unwrap_or_else(|| panic!("`{copy}` has no body"));
            let f = self.body_name(copy);
            let params: Vec<Type> = (1..=body.params)
                .map(|i| body.locals[i].ty.clone())
                .collect();
            let ret = body.locals[0].ty.clone();
            let name = c_name(&d.name.name);
            let hook = crate::check::PLATFORM_HOOKS.contains(&name);
            let c = match hook {
                true => name.to_string(),
                false => self.fresh(&format!("x_{name}")),
            };
            let proto = c_prototype(&c, &params, &ret);
            if !hook {
                let _ = writeln!(self.protos, "{proto} __asm__(T_SYMBOL(\"{name}\"));");
            }
            let ps: Vec<String> = (params.iter().enumerate())
                .map(|(i, p)| format!("{} a{i}", c_scalar(p)))
                .collect();
            let ps = match ps.is_empty() {
                true => "void".to_string(),
                false => ps.join(", "),
            };
            // A `Ptr` C gives is the struct of its address.
            let args: Vec<String> = (params.iter().enumerate())
                .map(|(i, p)| match p.erased() {
                    Type::Adt(n, ..) if n == crate::check::PTR => {
                        format!("({}){{a{i}}}", self.cty(p))
                    }
                    _ => format!("a{i}"),
                })
                .collect();
            let call = format!("{f}({})", args.join(", "));
            let body = match ret.erased() {
                Type::Never => format!("    {call};\n    t_unreachable();\n"),
                Type::Unit => format!("    (void){call};\n"),
                Type::Adt(n, ..) if n == crate::check::PTR => format!("    return {call}.p;\n"),
                _ => format!("    return {call};\n"),
            };
            let r = c_result(&ret);
            let _ = writeln!(
                self.exported,
                "/* extern fn {name} */\n{r} {c}({ps}) {{\n{body}}}\n"
            );
        }
    }

    fn finish(mut self) -> String {
        let main = match self.kernels.is_empty() {
            true => self.main(),
            false => self.kernel_entries(),
        };
        // The structs, each after those it holds by value.
        let mut defs: HashMap<String, (String, Vec<Type>)> = HashMap::new();
        let mut i = 0;
        while i < self.ty_order.len() {
            let t = self.ty_order[i].clone();
            let d = self.define(&t);
            defs.insert(key(&t), d);
            i += 1;
        }
        let mut structs = String::new();
        let mut done = HashSet::new();
        fn visit(
            t: &Type,
            defs: &HashMap<String, (String, Vec<Type>)>,
            done: &mut HashSet<String>,
            out: &mut String,
        ) {
            let Some((def, deps)) = defs.get(&key(t)) else {
                return;
            };
            if !done.insert(key(t)) {
                return;
            }
            for d in deps {
                visit(d, defs, done, out);
            }
            out.push_str(def);
        }
        for t in &self.ty_order {
            visit(t, &defs, &mut done, &mut structs);
        }
        let mut out = String::new();
        out.push_str("/* Written by `t build` (https://github.com/lkurcak/t-lang). */\n");
        if self.options.target == crate::Target::Hosted && self.kernels.is_empty() {
            // Threads and `sched_yield`, which strict C11 leaves out; and
            // `getentropy` and the terminal's size, which POSIX does too.
            out.push_str("#define _POSIX_C_SOURCE 200809L\n");
            out.push_str("#define _DEFAULT_SOURCE 1\n#define _DARWIN_C_SOURCE 1\n");
        }
        out.push_str(SHIM);
        out.push('\n');
        match self.options.target {
            _ if !self.kernels.is_empty() => out.push_str(DEVICE),
            crate::Target::Hosted => out.push_str(HOSTED),
            crate::Target::Freestanding => out.push_str(FREESTANDING),
        }
        out.push('\n');
        for t in &self.ty_order {
            let name = &self.tys[&key(t)];
            let _ = writeln!(out, "typedef struct {name} {name};");
        }
        out.push_str(&self.fn_ptr_defs);
        out.push_str(&structs);
        out.push('\n');
        out.push_str(&self.protos);
        out.push('\n');
        out.push_str(&self.lit_defs);
        out.push_str(&self.static_defs);
        out.push_str("\nstatic const char *const t_sites[] = {\n");
        for s in &self.site_texts {
            let _ = writeln!(out, "    {},", c_str(s.as_bytes()));
        }
        out.push_str("    \"\",\n};\n\n");
        out.push_str("static const char *t_site_text(uint32_t site) { return t_sites[site]; }\n\n");
        out.push_str(&self.defs);
        out.push_str(&self.exported);
        out.push_str(&main);
        out
    }

    /// C's `main`: runs T's, reports the error it gives back, if it gives
    /// back one, drops what it gives back, and ends as `t run` does. On the
    /// freestanding target, `t_main`, which the platform calls, and which
    /// runs T's and returns (lemma F4 of docs/39-freestanding.md). For a
    /// program of tests, runs the one its argument says, the same way.
    fn main(&mut self) -> String {
        if !self.tests.is_empty() {
            return self.test_main();
        }
        let exe: &'e Executable = self.exe;
        let Some(body) = exe.body("main") else {
            return String::new();
        };
        let main = self.body_name("main");
        // The functions `main` gets to are all written: these are only
        // looked up.
        let ret_ty = body.locals[0].ty.erased();
        let ret = self.cty(&ret_ty);
        let args = match body.params {
            0 => String::new(),
            _ => format!("({}){{0}}", self.cty(&body.locals[1].ty)),
        };
        let mut out = String::new();
        if self.options.target == crate::Target::Freestanding {
            assert!(
                exe.report("main").is_none(),
                "a freestanding `main` gives back `()`"
            );
            out.push_str("void t_main(void);\n\nvoid t_main(void) {\n");
            let _ = writeln!(out, "    {ret} r = {main}({args});\n    (void)r;");
            if let Some(glue) = exe.entry_drop("main") {
                let _ = writeln!(out, "    {}(r);", self.fn_names[glue]);
            }
            out.push_str("}\n");
            return out;
        }
        out.push_str("int main(int argc, char **argv) {\n    t_start();\n");
        match body.params {
            0 => out.push_str("    (void)argc;\n    (void)argv;\n"),
            _ => {
                let at = self.site_id(self.decls["main"].name.span);
                let _ = writeln!(out, "    t_start_os(argc, argv, {at});");
            }
        }
        out.push_str(&self.entry_body("main", &args));
        out.push_str("}\n");
        out
    }

    /// The functions the GPU calls, one for each kernel, by its name: each
    /// runs it for the thread's index `i`, given element `i` of each buffer
    /// it takes one of, if each has an element `i`, and the rest as they
    /// are (lemma K1 of docs/114-kernels.md). A buffer, whole or not, is a
    /// slice's struct, its address and its length, as the launch gives it.
    fn kernel_entries(&mut self) -> String {
        let exe: &'e Executable = self.exe;
        let mut out = String::new();
        for k in self.kernels.clone() {
            let body = exe.body(&k).expect("a kernel's body");
            let f = self.body_name(&k);
            let name = c_name(&k).to_string();
            let c = self.fresh(&format!("k_{name}"));
            let mut params = Vec::new();
            let mut bounds = Vec::new();
            let mut args = vec!["i".to_string()];
            // Local 0 is the result, 1 the index, and the parameters
            // after it the rest.
            let rest = body.locals.iter().enumerate().take(body.params + 1);
            for (j, local) in rest.skip(2) {
                let t = local.ty.erased();
                match &t {
                    Type::Ref(_, _, inner) if matches!(**inner, Type::Slice(_)) => {
                        params.push(format!("{} a{j}", self.cty(&t)));
                        args.push(format!("a{j}"));
                    }
                    Type::Ref(_, m, inner) => {
                        let slice =
                            Type::Ref(Region::Erased, *m, Box::new(Type::Slice(inner.clone())));
                        params.push(format!("{} a{j}", self.cty(&slice)));
                        bounds.push(format!("i >= a{j}.len"));
                        args.push(format!("&a{j}.ptr[i]"));
                    }
                    t => {
                        params.push(format!("{} a{j}", self.cty(t)));
                        args.push(format!("a{j}"));
                    }
                }
            }
            let params = match params.is_empty() {
                true => "void".to_string(),
                false => params.join(", "),
            };
            let attr = "__attribute__((nvptx_kernel))";
            let _ = writeln!(out, "/* kernel {name} */");
            let _ = writeln!(out, "{attr} void {c}({params}) __asm__(\"{name}\");");
            let _ = writeln!(out, "{attr} void {c}({params}) {{");
            out.push_str("    uint64_t i = t_thread();\n");
            if !bounds.is_empty() {
                let _ = writeln!(out, "    if ({}) return;", bounds.join(" || "));
            }
            let _ = writeln!(out, "    (void){f}({});", args.join(", "));
            out.push_str("}\n\n");
        }
        out
    }

    /// What C's `main` does to run `entry`, `main` or a test, with
    /// arguments `args`: runs it, reports the error it gives back, if any,
    /// drops what it gives back, and returns with what `t_exit` says: 1 if
    /// it gave back an error, the status an `ExitCode` says, or else 0.
    fn entry_body(&mut self, entry: &str, args: &str) -> String {
        let exe: &'e Executable = self.exe;
        let body = exe.body(entry).expect("an entry's body");
        let f = self.body_name(entry);
        let ret_ty = body.locals[0].ty.erased();
        let ret = self.cty(&ret_ty);
        let mut out = String::new();
        let _ = writeln!(out, "    {ret} r = {f}({args});");
        // An `ExitCode`'s one field is its status.
        let mut status = match &ret_ty {
            Type::Adt(symbol, ..) if symbol == crate::check::EXIT_CODE => "r.f0".to_string(),
            _ => "0".to_string(),
        };
        let _ = writeln!(out, "    (void)r;");
        if let Some(report) = exe.report(entry) {
            let err = self.variant(&ret_ty, "Err");
            let rb = exe.body(report).expect("a report's body");
            let report = self.fn_names[report].clone();
            let e_ty = self.cty(&self.variants(&ret_ty)[err].1[0].clone());
            let stderr = self.cty(&rb.locals[2].ty);
            let _ = writeln!(
                out,
                "    if (r.tag == {err}) {{ {e_ty} e = r.u.v{err}.f0; {report}(&e, ({stderr}){{0}}); }}"
            );
            let _ = writeln!(out, "    int status = r.tag == {err} ? 1 : 0;");
            status = "status".to_string();
        }
        if let Some(glue) = exe.entry_drop(entry) {
            let glue = self.fn_names[glue].clone();
            let _ = writeln!(out, "    {glue}(r);");
        }
        let at = self.site_id(self.decls[entry].name.span);
        let _ = writeln!(out, "    return t_exit({status}, {at});");
        out
    }

    /// C's `main` for a program of tests: runs test `tests[i]`, `i` its
    /// only argument, as `main` runs T's `main`. Anything else is a
    /// mistake of whatever ran it, which it says, and fails with 2.
    fn test_main(&mut self) -> String {
        let mut runners = String::new();
        let mut cases = String::new();
        for (i, test) in self.tests.clone().iter().enumerate() {
            let body = self.entry_body(test, "");
            let name = self.fresh(&format!("t_test_{i}"));
            let _ = writeln!(runners, "static int {name}(void) {{\n{body}}}\n");
            let _ = writeln!(cases, "    case {i}: return {name}();");
        }
        let mut out = runners;
        out.push_str("int main(int argc, char **argv) {\n");
        out.push_str("    char *end = NULL;\n");
        out.push_str("    long i = argc == 2 ? strtol(argv[1], &end, 10) : -1;\n");
        out.push_str("    if (end == NULL || *end != 0 || end == argv[1]) i = -1;\n");
        out.push_str("    t_start();\n    switch (i) {\n");
        out.push_str(&cases);
        out.push_str("    default:\n");
        out.push_str("        fputs(\"this runs a test of a T program: its index, as `t test` gives it\\n\", stderr);\n");
        out.push_str("        return 2;\n    }\n}\n");
        out
    }
}

/// Compiles C program `c` to an executable at `out`, with the C compiler
/// `c_compiler` names, and the flags `$T_LANG_CFLAGS` adds after the
/// usual ones. What it says when it fails is the error. For the
/// freestanding target, to an object, with no C library: the platform
/// links it with what it needs (see docs/39-freestanding.md). With no
/// stack protector, as nothing would be there to report a smashed stack.
pub fn compile(c: &str, out: &std::path::Path, target: crate::Target) -> Result<(), CompileError> {
    compile_linked(c, out, target, &[], &[])
}

/// `compile`, linking the C libraries `links`, each by name, as a
/// package's `links` says (docs/112-ffi.md), and passing the C compiler
/// `args` too, after the usual flags: where to find them, say, for a test.
/// The linker finds them where it looks, and where `$LIBRARY_PATH` says.
pub fn compile_linked(
    c: &str,
    out: &std::path::Path,
    target: crate::Target,
    links: &[String],
    args: &[String],
) -> Result<(), CompileError> {
    if cfg!(windows) && target == crate::Target::Hosted {
        return Err(CompileError::Unsupported);
    }
    let cc = c_compiler();
    let extra = std::env::var("T_LANG_CFLAGS").unwrap_or_default();
    let freestanding: &[&str] = match target {
        crate::Target::Hosted => &["-pthread"],
        crate::Target::Freestanding => &["-ffreestanding", "-fno-stack-protector", "-c"],
    };
    // `-O3`, as Rust's release builds are: at `-O2`, gcc inlines too
    // little of the small functions T's C is made of, and clang unrolls
    // too little (docs/105-float-speed.md). Each float operation rounded
    // once, as IEEE 754 says, as the interpreter does (lemma F7 of
    // docs/101-floats.md). Each page of a frame touched as it's made, so
    // that a stack that runs out meets what's below it, however big the
    // frame (C5 of docs/33-c-backend.md).
    let flags: Vec<String> = [
        "-std=c11",
        "-O3",
        "-ffp-contract=off",
        "-fno-math-errno",
        "-fstack-clash-protection",
    ]
    .iter()
    .chain(freestanding)
    .map(|f| f.to_string())
    .collect();
    // The C libraries the program's packages link, then the C math
    // library, after the program, which may import their functions
    // (docs/40-extern.md); T's floats need none of it.
    let after: Vec<String> = (links.iter().map(|l| format!("-l{l}")))
        .chain(match target {
            crate::Target::Hosted => Some("-lm".to_string()),
            crate::Target::Freestanding => None,
        })
        .chain(args.iter().cloned())
        .chain(extra.split_whitespace().map(str::to_string))
        .collect();
    // What a test keeps of what the compiler made before (`cache`).
    let entry = cache::entry(
        &cc,
        &[&flags[..], &["-o".to_string()], &after[..]].concat(),
        c,
    );
    if entry.as_ref().is_some_and(|e| cache::take(e, out)) {
        return Ok(());
    }
    let dir = crate::scratch_dir("build").map_err(CompileError::Failed)?;
    let file = dir.join("main.c");
    let result = (|| {
        std::fs::write(&file, c)
            .map_err(|e| CompileError::Failed(format!("cannot write `{}`: {e}", file.display())))?;
        let output = std::process::Command::new(&cc)
            .args(&flags)
            .arg("-o")
            .arg(out)
            .arg(&file)
            .args(&after)
            .output()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => CompileError::NoCompiler(cc.clone()),
                _ => CompileError::Failed(format!("cannot run the C compiler `{cc}`: {e}")),
            })?;
        match output.status.success() {
            true => Ok(()),
            false => Err(CompileError::Failed(format!(
                "the C compiler `{cc}` failed:\n{}",
                String::from_utf8_lossy(&output.stderr)
            ))),
        }
    })();
    let _ = std::fs::remove_dir_all(&dir);
    if let (Ok(()), Some(entry)) = (&result, entry) {
        cache::keep(out, &entry);
    }
    result
}

/// The PTX of C program `c` for the GPU (`emit_kernels`), compiled by
/// clang for its NVPTX target: `$CC` if it's a clang, else `clang`. Each
/// float operation rounded once, as on the CPU: `-ffp-contract=off` makes
/// clang write `add.rn`, `mul.rn`, `div.rn` and `sqrt.rn`, which `ptxas`
/// never fuses, and `fma.rn` only for a `mul_add` (lemma K4 of
/// docs/114-kernels.md). For `sm_52` and later, which the driver compiles
/// it for, whichever GPU it finds.
pub fn compile_ptx(c: &str) -> Result<String, CompileError> {
    let dir = crate::scratch_dir("ptx").map_err(CompileError::Failed)?;
    let (file, out) = (dir.join("kernels.c"), dir.join("kernels.ptx"));
    let result = (|| {
        std::fs::write(&file, c)
            .map_err(|e| CompileError::Failed(format!("cannot write `{}`: {e}", file.display())))?;
        let cc = clang();
        let output = std::process::Command::new(&cc)
            .args(["--target=nvptx64-nvidia-cuda", "-march=sm_52"])
            .args(["-std=c11", "-O3", "-ffp-contract=off", "-fno-math-errno"])
            .args(["-ffreestanding", "-S", "-o"])
            .arg(&out)
            .arg(&file)
            .output()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => CompileError::NoClang(cc.clone()),
                _ => CompileError::Failed(format!("cannot run `{cc}`: {e}")),
            })?;
        if !output.status.success() {
            let why = String::from_utf8_lossy(&output.stderr);
            return Err(match why.contains("nvptx") && why.contains("target") {
                true => CompileError::NoNvptx(cc, why.trim().to_string()),
                false => {
                    CompileError::Failed(format!("`{cc}` failed to compile the GPU's code:\n{why}"))
                }
            });
        }
        std::fs::read_to_string(&out)
            .map_err(|e| CompileError::Failed(format!("cannot read `{}`: {e}", out.display())))
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// The clang the GPU's code is compiled with: `$CC`, if it's a clang, as
/// it may be one of several versions; else `clang`.
fn clang() -> String {
    match std::env::var("CC") {
        Ok(cc)
            if Path::new(&cc)
                .file_name()
                .is_some_and(|n| n.to_string_lossy().contains("clang")) =>
        {
            cc
        }
        _ => "clang".to_string(),
    }
}

/// The C compiler programs are compiled with: `$CC`, or else `clang` if
/// there's one on the `PATH`, or else `cc` (D1 of docs/105-float-speed.md).
/// clang compiles T's C faster than gcc does, and makes faster code of it,
/// as LLVM does Rust's; and it's what `cc` is on macOS. The C means the
/// same to either, so a program does the same whichever compiles it.
pub fn c_compiler() -> String {
    static FOUND: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    if let Ok(cc) = std::env::var("CC") {
        return cc;
    }
    let found = FOUND.get_or_init(|| {
        let path = std::env::var_os("PATH").unwrap_or_default();
        match std::env::split_paths(&path).any(|dir| dir.join("clang").is_file()) {
            true => "clang".to_string(),
            false => "cc".to_string(),
        }
    });
    found.clone()
}

/// Whether C expression `c` is in parentheses that close at its end, as
/// `(a == b)` is, and neither `(*p).tag == 1` nor `(a) && (b)` is.
fn parenthesized(c: &str) -> bool {
    let mut depth = 0usize;
    for (i, ch) in c.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' if depth == 1 => return i + 1 == c.len(),
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => return false,
            _ => {}
        }
    }
    false
}

/// The type whose C struct a field or element of type `t` holds by value,
/// which must be defined before the struct it's in: a reference to a
/// slice or `str`, or a box of one, holds the struct of the slice.
fn held(t: &Type) -> Type {
    match t.erased() {
        Type::Ref(_, _, inner) | Type::Box(inner) => match *inner {
            Type::Slice(e) => Type::Slice(e),
            Type::Str => Type::Slice(Box::new(Type::Int(IntTy::U8))),
            inner => Type::Ref(Region::Erased, false, Box::new(inner)),
        },
        t => t,
    }
}

/// Why `compile` failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
    /// There's no C compiler of this name: `c_compiler`'s.
    NoCompiler(String),
    /// The C backend isn't for this machine's system: it's for 64-bit
    /// Linux and macOS (docs/33-c-backend.md).
    Unsupported,
    /// There's no clang of this name, which compiles the GPU's code.
    NoClang(String),
    /// This clang has no NVPTX target: its messages.
    NoNvptx(String, String),
    /// What went wrong otherwise, the C compiler's messages included.
    Failed(String),
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompileError::NoCompiler(cc) => write!(
                f,
                "there's no C compiler `{cc}`, which `t` compiles programs with: install clang \
                 or another, or name one with $CC"
            ),
            CompileError::Unsupported => {
                f.write_str("compiling programs is for Linux and macOS, for now, which this isn't")
            }
            CompileError::NoClang(cc) => write!(
                f,
                "there's no `{cc}`, which compiles the GPU's code, for `core::gpu::ptx`: install \
                 clang, or name one with $CC"
            ),
            CompileError::NoNvptx(cc, why) => write!(
                f,
                "`{cc}` can't compile for the GPU, for `core::gpu::ptx`: it has no NVPTX target, \
                 which LLVM's own builds and Linux's have, and Apple's hasn't ({why})"
            ),
            CompileError::Failed(why) => f.write_str(why),
        }
    }
}

impl From<CompileError> for String {
    fn from(e: CompileError) -> String {
        e.to_string()
    }
}
