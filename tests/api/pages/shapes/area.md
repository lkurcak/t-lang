# shapes::area

Areas.

**Traits**

- [`Area`](#Area): What covers something.
- [`Flat`](#Flat): What `is_flat` knows.
- [`Unit`](#Unit): Closed to others.

**Functions**

- [`total`](#total): The areas of `sides`, added up.
- [`left`](#left): What's left of `total`, a number here and no function, without `part`.

## `Area` {#Area}

```rust
trait Area: Copy
```

What covers something.

An impl writes `Unit`, `e` and `area`, and has the rest from them.

<small>[source](https://example.com/shapes/area.t#L6)</small>

<details><summary>Impls, 4</summary>

- [`shapes::Side`](../shapes.md#Side): `impl Area for Side`, where `Unit` is `u64` and `e` is `{}`
- [`shapes::Kind`](../shapes.md#Kind): `impl Area for Kind`, where `Unit` is `u64` and `e` is `{}`
- `impl Area for bool`, where `Unit` is `()` and `e` is `{}`

  Of a type with no page here:

  ```rust
  use shapes::area::Area;

  assert(!true.is_flat());
  ```

  ```text
  not T
  ```

  `area`: Nothing.

- `impl<'a, T: Area> Area for &'a T`, where `Unit` is `T::Unit` and `e` is `{T::e}`

  Of anything's: a type parameter is no type of its own.

</details>

### `Unit` {#Area.Unit}

```rust
type Unit: Discard
```

What it's counted in.

<small>`Area::Unit` · See [`Unit`](#Unit) · [source](https://example.com/shapes/area.t#L8)</small>

### `e` {#Area.e}

```rust
effect e
```

What counting may do.

<small>`Area::e` · [source](https://example.com/shapes/area.t#L11)</small>

### `area` {#Area.area}

```rust
fn area(self) -> Self::Unit with Self::e
```

How much, in its [`Unit`](#Area.Unit)s: [`is_flat`](#Area.is_flat) asks it.

<small>`Area::area` · [source](https://example.com/shapes/area.t#L14)</small>

### `is_flat` {#Area.is_flat}

```rust
fn is_flat(self) -> bool
```

Whether it covers nothing. It calls [`area`](#Area.area) once.

<small>`Area::is_flat` · [source](https://example.com/shapes/area.t#L17)</small>

## `Flat` {#Flat}

```rust
trait Flat: Area
```

What [`is_flat`](#Flat.law.is_flat) knows.

<small>See [`Area`](#Area) · [source](https://example.com/shapes/area.t#L21)</small>

### law `is_flat` {#Flat.law.is_flat}

```rust
law fn is_flat(self) -> { r: bool | !r }
```

Never.

<small>`Flat::is_flat` · [source](https://example.com/shapes/area.t#L23)</small>

## `Unit` {#Unit}

```rust
sealed trait Unit: Discard
```

Closed to others.

<small>[source](https://example.com/shapes/area.t#L27)</small>

### `name` {#Unit.name}

```rust
fn name(&self) -> &'static str
```

Its name.

<small>`Unit::name` · [source](https://example.com/shapes/area.t#L29)</small>

### `again` {#Unit.again}

```rust
fn again(&self) -> &'static str
```

Its name again.

<small>`Unit::again` · [source](https://example.com/shapes/area.t#L32)</small>

## `total` {#total}

```rust
fn total(sides: &[Side]) -> u64
```

The areas of `sides`, added up.

<small>See [`Side`](../shapes.md#Side) · [source](https://example.com/shapes/area.t#L79)</small>

## `left` {#left}

```rust
fn left(total: u64, part: { p: u64 | p <= total }) -> u64
```

What's left of `total`, a number here and no function, without `part`.

<small>[source](https://example.com/shapes/area.t#L85)</small>
