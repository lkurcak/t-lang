/* A dot product of two vectors of `n` floats, `reps` times, one element
   changed between each: a sum in order. The same algorithm as `dot.t`. */
#include <stdio.h>
#include <stdlib.h>

static double dot(size_t n, const double *a, const double *b) {
    double s = 0.0;
    for (size_t i = 0; i < n; i++) s = s + a[i] * b[i];
    return s;
}

int main(int argc, char **argv) {
    size_t n = argc > 1 ? (size_t)atol(argv[1]) : 1000;
    size_t reps = argc > 2 ? (size_t)atol(argv[2]) : 100;
    double *a = malloc(n * sizeof *a), *b = malloc(n * sizeof *b);
    for (size_t i = 0; i < n; i++) {
        a[i] = (double)(i % 7) * 0.25;
        b[i] = (double)(i % 5) * 0.5;
    }
    double total = 0.0;
    for (size_t r = 0; r < reps; r++) {
        if (n > 0) {
            size_t i = r % n;
            b[i] = b[i] + 1.0;
        }
        total = total + dot(n, a, b);
    }
    printf("%.17g\n", total);
    free(a), free(b);
    return 0;
}
