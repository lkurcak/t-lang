/* The hosted target (docs/39-freestanding.md): the platform's functions
 * from the C library, std's streams, and what's around `main`. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <signal.h>
#include <pthread.h>
#include <sched.h>
#include <unistd.h>
#include <fcntl.h>
#include <limits.h>
#include <poll.h>
#include <stdatomic.h>
#include <termios.h>
#include <time.h>
#include <dirent.h>
#include <sys/ioctl.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <sys/random.h>
#if defined(__linux__)
#include <sys/prctl.h>
#include <sys/syscall.h>
#endif

extern char **environ;

/* The terminal as it was before `Stdin::raw` (docs/49-time-entropy-terminal.md),
 * and whether it's in raw mode now. There's one slot, as there's never
 * more than one `Raw`: it holds the one `Stdin` by `&mut` (lemma T3). The
 * flag is atomic, and lock-free, as a signal's handler and a panicking
 * thread read it. */
static struct termios t_raw_saved;
static atomic_int t_raw_on;

/* Puts the terminal back as it was, if it's in raw mode: when a `Raw` is
 * dropped, when the program halts, and when a signal stops it (lemma T4).
 * Not when `main` returns: every `Raw` was dropped before. Safe in a
 * signal's handler: `tcsetattr` is async-signal-safe. */
static void t_raw_restore(void) {
    if (atomic_exchange(&t_raw_on, 0)) (void)tcsetattr(0, TCSANOW, &t_raw_saved);
}

void t_platform_write(uint8_t byte) {
    /* What the program wrote first, as the interpreter shows it. */
    fflush(stdout);
    fputc(byte, stderr);
}

_Noreturn void t_platform_halt(void) {
    fflush(stderr);
    t_raw_restore();
    _Exit(t_panicking ? 101 : 1);
}

/* `malloc` aligns for any type, which is all a T type needs: `align` is
 * at most `_Alignof(max_align_t)`. */
void *t_platform_alloc(size_t size, size_t align) {
    (void)align;
    return malloc(size);
}

void *t_platform_realloc(void *p, size_t size, size_t align, size_t new_size) {
    (void)size;
    (void)align;
    return realloc(p, new_size);
}

void t_platform_free(void *p, size_t size, size_t align) {
    (void)size;
    (void)align;
    free(p);
}

/* What a stream's intrinsic gives back when it fails with `errno` `e`:
 * bit 63, the `core::io::ErrorKind` by its place in the enum in bits 32
 * to 39, and `e` in the low 32 bits, as `std::io::failure` reads it. */
static uint64_t t_io_fail(int e) {
    uint64_t kind;
    switch (e) {
    case ENOENT: kind = 0; break;
    case EACCES: case EPERM: kind = 1; break;
    case EEXIST: kind = 2; break;
    case EPIPE: kind = 3; break;
    case ENOSYS: case ENOTSUP: case ENOTTY: kind = 6; break;
    case EINVAL: kind = 7; break;
    case ENOTDIR: kind = 8; break;
    case EISDIR: kind = 9; break;
#ifdef ENOTEMPTY
    case ENOTEMPTY: kind = 10; break;
#endif
    case EROFS: kind = 11; break;
#ifdef ELOOP
    case ELOOP: kind = 12; break;
#endif
    case ENOSPC: kind = 13; break;
#ifdef EDQUOT
    case EDQUOT: kind = 14; break;
#endif
    case EFBIG: kind = 15; break;
    case EBUSY: kind = 16; break;
#ifdef ETXTBSY
    case ETXTBSY: kind = 17; break;
#endif
    case ENAMETOOLONG: kind = 18; break;
    case ENOMEM: kind = 19; break;
    default: kind = 20; break;
    }
    return ((uint64_t)1 << 63) | (kind << 32) | (uint32_t)e;
}

/* The input's buffer: `Stdin` reads through it, so a byte at a time is
 * quick. Only the one `Stdin` reaches it, by `&mut` (lemma C2 of
 * docs/19-std-io.md), so no two threads do at once. */
static uint8_t t_in_buf[4096];
static size_t t_in_at, t_in_len;

/* Reads into `buf`, `n` bytes long, as `Read::read` does: what's in the
 * buffer, or else what one `read` gives. The output is written out first,
 * so that a prompt is seen before it's answered. */
static uint64_t t_stdin_read(uint8_t *buf, uint64_t n) {
    if (n == 0) return 0;
    if (fflush(stdout) != 0) return t_io_fail(errno);
    if (t_in_at == t_in_len) {
        uint8_t *into = n >= sizeof t_in_buf ? buf : t_in_buf;
        size_t len = n >= sizeof t_in_buf ? (size_t)n : sizeof t_in_buf;
        ssize_t r;
        do r = read(0, into, len); while (r < 0 && errno == EINTR);
        if (r < 0) return t_io_fail(errno);
        if (into == buf) return (uint64_t)r;
        t_in_at = 0;
        t_in_len = (size_t)r;
        if (r == 0) return 0;
    }
    size_t k = t_in_len - t_in_at;
    if (k > n) k = (size_t)n;
    memcpy(buf, t_in_buf + t_in_at, k);
    t_in_at += k;
    return k;
}

