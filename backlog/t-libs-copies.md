[← Backlog](../BACKLOG.md)

# Copies in t-libs' `nn`

Found by the review of t-libs, 18 Dec 2026.

`nn` fixes the order of every sum, which t-mnist's Rust mirror and `nn_gpu`'s kernels follow to
the bit. Where it says the same thing twice, a change to one copy changes the bits in one place
only:

- `loss::softmax_cross_entropy` and `loss::policy_gradient` work out a row's softmax in the same
  13 lines: `m`, the greatest logit; `e[j] = exp(z[j] - m)`, into the gradient's row; and `s`,
  their sum, in order. The second's doc says it's "as in `softmax_cross_entropy`".
- `Conv2d::backward` and `Conv2d::learn` share 12 lines: each image's weights' gradients, its row
  of `dy` as a matrix of a row a channel, its patches' size checked, then `gradients_of`.
  `Linear`'s two share two lines.

The fix is one function for each, which both call. No value should change: `nn`'s tests compare to
the bit where they can, and t-mnist's tests, run against the branch, give the same
`tests/expected.txt`.
