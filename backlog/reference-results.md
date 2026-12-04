# A measure of a reference a call gives

Found by t-libs' `nn_gpu` (its `FRICTION.md`, "A measure of a reference a
call gives"). `nn`'s `Linear::weights` says

```rust
fn weights(&self) -> { w: &Matrix<F> | w.rows() == self.inputs() && w.cols() == self.outputs() }
```

and where it's called, nothing of that is known: `nn_gpu`'s `Linear::of`,
which copies a CPU layer to the GPU, checks the shape at run time and
panics, with a comment pointing here. Once this is fixed, that check goes.

## The smallest case (0.123.0)

```rust
#[derive(Discard)]
struct M { r: usize }
impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}
#[derive(Discard)]
struct L { w: M, xs: [u8; 4] }
impl L {
    #[measure]
    fn inputs(&self) -> usize { self.w.r }
    fn three(&self) -> { w: &M | w.rows() == 3 } with panic { if self.w.r != 3 { panic("no") } &self.w }
    fn bytes(&self) -> { b: &[u8] | b.len() == 4 } { self.xs.as_slice() }
}
fn free(l: &L) -> { w: &M | w.rows() == l.inputs() } { &l.w }
fn by_value(l: &L) -> { r: usize | r == l.inputs() } { l.w.r }

fn a(l: &L) -> { n: usize | n == l.inputs() } with {} { free(l).rows() }       // refused
fn b(l: &L) -> { n: usize | n == 3 } with panic { l.three().rows() }           // refused
fn c(l: &L) -> { n: usize | n == 4 } with {} { l.bytes().len() }               // accepted
fn d(l: &L) -> { n: usize | n == l.inputs() } with {} { by_value(l) }          // accepted
fn e(w: { w: &M | w.rows() == 3 }) -> { n: usize | n == 3 } with {} { w.rows() } // accepted
```

So a user's measure of what a call's reference result points to is lost,
for a free function and a method alike, of a constant too; a slice's
length is kept, and so are a value result's measures and a reference
parameter's. `a`'s "known here" lists `(*w).r`'s range and nothing tying
it to `l`.

## Where to look

`mir_call` in `src/check/refine/mir.rs`, and how a call's result of a
reference type is valued: a fresh object whose pointee is
`Pointee::Unknown` (as a string literal's is), whose `len` measure is
stated on the reference. A user's measure in the same package is unfolded
to its body, `(*w).r`, so a fact stated of the reference's measure may
never meet the field the body reads; or the result's refinement may not
be assumed at all for a reference. A shared reference's pointee can't
change while the result lives, so the fact holds as long as it does; a
`&mut` result's holds until it's written through, as a `&mut` parameter's
does.
