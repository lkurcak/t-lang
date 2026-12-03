// The C side of hosted_plain.t: memory of any plain type, as bytes.
#include <stddef.h>
#include <stdint.h>
#include <string.h>

// What `plain_copy` copies from and into: bytes of no type.
static unsigned char store[256];

// Copies `n` bytes of `src` into the store.
int32_t plain_put(const void *src, size_t n) {
    if (n > sizeof store) return 1;
    memcpy(store, src, n);
    return 0;
}

// Copies `n` bytes of the store into `dst`.
int32_t plain_get(void *dst, size_t n) {
    if (n > sizeof store) return 1;
    memcpy(dst, store, n);
    return 0;
}

// Sets each of `n` bytes at `dst` to `b`.
void plain_set(void *dst, uint8_t b, size_t n) { memset(dst, b, n); }