/* Writes all `n` bytes at `p` to `f`: 0, or why it couldn't. Before
 * anything goes where errors go, the output is written out. */
static uint64_t t_out_write(FILE *f, const uint8_t *p, uint64_t n) {
    if (f == stderr) (void)fflush(stdout);
    if (n == 0) return 0;
    errno = 0;
    if (fwrite(p, 1, n, f) == n) return 0;
    return t_io_fail(errno ? errno : EIO);
}

static uint64_t t_out_flush(FILE *f) {
    errno = 0;
    return fflush(f) == 0 ? 0 : t_io_fail(errno ? errno : EIO);
}

/* A file open to be read (docs/48-files.md): where a `ReadFile` points.
 * Only the one `ReadFile` reaches it, by `&mut` to read, or by value to
 * close, so no two threads do at once. */
struct t_file {
    int fd;
    size_t at, len;
    uint8_t buf[4096];
};

/* Copies path `p`, `n` bytes with no `\0` in them, into `into` with a `\0`
 * after: 0, or `ENAMETOOLONG` if it doesn't fit, which no path that long
 * would anyway, as the operating system's are shorter. */
static int t_path(char into[4096], const uint8_t *p, uint64_t n) {
    if (n >= 4096) return ENAMETOOLONG;
    memcpy(into, p, n);
    into[n] = 0;
    return 0;
}

/* Opens the file at path `p`, `n` bytes long, to be read, into `*f`: 0, or
 * the failure, as `t_io_fail` gives it. Its buffer is memory: if there's
 * none, the program stops, at `site`. */
static uint64_t t_file_open(const uint8_t *p, uint64_t n, struct t_file **f, uint32_t site) {
    char path[4096];
    int e = t_path(path, p, n);
    if (e != 0) return t_io_fail(e);
    int fd;
    do fd = open(path, O_RDONLY | O_CLOEXEC); while (fd < 0 && errno == EINTR);
    if (fd < 0) return t_io_fail(errno);
    *f = t_alloc(sizeof **f, _Alignof(struct t_file), site);
    (*f)->fd = fd;
    (*f)->at = (*f)->len = 0;
    return 0;
}

/* Reads into `buf`, `n` bytes long, from `f`, as `t_stdin_read` does from
 * the input. */
static uint64_t t_file_read(struct t_file *f, uint8_t *buf, uint64_t n) {
    if (n == 0) return 0;
    if (f->at == f->len) {
        uint8_t *into = n >= sizeof f->buf ? buf : f->buf;
        size_t len = n >= sizeof f->buf ? (size_t)n : sizeof f->buf;
        ssize_t r;
        do r = read(f->fd, into, len); while (r < 0 && errno == EINTR);
        if (r < 0) return t_io_fail(errno);
        if (into == buf) return (uint64_t)r;
        f->at = 0;
        f->len = (size_t)r;
        if (r == 0) return 0;
    }
    size_t k = f->len - f->at;
    if (k > n) k = (size_t)n;
    memcpy(buf, f->buf + f->at, k);
    f->at += k;
    return k;
}

/* Closes `f`, and frees it. A file only read loses nothing if `close`
 * fails, and its descriptor is gone either way: it's never closed again. */
static void t_file_close(struct t_file *f) {
    (void)close(f->fd);
    t_free(f, sizeof *f, _Alignof(struct t_file));
}

/* Writes all `n` bytes at `b` to the file at path `p`, `pn` bytes long,
 * made if there's none, after what it holds if `append`, or else instead
 * of it: 0, or the first failure, closing it included. */
static uint64_t t_file_write(const uint8_t *p, uint64_t pn, const uint8_t *b, uint64_t n,
                             bool append) {
    char path[4096];
    int e = t_path(path, p, pn);
    if (e != 0) return t_io_fail(e);
    int flags = O_WRONLY | O_CREAT | O_CLOEXEC | (append ? O_APPEND : O_TRUNC);
    int fd;
    do fd = open(path, flags, 0666); while (fd < 0 && errno == EINTR);
    if (fd < 0) return t_io_fail(errno);
    uint64_t failed = 0;
    while (n > 0) {
        ssize_t r = write(fd, b, n);
        if (r < 0 && errno == EINTR) continue;
        if (r < 0) {
            failed = t_io_fail(errno);
            break;
        }
        b += r;
        n -= (uint64_t)r;
    }
    if (close(fd) != 0 && failed == 0 && errno != EINTR) failed = t_io_fail(errno);
    return failed;
}

