; Syntax highlighting for T, shared by Helix and Neovim.
;
; The two editors disagree on which of two overlapping captures wins (Helix
; takes the first, Neovim the last), so no node is captured twice here. Plain
; variables aren't captured at all, and show in the default color.
;
; Names a highlighter doesn't know fall back to the part before the last dot,
; so `@constant.numeric` (Helix's name) is `@constant` in Neovim.

(line_comment) @comment
(doc_comment) @comment.documentation
(inner_doc_comment) @comment.documentation

; Literals

(integer_literal) @constant.numeric
(float_literal) @constant.numeric.float
(byte_literal) @constant.numeric
(char_literal) @constant.character
(string_literal) @string
(byte_string_literal) @string
(c_string_literal) @string
(format_string "f\"" @string)
(format_string "\"" @string)
(format_text) @string
(escape_sequence) @constant.character.escape
(format_spec) @punctuation.special
(boolean_literal) @constant.builtin.boolean
(unit_expression) @constant.builtin
(unit_pattern) @constant.builtin

; Types

((type_identifier) @type.builtin
  (#match? @type.builtin "^([iu](8|16|32|64|size)|bool)$"))
((type_identifier) @type
  (#not-match? @type "^([iu](8|16|32|64|size)|bool)$"))
(unit_type) @type.builtin
(never_type) @type.builtin
(type_parameter) @type.parameter
(lifetime) @label

; Functions

(function_item name: (identifier) @function)
(const_item name: (identifier) @constant)
(static_item name: (identifier) @constant)
(function_signature_item name: (identifier) @function)
(law_item name: (identifier) @function)
(method_call_expression method: (identifier) @function.method)
(self) @variable.builtin

((call_expression function: (identifier) @function.builtin)
  (#match? @function.builtin "^(replace|swap)$"))
((call_expression function: (identifier) @function)
  (#not-match? @function "^(replace|swap|[A-Z].*)$"))

(generic_function function: (identifier) @function)

(parameter pattern: (identifier) @variable.parameter)
(closure_parameter pattern: (identifier) @variable.parameter)

; Structs and enums

; The `x` of a shorthand `P { x }` is a field and a variable at once, and
; is left as a variable, as `t lsp` takes it for hover and rename.
(field_identifier) @variable.other.member

(enum_variant name: (identifier) @constructor)
(variant_expression variant: (identifier) @constructor)
(variant_pattern variant: (identifier) @constructor)

; A name that starts with an uppercase letter, by itself: a variant, as
; `None` or `Some(x)`, or a const. In a pattern it's never a variable.
((_expression/identifier) @constructor
  (#match? @constructor "^[A-Z]"))
((_pattern/identifier) @constructor
  (#match? @constructor "^[A-Z]"))

; Modules

(mod_item name: (identifier) @module)
(scoped_identifier path: (identifier) @module)
(scoped_type_identifier path: (identifier) @module)
(crate) @module.builtin
(super) @module.builtin

; Attributes

(attribute_item) @attribute
(inner_attribute_item) @attribute

; Keywords

"fn" @keyword.function
["trait" "sealed" "impl" "for" "mod" "use" "where" "ensures" "invariant" "ends" "by" "unless" "law" "with" "effect" "unsized" "const" "static" "extern" "unsafe"] @keyword
(effect) @type.builtin
(visibility_modifier) @keyword.storage.modifier
"let" @keyword
["struct" "enum" "type"] @keyword.type
"as" @keyword.operator
["if" "else" "match"] @keyword.conditional
["while" "loop" "in" "break" "continue"] @keyword.repeat
"return" @keyword.return
"move" @keyword.storage.modifier
(mutable_specifier) @keyword.storage.modifier

; Operators and punctuation

[
  "+" "-" "*" "/" "%"
  "==" "!=" "<" "<=" ">" ">="
  "&&" "!" "&"
  "^" "<<" ">>"
  "=" "+=" "-=" "*=" "/=" "%=" "&=" "|=" "^=" "<<=" ">>="
  "->" "=>" ".." "..=" "@"
] @operator

(try_expression "?" @operator)

(binary_expression "||" @operator)
(binary_expression "|" @operator)
(closure_parameters "|" @punctuation.bracket)
(closure_parameters "||" @punctuation.bracket)
(or_pattern "|" @operator)

(wildcard_pattern) @variable.builtin
(remaining_field_pattern) @variable.builtin
(rest_pattern) @variable.builtin

["(" ")" "[" "]" "{" "}"] @punctuation.bracket
["," ";" ":" "::" "."] @punctuation.delimiter
(refinement_type name: (identifier) @variable.parameter)
