/* Writes the inputs tests/generated/math.rs checks, with MPFR's answers
 * (docs/102-math.md):
 *
 *     cc -O2 -pthread -Iscripts/math -o vectors scripts/math/vectors.c -lmpfr -lgmp -lm
 *     ./vectors > tests/math/vectors.txt
 *
 * For each function and type: the inputs, among 300 million drawn at
 * random, whose exact values are nearest halfway between two floats, which
 * are those the fast paths can't decide and the slow paths do; some at
 * random; the edges; and `pow`'s exact and halfway values. A line is `name
 * type x [y] want`, in hex bits. The same seeds give the same file, in
 * about 40 minutes on 32 threads. */
#include <math.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>

#include "oracle.h"

static uint64_t next(uint64_t *s) {
    uint64_t z = (*s += 0x9E3779B97F4A7C15u);
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9u;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBu;
    return z ^ (z >> 31);
}

static double uniform(uint64_t *s, double lo, double hi) {
    return lo + (hi - lo) * ((double)(next(s) >> 11) * 0x1p-53);
}

/* Where each function's inputs are drawn from, half of them: the other
 * half are uniform bit patterns, every exponent alike. A function named
 * again is searched again, every input in its second range, for its
 * hardest alone: where a range wide enough for the rest leaves a branch of
 * a slow path that few of the hardest reach. Of a `log` one, `lo` and `hi`
 * are exponents, and an input is `at ± 2^u`, `u` uniform from `lo` to `hi`,
 * so each magnitude alike (`at + 2^u` alone if `log` is 2); of an `only64`
 * one, only `f64` inputs are searched for. */
static const struct {
    const char *name;
    double lo, hi, lo2, hi2;
    int log;
    double at;
    int only64;
} RANGES[] = {
    {"exp", -745, 710},  {"exp2", -1075, 1024}, {"exp_m1", -40, 710}, {"ln", 0, 4},
    {"log2", 0, 4},      {"log10", 0, 4},       {"ln_1p", -1, 3},     {"sin", -20, 20},
    {"cos", -20, 20},    {"tan", -20, 20},      {"sinh", -712, 712},  {"cosh", -712, 712},
    {"tanh", -20, 20},   {"pow", 0, 4, -60, 60},  {"asin", -1, 1},       {"acos", -1, 1},
    {"atan", -20, 20},   {"atan2", -20, 20, -20, 20},                 {"asinh", -20, 20},
    {"acosh", 1, 20},    {"atanh", -1, 1},      {"cbrt", -100, 100},  {"hypot", -20, 20, -20, 20},
    {"sin_pi", -20, 20}, {"cos_pi", -20, 20},
    {"atan", -1, 1},     {"asinh", -1, 1},      {"acosh", 1, 2},
    /* Step 107's (docs/107-math-speed-rest.md): `tan` from 0.004 to 1/128,
     * where its double-double path was a bit off on some inputs before
     * 0.115.0, and where each quick path takes another way: `exp_m1`,
     * `sinh` and `tanh` below 1, `sinh` and `cosh` from 1 to 37, `ln_1p`
     * and `atanh` by a series. */
    {"tan", 0.004, 0.0078125}, {"exp_m1", -1, 1}, {"sinh", -1, 1}, {"tanh", -1, 1},
    {"sinh", 1, 37}, {"cosh", 1, 37},
    {"ln_1p", -0.0078125, 0.0078125}, {"atanh", -0.00390625, 0.00390625},
    /* Retrospective 22's, where none of the hardest went, so that no test
     * saw a branch's error unless it was large: `exp_m1` below 2^-7.5,
     * where `exp_m1_core` takes its series, a bit off before 0.115.1; each
     * function near 0 at every magnitude from 2^-40 to 2^-7 alike, and
     * `ln`, `log2`, `log10` and `acosh` near 1, as a uniform range leaves
     * all but its top octaves out and uniform bits leave them all but out;
     * subnormal `cbrt` and `hypot`, which are scaled first, and `hypot` past
     * its quick path's 2^500; and `exp_m1` from 2^-13.6 to 2^-11, where
     * `em1_quick`'s `rh · rl` matters, as no other search caught it left
     * out. Of `f64`s only: every `f32` input is checked against MPFR before
     * a change. */
    {"exp_m1", -0.0054, 0.0054, .only64 = 1},
    {"exp", -40, -7, .log = 1, .only64 = 1}, {"exp2", -40, -7, .log = 1, .only64 = 1},
    {"exp_m1", -40, -7, .log = 1, .only64 = 1}, {"ln_1p", -40, -7, .log = 1, .only64 = 1},
    {"sin", -40, -7, .log = 1, .only64 = 1}, {"cos", -40, -7, .log = 1, .only64 = 1},
    {"tan", -40, -7, .log = 1, .only64 = 1}, {"sinh", -40, -7, .log = 1, .only64 = 1},
    {"cosh", -40, -7, .log = 1, .only64 = 1}, {"tanh", -40, -7, .log = 1, .only64 = 1},
    {"asin", -40, -7, .log = 1, .only64 = 1}, {"acos", -40, -7, .log = 1, .only64 = 1},
    {"atan", -40, -7, .log = 1, .only64 = 1}, {"asinh", -40, -7, .log = 1, .only64 = 1},
    {"atanh", -40, -7, .log = 1, .only64 = 1}, {"sin_pi", -40, -7, .log = 1, .only64 = 1},
    {"cos_pi", -40, -7, .log = 1, .only64 = 1},
    {"ln", -40, -7, .log = 1, .at = 1, .only64 = 1}, {"log2", -40, -7, .log = 1, .at = 1, .only64 = 1},
    {"log10", -40, -7, .log = 1, .at = 1, .only64 = 1},
    {"acosh", -40, -1, .log = 2, .at = 1, .only64 = 1},
    {"cbrt", -0x1p-1022, 0x1p-1022, .only64 = 1},
    {"hypot", -0x1p-1022, 0x1p-1022, -0x1p-1022, 0x1p-1022, .only64 = 1},
    {"hypot", 0x1p900, 0x1p1000, -0x1p1000, 0x1p1000, .only64 = 1},
    {"exp_m1", -13.6, -11, .log = 1, .only64 = 1},
};
enum { N_RANGES = sizeof RANGES / sizeof RANGES[0] };

