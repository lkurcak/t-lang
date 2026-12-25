/**
 * @file Tree-sitter grammar for T, for syntax highlighting in editors.
 * @license MIT OR Apache-2.0
 *
 * The real parser is src/parser.rs; this follows it. It's more permissive in
 * places where that makes no difference to highlighting, like commas between
 * `match` arms.
 */

/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

const PREC = {
  // A block-like expression (`if`, `match`, a block) at the start of a
  // statement is the whole statement, as in Rust: `if c { a } else { b } - x`
  // is two statements.
  block_statement: 20,
  call: 15,
  field: 14,
  unary: 12,
  cast: 11,
  multiplicative: 10,
  additive: 9,
  // `&`, `|`, `^`, `<<` and `>>`. Mixing them with each other or with
  // arithmetic needs parentheses, which the compiler checks: any
  // precedence parses what it accepts the same.
  bitwise: 8,
  comparative: 7,
  and: 6,
  or: 5,
  range: 4,
  assign: 0,
  closure: -1,
};

/** `rule ("," rule)* ","?`, possibly empty. */
function commaSep(rule) {
  return optional(commaSep1(rule));
}

/** `rule ("," rule)* ","?` */
function commaSep1(rule) {
  return seq(rule, repeat(seq(',', rule)), optional(','));
}

