/* `n` calls of a math function, `exp`, `ln`, `sin` or `tanh`, at points
   evenly apart, summed. The same algorithm as `math.t`, on the C
   library's functions. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define SUM(F)                                                          \
    static double sum_##F(size_t n, double x, double step) {            \
        double s = 0.0;                                                 \
        for (size_t i = 0; i < n; i++) s = s + F(x), x = x + step;      \
        return s;                                                       \
    }
SUM(exp)
SUM(log)
SUM(sin)
SUM(tanh)

int main(int argc, char **argv) {
    const char *f = argc > 1 ? argv[1] : "exp";
    size_t n = argc > 2 ? (size_t)atol(argv[2]) : 1000;
    double s = strcmp(f, "exp") == 0  ? sum_exp(n, -10.0, 2e-6)
               : strcmp(f, "ln") == 0 ? sum_log(n, 0.001, 1e-4)
               : strcmp(f, "sin") == 0 ? sum_sin(n, -10.0, 2e-6)
                                       : sum_tanh(n, -10.0, 2e-6);
    printf("%.17g\n", s);
    return 0;
}