enum { KEEP = 24, RANDOM = 40, THREADS = 32 };

typedef struct {
    int h;
    uint64_t x, y;
} Hard;

static int f, type, range, again;
static uint64_t draws;
static Hard best[THREADS][KEEP];

static uint64_t to_bits(double d) { return type == F64 ? bits64(d) : bits32((float)d); }

static uint64_t draw(uint64_t *s, int second) {
    if (!again && next(s) & 1) {
        uint64_t b = next(s);
        return type == F64 ? b : (b & 0xFFFFFFFFu);
    }
    double lo = second ? RANGES[range].lo2 : RANGES[range].lo;
    double hi = second ? RANGES[range].hi2 : RANGES[range].hi;
    if (RANGES[range].log) {
        double d = exp2(uniform(s, lo, hi));
        return to_bits(RANGES[range].at + (RANGES[range].log == 2 || next(s) & 1 ? d : -d));
    }
    return to_bits(uniform(s, lo, hi));
}

static void *search(void *arg) {
    uint64_t me = (uint64_t)(uintptr_t)arg;
    uint64_t s = 0x5EED0000u + me * 7919 + f * 104729 + type + (again ? range * 1299709u : 0);
    Hard *keep = best[me];
    for (int i = 0; i < KEEP; i++) keep[i].h = -1;
    for (uint64_t i = me; i < draws; i += THREADS) {
        uint64_t x = draw(&s, 0), y = arity(f) == 2 ? draw(&s, 1) : 0;
        int h = hardness(f, type, x, y);
        int worst = 0;
        for (int k = 1; k < KEEP; k++)
            if (keep[k].h < keep[worst].h) worst = k;
        if (h > keep[worst].h) keep[worst] = (Hard){h, x, y};
    }
    return 0;
}

static void line(uint64_t x, uint64_t y) {
    uint64_t want = oracle(f, type, x, y);
    const char *t = type == F64 ? "f64" : "f32";
    if (arity(f) == 1)
        printf("%s %s %llx %llx\n", FUNCTIONS[f].name, t, (unsigned long long)x,
               (unsigned long long)want);
    else
        printf("%s %s %llx %llx %llx\n", FUNCTIONS[f].name, t, (unsigned long long)x,
               (unsigned long long)y, (unsigned long long)want);
}

static int by_hardness(const void *a, const void *b) {
    return ((const Hard *)b)->h - ((const Hard *)a)->h;
}

