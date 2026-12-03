// The C side of hosted_pointers.t: what it lends, keeps and gives back.
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct counter { int64_t n; } counter;

int32_t ptr_open(const char *name, counter **out) {
    if (!name[0]) return 1;
    *out = malloc(sizeof(counter));
    (*out)->n = (int64_t)strlen(name);
    return 0;
}
int64_t ptr_count(counter *c) { return c->n; }
void ptr_close(counter *c) { free(c); }

int32_t ptr_sum(const float *xs, uint64_t n, float *out) {
    float s = 0;
    for (uint64_t i = 0; i < n; i++) s += xs[i];
    *out = s;
    return 0;
}
void ptr_fill(uint8_t *buf, uint64_t n) {
    for (uint64_t i = 0; i < n; i++) buf[i] = 'a' + i % 26;
}
void ptr_square(int32_t xs[4]) {
    for (int i = 0; i < 4; i++) xs[i] *= xs[i];
}
const char *ptr_name(void) { return "ptr-lib"; }
void ptr_args(void **args, uint64_t n, int64_t *out) {
    int64_t s = 0;
    for (uint64_t i = 0; i < n; i++) s += *(int64_t *)args[i];
    *out = s;
}
int32_t *ptr_numbers(void) {
    static int32_t xs[3] = {4, 5, 6};
    return xs;
}

// Memory C owns, which T may write through a `Ptr`.
int64_t *ptr_cells(void) { return calloc(4, sizeof(int64_t)); }
int64_t ptr_cells_sum(int64_t *xs) { return xs[0] + xs[1] + xs[2] + xs[3]; }
void ptr_cells_free(int64_t *xs) { free(xs); }

// What T exports, taking an address, and called from C.
int64_t on_cell(int64_t *x);
int64_t ptr_call_back(void) {
    int64_t x = 20;
    return on_cell(&x);
}