/* Removes the file at path `p`, `n` bytes long: 0, or the failure. */
static uint64_t t_file_remove(const uint8_t *p, uint64_t n) {
    char path[4096];
    int e = t_path(path, p, n);
    if (e != 0) return t_io_fail(e);
    return unlink(path) == 0 ? 0 : t_io_fail(errno);
}

/* What kind of file `mode` says, by its place in `std::fs::Kind`: `File`,
 * `Dir`, `Symlink` or `Other`. */
static uint64_t t_kind(mode_t mode) {
    if (S_ISREG(mode)) return 0;
    if (S_ISDIR(mode)) return 1;
    if (S_ISLNK(mode)) return 2;
    return 3;
}

/* What the file at path `p`, `n` bytes long, is, following a symbolic link
 * if `follow`: its kind, as `t_kind` gives it, with its length in `*len`,
 * or the failure, which leaves `*len` as it was. */
static uint64_t t_metadata(const uint8_t *p, uint64_t n, bool follow, uint64_t *len) {
    char path[4096];
    int e = t_path(path, p, n);
    if (e != 0) return t_io_fail(e);
    struct stat st;
    int r;
    do r = follow ? stat(path, &st) : lstat(path, &st); while (r != 0 && errno == EINTR);
    if (r != 0) return t_io_fail(errno);
    *len = st.st_size < 0 ? 0 : (uint64_t)st.st_size;
    return t_kind(st.st_mode);
}

/* One of what a directory holds: its name, at first where it starts in the
 * directory's names, and once they're all read, its address there; how
 * long it is; and its kind, as `t_kind` gives it, or the failure finding
 * it. */
struct t_dir_entry {
    union {
        size_t at;
        const char *p;
    } name;
    size_t len;
    uint64_t kind;
};

/* A directory read whole (docs/136-directories.md): where a `ReadDir`
 * points. Its entries, sorted by their names' bytes, and how many there
 * are, and how many `t_dir_next` has gone through; their names, one after
 * another, each with a `\0` after it; and how big each block is. Only the
 * one `ReadDir` reaches it, by `&mut` to go on, by `&` to read a name, or
 * by value to free it, so no two threads do at once. */
struct t_dir {
    struct t_dir_entry *e;
    size_t n, at, e_cap;
    char *names;
    size_t names_cap;
};

/* The block `p`, `*cap` bytes, aligned to `align`, or none if it's `NULL`,
 * grown to at least `need` bytes, doubling, with `*cap` its new size. If
 * there's no memory, the program stops, at `site`, as when a `List` can't
 * grow. */
static void *t_grow(void *p, size_t *cap, size_t need, size_t align, uint32_t site) {
    if (need <= *cap) return p;
    size_t c = *cap ? *cap : 256;
    while (c < need) {
        if (c > SIZE_MAX / 2) t_fail("out of memory", site);
        c *= 2;
    }
    void *q = p ? t_platform_realloc(p, *cap, align, c) : t_platform_alloc(c, align);
    if (q == NULL) t_fail("out of memory", site);
    *cap = c;
    return q;
}

/* The order of two entries' names, by their bytes, as `strcmp` compares
 * them, each `unsigned char`. Two names of a directory are never the
 * same. */
static int t_dir_order(const void *a, const void *b) {
    return strcmp(((const struct t_dir_entry *)a)->name.p, ((const struct t_dir_entry *)b)->name.p);
}

/* Frees what's in `d`, but not `d`. */
static void t_dir_free(struct t_dir *d) {
    if (d->e) t_platform_free(d->e, d->e_cap, _Alignof(struct t_dir_entry));
    if (d->names) t_platform_free(d->names, d->names_cap, 1);
}

/* Reads the directory at path `p`, `n` bytes long, whole, into `*d`, but
 * for `.` and `..`, sorted by their names: 0, or the failure, as
 * `t_io_fail` gives it. An entry's kind is what `readdir` says, or if it
 * doesn't, `fstatat`, not following a link; one that's gone by then is
 * left out, as if it had gone before. What it reads is memory: if there's
 * none, the program stops, at `site`. */