int main(int argc, char **argv) {
    draws = argc > 1 ? strtoull(argv[1], 0, 10) : 300000000;
    static const double EDGES[] = {0.0, -0.0, 1.0, -1.0, 0.5, 2.0, 10.0, 1e-300, -1e-300,
                                   5e-324, 1e300, -1e300, 0.1, 3.0, -3.0, 709.8, -745.2,
                                   88.7, -104.0, 1e22, 1048576.5, INFINITY, -INFINITY, NAN};
    for (range = 0; range < N_RANGES; range++) {
        f = function_named(RANGES[range].name);
        again = 0;
        for (int r = 0; r < range; r++) again |= function_named(RANGES[r].name) == f;
        for (type = RANGES[range].only64 ? F64 : F32; type <= F64; type++) {
            pthread_t ts[THREADS];
            for (int i = 0; i < THREADS; i++)
                pthread_create(&ts[i], 0, search, (void *)(uintptr_t)i);
            for (int i = 0; i < THREADS; i++) pthread_join(ts[i], 0);
            Hard all[THREADS * KEEP];
            for (int i = 0; i < THREADS; i++)
                for (int k = 0; k < KEEP; k++) all[i * KEEP + k] = best[i][k];
            qsort(all, THREADS * KEEP, sizeof all[0], by_hardness);
            for (int k = 0; k < KEEP; k++) line(all[k].x, all[k].y);
            fprintf(stderr, "%s %s%s: hardest %d bits past the format's\n", RANGES[range].name,
                    type == F64 ? "f64" : "f32", again ? ", again" : "", all[0].h);
            if (again) continue;
            uint64_t s = 0xACE + range * 31 + type;
            for (int k = 0; k < RANDOM; k++) {
                uint64_t x = draw(&s, 0), y = arity(f) == 2 ? draw(&s, 1) : 0;
                line(x, y);
            }
            int n = sizeof EDGES / sizeof EDGES[0];
            for (int i = 0; i < n; i++) {
                if (arity(f) == 1)
                    line(to_bits(EDGES[i]), 0);
                else
                    /* Of the second, every third, and every zero, infinity
                     * and NaN, so each sign of each against each. */
                    for (int j = 0; j < n; j++)
                        if (j % 3 == 0 || EDGES[j] == 0.0 || !isfinite(EDGES[j]))
                            line(to_bits(EDGES[i]), to_bits(EDGES[j]));
            }
        }
    }
    /* `pow`'s exact values and halfway ones (lemma M4), which no random
     * draw finds: perfect powers, squares of odd integers of p/2 + 1 bits,
     * which are halfway between two floats, powers of two to the edge of
     * the subnormals, and -1 and 1. */
    f = function_named("pow");
    for (type = F32; type <= F64; type++) {
        int half = type == F64 ? 27 : 13;
        uint64_t s = 0x9E37 + type;
        for (int k = 0; k < 12; k++) {
            uint64_t r = ((next(&s) >> 40) % (1u << (half - 1))) | (1u << (half - 1)) | 1;
            line(to_bits((double)r), to_bits(2.0));
            line(to_bits((double)r * (double)r), to_bits(0.5));
            line(to_bits((double)r * (double)r), to_bits(1.5));
        }
        /* Cubes halfway between two floats: `r^3` of `p + 1` bits, `r` 3 mod
         * 4, so the even one is above, unlike a square's, whose is below:
         * rounding the value down by chance would get them wrong. */
        double lo = type == F64 ? 208064.0 : 256.0, span = type == F64 ? 54000.0 : 66.0;
        double top = type == F64 ? 0x1p54 : 0x1p25, bottom = top / 2;
        for (int k = 0, found = 0; k < 4000 && found < 12; k++) {
            uint64_t r = (uint64_t)(lo + (double)((next(&s) >> 11) % (uint64_t)span));
            r = (r & ~3ull) | 3;
            double cube = (double)r * (double)r * (double)r;
            if (cube < bottom || cube >= top) continue;
            line(to_bits((double)r), to_bits(3.0));
            line(to_bits(-(double)r), to_bits(3.0));
            if ((double)r * (double)r < top / 2) line(to_bits((double)r * (double)r), to_bits(1.5));
            found++;
        }
        static const double BASES[] = {9.0, 27.0, 3.0, 0.25, 6.25, 1e10, -2.0, -3.0, -1.0, 2.0, 0.5};
        static const double POWERS[] = {0.5, 1.0 / 3.0, 3.0, 2.0, 1.5, -1.0, -2.0, 0.25, 64.0, 33.0};
        for (unsigned i = 0; i < sizeof BASES / sizeof BASES[0]; i++)
            for (unsigned j = 0; j < sizeof POWERS / sizeof POWERS[0]; j++)
                line(to_bits(BASES[i]), to_bits(POWERS[j]));
        double edge = type == F64 ? -1075.0 : -150.0;
        line(to_bits(2.0), to_bits(edge));
        line(to_bits(2.0), to_bits(edge + 0.5));
        line(to_bits(2.0), to_bits(edge + 1.0));
        line(to_bits(0.5), to_bits(-edge));
        line(to_bits(4.0), to_bits(edge / 2));
        line(to_bits(-1.0), to_bits(9007199254740992.0));
        line(to_bits(-1.0), to_bits(1e300));
    }
    /* Of step 103's, what no random draw finds either (docs/103-more-math.md):
     * `hypot`'s halfway values, of `a = m^2 - n^2` and `b = 2mn`, whose
     * `m^2 + n^2`, odd and just past 2^p, is halfway between two floats; the
     * exact cube roots; `atan2`'s quotients halfway between two subnormals,
     * whose angle, a little less, rounds down; an input in each interval of
     * `atan`'s table; and `sin_pi` and `cos_pi` at multiples of 1/2, of big
     * and tiny values, and of integers past 2^52. */
    f = function_named("hypot");
    for (type = F32; type <= F64; type++) {
        int p = type == F64 ? 53 : 24, scale = type == F64 ? -900 : -100;
        uint64_t top = 1ull << p;
        int found = 0;
        for (uint64_t m = (uint64_t)sqrt((double)top); found < 12 && m > 1; m--)
            for (uint64_t n = 1; n < m; n++) {
                if ((m + n) % 2 == 0) continue;
                if (m * m + n * n <= top) continue;
                uint64_t a = m * m - n * n, b = 2 * m * n;
                if (a < top && b < top) {
                    line(to_bits((double)a), to_bits((double)b));
                    line(to_bits(-ldexp((double)b, scale)), to_bits(ldexp((double)a, scale)));
                    found++;
                }
                break;
            }
    }
    f = function_named("cbrt");
    for (type = F32; type <= F64; type++) {
        int bits = type == F64 ? 17 : 8;
        uint64_t s = 0xCB27 + type;
        for (int k = 0; k < 12; k++) {
            double r = (double)((next(&s) >> 40) % (1u << bits) | 1);
            line(to_bits(r * r * r), 0);
            line(to_bits(-ldexp(r * r * r, type == F64 ? -990 : -120)), 0);
        }
    }
    f = function_named("atan2");
    for (type = F32; type <= F64; type++) {
        double least = type == F64 ? 0x1p-1074 : 0x1p-149;
        for (int k = 0; k < 6; k++) {
            line(to_bits((2 * k + 1) * least), to_bits(2.0));
            line(to_bits(-(2 * k + 3) * least), to_bits(2.0));
        }
    }
    /* An input in each interval of `atan`'s table, `t` nearest `j/64`, so
     * that an entry wrong in its last bit is caught, which random inputs
     * leave most of: `atan` of `t` and of `-1/t`; `asin` and `acos` of the
     * `a` whose quotient `a / sqrt(1 - a^2)` is `t`, and of the one whose
     * inverse is; `atan2` of `(t, 1)` and `(1, -t)`. Of an `f64` only, as
     * an `f32`'s rounding hides an error that small. */
    type = F64;
    for (int j = 0; j <= 64; j++) {
        double t = (j + (j < 64 ? 0.3 : -0.3)) / 64, r = sqrt(1 + t * t);
        f = function_named("atan");
        line(to_bits(t), 0);
        line(to_bits(-1 / t), 0);
        for (int g = 0; g < 2; g++) {
            f = function_named(g == 0 ? "asin" : "acos");
            line(to_bits(t / r), 0);
            line(to_bits(-1 / r), 0);
        }
        f = function_named("atan2");
        line(to_bits(t), to_bits(1.0));
        line(to_bits(1.0), to_bits(-t));
    }
    static const double HALVES[] = {0.5, 1.0, 1.5, 2.0, 2.5, 0.25, 0.75, 1e15 + 0.5, 0x1p52,
                                    0x1p52 + 1.0, 0x1p53, 1e300, 1e-300, 5e-324, 0x1p-52,
                                    0x1p-53, 1.0 / 3.0, 1.0 / 6.0};
    for (int g = 0; g < 2; g++) {
        f = function_named(g == 0 ? "sin_pi" : "cos_pi");
        for (type = F32; type <= F64; type++)
            for (unsigned i = 0; i < sizeof HALVES / sizeof HALVES[0]; i++) {
                line(to_bits(HALVES[i]), 0);
                line(to_bits(-HALVES[i]), 0);
            }
    }
    /* Of step 106's quick paths (docs/106-math-speed.md), an input in each
     * interval of each table, as `atan`'s above: `exp` of `k` near `64i +
     * 19` and `320 + j` (of `k · ln 2 / 4096`), for each `i` of `EXP2` and `j`
     * of `EXP2_FINE`, and `exp2` the same of `k / 4096`; `ln`, `log2` and
     * `log10` of a significand in each of `LNQ`'s intervals; `sin` and `cos`
     * of `r` near each `j/64` of `SINCOS`. Of an `f64`. */
    type = F64;
    for (int i = 0; i < 64; i++) {
        double k[2] = {64 * i + 19.3, 320 + i + 0.3};
        for (int g = 0; g < 2; g++) {
            f = function_named("exp");
            line(to_bits(k[g] * 0x1.62e42fefa39efp-13), 0);
            line(to_bits(-k[g] * 0x1.62e42fefa39efp-13), 0);
            f = function_named("exp2");
            line(to_bits(k[g] / 4096), 0);
            line(to_bits(-k[g] / 4096), 0);
        }
    }
    for (int i = 0; i < 128; i++) {
        double x = 1 + (i + 0.3) / 128;
        static const char *LOGS[] = {"ln", "log2", "log10"};
        for (int g = 0; g < 3; g++) {
            f = function_named(LOGS[g]);
            line(to_bits(x), 0);
            line(to_bits(ldexp(x, -300)), 0);
        }
    }
    for (int j = 0; j <= 51; j++) {
        double r = (j + 0.3) / 64;
        for (int g = 0; g < 2; g++) {
            f = function_named(g == 0 ? "sin" : "cos");
            line(to_bits(r), 0);
            line(to_bits(-r), 0);
            line(to_bits(r + 0x1.921fb54442d18p+2), 0);
        }
    }
    /* Of step 107's (docs/107-math-speed-rest.md), the same: `tan` of `r`
     * near each `j/64` of `SINCOS`, and past π/2, where it's `-cos / sin`;
     * `sin_pi` and `cos_pi` of the `r` whose `πr` is; `exp_m1`, `sinh`,
     * `cosh` and `tanh` of `k` near `64i + 19` and `320 + j`, as `exp`, and
     * `pow` of 2 to `k / 4096`; `ln_1p`, `asinh`, `acosh` and `atanh` of
     * the `x` whose `1 + x`, `x + sqrt(x^2 ± 1)` or `(1 + x) / (1 - x)` is
     * in each of `LNQ`'s intervals; and `cbrt` of each of `CBRTQ`'s, times
     * 1, 2 and 4. Of an `f64`. */
    type = F64;
    for (int j = 0; j <= 51; j++) {
        double r = (j + 0.3) / 64;
        f = function_named("tan");
        line(to_bits(r), 0);
        line(to_bits(-r), 0);
        line(to_bits(r + 0x1.921fb54442d18p+0), 0);
        line(to_bits(r + 0x1.921fb54442d18p+1), 0);
        for (int g = 0; g < 2; g++) {
            f = function_named(g == 0 ? "sin_pi" : "cos_pi");
            line(to_bits(r / 0x1.921fb54442d18p+1), 0);
            line(to_bits(-r / 0x1.921fb54442d18p+1 + 3.5), 0);
        }
    }
    for (int i = 0; i < 64; i++) {
        double k[2] = {64 * i + 19.3, 320 + i + 0.3};
        static const char *EXPS[] = {"exp_m1", "sinh", "cosh"};
        for (int g = 0; g < 2; g++) {
            double x = k[g] * 0x1.62e42fefa39efp-13;
            for (int e = 0; e < 3; e++) {
                f = function_named(EXPS[e]);
                line(to_bits(x), 0);
                line(to_bits(-x), 0);
            }
            f = function_named("tanh");
            line(to_bits(x / 2), 0);
            f = function_named("pow");
            line(to_bits(2.0), to_bits(k[g] / 4096));
            line(to_bits(2.0), to_bits(-k[g] / 4096));
        }
    }
    for (int i = 0; i < 128; i++) {
        double y = 1 + (i + 0.3) / 128;
        f = function_named("ln_1p");
        line(to_bits(y - 1), 0);
        line(to_bits(y / 2 - 1), 0);
        f = function_named("asinh");
        line(to_bits((y - 1 / y) / 2), 0);
        f = function_named("acosh");
        line(to_bits((y + 1 / y) / 2), 0);
        line(to_bits((4 * y + 1 / (4 * y)) / 2), 0);
        f = function_named("atanh");
        line(to_bits((y - 1) / (y + 1)), 0);
        f = function_named("cbrt");
        for (int r = 0; r < 3; r++) {
            line(to_bits(ldexp(y, r)), 0);
            line(to_bits(-ldexp(y, r - 3)), 0);
        }
    }
    return 0;
}
