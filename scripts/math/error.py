#!/usr/bin/env python3
"""How far one of core's math paths is from the exact value, at most, as MPFR measures it.

    scripts/math/error.py <fn> <lo> <hi> <expr> [N]
    scripts/math/error.py ln 0.5 2 'f_ln_quick(x)'
    scripts/math/error.py cos -0.79 0.79 '(T_f64_f64){f_sincos_core(x, 0.0).f2, f_sincos_core(x, 0.0).f3}'

`expr` is C, of a `double x`, whose value has fields `f0` and `f1`: a path's `hi + lo`
before its rounding test, as core's C names it (`f_` and the function's name, of a
function that isn't generic), whose relative error against MPFR's `fn` it measures over
`N` inputs uniform in [lo, hi] (a million if not said), as `check.sh <fn> f64 error`
does. The expression is put after core's C, so it can call what core doesn't export,
with no change to core. An input whose `f0` is a NaN is skipped, so a path that may
give up can say so. A bound a path states is checked so before it merges (`CLAUDE.md`):
retrospective 22 found five that said less than they had, one of them off by more than
what its test allowed.

Needs MPFR and GMP; `$T` is the `t` to build with, target/release/t if not said.
"""

import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
T = os.environ.get("T", os.path.join(ROOT, "target/release/t"))


def main():
    if len(sys.argv) < 5:
        sys.exit(__doc__)
    fn, lo, hi, expr = sys.argv[1:5]
    n = sys.argv[5] if len(sys.argv) > 5 else "1000000"
    tmp = tempfile.mkdtemp(prefix="t-error-")
    try:
        # Core's C, from a program that uses the function, as gcc preprocesses it;
        # then the probe, in the same unit, so that core's own functions are in scope.
        # The function itself is exported, as `check` asks for it by name, and so that
        # core's math is in the program whatever the probe calls.
        with open(os.path.join(tmp, "probe.t"), "w") as p:
            if fn in ("pow", "atan2", "hypot"):
                p.write(f"extern fn m_{fn}_f64(x: f64, y: f64) -> f64 with {{}} {{ x.{fn}(y) }}\n")
            else:
                p.write(f"extern fn m_{fn}_f64(x: f64) -> f64 with {{}} {{ x.{fn}() }}\n")
            p.write("fn main() {}\n")
        env = dict(os.environ, CC="gcc", T_LANG_CFLAGS="-c -Dmain=t_program_main -save-temps=obj")
        subprocess.run([T, "build", "-o", os.path.join(tmp, "probe.o"), "probe.t"], cwd=tmp, env=env, check=True)
        c = open(os.path.join(tmp, "probe.i")).read()
        c += f"""
static T_f64_f64 t_probe(double x) {{ return {expr}; }}
double m_core_hi(double x) {{ return t_probe(x).f0; }}
double m_core_lo(double x) {{ return t_probe(x).f1; }}
"""
        open(os.path.join(tmp, "error.i"), "w").write(c)
        cflags = ["-std=c11", "-O2", "-ffp-contract=off", "-fno-math-errno", "-pthread"]
        subprocess.run(["gcc", *cflags, "-c", "-o", "error.o", "error.i"], cwd=tmp, check=True)
        subprocess.run(["gcc", "-std=gnu11", "-O2", "-pthread", "-I", HERE, "-o", "check",
                        os.path.join(HERE, "check.c"), "error.o", "-lmpfr", "-lgmp", "-lm"],
                       cwd=tmp, check=True)
        r = subprocess.run([os.path.join(tmp, "check"), fn, "f64", "error", "range", lo, hi, n],
                           cwd=tmp, capture_output=True, text=True)
        sys.stdout.write(r.stdout + r.stderr)
        return r.returncode
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