static uint64_t t_dir_open(const uint8_t *p, uint64_t n, struct t_dir **d, uint32_t site) {
    char path[4096];
    int e = t_path(path, p, n);
    if (e != 0) return t_io_fail(e);
    DIR *dir;
    do dir = opendir(path); while (dir == NULL && errno == EINTR);
    if (dir == NULL) return t_io_fail(errno);
    struct t_dir r = {0};
    size_t used = 0;
    for (;;) {
        errno = 0;
        struct dirent *de = readdir(dir);
        if (de == NULL) {
            if (errno == 0) break;
            e = errno;
            t_dir_free(&r);
            (void)closedir(dir);
            return t_io_fail(e);
        }
        const char *name = de->d_name;
        if (name[0] == '.' && (name[1] == 0 || (name[1] == '.' && name[2] == 0))) continue;
        uint64_t kind;
        switch (de->d_type) {
        case DT_REG: kind = 0; break;
        case DT_DIR: kind = 1; break;
        case DT_LNK: kind = 2; break;
        case DT_UNKNOWN: {
            struct stat st;
            if (fstatat(dirfd(dir), name, &st, AT_SYMLINK_NOFOLLOW) == 0) {
                kind = t_kind(st.st_mode);
            } else if (errno == ENOENT) {
                continue;
            } else {
                kind = t_io_fail(errno);
            }
            break;
        }
        default: kind = 3; break;
        }
        size_t len = strlen(name);
        r.names = t_grow(r.names, &r.names_cap, used + len + 1, 1, site);
        memcpy(r.names + used, name, len + 1);
        r.e = t_grow(r.e, &r.e_cap, (r.n + 1) * sizeof *r.e, _Alignof(struct t_dir_entry), site);
        r.e[r.n].name.at = used;
        r.e[r.n].len = len;
        r.e[r.n].kind = kind;
        r.n++;
        used += len + 1;
    }
    (void)closedir(dir);
    for (size_t i = 0; i < r.n; i++) r.e[i].name.p = r.names + r.e[i].name.at;
    if (r.n > 1) qsort(r.e, r.n, sizeof *r.e, t_dir_order);
    *d = t_alloc(sizeof **d, _Alignof(struct t_dir), site);
    **d = r;
    return 0;
}

/* Goes on to the next of `d`'s entries: 0 if there's none, or else its
 * name's length, which isn't 0, and its kind shifted up 32 bits; or the
 * failure finding its kind. A name too long to say in 32 bits, which no
 * system's is, is `ENAMETOOLONG`. */
static uint64_t t_dir_next(struct t_dir *d) {
    if (d->at == d->n) return 0;
    struct t_dir_entry *e = &d->e[d->at++];
    if (e->kind >> 63) return e->kind;
    if (e->len > 0xFFFFFFFFu) return t_io_fail(ENAMETOOLONG);
    return e->kind << 32 | (uint64_t)e->len;
}

/* Writes the name of the entry `t_dir_next` went on to last, as much of it
 * as fits, into `buf`, `n` bytes long: nothing, if it hasn't gone on to
 * one. */
static void t_dir_name(struct t_dir *d, uint8_t *buf, uint64_t n) {
    if (d->at == 0) return;
    struct t_dir_entry *e = &d->e[d->at - 1];
    size_t k = n < e->len ? (size_t)n : e->len;
    if (k > 0) memcpy(buf, e->name.p, k);
}

/* Frees `d`, and what it read. */
static void t_dir_close(struct t_dir *d) {
    t_dir_free(d);
    t_free(d, sizeof *d, _Alignof(struct t_dir));
}

/* What the program was started with (docs/47-io.md): its name, then its
 * arguments, and its environment's variables, each `NAME=value`, with
 * where its `=` is. Kept as they were when it started: nothing in T
 * changes them, so a `&'static str` of one lives as long as the program. */
static char *t_no_args[] = {"", NULL};
static char **t_argv = t_no_args;
static uint64_t t_argc = 1;
static char **t_envp;
static size_t *t_env_eq;
static uint64_t t_envc;

/* Are the `n` bytes at `s` UTF-8, as `core::str::from_utf8` says? */
static bool t_utf8(const uint8_t *s, size_t n) {
    size_t i = 0;
    while (i < n) {
        uint8_t b = s[i];
        size_t k;
        uint32_t c, least;
        if (b < 0x80) { i++; continue; }
        if ((b & 0xE0) == 0xC0) { k = 1; c = b & 0x1F; least = 0x80; }
        else if ((b & 0xF0) == 0xE0) { k = 2; c = b & 0x0F; least = 0x800; }
        else if ((b & 0xF8) == 0xF0) { k = 3; c = b & 0x07; least = 0x10000; }
        else return false;
        if (n - i <= k) return false;
        for (size_t j = 1; j <= k; j++) {
            if ((s[i + j] & 0xC0) != 0x80) return false;
            c = c << 6 | (s[i + j] & 0x3F);
        }
        if (c < least || c > 0x10FFFF || (c >= 0xD800 && c < 0xE000)) return false;
        i += k + 1;
    }
    return true;
}

/* Keeps what the program was started with, for a `main` that takes the
 * `Os`: if something of it isn't UTF-8, the program says so, at `site`,
 * where `main` is, and stops, before `main` (lemma A1 of docs/47-io.md). */
