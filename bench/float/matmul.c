/* `n` by `n` matrices multiplied, row by row in an array each: naively, or
   in tiles of 64 by 64. The same algorithm as `matmul.t`. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void naive(size_t n, const double *a, const double *b, double *c) {
    for (size_t i = 0; i < n; i++)
        for (size_t j = 0; j < n; j++) {
            double s = 0.0;
            for (size_t k = 0; k < n; k++) s = s + a[i * n + k] * b[k * n + j];
            c[i * n + j] = c[i * n + j] + s;
        }
}

#define TILE 64

static size_t min(size_t a, size_t b) { return a < b ? a : b; }

static void tiled(size_t n, const double *a, const double *b, double *c) {
    for (size_t ii = 0; ii < n; ii = min(ii + TILE, n)) {
        size_t ie = min(ii + TILE, n);
        for (size_t kk = 0; kk < n; kk = min(kk + TILE, n)) {
            size_t ke = min(kk + TILE, n);
            for (size_t jj = 0; jj < n; jj = min(jj + TILE, n)) {
                size_t je = min(jj + TILE, n);
                for (size_t i = ii; i < ie; i++)
                    for (size_t k = kk; k < ke; k++) {
                        double aik = a[i * n + k];
                        for (size_t j = jj; j < je; j++) c[i * n + j] = c[i * n + j] + aik * b[k * n + j];
                    }
            }
        }
    }
}

int main(int argc, char **argv) {
    size_t n = argc > 1 ? (size_t)atol(argv[1]) : 64;
    int tile = argc > 2 && strcmp(argv[2], "tiled") == 0;
    double *a = malloc(n * n * sizeof *a), *b = malloc(n * n * sizeof *b), *c = malloc(n * n * sizeof *c);
    for (size_t i = 0; i < n * n; i++) {
        a[i] = (double)(i % 7) * 0.25;
        b[i] = (double)(i % 5) * 0.5;
        c[i] = 0.0;
    }
    if (tile) tiled(n, a, b, c);
    else naive(n, a, b, c);
    double sum = 0.0;
    for (size_t i = 0; i < n * n; i++) sum = sum + c[i];
    printf("%.17g\n", sum);
    free(a), free(b), free(c);
    return 0;
}
