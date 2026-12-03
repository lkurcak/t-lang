# The GPU, through CUDA's driver API

Item 7 of [the ML path](ml-path.md). Groundwork, from step 112 (0.120.0,
`docs/112-ffi.md`), on 2026-12-03.

## What works

The program below adds two vectors of 4096 floats on the RTX 5070 (compute capability 12.0,
driver 620.73.04), through `libcuda` alone: its `t.toml` says `libraries = ["std"]` and
`links = ["cuda"]`, and `t run main.t` prints the GPU's name, `6142.5` and `0` wrong
elements. The kernel is PTX, NVIDIA's assembly language, written by hand as a `c"..."`
literal for `.target sm_50`, which the driver compiles for the GPU it finds
(`cuModuleLoadData`). Every call is through step 112's rules: out-parameters as `&mut`
(`cuCtxCreate_v2`, `cuMemAlloc_v2`), handles as `Ptr`s of fieldless structs, host buffers lent
as slices with their byte counts tied to them by refinements, C strings as `CStr`, and the
kernel's arguments as an array of `Ptr::to`s cast to `Ptr<u8>`, CUDA's `void **`.

## What it found

- **No toolkit here.** The machine has the driver (`/usr/lib/libcuda.so`) but not the CUDA
  toolkit, so no NVRTC (`libnvrtc`) and no `nvcc`. PTX through `cuModuleLoadData` needs
  neither. Item 8's plan compiles kernels to CUDA C and then through NVRTC; without the
  toolkit, T would write PTX itself, which the C backend's shape (one statement per operation)
  suits, and which keeps T's rounding (`add.rn.f32`, no fused `fma` unless asked) in its own
  hands.
- **A library, not `std`.** Since step 112 a library may import and link, so item 7 can be a
  package of t-libs, `cuda`, with `links = ["cuda"]`, rather than a module of `std`. A program
  that doesn't use the GPU then doesn't link `libcuda`, and CI machines without one still
  build everything else.
- **Generic buffers.** A `DeviceBuffer<T: Copy>` copies any `T` by casting a slice's address,
  `Ptr::to_first(xs).cast::<u8>()`, and passing its byte count, which needs the size of a `T`:
  T has no `size_of` yet. One C function at several T types in one package (a `link_name`)
  isn't needed then.
- **Status codes** are `i32`s; a wrapper gives back `Result<_, CudaError>`, with `check`'s
  message.
- **A context is per thread**, so a `Context` type must not be `Send`, as `Ptr` isn't.

## Next

`cuda` in t-libs: `Device`, `Context` (dropped by `cuCtxDestroy`), `Module::load(ptx: CStr)`,
`Function`, `DeviceBuffer<T>` (`cuMemAlloc`, copies both ways, freed when dropped) and
`launch`, each safe, with its `unsafe` calls' obligations argued in the wrapper; a
`size_of`; and t-mnist's matrix product on the GPU against the CPU's bits, which for a sum in
a fixed order, without fused multiply-adds, should be the same.

## The program