static void t_start_os(int argc, char **argv, uint32_t site) {
    if (argc > 0) {
        t_argc = (uint64_t)argc;
        t_argv = argv;
    }
    for (uint64_t i = 0; i < t_argc; i++) {
        if (t_utf8((const uint8_t *)t_argv[i], strlen(t_argv[i]))) continue;
        t_begin();
        if (i == 0) {
            t_say("the program's name isn't UTF-8");
        } else {
            t_say("argument ");
            t_say_i((int64_t)(i - 1));
            t_say(" isn't UTF-8");
        }
        t_end(site);
    }
    size_t n = 0;
    while (environ != NULL && environ[n] != NULL) n++;
    t_envp = malloc((n + 1) * sizeof *t_envp);
    t_env_eq = malloc((n + 1) * sizeof *t_env_eq);
    if (t_envp == NULL || t_env_eq == NULL) t_fail("out of memory", site);
    for (size_t i = 0; i < n; i++) {
        char *v = environ[i];
        char *eq = strchr(v, '=');
        /* Not a variable: the C library would skip it too. */
        if (eq == NULL) continue;
        if (!t_utf8((const uint8_t *)v, strlen(v))) {
            t_begin();
            t_say("environment variable `");
            for (char *c = v; c < eq; c++) t_platform_write((uint8_t)*c);
            t_say("` isn't UTF-8");
            t_end(site);
        }
        t_envp[t_envc] = v;
        t_env_eq[t_envc] = (size_t)(eq - v);
        t_envc++;
    }
}

/* Now, by the clock that only goes forward, in nanoseconds since some
 * moment before the program began: what `Clock::now` tells. */
static uint64_t t_clock_now(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) t_bug("the clock couldn't be read");
    return (uint64_t)ts.tv_sec * 1000000000u + (uint64_t)ts.tv_nsec;
}

/* Waits until `t_clock_now()` is no less than `deadline`. A signal may
 * wake it early, so it checks again: it never returns before. */
static void t_clock_sleep_until(uint64_t deadline) {
    for (;;) {
        uint64_t now = t_clock_now();
        if (now >= deadline) return;
        uint64_t left = deadline - now;
        struct timespec ts;
        ts.tv_sec = (time_t)(left / 1000000000u);
        ts.tv_nsec = (long)(left % 1000000000u);
        (void)nanosleep(&ts, NULL);
    }
}

/* The nanoseconds since 1970 by the time of day, or `UINT64_MAX` if that's
 * before 1970 (`Clock::unix_time`); a time too far ahead to count in a
 * `u64` is one short of that, as far as one can go. */
static uint64_t t_unix_time(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_REALTIME, &ts) != 0) t_bug("the time of day couldn't be read");
    if (ts.tv_sec < 0) return UINT64_MAX;
    if ((uint64_t)ts.tv_sec > (UINT64_MAX - 1 - 999999999u) / 1000000000u) return UINT64_MAX - 1;
    return (uint64_t)ts.tv_sec * 1000000000u + (uint64_t)ts.tv_nsec;
}

/* Fills the `n` bytes at `buf` with entropy: 0, or the failure. */
static uint64_t t_entropy_fill(uint8_t *buf, uint64_t n) {
    while (n > 0) {
        size_t k = n > 256 ? 256 : (size_t)n;
        if (getentropy(buf, k) != 0) return t_io_fail(errno);
        buf += k;
        n -= k;
    }
    return 0;
}

/* A signal that stops the program: the terminal is put back first, then it
 * stops as it would have, by the signal (lemma T4). */
static void t_raw_signal(int sig) {
    t_raw_restore();
    signal(sig, SIG_DFL);
    raise(sig);
}

/* Puts the terminal in raw mode (`Stdin::raw`): keys come one at a time,
 * unseen, and Ctrl-C is a key, but what's written is as before, so `\n`
 * still starts a line. 0, or why not: `ENOTTY` if the input isn't a
 * terminal, which is `Unsupported`. */
static uint64_t t_raw_enter(void) {
    struct termios t;
    if (tcgetattr(0, &t) != 0) return t_io_fail(errno);
    t_raw_saved = t;
    t.c_iflag &= ~(tcflag_t)(BRKINT | ICRNL | INPCK | ISTRIP | IXON);
    t.c_lflag &= ~(tcflag_t)(ECHO | ICANON | IEXTEN | ISIG);
    t.c_cflag = (t.c_cflag & ~(tcflag_t)CSIZE) | CS8;
    t.c_cc[VMIN] = 1;
    t.c_cc[VTIME] = 0;
    static atomic_int handled;
    if (!atomic_exchange(&handled, 1)) {
        int sigs[] = {SIGHUP, SIGINT, SIGQUIT, SIGTERM};
        for (size_t i = 0; i < sizeof sigs / sizeof *sigs; i++) {
            struct sigaction sa, old;
            memset(&sa, 0, sizeof sa);
            sa.sa_handler = t_raw_signal;
            sigemptyset(&sa.sa_mask);
            /* Not if it's ignored: then it doesn't stop the program. */
            if (sigaction(sigs[i], NULL, &old) == 0 && old.sa_handler == SIG_DFL)
                (void)sigaction(sigs[i], &sa, NULL);
        }
    }
    atomic_store(&t_raw_on, 1);
    if (tcsetattr(0, TCSANOW, &t) != 0) {
        int e = errno;
        atomic_store(&t_raw_on, 0);
        return t_io_fail(e);
    }
    return 0;
}

