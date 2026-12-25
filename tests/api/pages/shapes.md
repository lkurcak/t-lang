# shapes

Shapes, and what they cover. [`area`](shapes/area.md) has the sums.

**Units**

None: a [`Side`](#Side) is a number.

```rust
let s = shapes::Side::new(3); // `Side`, in code
assert_eq(&s.n, &3);
```

**Modules**

- [`shapes::area`](shapes/area.md): Areas.

**Types**

- [`Corner`](#Corner): Where two `Side`s meet.
- [`Side`](#Side): A side, `n` long.
- [`Sides`](#Sides): Sides, some of them.
- [`Kind`](#Kind): What's drawn. e.g. a square: it's one of `Kind::Dot`, .. `Kind::Square`.
- [`Bag`](#Bag): A box of `T`s.

**Functions**

- [`count`](#count): How many `corners` there are: a `Corner` each.
- [`meters`](#meters): Sides in a dependency's `Meters`: `units::Meters`, which has no page here.
- [`max`](#max): The longer of `a` and `b`.
- [`undocumented`](#undocumented)

**Constants**

- [`MOST`](#MOST): The most sides anything here has.
- [`MADE`](#MADE): How many shapes were made: a `static`, which `area::total` reads.

**From elsewhere**

- [`Area`](shapes/area.md#Area), of `shapes::area`
- `Ordering`, of `core::cmp`

## `Corner` {#Corner}

```rust
#[derive(Copy, Discard)]
struct Corner { at: u8 }
```

Where two `Side`s meet.

<small>[source](https://example.com/shapes/corner.t#L5)</small>

## `count` {#count}

```rust
fn count() -> usize
```

How many `corners` there are: a [`Corner`](#Corner) each.

<small>[source](https://example.com/shapes/corner.t#L8)</small>

## `MOST` {#MOST}

```rust
const MOST: usize = 8;
```

The most sides anything here has. [`Side`](#Side) doesn't know it.

<small>[source](https://example.com/shapes/lib.t#L21)</small>

## `MADE` {#MADE}

```rust
static MADE: core::sync::Atomic<u64>
```

How many shapes were made: a `static`, which [`area::total`](shapes/area.md#total) reads.

<small>[source](https://example.com/shapes/lib.t#L24)</small>

## `Side` {#Side}

```rust
#[derive(Copy, Discard, Eq)]
struct Side {
    /// How long it is.
    n: u64,
    ..
}
```

A side, `n` long. [`Side::new(3)`](#Side.new) makes one, and `new` is in `Side`, not in
`Square`; [`Sides<T>`](#Sides) has many, `Vec` is nothing here, and `n` is its own.

**Invariant**

It's at least 1.

<small>[source](https://example.com/shapes/lib.t#L33)</small>

**Impls**

- `Count`: `impl units::Count for Side`

  A dependency's trait, for a type of this one.

- [`Area`](shapes/area.md#Area): `impl Area for Side`, where `Unit` is `u64` and `e` is `{}`

  A side covers nothing, by itself.

  `area`: Always 0, of a [`Side`](#Side).

### `new` {#Side.new}

```rust
fn new(n: { n: u64 | n > 0 }) -> Side
```

One `n` long. Its `n` is the parameter; [`twice`](#Side.twice) is a method.

<small>`Side::new` · [source](https://example.com/shapes/lib.t#L54)</small>

### `twice` {#Side.twice}

```rust
fn twice(self) -> Side with panic
```

Twice it, as [`Side::new`](#Side.new) of twice `n` is.

<small>`Side::twice` · [source](https://example.com/shapes/lib.t#L58)</small>

## `Sides` {#Sides}

```rust
type Sides<T> = (T, Side);
```

Sides, some of them. A [`Side`](#Side) each.

<small>See [`Side`](#Side) · [source](https://example.com/shapes/lib.t#L40)</small>

## `Kind` {#Kind}

```rust
#[derive(Copy, Discard)]
enum Kind {
    /// No size at all.
    Dot,
    /// Four of the same.
    Square(Side),
}
```

What's drawn. e.g. a square: it's one of `Kind::Dot`, .. `Kind::Square`.
A second sentence.

<small>See [`Side`](#Side) · [source](https://example.com/shapes/lib.t#L45)</small>

**Impls**

- [`Area`](shapes/area.md#Area): `impl Area for Kind`, where `Unit` is `u64` and `e` is `{}`

## `Bag` {#Bag}

```rust
#[derive(Discard where T: Discard)]
struct Bag<T> { .. }
```

A box of `T`s.

<small>[source](https://example.com/shapes/lib.t#L70)</small>

**Impls**

- `Eq`: `impl<T: Eq> Eq for Bag<T>`

  Bags in the order of what's in them.

What any bag has.

### `new` {#Bag.new}

```rust
fn new(v: T) -> Bag<T>
```

A bag of `v`.

<small>`Bag::new` · [source](https://example.com/shapes/lib.t#L75)</small>

What a bag of what's `Copy` has too.

### `get` {#Bag.get}

```rust
impl<T: Copy> Bag<T>
fn get(&self) -> T
```

What's in it.

<small>`Bag::get` · [source](https://example.com/shapes/lib.t#L81)</small>

Of bytes.

### `size` {#Bag.size}

```rust
impl Bag<u8>
fn size(&self) -> usize
```

A byte.

<small>`Bag::size` · [source](https://example.com/shapes/lib.t#L87)</small>

Of pairs of bytes.

### `size` {#Bag.size-1}

```rust
impl Bag<u16>
fn size(&self) -> usize
```

Two, and not what [`size`](#Bag.size) of a [`Bag<u8>`](#Bag) is.

<small>`Bag::size` · [source](https://example.com/shapes/lib.t#L93)</small>

## `meters` {#meters}

```rust
fn meters(s: Side) -> units::Meters
```

Sides in a dependency's `Meters`: `units::Meters`, which has no page here.

<small>See [`Side`](#Side) · [source](https://example.com/shapes/lib.t#L102)</small>

## `max` {#max}

```rust
fn max(a: Side, b: Side) -> Side
```

The longer of `a` and `b`.

Both are [`Side`](#Side)s, compared by `Ordering`, and `max` is this. `b` if they're
`Equal`, and not `Side`, [`crate::area::total`](shapes/area.md#total) or `core::cmp::max`.

<small>See [`Side`](#Side) · [source](https://example.com/shapes/lib.t#L117)</small>

## `undocumented` {#undocumented}

```rust
fn undocumented(_p: Side) with {}
```

<small>See [`Side`](#Side) · [source](https://example.com/shapes/lib.t#L121)</small>
