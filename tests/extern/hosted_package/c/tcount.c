// The C library `count`'s `t.toml` links: built as a shared library,
// `libtcount`, before the program is.
#include <stdint.h>
#include <string.h>

uint64_t tcount_len(const char *s) { return strlen(s); }
uint64_t tcount_twice(uint64_t n) { return 2 * n; }