/* Puts the terminal back as `t_raw_enter` found it: a `Raw` dropped. */
static void t_raw_leave(void) { t_raw_restore(); }

/* Waits until there's input to read, or `t_clock_now()` is no less than
 * `deadline` (`Raw::wait`): 1, 0, or the failure. 0 only if there's none:
 * it looks once even if `deadline` was past from the start, or a program
 * that's always late would never see a key. What's in the buffer counts,
 * and the output is written out first, as for a read. */
static uint64_t t_stdin_wait(uint64_t deadline) {
    if (fflush(stdout) != 0) return t_io_fail(errno);
    if (t_in_at < t_in_len) return 1;
    for (;;) {
        uint64_t now = t_clock_now();
        /* Once it's past, one look that waits for nothing. */
        uint64_t ms = now < deadline ? (deadline - now + 999999u) / 1000000u : 0;
        struct pollfd p = {.fd = 0, .events = POLLIN};
        int r = poll(&p, 1, ms > INT_MAX ? INT_MAX : (int)ms);
        if (r > 0) return 1;
        if (r == 0 && ms == 0) return 0;
        if (r < 0 && errno != EINTR) return t_io_fail(errno);
    }
}

/* The size of the terminal `fd` is: its columns, shifted up 16 bits, and
 * its rows, or the failure, `ENOTTY` if it isn't one. */
static uint64_t t_term_size(int fd) {
    struct winsize w;
    if (ioctl(fd, TIOCGWINSZ, &w) != 0) return t_io_fail(errno);
    return (uint64_t)w.ws_col << 16 | w.ws_row;
}

/* Ends the program after `main` returned: flushes its output, and ends
 * with `status`, as `t run` does; a failed flush is shown at `site`, where
 * `main` is, and ends it with 1. */
static int t_exit(int status, uint32_t site) {
    errno = 0;
    if (fflush(stdout) != 0) {
        int e = errno;
        t_begin();
        t_say("cannot flush stdout: ");
        t_say(strerror(e));
        t_say(" (os error ");
        t_say_i(e);
        t_say(")");
        t_end(site);
    }
    return status;
}

#if !T_FMA_ALWAYS && defined(__x86_64__) && !defined(T_FMA_SOFT)
#include <cpuid.h>
/* Whether the processor has a fused multiply-add, and the system keeps the
 * registers it uses (AVX's), as `cpuid` and `xgetbv` say: before `main`,
 * so it's set before any T runs, and the same all the program long. */
__attribute__((constructor)) static void t_fma_find(void) {
    unsigned a, b, c, d;
    if (!__get_cpuid(1, &a, &b, &c, &d)) return;
    /* FMA, OSXSAVE and AVX. */
    if ((c & (1u << 12 | 1u << 27 | 1u << 28)) != (1u << 12 | 1u << 27 | 1u << 28)) return;
    unsigned lo, hi;
    __asm__("xgetbv" : "=a"(lo), "=d"(hi) : "c"(0));
    /* The SSE and AVX state. */
    t_fma_found = (lo & 6) == 6;
}
#endif

/* A thread's stack, as big as `main`'s usually is, and its guard: what's
 * below it that nothing is ever in, so that a stack that runs out stops the
 * program (C5 of docs/33-c-backend.md). As much as Linux keeps below
 * `main`'s, not the page a thread gets unless it's asked for: T's own code
 * touches each page of a frame as it makes it, but a C library's may not. */
#define T_STACK ((size_t)8 << 20)
#define T_STACK_GUARD ((size_t)1 << 20)

/* What a signal's handler runs on when the stack has run out: enough for
 * the registers the machine saves there and a `fflush`. */
#define T_SPARE_STACK ((size_t)64 << 10)

/* Where this thread's stack ends, its guard included, and somewhere near
 * where it starts: both 0 if that isn't known, as of a thread that T
 * didn't start, or a `main` whose stack has no limit. */
static _Thread_local uintptr_t t_stack_low, t_stack_high;

/* Waits for `ns` nanoseconds, less than a second, or until a signal. */
static void t_nap(long ns) {
    struct timespec ts = {.tv_sec = 0, .tv_nsec = ns};
    (void)nanosleep(&ts, NULL);
}

/* An address that nothing is at was read or written. In this thread's
 * stack or its guard, the stack has run out: nothing else is unmapped
 * there. Then the program stops, saying so, with status 1, as when the
 * memory runs out. Anywhere else it's `unsafe` code's mistake, or a C
 * library's: it says that, and stops by the signal, as it would have.
 *
 * It waits for nothing without an end, as this thread may be what would
 * have to go on: the one saying already why the program stops
 * (`t_begin`), or one in the middle of writing the output. The output's
 * lock is a thread's own again, so it's written out then too: a stack runs
 * out as a function is called, with the buffer as the last one left it. */
