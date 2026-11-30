/* A dot product of two vectors of `n` floats, `reps` times, one element
   changed between each: a sum in order, or, given `lanes`, in the order
   T's `Float::dot` says. The same algorithm as `dot.t`. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static double dot(size_t n, const double *a, const double *b) {
    double s = 0.0;
    for (size_t i = 0; i < n; i++) s = s + a[i] * b[i];
    return s;
}

/* The sum of the products in T's order: 8 lanes, lane `k` adding the
   products at `k`, `k + 8` and so on from -0.0, joined by halves, in
   blocks of 1024; a longer slice cut after the greatest block times a
   power of two below its length. */
static double dot_lanes(size_t n, const double *a, const double *b) {
    enum { BLOCK = 1024 };
    if (n > BLOCK) {
        size_t m = BLOCK;
        while (n - m > m) m += m;
        return dot_lanes(m, a, b) + dot_lanes(n - m, a + m, b + m);
    }
    double s[8];
    for (int k = 0; k < 8; k++) s[k] = -0.0;
    size_t i = 0;
    for (; n - i >= 8; i += 8)
        for (int k = 0; k < 8; k++) s[k] = s[k] + a[i + k] * b[i + k];
    for (size_t k = 0; i + k < n; k++) s[k] = s[k] + a[i + k] * b[i + k];
    for (int k = 0; k < 4; k++) s[k] = s[k] + s[k + 4];
    for (int k = 0; k < 2; k++) s[k] = s[k] + s[k + 2];
    return s[0] + s[1];
}

int main(int argc, char **argv) {
    size_t n = argc > 1 ? (size_t)atol(argv[1]) : 1000;
    size_t reps = argc > 2 ? (size_t)atol(argv[2]) : 100;
    int lanes = argc > 3 && strcmp(argv[3], "lanes") == 0;
    double *a = malloc(n * sizeof *a), *b = malloc(n * sizeof *b);
    for (size_t i = 0; i < n; i++) {
        a[i] = 1.0 / (double)(i + 1);
        b[i] = (double)(i % 5) * 0.5 - 1.0;
    }
    double total = 0.0;
    for (size_t r = 0; r < reps; r++) {
        if (n > 0) {
            size_t i = r % n;
            b[i] = b[i] + 1.0;
        }
        total = total + (lanes ? dot_lanes(n, a, b) : dot(n, a, b));
    }
    printf("%.17g\n", total);
    free(a), free(b);
    return 0;
}