module.exports = grammar({
  name: 't',

  extras: $ => [/\s/, $.line_comment, $.doc_comment, $.inner_doc_comment],

  word: $ => $.identifier,

  supertypes: $ => [$._expression, $._type, $._pattern],

  conflicts: $ => [
    // `if x {` could start a struct literal or the `if`'s block; the real
    // parser forbids struct literals there, here the struct reading loses.
    [$._expression, $._type_identifier],
    // `a::f` could be a path to a function or a type, and `x::` could go
    // on as `x::<i64>` (a function) or `x::V` (a variant): the tokens
    // after decide.
    [$._path, $._type_identifier],
    [$._path, $.generic_function],
    // In `#[derive(Eq where T: Eq, U: Show)]`, a name after a `,` could be
    // another bound or another trait: the `:` after it decides.
    [$.where_clause],
    // `ensures p, {` could go on to another predicate (a block) or end.
    [$.ensures_clause],
    // So could `invariant p, {`, a loop's body after it, and after `,` an
    // `invariant` could be a name or another clause.
    [$.invariant_clause],
    [$._path, $.projection_type],
    [$._path, $.variant_expression],
    [$._path, $.generic_function, $._type_identifier],
    [$._path, $.variant_pattern],
    [$.scoped_identifier, $._type_identifier],
  ],

  rules: {
    source_file: $ => seq(repeat($.inner_attribute_item), repeat(choice($._item, $.attribute_item))),

    _item: $ => choice(
      $.function_item,
      $.function_signature_item,
      $.struct_item,
      $.enum_item,
      $.type_item,
      $.const_item,
      $.static_item,
      $.trait_item,
      $.impl_item,
      $.mod_item,
      $.use_declaration,
    ),

    visibility_modifier: _ => choice('pub', 'export'),

    // `mod geometry { .. }`, or `mod geometry;` in a file of its own
    mod_item: $ => seq(
      optional($.visibility_modifier),
      'mod',
      field('name', $._name),
      choice(field('body', $.mod_body), ';'),
    ),

    mod_body: $ => seq(
      '{',
      repeat($.inner_attribute_item),
      repeat(choice($._item, $.attribute_item)),
      '}',
    ),

    // `use a::b;`, `pub use a::{b, c as d};`
    use_declaration: $ => seq(
      optional($.visibility_modifier),
      'use',
      field('argument', $._use_clause),
      ';',
    ),

    _use_clause: $ => choice($._path, $.use_as_clause, $.scoped_use_list),

    use_as_clause: $ => seq(field('path', $._path), 'as', field('alias', $._name)),

    scoped_use_list: $ => seq(field('path', $._path), '::', field('list', $.use_list)),

    use_list: $ => seq('{', commaSep($._use_clause), '}'),

    // A path to an item: `a::b::f`, `crate::a`, `super::f`, `self::f`.
    _path: $ => choice($._name, $.crate, $.super, $.self, $.scoped_identifier),

    scoped_identifier: $ => seq(field('path', $._path), '::', field('name', $._name)),

    // `a::Point`, `crate::shapes::Show`: a path to a type or trait.
    scoped_type_identifier: $ => seq(
      field('path', $._path),
      '::',
      field('name', $._type_identifier),
    ),

    _path_type: $ => choice($._type_identifier, $.scoped_type_identifier),

    crate: _ => 'crate',

    super: _ => 'super',

    // `//`, but not `///` followed by anything but another `/`: `////` is
    // a plain comment, as in Rust. Nor `//!`. They never match the same
    // line, so the longer match decides, with no precedence needed.
    line_comment: _ => token(seq('//', optional(choice(/[^/!\n].*/, /\/\/.*/)))),

    // `///` documents the item, field or variant after it. Here it's only
    // for highlighting, so it can go anywhere a comment can.
    doc_comment: _ => token(seq('///', optional(/[^/\n].*/))),

    // `//!` documents the module it starts. Also only for highlighting.
    inner_doc_comment: _ => token(seq('//!', /.*/)),

    // Items

    // `#![allow(dead_code)]` or `#![warn(unused_variables)]` at the top of
    // a module: of all of it.
    inner_attribute_item: $ => seq(
      '#',
      '!',
      '[',
      field('name', $._name),
      '(',
      commaSep($._name),
      ')',
      ']',
    ),

    // `#[allow(dead_code)]` before an item, field or variant,
    // `#[derive(Copy)]` before a struct or enum, `#[intrinsic]` before a
    // function of the core library's, `#[measure]` before a method, or
    // `#[test]` or `#[test(panics)]` before a function, `#[kernel]` before
    // one the GPU runs. As in Rust's
    // grammar, it's a sibling of what it's on rather than part of it.
    attribute_item: $ => seq(
      '#',
      '[',
      field('name', $._name),
      optional(seq(
        '(',
        commaSep(choice($._path, $.derive_with_bounds)),
        ')',
      )),
      ']',
    ),

    // `Discard where T: Discard` in a `#[derive(..)]`: what the derived
    // impl needs, written down.
    derive_with_bounds: $ => seq(field('trait', $._path_type), $.where_clause),

    // In a derive, or after a function's signature, where what's bounded
    // can be `Self` or a projection, `Self::Item`.
    where_clause: $ => seq(
      'where',
      $.where_predicate,
      repeat(seq(',', $.where_predicate)),
      optional(','),
    ),

    // `ensures self.len() == old(self.len()) + 1`: what a function
    // promises to leave behind its `&mut` parameters.
    ensures_clause: $ => seq(
      'ensures',
      $._expression,
      repeat(seq(',', $._expression)),
      optional(','),
    ),

    // `ends`, of a function that does, and `ends by n - i`, what's less in
    // each call that leads back to it, or each time round a loop.
    ends_clause: $ => seq('ends', optional($._ends_by)),

    _ends_by: $ => seq('by', $._expression, repeat(seq(',', $._expression))),

    where_predicate: $ => seq(
      field('left', $._type),
      field('bounds', $.trait_bounds),
    ),

    // `extern fn tick() { .. }`: one C can call, an export.
    function_item: $ => seq(
      optional($.visibility_modifier),
      optional('extern'),
      'fn',
      field('name', $._name),
      optional(field('type_parameters', $.type_parameters)),
      field('parameters', $.parameters),
      optional(seq('->', field('return_type', $._type))),
      optional(field('effects', $.function_effects)),
      optional($.ends_clause),
      optional($.where_clause),
      optional($.ensures_clause),
      field('body', $.block),
    ),

    // A method of a trait with no default, `fn show(&self);`, an
    // intrinsic, which the compiler provides, or an import, `extern fn
    // putchar(c: i32) -> i32;`, a C function.
    function_signature_item: $ => seq(
      optional($.visibility_modifier),
      optional('extern'),
      'fn',
      field('name', $._name),
      optional(field('type_parameters', $.type_parameters)),
      field('parameters', $.parameters),
      optional(seq('->', field('return_type', $._type))),
      optional(field('effects', $.function_effects)),
      optional($.ends_clause),
      optional($.where_clause),
      optional($.ensures_clause),
      ';',
    ),

    // `law fn next(&mut self) -> { r: .. | .. } ensures ..;` in a trait:
    // what a supertrait's method, or one of a trait its `where` names,
    // promises of every type implementing this one too.
    law_item: $ => seq(
      'law',
      'fn',
      field('name', $._name),
      optional(field('type_parameters', $.type_parameters)),
      field('parameters', $.parameters),
      optional(seq('->', field('return_type', $._type))),
      optional(field('effects', $.function_effects)),
      optional($.where_clause),
      optional($.ensures_clause),
      ';',
    ),

    // `trait Ord: Eq { .. }`, maybe `sealed`: only its package implements
    // it.
    trait_item: $ => seq(
      optional($.visibility_modifier),
      optional('sealed'),
      'trait',
      field('name', $._type_identifier),
      optional(field('bounds', $.trait_bounds)),
      field('body', $.declaration_list),
    ),

    // `impl<T: Show> Show for Option<T> { .. }` or `impl Point { .. }`,
    // maybe with a `where` clause before the body; `unsafe impl<T: Send>
    // Sync for Mutex<T> {}`, a promise.
    impl_item: $ => seq(
      optional('unsafe'),
      'impl',
      optional(field('type_parameters', $.type_parameters)),
      optional(seq(field('trait', $._path_type), 'for')),
      field('type', $._type),
      optional($.where_clause),
      field('body', $.declaration_list),
    ),

    declaration_list: $ => seq(
      '{',
      repeat(choice(
        $.function_item,
        $.function_signature_item,
        $.law_item,
        $.associated_type,
        $.associated_effect,
        $.attribute_item,
      )),
      '}',
    ),

    // `type Item: Discard;` in a trait, or `type Item = i64;` in an impl.
    associated_type: $ => seq(
      'type',
      field('name', $._type_identifier),
      optional(field('bounds', $.trait_bounds)),
      optional(seq('=', field('type', $._type))),
      ';',
    ),

    // `effect e;` in a trait, or `effect e = {I::e, f};` in an impl, where
    // an effect may hang on a bound: `{I::e, panic unless I: Bounded}`.
    associated_effect: $ => seq(
      'effect',
      field('name', $._name),
      optional(seq('=', field('effects', $.binding_effects))),
      ';',
    ),

    binding_effects: $ => choice(
      $._binding_effect,
      seq('{', commaSep($._binding_effect), '}'),
    ),

    _binding_effect: $ => choice($._effect, $.guarded_effect),

    // `with panic` or `with {alloc, e}`: what a call may do.
    effects: $ => seq('with', $.effect_set),

    // A function's own: each may say when it happens, `with panic if x > 3`.
    function_effects: $ => seq(
      'with',
      choice($._function_effect, seq('{', commaSep($._function_effect), '}')),
    ),

    _function_effect: $ => choice($._effect, $.conditional_effect, $.guarded_effect),

    // `panic unless T: Bounded`: an effect a call has only where the bound
    // isn't known to hold of its type arguments.
    guarded_effect: $ => seq(
      field('effect', $._effect),
      'unless',
      field('bound', $.where_predicate),
    ),

    // `panic if x > 3`: an effect a call has only when its condition holds
    // of the arguments.
    conditional_effect: $ => seq(
      field('effect', $._effect),
      'if',
      field('condition', $._expression),
      // Parsed, to be refused: an effect has one or the other.
      optional(seq('unless', field('bound', $.where_predicate))),
    ),

    effect_set: $ => choice($._effect, seq('{', commaSep($._effect), '}')),

    // `panic`, `alloc`, `unsafe`, an effect parameter, or an associated
    // effect.
    _effect: $ => choice(
      alias($._name, $.effect),
      alias('unsafe', $.effect),
      $.projection_type,
      $.qualified_type,
    ),

    // `: Show + 'a`
    trait_bounds: $ => seq(
      ':',
      $._bound,
      repeat(seq('+', $._bound)),
    ),

    _bound: $ => choice(
      $.lifetime,
      $._path_type,
      $.trait_with_associated,
      $.trait_with_signature,
    ),

    // `Fn(i64) -> i64`, `FnMut()` or `FnOnce(T)` in a bound.
    trait_with_signature: $ => prec.right(seq(
      field('trait', $._path_type),
      field('parameters', $.type_parameters_list),
      optional(seq('->', field('return_type', $._type))),
      optional(field('effects', $.effects)),
    )),

    // `Iter<Item = i64>` or `Iter<Item: Discard>` in a bound.
    trait_with_associated: $ => seq(
      field('trait', $._path_type),
      '<',
      commaSep1(choice($.associated_equality, $.associated_effect_bound, $.associated_bound)),
      '>',
    ),

    associated_equality: $ => seq(field('name', $._type_identifier), '=', field('type', $._type)),

    // `e = {alloc}`: what an associated effect may be at most; `e = panic`
    // reads as an `associated_equality`.
    associated_effect_bound: $ => seq(
      field('name', $._type_identifier),
      '=',
      field('effects', seq('{', commaSep($._effect), '}')),
    ),

    associated_bound: $ => seq(field('name', $._type_identifier), field('bounds', $.trait_bounds)),

    // `<'a, T: Show + 'a>` after the name of a function, struct or enum,
    // or after `impl`.
    type_parameters: $ => seq(
      '<',
      commaSep(choice(
        $.lifetime_parameter,
        $.constrained_type_parameter,
        $.effect_parameter,
        $.const_parameter,
      )),
      '>',
    ),

    // `effect e`: it stands for any effects, so it has no bounds.
    effect_parameter: $ => seq('effect', field('name', alias($._name, $.effect))),

    // `const N: usize`: it stands for a length.
    const_parameter: $ => seq(
      'const',
      field('name', $._name),
      ':',
      field('type', $._type),
    ),

    lifetime_parameter: $ => seq(
      field('name', $.lifetime),
      optional(field('bounds', $.lifetime_bounds)),
    ),

    // `T: Show`, or `unsized D: Show` for one that may stand for `str` or
    // a slice, so is only ever behind a reference.
    constrained_type_parameter: $ => seq(
      optional('unsized'),
      field('name', alias($._name, $.type_parameter)),
      optional(field('bounds', $.trait_bounds)),
    ),

    // `: 'a + 'b`
    lifetime_bounds: $ => seq(':', $.lifetime, repeat(seq('+', $.lifetime))),

    lifetime: _ => token(seq("'", /[a-zA-Z_][a-zA-Z0-9_]*/)),

    mutable_specifier: _ => 'mut',

    parameters: $ => seq('(', commaSep(choice($.self_parameter, $.parameter)), ')'),

    // A method's receiver: `self`, `mut self`, `&self`, `&'a mut self`.
    self_parameter: $ => seq(
      optional(seq('&', optional($.lifetime))),
      optional($.mutable_specifier),
      $.self,
    ),

    self: _ => 'self',

    parameter: $ => seq(
      optional($.mutable_specifier),
      field('pattern', $._name),
      ':',
      field('type', $._type),
    ),

    struct_item: $ => seq(
      optional($.visibility_modifier),
      'struct',
      field('name', $._type_identifier),
      optional(field('type_parameters', $.type_parameters)),
      field('body', $.field_declaration_list),
    ),

    field_declaration_list: $ => seq(
      '{',
      commaSep(seq(repeat($.attribute_item), $.field_declaration)),
      '}',
    ),

    field_declaration: $ => seq(
      optional($.visibility_modifier),
      field('name', $._field_identifier),
      ':',
      field('type', $._type),
    ),

    // `type Nodes<'a> = Arena<Expr<'a>>;`, a type alias.
    type_item: $ => seq(
      optional($.visibility_modifier),
      'type',
      field('name', $._type_identifier),
      optional(field('type_parameters', $.type_parameters)),
      '=',
      field('type', $._type),
      ';',
    ),

    // `const SIZE: usize = 4;`, a const item.
    const_item: $ => seq(
      optional($.visibility_modifier),
      'const',
      field('name', $._name),
      ':',
      field('type', $._type),
      '=',
      field('value', $._expression),
      ';',
    ),

    enum_item: $ => seq(
      optional($.visibility_modifier),
      'enum',
      field('name', $._type_identifier),
      optional(field('type_parameters', $.type_parameters)),
      field('body', $.enum_variant_list),
    ),

    enum_variant_list: $ => seq(
      '{',
      commaSep(seq(repeat($.attribute_item), $.enum_variant)),
      '}',
    ),

    enum_variant: $ => seq(
      field('name', $._name),
      optional(field('fields', $.ordered_field_declaration_list)),
    ),

    ordered_field_declaration_list: $ => seq('(', commaSep($._type), ')'),

    // Types

    _type: $ => choice(
      $._type_identifier,
      $.generic_type,
      $.unit_type,
      $.tuple_type,
      $.function_type,
      $.reference_type,
      $.slice_type,
      $.array_type,
      $.never_type,
      $.qualified_type,
      $.projection_type,
      $.impl_type,
      $.refinement_type,
    ),

    // `[T]`, a slice: only right after `&` or `&mut`, which the checker
    // says.
    slice_type: $ => seq('[', field('element', $._type), ']'),

    // `static COUNT: Atomic<u32> = Atomic::new(0);`, a static item.
    static_item: $ => seq(
      optional($.visibility_modifier),
      'static',
      field('name', $._name),
      ':',
      field('type', $._type),
      '=',
      field('value', $._expression),
      ';',
    ),

    // `[T; N]`, an array, whose length is a literal, a const parameter or a const.
    array_type: $ => seq(
      '[',
      field('element', $._type),
      ';',
      field('length', choice($.integer_literal, $._name, $.scoped_identifier)),
      ']',
    ),

    // `{ v: i64 | v > 0 }`: the values of a type a predicate holds of.
    // A struct's field's may hold only where a bound does: `{ n: usize |
    // n + iter.most() <= cap where I: BoundedIterator }`.
    refinement_type: $ => seq(
      '{',
      field('name', $._name),
      ':',
      field('type', $._type),
      '|',
      field('predicate', $._expression),
      optional(seq('where', field('bound', $.where_predicate))),
      '}',
    ),

    // `impl Fn(i64) -> i64 + Discard`, in a return type: an opaque type.
    impl_type: $ => prec.right(seq(
      'impl',
      $._trait_bound,
      repeat(seq('+', $._trait_bound)),
    )),

    _trait_bound: $ => choice(
      $._path_type,
      $.trait_with_associated,
      $.trait_with_signature,
    ),

    // `<T as Iter>::Item`
    qualified_type: $ => seq(
      '<',
      field('type', $._type),
      'as',
      field('trait', $._path_type),
      '>',
      '::',
      field('name', $._type_identifier),
    ),

    // `T::Item`, or a path to a type, `a::Point`, which looks the same.
    projection_type: $ => seq(
      field('type', choice(
        $._type_identifier,
        $.qualified_type,
        $.projection_type,
        $.crate,
        $.super,
        $.self,
      )),
      '::',
      field('name', $._type_identifier),
    ),

    // `&T`, `&'a mut T`
    reference_type: $ => seq(
      '&',
      optional($.lifetime),
      optional($.mutable_specifier),
      field('type', $._type),
    ),

    // `Option<i64>`
    generic_type: $ => seq(
      field('type', choice($._type_identifier, $.projection_type)),
      field('type_arguments', $.type_arguments),
    ),

    type_arguments: $ => seq('<', commaSep1(choice($.lifetime, $._type, $.integer_literal)), '>'),

    // `::<i64, bool>`: type arguments written out where a type can't go
    // straight after a name, since `<` would read as less-than.
    _turbofish: $ => seq('::', field('type_arguments', $.type_arguments)),

    unit_type: _ => seq('(', ')'),

    // `(i64, bool)`: a tuple, of two or more types.
    tuple_type: $ => seq('(', $._type, repeat1(seq(',', $._type)), optional(','), ')'),

    never_type: _ => '!',

    function_type: $ => prec.right(seq(
      'fn',
      field('parameters', $.type_parameters_list),
      optional(seq('->', field('return_type', $._type))),
      optional(field('effects', $.effects)),
    )),

    type_parameters_list: $ => seq('(', commaSep($._type), ')'),

    // Statements and blocks

    block: $ => seq(
      '{',
      repeat($._statement),
      optional(choice($._expression, $.by_call)),
      '}',
    ),

    // A `fn`, `struct`, `enum` or `type` in a block is local to it: an
    // item like any other.
    _statement: $ => choice(
      $.let_declaration,
      $.expression_statement,
      $._item,
      $.attribute_item,
    ),

    let_declaration: $ => seq(
      'let',
      field('pattern', $._pattern),
      optional(seq(':', field('type', $._type))),
      optional(seq('=', field('value', $._expression))),
      optional(seq('else', field('alternative', $.block))),
      ';',
    ),

    expression_statement: $ => choice(
      seq(choice($._expression, $.by_call), ';'),
      prec(PREC.block_statement, $._block_like),
    ),

    _block_like: $ => choice(
      $.if_expression,
      $.match_expression,
      $.while_expression,
      $.loop_expression,
      $.for_expression,
      $.block,
      $.unsafe_block,
    ),

    // `by f(x)`, a call made only for what it proves. `by` before anything
    // that a name can have after it, `by(x)` or `by - 1`, is a name.
    by_call: $ => prec(-1, seq('by', $._expression)),

    // `unsafe { .. }`, which keeps the obligations of what's in it.
    unsafe_block: $ => seq('unsafe', field('body', $.block)),

    // Expressions

    _expression: $ => choice(
      $.integer_literal,
      $.float_literal,
      $.char_literal,
      $.byte_literal,
      $.string_literal,
      $.byte_string_literal,
      $.c_string_literal,
      $.format_string,
      $.boolean_literal,
      $.unit_expression,
      $._name,
      $.self,
      $.generic_function,
      $.unary_expression,
      $.reference_expression,
      $.binary_expression,
      $.cast_expression,
      $.range_expression,
      $.assignment_expression,
      $.compound_assignment_expr,
      $.call_expression,
      $.method_call_expression,
      $.field_expression,
      $.index_expression,
      $.try_expression,
      $.parenthesized_expression,
      $.tuple_expression,
      $.struct_expression,
      $.variant_expression,
      $.array_expression,
      $.closure_expression,
      $.return_expression,
      $.break_expression,
      $.continue_expression,
      $._block_like,
    ),

    // `42`, `1_000`, `0xFF`, `0b1010`, `0o17`, or `255u8`, with a suffix
    // that says its type.
    integer_literal: _ => token(seq(
      choice(
        /[0-9][0-9_]*/,
        /0x[0-9a-fA-F_]+/,
        /0b[01_]+/,
        /0o[0-7_]+/,
      ),
      optional(/(i8|i16|i32|i64|isize|u8|u16|u32|u64|usize)/),
    )),

    // `2.5`, `1e-3`, `6.02e23`, `2.5f32` or `1f64`: digits with a
    // fraction, an exponent or both, or a float type's suffix. Not `1.`
    // or `.5`, so `1..2` is a range; after a `.`, a tuple's field is an
    // integer, as the lexer is told only what may come next.
    float_literal: _ => token(choice(
      seq(/[0-9][0-9_]*/, '.', /[0-9][0-9_]*/, optional(/e[+-]?[0-9][0-9_]*/), optional(/f32|f64/)),
      seq(/[0-9][0-9_]*/, /e[+-]?[0-9][0-9_]*/, optional(/f32|f64/)),
      seq(/[0-9][0-9_]*/, /f32|f64/),
    )),

    // `'a'`, `'\n'`, `'\x7F'`, `'\u{20AC}'`: one character; `\x` only
    // for ASCII. Longer than a lifetime, `'a`, so the lexer takes it where
    // both could start.
    char_literal: _ => token(seq(
      "'",
      choice(/[^'\\\n\r\t]/, /\\[nrt\\0'"]/, /\\x[0-7][0-9a-fA-F]/, /\\u\{[0-9a-fA-F]{1,6}\}/),
      "'",
    )),

    // `b'a'`, `b'\xFF'`: a byte, a `u8`.
    byte_literal: _ => token(seq(
      "b'",
      choice(/[ -&(-\[\]-~]/, /\\[nrt\\0'"]/, /\\x[0-9a-fA-F]{2}/),
      "'",
    )),

    // `"hi\n"`, a `&'static str`; escapes as in a character literal.
    string_literal: _ => token(seq(
      '"',
      repeat(choice(/[^"\\]/, /\\[nrt\\0'"]/, /\\x[0-7][0-9a-fA-F]/, /\\u\{[0-9a-fA-F]{1,6}\}/, /\\\r?\n[ \t\r\n]*/)),
      '"',
    )),

    // `f"x = {x}, p = {p.y:?}"`: a format string, a value that's
    // `Display`. Its text is a string literal's, with `{{` and `}}` for
    // braces; a hole holds an expression, with `:?` after it for
    // `Debug`, `:x` or `:08x` for hexadecimal, `:05` for zeros in front,
    // or a width, `:<8`, `:*^8?` or `:>w$x`.
    format_string: $ => seq(
      'f"',
      repeat(choice(
        alias(token.immediate(prec(1, /[^"\\{}]+/)), $.format_text),
        alias(token.immediate(choice(/\\[nrt\\0'"]/, /\\x[0-7][0-9a-fA-F]/, /\\u\{[0-9a-fA-F]{1,6}\}/, /\\\r?\n[ \t\r\n]*/)), $.escape_sequence),
        alias(token.immediate(choice('{{', '}}')), $.escape_sequence),
        $.format_hole,
      )),
      token.immediate('"'),
    ),

    // `{p.x}`, `{n + 1}`, `{f(x):?}`, `{n:08x}` or `{s:>8}` in a format
    // string: an expression, with `:?` after it for `Debug`, `:x` or
    // `:08x` for hexadecimal, `:05` for zeros in front, `:.3` for a
    // float's digits after its point, or a width, with a fill before its
    // side and `?`, `x` or `.3` after it.
    format_hole: $ => seq(
      token.immediate('{'),
      field('value', $._expression),
      optional(alias(
        token(prec(1, /:([^{}"\\]?[<^>]([1-9][0-9]*|[a-zA-Z_][a-zA-Z0-9_]*\$)(\?|x|\.[0-9]+)?|\?|x|0[0-9]+x?|\.[0-9]+)/)),
        $.format_spec,
      )),
      '}',
    ),

    // `b"hi\xFF"`, a `&'static [u8]`: ASCII and `\x` escapes.
    byte_string_literal: _ => token(seq(
      'b"',
      repeat(choice(/[\x00-!#-\[\]-\x7F]/, /\\[nrt\\0'"]/, /\\x[0-9a-fA-F]{2}/, /\\\r?\n[ \t\r\n]*/)),
      '"',
    )),

    // `c"vadd"`, a `core::ffi::CStr<'static>`: a string literal's text, with
    // no 0 in it, which C's string ends at.
    c_string_literal: _ => token(seq(
      'c"',
      repeat(choice(/[^"\\\x00]/, /\\[nrt\\'"]/, /\\x[0-7][0-9a-fA-F]/, /\\u\{[0-9a-fA-F]{1,6}\}/, /\\\r?\n[ \t\r\n]*/)),
      '"',
    )),

    boolean_literal: _ => choice('true', 'false'),

    unit_expression: _ => seq('(', ')'),

    parenthesized_expression: $ => seq('(', $._expression, ')'),

    // `(a, b)`: a tuple, of two or more values.
    tuple_expression: $ => seq(
      '(',
      $._expression,
      repeat1(seq(',', $._expression)),
      optional(','),
      ')',
    ),

    unary_expression: $ => prec(PREC.unary, seq(
      field('operator', choice('-', '!', '*')),
      field('operand', $._expression),
    )),

    // `&x`, `&mut x`
    reference_expression: $ => prec(PREC.unary, seq(
      '&',
      optional($.mutable_specifier),
      field('value', $._expression),
    )),

    assignment_expression: $ => prec.right(PREC.assign, seq(
      field('left', $._expression),
      '=',
      field('right', $._expression),
    )),

    compound_assignment_expr: $ => prec.right(PREC.assign, seq(
      field('left', $._expression),
      field('operator', choice('+=', '-=', '*=', '/=', '%=', '&=', '|=', '^=', '<<=', '>>=')),
      field('right', $._expression),
    )),

    binary_expression: $ => {
      const table = [
        [PREC.or, '||'],
        [PREC.and, '&&'],
        [PREC.comparative, choice('==', '!=', '<', '<=', '>', '>=')],
        [PREC.bitwise, choice('&', '|', '^', '<<', '>>')],
        [PREC.additive, choice('+', '-')],
        [PREC.multiplicative, choice('*', '/', '%')],
      ];
      return choice(...table.map(([precedence, operator]) => prec.left(precedence, seq(
        field('left', $._expression),
        // @ts-ignore
        field('operator', operator),
        field('right', $._expression),
      ))));
    },

    // `x as u8`: the same integer, as another integer type. Only a name
    // can follow `as` here, as only an integer type or a type parameter
    // can be right there: any other type would make `x as T < y` and
    // others ambiguous.
    cast_expression: $ => prec.left(PREC.cast, seq(
      field('value', $._expression),
      'as',
      field('type', $._type_identifier),
    )),

    call_expression: $ => prec(PREC.call, seq(
      field('function', $._expression),
      field('arguments', $.arguments),
    )),

    arguments: $ => seq('(', commaSep($._expression), ')'),

    // `v.push(1)`, `x.m::<i64>()`
    method_call_expression: $ => prec(PREC.call, seq(
      field('receiver', $._expression),
      '.',
      field('method', $._name),
      optional($._turbofish),
      field('arguments', $.arguments),
    )),

    // `p.x`, or `t.0`, a tuple's field by its index.
    field_expression: $ => prec(PREC.field, seq(
      field('value', $._expression),
      '.',
      field('field', choice($._field_identifier, alias($.integer_literal, $.field_identifier))),
    )),

    // `s[i]`: binds as tightly as a call
    // `[a, b, c]`, or `[v; n]`: `n` copies of `v`.
    array_expression: $ => seq(
      '[',
      optional(choice(
        seq(field('value', $._expression), ';', field('length', $._expression)),
        commaSep1($._expression),
      )),
      ']',
    ),

    index_expression: $ => prec(PREC.call, seq(
      field('value', $._expression),
      '[',
      field('index', $._expression),
      ']',
    )),

    // `f(x)?`: binds as tightly as a call
    try_expression: $ => prec(PREC.call, seq(
      field('value', $._expression),
      '?',
    )),

    // `id::<i64>`
    generic_function: $ => seq(
      field('function', choice($._name, $.scoped_identifier)),
      $._turbofish,
    ),

    struct_expression: $ => prec.dynamic(-1, seq(
      field('name', $._path_type),
      optional($._turbofish),
      field('body', $.field_initializer_list),
    )),

    field_initializer_list: $ => seq(
      '{',
      commaSep(choice($.field_initializer, $.shorthand_field_initializer)),
      '}',
    ),

    field_initializer: $ => seq(
      field('field', $._field_identifier),
      ':',
      field('value', $._expression),
    ),

    shorthand_field_initializer: $ => $._name,

    // `Shape::Rect(2, 3)` or `Shape::Empty`, or a path to a method,
    // `Point::new(1, 2)` or `Show::show`, which look the same.
    variant_expression: $ => prec.right(seq(
      field('type', choice($._path_type, $.crate, $.super, $.self)),
      optional($._turbofish),
      '::',
      field('variant', $._name),
      optional(field('arguments', $.arguments)),
    )),

    closure_expression: $ => prec(PREC.closure, seq(
      optional('move'),
      field('parameters', $.closure_parameters),
      choice(
        seq('->', field('return_type', $._type), field('body', $.block)),
        field('body', $._expression),
      ),
    )),

    closure_parameters: $ => choice(
      '||',
      seq('|', commaSep($.closure_parameter), '|'),
    ),

    // `x`, `mut x`, or a pattern that always matches, `(a, b)`, `&(a, b)`.
    closure_parameter: $ => seq(
      choice(
        seq(optional($.mutable_specifier), field('pattern', $._name)),
        field('pattern', choice(
          $.tuple_pattern,
          $.struct_pattern,
          $.array_pattern,
          $.variant_pattern,
          $.reference_pattern,
        )),
      ),
      optional(seq(':', field('type', $._type))),
    ),

    if_expression: $ => prec.right(seq(
      'if',
      field('condition', $._condition),
      field('consequence', $.block),
      optional(field('alternative', $.else_clause)),
    )),

    else_clause: $ => seq('else', choice($.block, $.if_expression)),

    // `let pat = e`, what an `if let` or `while let` matches. Its value
    // binds more tightly than `&&`, which joins it to the next condition.
    let_condition: $ => seq(
      'let',
      field('pattern', $._pattern),
      '=',
      field('value', prec.left(PREC.and, $._expression)),
    ),

    // What an `if` or a `while` tests: an expression, a `let`, or a chain of
    // them joined by `&&`, `let Some(x) = a && x > 3`.
    _condition: $ => choice(
      $._expression,
      $.let_condition,
      alias($._let_chain, $.let_chain),
    ),

    _let_chain: $ => prec.left(PREC.and, choice(
      seq($._let_chain, '&&', $.let_condition),
      seq($._let_chain, '&&', $._expression),
      seq($.let_condition, '&&', $._expression),
      seq($.let_condition, '&&', $.let_condition),
      seq($._expression, '&&', $.let_condition),
    )),

    while_expression: $ => seq(
      optional(seq(field('label', $.lifetime), ':')),
      'while',
      field('condition', $._condition),
      repeat($.invariant_clause),
      optional(alias($.loop_ends_clause, $.ends_clause)),
      field('body', $.block),
    ),

    // `invariant lo <= hi`, between a loop's head and its body: what holds
    // each time round.
    // A clause may be said only where a bound holds: `invariant n +
    // it.most() <= cap where I: BoundedIterator`. A loop may have several,
    // each after an `invariant` of its own or a comma, and a comma may end
    // them: `invariant i <= n, n <= cap`.
    invariant_clause: $ => seq(
      'invariant',
      $._invariant_predicate,
      repeat(seq(',', $._invariant_predicate)),
      optional(','),
    ),

    loop_ends_clause: $ => seq('ends', $._ends_by),

    _invariant_predicate: $ => seq(
      field('predicate', $._expression),
      optional(seq('where', field('bound', $.where_predicate))),
    ),

    // `for x in 0..n { .. }`, maybe with a label, and maybe naming the
    // iterator for its invariant and body: `for x in it: l.iter() { .. }`.
    for_expression: $ => seq(
      optional(seq(field('label', $.lifetime), ':')),
      'for',
      field('pattern', $._pattern),
      'in',
      optional(seq(field('iterator', $._name), ':')),
      field('value', $._expression),
      repeat($.invariant_clause),
      optional(alias($.loop_ends_clause, $.ends_clause)),
      field('body', $.block),
    ),

    // `a..b` or `a..=b`, which doesn't chain.
    range_expression: $ => prec.left(PREC.range, seq(
      field('start', $._expression),
      choice('..', '..='),
      field('end', $._expression),
    )),

    // `'a: loop { .. }`, with a label for `break 'a` to name.
    loop_expression: $ => seq(
      optional(seq(field('label', $.lifetime), ':')),
      'loop',
      repeat($.invariant_clause),
      optional(alias($.loop_ends_clause, $.ends_clause)),
      field('body', $.block),
    ),

    // What follows a `return` or `break` runs as far right as it can.
    return_expression: $ => choice(
      prec.left(seq('return', $._expression)),
      prec(-1, 'return'),
    ),

    break_expression: $ => choice(
      prec.left(seq('break', optional(field('label', $.lifetime)), $._expression)),
      prec(-1, seq('break', optional(field('label', $.lifetime)))),
    ),

    continue_expression: $ => seq('continue', optional(field('label', $.lifetime))),

    match_expression: $ => seq(
      'match',
      field('value', $._expression),
      field('body', $.match_block),
    ),

    match_block: $ => seq('{', repeat($.match_arm), '}'),

    match_arm: $ => prec.right(seq(
      field('pattern', $._pattern),
      optional(field('guard', $.match_guard)),
      '=>',
      field('value', $._expression),
      optional(','),
    )),

    // `if c`, after an arm's pattern: a condition, or a chain of them, as
    // an `if` has.
    match_guard: $ => seq('if', field('condition', $._condition)),

    // Patterns

    _pattern: $ => choice(
      $.wildcard_pattern,
      $._name,
      $.mut_pattern,
      $.integer_pattern,
      $.range_pattern,
      $.boolean_literal,
      $.string_literal,
      $.unit_pattern,
      $.tuple_pattern,
      $.variant_pattern,
      $.struct_pattern,
      $.array_pattern,
      $.or_pattern,
      $.reference_pattern,
      $.parenthesized_pattern,
    ),

    wildcard_pattern: _ => '_',

    // `&p` or `&mut p`, of a reference in the value's type; `&&p` is two.
    reference_pattern: $ => prec(PREC.unary, seq(
      choice('&', '&&'),
      optional($.mutable_specifier),
      $._pattern,
    )),

    // `mut x`. After a `&`, the `mut` is the reference's: `&mut x`.
    mut_pattern: $ => prec(-1, seq($.mutable_specifier, $._name)),

    integer_pattern: $ => choice(
      seq(optional('-'), $.integer_literal),
      $.char_literal,
      $.byte_literal,
    ),

    range_pattern: $ => prec.right(choice(
      seq($.integer_pattern, '..', optional($.integer_pattern)),
      seq($.integer_pattern, '..=', $.integer_pattern),
      seq(choice('..', '..='), $.integer_pattern),
    )),

    unit_pattern: _ => seq('(', ')'),

    // `(p)`, which only groups: `&(mut x)`, `(a | b)`.
    parenthesized_pattern: $ => seq('(', $._pattern, ')'),

    // `(a, b)`: a tuple's values, two or more; `(..)`, any tuple's.
    tuple_pattern: $ => choice(
      seq('(', $._element, repeat1(seq(',', $._element)), optional(','), ')'),
      seq('(', $.rest_pattern, ')'),
    ),

    // One of a tuple's, a variant's or an array's values: a pattern, or
    // `..`, for the values the others don't name.
    _element: $ => choice($._pattern, $.rest_pattern),

    rest_pattern: _ => '..',

    // `Shape::Dot(p)`, or `Dot(p)` by itself: a name that starts with an
    // uppercase letter is a path in a pattern, never a variable, so a bare
    // `None` is an `identifier` the queries color as a constructor.
    variant_pattern: $ => choice(
      seq(
        field('type', choice($._path_type, $.crate, $.super, $.self)),
        optional($._turbofish),
        '::',
        field('variant', $._name),
        optional(seq('(', commaSep($._element), ')')),
      ),
      seq(field('variant', $._name), '(', commaSep($._element), ')'),
    ),

    // An array's or a slice's: a slice's `..` can have a name, `[first,
    // rest @ ..]`.
    array_pattern: $ => seq(
      '[',
      commaSep(choice($._element, $.named_rest_pattern)),
      ']',
    ),

    named_rest_pattern: $ => seq(
      optional($.mutable_specifier),
      field('name', $._name),
      '@',
      $.rest_pattern,
    ),

    struct_pattern: $ => seq(
      field('type', $._path_type),
      optional($._turbofish),
      '{',
      repeat(seq($.field_pattern, ',')),
      optional(choice($.field_pattern, $.remaining_field_pattern)),
      '}',
    ),

    // `x`, `mut x` (short for `x: mut x`) or `x: pattern`.
    field_pattern: $ => choice(
      field('name', $._name),
      seq($.mutable_specifier, field('name', $._name)),
      seq(field('name', $._field_identifier), ':', field('pattern', $._pattern)),
    ),

    remaining_field_pattern: _ => '..',

    or_pattern: $ => prec.left(seq($._pattern, '|', $._pattern)),

    // Names

    identifier: _ => /[a-zA-Z_][a-zA-Z0-9_]*/,

    // A name, which can be one of T's own keywords, the ones Rust doesn't
    // have: each is a name wherever a name can be, and a keyword only where
    // a rule asks for it (docs/125-keywords-as-names.md). Where a rule asks
    // for one, the lexer makes it the keyword's token, so a name that's one
    // is that token too.
    _name: $ => choice(
      $.identifier,
      ...['with', 'ensures', 'invariant', 'ends', 'by', 'law', 'effect', 'sealed', 'unsized', 'export', 'unless']
        .map(word => alias(word, $.identifier)),
    ),

    _type_identifier: $ => alias($._name, $.type_identifier),

    _field_identifier: $ => alias($._name, $.field_identifier),
  },
});