```rust
//! Adds two vectors on the GPU, through CUDA's driver API: a kernel in PTX,
//! which the driver compiles for the GPU it has.

use core::ffi::{CStr, Ptr};

/// What `cuCtxCreate` makes, `cuModuleLoadData` loads and
/// `cuModuleGetFunction` finds: CUDA's own.
struct Context {}
struct Module {}
struct Function {}

extern fn cuInit(flags: u32) -> i32;
extern fn cuDeviceGet(device: &mut i32, ordinal: i32) -> i32;
extern fn cuDeviceGetName(
    name: &mut [u8],
    len: { n: i32 | n >= 0 && n <= name.len() },
    device: i32,
) -> i32;
extern fn cuCtxCreate_v2(ctx: &mut Ptr<Context>, flags: u32, device: i32) -> i32;
extern fn cuCtxDestroy_v2(ctx: Ptr<Context>) -> i32;
extern fn cuModuleLoadData(module: &mut Ptr<Module>, image: CStr) -> i32;
extern fn cuModuleGetFunction(f: &mut Ptr<Function>, module: Ptr<Module>, name: CStr) -> i32;
extern fn cuMemAlloc_v2(dptr: &mut u64, bytes: usize) -> i32;
extern fn cuMemFree_v2(dptr: u64) -> i32;
extern fn cuMemcpyHtoD_v2(dst: u64, src: &[f32], bytes: { n: usize | n <= 4 * src.len() }) -> i32;
extern fn cuMemcpyDtoH_v2(
    dst: &mut [f32],
    src: u64,
    bytes: { n: usize | n <= 4 * dst.len() },
) -> i32;
extern fn cuLaunchKernel(
    f: Ptr<Function>,
    gx: u32,
    gy: u32,
    gz: u32,
    bx: u32,
    by: u32,
    bz: u32,
    shared: u32,
    stream: Ptr<u8>,
    params: &[Ptr<u8>],
    extra: Ptr<Ptr<u8>>,
) -> i32;
extern fn cuCtxSynchronize() -> i32;

const N: usize = 4096;

/// `c[i] = a[i] + b[i]`, for each `i < n`, a thread each.
const PTX: CStr = c"
.version 7.0
.target sm_50
.address_size 64

.visible .entry vadd(.param .u64 a, .param .u64 b, .param .u64 c, .param .u32 n)
{
    .reg .pred p;
    .reg .b32 r<5>;
    .reg .b64 rd<10>;
    .reg .f32 f<4>;

    ld.param.u64 rd1, [a];
    ld.param.u64 rd2, [b];
    ld.param.u64 rd3, [c];
    ld.param.u32 r1, [n];
    mov.u32 r2, %ctaid.x;
    mov.u32 r3, %ntid.x;
    mov.u32 r4, %tid.x;
    mad.lo.s32 r2, r2, r3, r4;
    setp.ge.u32 p, r2, r1;
    @p bra DONE;
    cvta.to.global.u64 rd4, rd1;
    cvta.to.global.u64 rd5, rd2;
    cvta.to.global.u64 rd6, rd3;
    mul.wide.u32 rd7, r2, 4;
    add.s64 rd8, rd4, rd7;
    ld.global.f32 f1, [rd8];
    add.s64 rd8, rd5, rd7;
    ld.global.f32 f2, [rd8];
    add.rn.f32 f3, f1, f2;
    add.s64 rd8, rd6, rd7;
    st.global.f32 [rd8], f3;
DONE:
    ret;
}
";

/// Stops, saying `what` failed, unless CUDA's status `r` is 0, success.
fn check(what: &str, r: i32) with panic {
    if r != 0 { panic(what) }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut device = 0;
    let mut name = [0u8; 100];
    // SAFETY: each call writes only what it's lent, as CUDA's documentation says.
    unsafe {
        check("cuInit", cuInit(0));
        check("cuDeviceGet", cuDeviceGet(&mut device, 0));
        check("cuDeviceGetName", cuDeviceGetName(name.as_mut_slice(), 100, device));
    }
    if let Some(name) = CStr::from_bytes(name.as_slice()) {
        if let Some(name) = name.to_str() {
            out.line(name)?;
        }
    }
    let mut ctx = Ptr::null();
    let mut module = Ptr::null();
    let mut vadd = Ptr::null();
    let (mut a, mut b, mut c) = (0u64, 0u64, 0u64);
    let mut xs = [0.0f32; N];
    let mut ys = [0.0f32; N];
    let mut i = 0;
    while i < N {
        xs[i] = i as f32;
        ys[i] = 0.5 * i as f32;
        i += 1;
    }
    let bytes = 4 * N;
    // SAFETY: as above; the module's text ends in a 0, and the context is
    // destroyed once, after the memory it holds is freed.
    unsafe {
        check("cuCtxCreate", cuCtxCreate_v2(&mut ctx, 0, device));
        check("cuModuleLoadData", cuModuleLoadData(&mut module, PTX));
        check("cuModuleGetFunction", cuModuleGetFunction(&mut vadd, module, c"vadd"));
        check("cuMemAlloc", cuMemAlloc_v2(&mut a, bytes));
        check("cuMemAlloc", cuMemAlloc_v2(&mut b, bytes));
        check("cuMemAlloc", cuMemAlloc_v2(&mut c, bytes));
        check("cuMemcpyHtoD", cuMemcpyHtoD_v2(a, xs.as_slice(), bytes));
        check("cuMemcpyHtoD", cuMemcpyHtoD_v2(b, ys.as_slice(), bytes));
    }
    let n = N as u32;
    // The kernel's arguments, each by its address, which CUDA reads while
    // it launches it.
    let args = [Ptr::to(&a).cast(), Ptr::to(&b).cast(), Ptr::to(&c).cast(), Ptr::to(&n).cast()];
    let mut zs = [0.0f32; N];
    // SAFETY: as above; `vadd` takes three addresses of the GPU's and a
    // `u32`, and writes `n` floats at `c`.
    unsafe {
        let r = cuLaunchKernel(
            vadd,
            n / 256,
            1,
            1,
            256,
            1,
            1,
            0,
            Ptr::null(),
            args.as_slice(),
            Ptr::null(),
        );
        check("cuLaunchKernel", r);
        check("cuCtxSynchronize", cuCtxSynchronize());
        check("cuMemcpyDtoH", cuMemcpyDtoH_v2(zs.as_mut_slice(), c, bytes));
        check("cuMemFree", cuMemFree_v2(a));
        check("cuMemFree", cuMemFree_v2(b));
        check("cuMemFree", cuMemFree_v2(c));
        check("cuCtxDestroy", cuCtxDestroy_v2(ctx));
    }
    let mut wrong = 0u32;
    let mut i = 0;
    while i < N {
        if zs[i] != xs[i] + ys[i] {
            wrong += 1;
        }
        i += 1;
    }
    out.line(&zs[N - 1])?;
    out.line(&wrong)?;
    Ok(())
}
```