static void t_on_fault(int sig, siginfo_t *info, void *context) {
    (void)context;
    uintptr_t at = (uintptr_t)info->si_addr;
    if (at < t_stack_low || at >= t_stack_high) {
        static const char whose[] =
            "runtime error: an address that nothing is at was used: a mistake in `unsafe` code, "
            "or in a C library\n";
        ssize_t n = write(2, whose, sizeof whose - 1);
        (void)n;
        t_raw_signal(sig);
        return;
    }
    if (__atomic_exchange_n(&t_stopping, 1, __ATOMIC_SEQ_CST)) t_nap(500000000);
    for (int i = 0; i < 500; i++) {
        if (ftrylockfile(stdout) == 0) {
            (void)fflush(stdout);
            break;
        }
        t_nap(1000000);
    }
    static const char why[] = "runtime error: stack overflow\n";
    ssize_t n = write(2, why, sizeof why - 1);
    (void)n;
    t_raw_restore();
    _Exit(1);
}

/* Says where this thread's stack is, of `size` bytes, and that a signal
 * that says so is handled on `spare`, unless something else, a sanitizer,
 * gave the thread a stack for that already. */
static void t_stack_known(size_t size, uint8_t spare[T_SPARE_STACK]) {
    uintptr_t here = (uintptr_t)__builtin_frame_address(0);
    size_t below = size + T_STACK_GUARD;
    t_stack_high = here;
    t_stack_low = here > below ? here - below : 1;
    stack_t mine, old;
    memset(&mine, 0, sizeof mine);
    mine.ss_sp = spare;
    mine.ss_size = T_SPARE_STACK;
    if (sigaltstack(&mine, &old) == 0 && !(old.ss_flags & SS_DISABLE))
        (void)sigaltstack(&old, NULL);
}

/* What starts the program, before any of T's. Of one that `t` runs itself,
 * `t` says so in lines before all this (`cgen::removes_itself`,
 * `cgen::ends_with_t`).
 *
 * `t run` becomes the program, so it's no longer there to remove the
 * directory it was made in, `T_RUN_DIR`, nor its file, `T_RUN_FILE`, which a
 * program that runs needs no more.
 *
 * `t test` waits for it, and it ends with `t`, `T_ENDS_WITH_T`, however `t`
 * does: a test that never ends would go on with no one to end it. Linux
 * alone has a way to ask for that which costs nothing. */
static void t_start(void) {
#ifdef T_RUN_FILE
    (void)unlink(T_RUN_FILE);
    (void)rmdir(T_RUN_DIR);
#endif
#if defined(T_ENDS_WITH_T) && defined(__linux__)
    (void)prctl(PR_SET_PDEATHSIG, SIGKILL);
#endif
#ifdef SIGPIPE
    signal(SIGPIPE, SIG_IGN);
#endif
    static uint8_t spare[T_SPARE_STACK];
    struct rlimit most;
    if (getrlimit(RLIMIT_STACK, &most) == 0 && most.rlim_cur < (rlim_t)1 << 40)
        t_stack_known((size_t)most.rlim_cur, spare);
    /* On macOS, a guard's fault may be a `SIGBUS`. */
    int sigs[] = {SIGSEGV, SIGBUS};
    for (size_t i = 0; i < sizeof sigs / sizeof *sigs; i++) {
        struct sigaction sa, old;
        memset(&sa, 0, sizeof sa);
        sa.sa_sigaction = t_on_fault;
        sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
        sigemptyset(&sa.sa_mask);
        /* Not if a sanitizer's handler is there, which says more. */
        if (sigaction(sigs[i], NULL, &old) == 0 && old.sa_handler == SIG_DFL)
            (void)sigaction(sigs[i], &sa, NULL);
    }
}

static void t_spin(void) { sched_yield(); }

/* Threads that wait sleep, on Linux by its futexes, and elsewhere, as on
 * macOS, whose own are private or new, by POSIX's mutexes and condition
 * variables (docs/141-waiting.md). `-DT_NO_FUTEX` tries the second anywhere. */
#if defined(__linux__) && defined(SYS_futex) && !defined(T_NO_FUTEX)
#define T_FUTEX 1
#else
#define T_FUTEX 0
#endif

#if !T_FUTEX
/* One that sleeps, on its own stack. */
typedef struct t_sleeper {
    struct t_sleeper *next;
    uint32_t *at;
    bool woken;
    pthread_cond_t wake;
} t_sleeper;
#endif

/* Where threads sleep, by the address they wait at: several addresses may
 * share one. */
typedef struct {
    /* How many sleep here, or are about to: while it's 0, there's no one to
     * wake, and nothing to ask the system. */
    _Alignas(64) uint32_t asleep;
#if !T_FUTEX
    pthread_mutex_t lock;
    /* Those that do, in the order they came: `lock` guards them. */
    t_sleeper *first;
#endif
} t_bed;

