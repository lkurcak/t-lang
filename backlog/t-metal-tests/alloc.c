/* A test of t-metal's allocator (boot/platform.c), on this machine: blocks
 * asked for, resized and freed at random, 300,000 times, beside a model of
 * what each holds. It fails if a block changes that nobody wrote, isn't
 * aligned to 16, or loses what a resize should keep, or if a counter is
 * wrong. Then memmove and memcmp, which nothing on the kernel calls yet.
 *
 *   clang -ffreestanding -O2 -Wall -Wextra -Werror -c boot/platform.c -o build/host.o
 *   clang -fno-builtin -O1 -o build/alloc tests/alloc.c build/host.o && build/alloc
 *
 * The program's memcpy, memset and the rest are platform.c's too. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* The heap, as kernel.ld sets it aside: 4 MiB, and where it ends. */
unsigned char _heap_start[4 << 20] __attribute__((aligned(16)));
__asm__(".globl _heap_end\n.set _heap_end, _heap_start + 4194304");

void *t_platform_alloc(size_t size, size_t align);
void *t_platform_realloc(void *p, size_t size, size_t align, size_t new_size);
void t_platform_free(void *p, size_t size, size_t align);
size_t heap_used(void), heap_peak(void), heap_live(void);

struct block { unsigned char *p, value; size_t size; };
static struct block blocks[200];

static void check(int ok, const char *what) {
    if (!ok) {
        printf("FAIL: %s\n", what);
        exit(1);
    }
}

/* That the first `n` bytes of `b` hold what was put there. */
static void holds(const struct block *b, size_t n) {
    for (size_t i = 0; i < n; i++) check(b->p[i] == b->value, "a block changed");
}

static size_t some_size(void) { return 1 + rand() % (rand() % 4 ? 200 : 9000); }

int main(void) {
    size_t used = 0, live = 0, peak = 0;
    for (int round = 0; round < 300000; round++) {
        struct block *b = &blocks[rand() % 200];
        size_t size = some_size();
        if (b->p && rand() % 2) {
            holds(b, b->size);
            t_platform_free(b->p, b->size, 16);
            used -= b->size;
            live--;
            b->p = NULL;
        } else {
            if (b->p) {
                holds(b, b->size);
                b->p = t_platform_realloc(b->p, b->size, 16, size);
                check(b->p != NULL, "out of memory");
                holds(b, size < b->size ? size : b->size);
                used -= b->size;
            } else {
                b->p = t_platform_alloc(size, 16);
                check(b->p != NULL, "out of memory");
                live++;
            }
            check((uintptr_t)b->p % 16 == 0, "a block isn't aligned");
            used += size;
            b->size = size;
            b->value = rand();
            memset(b->p, b->value, size);
        }
        if (used > peak) peak = used;
        check(heap_used() == used && heap_live() == live && heap_peak() == peak, "a counter");
    }

    char s[] = "0123456789";
    memmove(s + 2, s, 6);
    check(strcmp(s, "0101234589") == 0, "memmove up");
    memmove(s, s + 2, 6);
    check(strcmp(s, "0123454589") == 0, "memmove down");
    check(memcmp("ab", "ac", 2) < 0 && memcmp("\xff", "a", 1) > 0 && memcmp("ab", "ac", 1) == 0, "memcmp");
    puts("ok");
    return 0;
}
