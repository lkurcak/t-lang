/* The spectral-norm of the Computer Language Benchmarks Game: the largest
   singular value of an `n` by `n` matrix, by ten steps of the power
   method. The same algorithm as `spectral.t`, line for line. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

static double a(size_t i, size_t j) { return 1.0 / (double)((i + j) * (i + j + 1) / 2 + i + 1); }

static void mul_av(size_t n, const double *v, double *out) {
    for (size_t i = 0; i < n; i++) {
        double s = 0.0;
        for (size_t j = 0; j < n; j++) s = s + a(i, j) * v[j];
        out[i] = s;
    }
}

static void mul_atv(size_t n, const double *v, double *out) {
    for (size_t i = 0; i < n; i++) {
        double s = 0.0;
        for (size_t j = 0; j < n; j++) s = s + a(j, i) * v[j];
        out[i] = s;
    }
}

static void mul_atav(size_t n, const double *v, double *out, double *tmp) {
    mul_av(n, v, tmp);
    mul_atv(n, tmp, out);
}

int main(int argc, char **argv) {
    size_t n = argc > 1 ? (size_t)atol(argv[1]) : 100;
    double *u = malloc(n * sizeof *u), *v = malloc(n * sizeof *v), *tmp = malloc(n * sizeof *tmp);
    for (size_t i = 0; i < n; i++) u[i] = 1.0, v[i] = 0.0, tmp[i] = 0.0;
    for (int k = 0; k < 10; k++) {
        mul_atav(n, u, v, tmp);
        mul_atav(n, v, u, tmp);
    }
    double vbv = 0.0, vv = 0.0;
    for (size_t i = 0; i < n; i++) {
        vbv = vbv + u[i] * v[i];
        vv = vv + v[i] * v[i];
    }
    printf("%.9f\n", sqrt(vbv / vv));
    free(u), free(v), free(tmp);
    return 0;
}
