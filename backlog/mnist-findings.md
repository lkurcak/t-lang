[← Backlog](../BACKLOG.md)

# What MNIST found

Writing t-libs' `matrix` and `nn` and training them on MNIST (t-mnist,
0.116.0, 2026-11-30) found two checker bugs, fixed in 0.116.1, and the gaps
below. The evidence is in t-libs' `FRICTION.md` ("Matrices and neural
networks") and t-mnist's. The first three, a struct's invariant across
lending its generic field, lends framed by the types they write, and
products of equal factors, were step 109 (0.117.0). What's left:

## Equality bounds between projections

`B: Layer<Num = A::Num>` says "an equality bound can only say a
projection is a type without projections in it (for now)". So `Seq` takes
the float's type as a parameter of its own, and a model's type says `f32`
at every level (`Seq<f32, Linear<f32>, Seq<f32, Relu<f32>, ..>>`). Two
rigid projections said equal would need classes of equal projections in
the environment, which normalisation consults.

## Smaller ones

- `panic` takes a `&str`: a message with values in it needs
  `panic(String::of(&f"..").as_str())`, which allocates. A `panic` of
  anything `Display`, written to stderr as it's raised, wouldn't.
- `for` takes no `invariant`: a local written in the loop loses what's
  known of it unless its `let` says it in its type, which the message
  ("facts from before this loop are not assumed") doesn't suggest. t-maze's
  agent met it again, lending a matrix of 4 columns to a function in a
  `for`, though the parameter's type says it keeps them.
- Strings: `&String` isn't a `&str` (`dir.as_str()`), a `String` can't be
  compared with a literal (`model.as_str() == "linear"`), and an `f".."`
  becomes a `String` only by `String::of(&f"..")`.
