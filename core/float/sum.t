//! Sums and dot products of floats, in a fixed order that a machine can
//! add side by side (see docs/108-sums.md).
//!
//! A sum in order is a chain: each add waits for the one before. Here the
//! values go to `L` lanes, 64 bytes of them, which add at once, as a
//! vector register's do, and the lanes' sums are joined in a fixed tree,
//! as such a register is summed; a long slice is cut into blocks, each
//! summed so, and the blocks' sums added pairwise. It's ordinary T over
//! the operators, so it's the same in the interpreter and in every build,
//! on every machine: what makes it fast is that a C compiler may
//! vectorise it without reordering anything, as each lane is a chain of
//! its own.

use crate::num::Float;

/// How many rows of lanes a block has: 1,024 values of an `f64`, 2,048 of
/// an `f32`. Joining blocks costs a few percent at this size.
pub const ROWS: usize = 128;

/// The greatest `b` times a power of two that's less than `n`. It's at
/// least half of `n`, as twice it isn't less.
fn split(n: usize, b: { b: usize | b > 0 && b < n }) -> { m: usize | m >= b && m < n && n - m <= m }
with {}
{
    let mut m = b;
    while n - m > m invariant m >= b && m < n {
        m = m + m;
    }
    m
}

/// Lanes `s` joined: the second half added to the first, lane by lane,
/// then the second half of that to its first, and so on to one, as a
/// vector register's lanes are summed. `L` is a power of two, so each
/// lane is added once.
fn join<F: Float, const L: usize>(mut s: { s: [F; L] | s.len() > 0 }) -> F with {} {
    let mut w = s.len() / 2;
    while w > 0 invariant w + w <= s.len() {
        for k in 0..w {
            s[k] = s[k] + s[k + w];
        }
        w = w / 2;
    }
    s[0]
}

/// The sum of `a`, at most a block, in `L` lanes: lane `k` adds, in
/// order, the values at `k`, `k + L`, `k + 2L` and so on, from `-0.0`,
/// and then they're joined. Each row of `L` values is cut off the front,
/// so the C compiler sees a whole row at a time, with no index to check.
fn block_sum<F: Float, const L: usize>(a: &[F]) -> F with {} {
    let mut s = [-0.0; L];
    let mut x = a;
    while x.len() >= L {
        let (row, rest) = x.cut(L);
        for k in 0..L {
            s[k] = s[k] + row[k];
        }
        x = rest;
    }
    for k in 0..x.len() {
        s[k] = s[k] + x[k];
    }
    join::<F, L>(s)
}

/// The sum of the products `a[i] * b[i]`, of at most a block, each
/// rounded, in lanes as `block_sum`'s.
fn block_dot<F: Float, const L: usize>(a: &[F], b: { b: &[F] | b.len() == a.len() }) -> F with {} {
    let mut s = [-0.0; L];
    let mut x = a;
    let mut y = b;
    while x.len() >= L invariant y.len() == x.len() {
        let (p, xs) = x.cut(L);
        let (q, ys) = y.cut(L);
        for k in 0..L {
            s[k] = s[k] + p[k] * q[k];
        }
        x = xs;
        y = ys;
    }
    for k in 0..x.len() {
        s[k] = s[k] + x[k] * y[k];
    }
    join::<F, L>(s)
}

/// `F::sum(a)`, in `L` lanes, a power of two, and blocks of `block`
/// values: a slice of at most a block is summed in lanes; a longer one is
/// cut after the greatest block times a power of two that's less than its
/// length, and the sums of the two parts are added. So the first part's
/// whole blocks are joined pairwise, a perfect tree of them, as a binary
/// counter of blocks joins them, and what's left is added to it.
pub fn sum<F: Float, const L: usize>(a: &[F], block: { b: usize | b > 0 }) -> F with {} {
    let n = a.len();
    if n <= block {
        block_sum::<F, L>(a)
    } else {
        let (x, y) = a.cut(split(n, block));
        sum::<F, L>(x, block) + sum::<F, L>(y, block)
    }
}

/// `F::dot(a, b)`: as `sum`, of the products.
pub fn dot<F: Float, const L: usize>(
    a: &[F],
    b: { b: &[F] | b.len() == a.len() },
    block: { k: usize | k > 0 },
) -> F with {} {
    let n = a.len();
    if n <= block {
        block_dot::<F, L>(a, b)
    } else {
        let m = split(n, block);
        let (x, xs) = a.cut(m);
        let (y, ys) = b.cut(m);
        dot::<F, L>(x, y, block) + dot::<F, L>(xs, ys, block)
    }
}
