/* `n` calls of a math function, of `double` or of `float` (`expf` and so
   on), at points evenly apart, summed. The same algorithm as `math.t`, on
   the C library's functions. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define SUM(NAME, F)                                                    \
    static double sum_##NAME(size_t n, double x, double step) {         \
        double s = 0.0;                                                 \
        for (size_t i = 0; i < n; i++) s = s + F(x), x = x + step;      \
        return s;                                                       \
    }
#define SUM32(F)                                                        \
    static double sum_##F(size_t n, float x, float step) {              \
        double s = 0.0;                                                 \
        for (size_t i = 0; i < n; i++) s = s + (double)F(x), x = x + step; \
        return s;                                                       \
    }
static double pow17(double x) { return pow(x, 1.7); }
static double atan2_13(double x) { return atan2(x, 1.3); }
static double hypot_13(double x) { return hypot(x, 1.3); }
/* C23's `sinpi` and `cospi`: glibc's since 2.41, and Apple's as `__sinpi`. */
#ifdef __APPLE__
#define sinpi __sinpi
#define cospi __cospi
#endif
double sinpi(double);
double cospi(double);
static double sinpi_(double x) { return sinpi(x); }
static double cospi_(double x) { return cospi(x); }
SUM(exp, exp)
SUM(exp2, exp2)
SUM(ln, log)
SUM(log2, log2)
SUM(sin, sin)
SUM(cos, cos)
SUM(tan, tan)
SUM(atan, atan)
SUM(pow, pow17)
SUM(tanh, tanh)
SUM(exp_m1, expm1)
SUM(ln_1p, log1p)
SUM(sinh, sinh)
SUM(cosh, cosh)
SUM(asin, asin)
SUM(acos, acos)
SUM(atan2, atan2_13)
SUM(asinh, asinh)
SUM(acosh, acosh)
SUM(atanh, atanh)
SUM(cbrt, cbrt)
SUM(hypot, hypot_13)
SUM(sin_pi, sinpi_)
SUM(cos_pi, cospi_)
SUM32(expf)
SUM32(logf)
SUM32(sinf)
SUM32(cosf)
SUM32(tanhf)

int main(int argc, char **argv) {
    const char *f = argc > 1 ? argv[1] : "exp";
    size_t n = argc > 2 ? (size_t)atol(argv[2]) : 1000;
    double s;
    if (strcmp(f, "exp") == 0) s = sum_exp(n, -10.0, 2e-6);
    else if (strcmp(f, "exp2") == 0) s = sum_exp2(n, -10.0, 2e-6);
    else if (strcmp(f, "ln") == 0) s = sum_ln(n, 0.001, 1e-4);
    else if (strcmp(f, "log2") == 0) s = sum_log2(n, 0.001, 1e-4);
    else if (strcmp(f, "sin") == 0) s = sum_sin(n, -10.0, 2e-6);
    else if (strcmp(f, "cos") == 0) s = sum_cos(n, -10.0, 2e-6);
    else if (strcmp(f, "tan") == 0) s = sum_tan(n, -1.5, 3e-7);
    else if (strcmp(f, "atan") == 0) s = sum_atan(n, -10.0, 2e-6);
    else if (strcmp(f, "pow") == 0) s = sum_pow(n, 0.001, 1e-4);
    else if (strcmp(f, "tanh") == 0) s = sum_tanh(n, -10.0, 2e-6);
    else if (strcmp(f, "exp_m1") == 0) s = sum_exp_m1(n, -10.0, 2e-6);
    else if (strcmp(f, "ln_1p") == 0) s = sum_ln_1p(n, -0.999, 1e-4);
    else if (strcmp(f, "sinh") == 0) s = sum_sinh(n, -10.0, 2e-6);
    else if (strcmp(f, "cosh") == 0) s = sum_cosh(n, -10.0, 2e-6);
    else if (strcmp(f, "asin") == 0) s = sum_asin(n, -1.0, 2e-7);
    else if (strcmp(f, "acos") == 0) s = sum_acos(n, -1.0, 2e-7);
    else if (strcmp(f, "atan2") == 0) s = sum_atan2(n, -10.0, 2e-6);
    else if (strcmp(f, "asinh") == 0) s = sum_asinh(n, -10.0, 2e-6);
    else if (strcmp(f, "acosh") == 0) s = sum_acosh(n, 1.0, 2e-6);
    else if (strcmp(f, "atanh") == 0) s = sum_atanh(n, -1.0, 2e-7);
    else if (strcmp(f, "cbrt") == 0) s = sum_cbrt(n, -10.0, 2e-6);
    else if (strcmp(f, "hypot") == 0) s = sum_hypot(n, -10.0, 2e-6);
    else if (strcmp(f, "sin_pi") == 0) s = sum_sin_pi(n, -10.0, 2e-6);
    else if (strcmp(f, "cos_pi") == 0) s = sum_cos_pi(n, -10.0, 2e-6);
    else if (strcmp(f, "expf") == 0) s = sum_expf(n, -10.0f, 2e-6f);
    else if (strcmp(f, "lnf") == 0) s = sum_logf(n, 0.001f, 1e-4f);
    else if (strcmp(f, "sinf") == 0) s = sum_sinf(n, -10.0f, 2e-6f);
    else if (strcmp(f, "cosf") == 0) s = sum_cosf(n, -10.0f, 2e-6f);
    else s = sum_tanhf(n, -10.0f, 2e-6f);
    printf("%.17g\n", s);
    return 0;
}
