#!/bin/sh
# Checks one of core's math functions against MPFR (see check.c):
#
#     scripts/math/check.sh <fn> f32|f64 all|bits|range|range2|log|list ...
#
# It exports T's function to C, as `m_<fn>_<type>`, compiles that with
# check.c and MPFR, and runs it with the rest of the arguments. `$T` is the
# `t` to build with, `target/release/t` if not said. Needs MPFR and GMP.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
t=${T:-$root/target/release/t}
fn=$1
ty=$2
dir=$(mktemp -d "${TMPDIR:-/tmp}/t-math-XXXXXX")
trap 'rm -rf "$dir"' EXIT
# `$T_FILE`, if set, is a T program that exports them itself.
if [ -n "${T_FILE:-}" ]; then
    cp "$T_FILE" "$dir/exports.t"
else
case $fn in
pow | atan2 | hypot)
    echo "extern fn m_${fn}_$ty(x: $ty, y: $ty) -> $ty with {} { x.$fn(y) }" >"$dir/exports.t" ;;
*)
    echo "extern fn m_${fn}_$ty(x: $ty) -> $ty with {} { x.$fn() }" >"$dir/exports.t" ;;
esac
echo 'fn main() {}' >>"$dir/exports.t"
fi
"$t" build --emit-c "$dir/exports.t" >"$dir/exports.c"
# The compiler and flags `t build` compiles with (src/cgen.rs `compile`
# and `c_compiler`: `$CC`, else clang if there's one, else `cc`), and its
# `main` out of the way of check.c's; and `$T_LANG_CFLAGS`, as `t build`
# adds them: `-DT_FMA_SOFT` checks the way a machine with no fused
# multiply-add goes (docs/106-math-speed.md).
if [ -z "${CC:-}" ]; then
    if command -v clang >/dev/null 2>&1; then CC=clang; else CC=cc; fi
fi
"$CC" -std=c11 -O3 -ffp-contract=off -fno-math-errno -pthread -Dmain=t_program_main \
    ${T_LANG_CFLAGS:-} -c -o "$dir/exports.o" "$dir/exports.c"
cc -std=gnu11 -O2 -pthread -I"$here" -o "$dir/check" "$here/check.c" "$dir/exports.o" \
    -lmpfr -lgmp -lm
shift 2
"$dir/check" "$fn" "$ty" "$@"