#define T_BEDS 64
#if T_FUTEX
static t_bed t_beds[T_BEDS];
#else
#define T_BED {0, PTHREAD_MUTEX_INITIALIZER, NULL}
#define T_BED8 T_BED, T_BED, T_BED, T_BED, T_BED, T_BED, T_BED, T_BED
static t_bed t_beds[T_BEDS] = {T_BED8, T_BED8, T_BED8, T_BED8, T_BED8, T_BED8, T_BED8, T_BED8};
#endif

static t_bed *t_bed_at(uint32_t *at) {
    uint64_t a = (uint64_t)(uintptr_t)at >> 2;
    return &t_beds[a * 0x9e3779b97f4a7c15u >> 58];
}
_Static_assert(T_BEDS == 1 << (64 - 58), "a bed for each of the hash's values");

static void t_sleep(uint32_t *at, uint32_t value, uint32_t looks) {
    for (uint32_t i = 0; i < looks; i++) {
        if (__atomic_load_n(at, __ATOMIC_SEQ_CST) != value) return;
        t_spin();
    }
    t_bed *bed = t_bed_at(at);
    (void)__atomic_fetch_add(&bed->asleep, 1, __ATOMIC_SEQ_CST);
#if T_FUTEX
    /* `FUTEX_WAIT_PRIVATE`: the system looks at what's there, and puts the
     * thread to sleep if it's `value`, in one step. */
    (void)syscall(SYS_futex, at, 0 | 128, value, NULL, NULL, 0);
#else
    if (pthread_mutex_lock(&bed->lock) != 0) t_bug("a lock couldn't be taken");
    if (__atomic_load_n(at, __ATOMIC_SEQ_CST) == value) {
        t_sleeper me = {NULL, at, false, PTHREAD_COND_INITIALIZER};
        t_sleeper **last = &bed->first;
        while (*last) last = &(*last)->next;
        *last = &me;
        while (!me.woken) (void)pthread_cond_wait(&me.wake, &bed->lock);
        (void)pthread_cond_destroy(&me.wake);
    }
    (void)pthread_mutex_unlock(&bed->lock);
#endif
    (void)__atomic_fetch_sub(&bed->asleep, 1, __ATOMIC_SEQ_CST);
}

static void t_wake(uint32_t *at, bool all) {
    t_bed *bed = t_bed_at(at);
    if (__atomic_load_n(&bed->asleep, __ATOMIC_SEQ_CST) == 0) return;
#if T_FUTEX
    /* `FUTEX_WAKE_PRIVATE`. */
    (void)syscall(SYS_futex, at, 1 | 128, all ? INT_MAX : 1, NULL, NULL, 0);
#else
    if (pthread_mutex_lock(&bed->lock) != 0) t_bug("a lock couldn't be taken");
    for (t_sleeper **p = &bed->first; *p;) {
        t_sleeper *s = *p;
        if (s->at != at) {
            p = &s->next;
            continue;
        }
        *p = s->next;
        s->woken = true;
        /* With the lock held, as `s` is gone once its thread has it. */
        (void)pthread_cond_signal(&s->wake);
        if (!all) break;
    }
    (void)pthread_mutex_unlock(&bed->lock);
#endif
}

/* How many threads the machine runs at once, for the program: on Linux,
 * the processors it may run on, as `taskset` and containers limit them;
 * elsewhere, those online. 0 if it can't say. */
static uint64_t t_threads_available(void) {
#if defined(__linux__) && defined(SYS_sched_getaffinity)
    unsigned long mask[1024 / (8 * sizeof(unsigned long))] = {0};
    long n = syscall(SYS_sched_getaffinity, 0, sizeof mask, mask);
    if (n > 0) {
        uint64_t count = 0;
        for (size_t i = 0; i < (size_t)n / sizeof mask[0]; i++) {
            count += (uint64_t)__builtin_popcountl(mask[i]);
        }
        if (count > 0) return count;
    }
#endif
    long online = sysconf(_SC_NPROCESSORS_ONLN);
    return online > 0 ? (uint64_t)online : 0;
}

/* Starts a thread, `th`, running `go(k)`. If it can't, the program stops,
 * as when there's no memory: a stack is memory (docs/41-threads.md). */
static void t_thread_start(pthread_t *th, void *(*go)(void *), void *k, uint32_t site) {
    pthread_attr_t attr;
    int failed = pthread_attr_init(&attr) != 0;
    if (!failed) {
        failed = pthread_attr_setstacksize(&attr, T_STACK) != 0
            || pthread_attr_setguardsize(&attr, T_STACK_GUARD) != 0
            || pthread_create(th, &attr, go, k) != 0;
        (void)pthread_attr_destroy(&attr);
    }
    if (failed) t_fail("out of memory: no thread could be started", site);
}

/* Waits for thread `th` to end. */
static void t_thread_join(pthread_t th) {
    if (pthread_join(th, NULL) != 0) t_bug("a thread couldn't be joined");
}
