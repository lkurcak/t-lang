/* The mandelbrot of the Computer Language Benchmarks Game: which points of
   an `n` by `n` grid over [-1.5, 0.5] by [-1, 1] stay within 2 of 0 for 50
   steps of z² + c. The same algorithm as `mandelbrot.t`. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    size_t n = argc > 1 ? (size_t)atol(argv[1]) : 200;
    double size = (double)n;
    uint64_t count = 0;
    for (size_t y = 0; y < n; y++) {
        double ci = 2.0 * (double)y / size - 1.0;
        for (size_t x = 0; x < n; x++) {
            double cr = 2.0 * (double)x / size - 1.5;
            double zr = 0.0, zi = 0.0, tr = 0.0, ti = 0.0;
            int i = 0;
            while (i < 50 && tr + ti <= 4.0) {
                zi = 2.0 * zr * zi + ci;
                zr = tr - ti + cr;
                tr = zr * zr;
                ti = zi * zi;
                i = i + 1;
            }
            if (tr + ti <= 4.0) count = count + 1;
        }
    }
    printf("%llu\n", (unsigned long long)count);
    return 0;
}
