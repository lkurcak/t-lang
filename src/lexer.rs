//! Turns source text into a flat list of tokens.

use crate::ast::{FmtAlign, FmtKind, FmtPad, FmtSpec, FmtWidth};
use crate::error::{Edit, Error, Fix, Span};
use crate::types::{FloatTy, IntTy};

/// The keywords T has and Rust doesn't, which are ordinary words a program
/// wants as names (`fn with(..)`, `let sealed = ..`). Each is a name
/// wherever a name can be, and lexed as one: the parser reads it as the
/// keyword only where it looks for that word, where no name can be, or the
/// token after it says which it is (docs/125-keywords-as-names.md). Rust's
/// keywords, `type` or `match`, are reserved, as a Rust programmer expects.
pub const WORDS: [&str; 11] = [
    "by",
    "ends",
    "ensures",
    "invariant",
    "law",
    "with",
    "effect",
    "sealed",
    "unsized",
    "export",
    "unless",
];

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    /// An integer literal: its value, and the type its suffix says, as
    /// in `255u8`, if it has one.
    Int(u64, Option<IntTy>),
    /// A floating-point literal, `2.5e-3`: as written, without its `_`s
    /// or suffix, and the type its suffix says, as in `2.5f32`, if it has
    /// one (see docs/101-floats.md).
    Float(String, Option<FloatTy>),
    /// `b'a'`: a byte literal, a `u8`.
    Byte(u8),
    /// `'a'`: a character literal.
    Char(char),
    /// `"hi"`: a string literal, its escapes worked out.
    Str(String),
    /// `b"hi"`: a byte string literal, its escapes worked out.
    ByteStr(Vec<u8>),
    /// `c"hi"`: a C string literal, its escapes worked out, without the 0
    /// that ends it, which it never holds itself.
    CStr(String),
    /// `f"x = {x}"`: a format string, its text's escapes worked out, and
    /// its holes read.
    FStr(Vec<FPiece>),
    /// A name, or one of `WORDS`, which the parser reads as a keyword only
    /// where it looks for it.
    Ident(String),
    // keywords, Rust's: reserved everywhere
    Fn,
    Let,
    If,
    Else,
    True,
    False,
    Struct,
    Enum,
    Trait,
    Impl,
    For,
    In,
    Match,
    Mut,
    Move,
    While,
    Loop,
    Unsafe,
    Return,
    Break,
    Continue,
    Type,
    As,
    Pub,
    Mod,
    Use,
    Crate,
    Super,
    Where,
    Const,
    Static,
    Extern,
    /// `'a`: a lifetime, with its `'`.
    Lifetime(String),
    // punctuation
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Hash,
    /// `?`, after an expression: return early (step 15).
    Question,
    /// `@`, which names a pattern's `..`: `[first, rest @ ..]` (step 143).
    At,
    Comma,
    Colon,
    ColonColon,
    Semi,
    Dot,
    DotDot,
    DotDotEq,
    Arrow,
    FatArrow,
    // operators
    Eq,
    /// `+=`, `-=` and the others: an operator and `=`, assigning.
    OpEq(OpEq),
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    Amp,
    AndAnd,
    OrOr,
    Pipe,
    Caret,
    /// `<<`. There's no `>>` token: a type's arguments may end with two
    /// `>`s, as in `Option<Option<u8>>`, so the parser takes two `>`s
    /// with nothing between them as a shift.
    Shl,
    /// A `///` doc comment line: the text after the `///`. The parser sets
    /// these aside, and attaches them to what comes after.
    Doc(String),
    /// A `//!` doc comment line, documenting the module it starts: the
    /// text after the `//!`.
    InnerDoc(String),
    Eof,
}

impl Tok {
    /// The word it is, if it's a keyword: `type`, `match`.
    pub fn keyword(&self) -> Option<String> {
        match self {
            Tok::Ident(_) | Tok::Lifetime(_) | Tok::True | Tok::False => None,
            _ => {
                let d = self.describe();
                let w = d.strip_prefix('`')?.strip_suffix('`')?;
                w.bytes()
                    .all(|b| b.is_ascii_lowercase())
                    .then(|| w.to_string())
            }
        }
    }

    /// How the token is shown in error messages.
    pub fn describe(&self) -> String {
        let s = match self {
            Tok::Int(n, None) => return format!("`{n}`"),
            Tok::Int(n, Some(t)) => return format!("`{n}{}`", t.name()),
            Tok::Float(x, None) => return format!("`{x}`"),
            Tok::Float(x, Some(t)) => return format!("`{x}{}`", t.name()),
            Tok::Byte(b) => return format!("`{}`", byte_literal(*b)),
            Tok::Char(c) => return format!("`{}`", char_literal(*c)),
            Tok::Str(_) => return "a string literal".to_string(),
            Tok::FStr(_) => return "a format string".to_string(),
            Tok::ByteStr(_) => return "a byte string literal".to_string(),
            Tok::CStr(_) => return "a C string literal".to_string(),
            Tok::Ident(name) => return format!("`{name}`"),
            Tok::Doc(_) | Tok::InnerDoc(_) => return "a doc comment".to_string(),
            Tok::Lifetime(name) => return format!("`{name}`"),
            Tok::OpEq(op) => return format!("`{}=`", op.symbol()),
            Tok::Eof => return "end of file".to_string(),
            Tok::Fn => "fn",
            Tok::Let => "let",
            Tok::If => "if",
            Tok::Else => "else",
            Tok::True => "true",
            Tok::False => "false",
            Tok::Struct => "struct",
            Tok::Enum => "enum",
            Tok::Trait => "trait",
            Tok::Impl => "impl",
            Tok::For => "for",
            Tok::In => "in",
            Tok::Match => "match",
            Tok::Mut => "mut",
            Tok::Move => "move",
            Tok::While => "while",
            Tok::Loop => "loop",
            Tok::Unsafe => "unsafe",
            Tok::Return => "return",
            Tok::Break => "break",
            Tok::Continue => "continue",
            Tok::Type => "type",
            Tok::As => "as",
            Tok::Pub => "pub",
            Tok::Mod => "mod",
            Tok::Use => "use",
            Tok::Crate => "crate",
            Tok::Super => "super",
            Tok::Where => "where",
            Tok::Const => "const",
            Tok::Static => "static",
            Tok::Extern => "extern",
            Tok::LParen => "(",
            Tok::RParen => ")",
            Tok::LBrace => "{",
            Tok::RBrace => "}",
            Tok::LBracket => "[",
            Tok::RBracket => "]",
            Tok::Hash => "#",
            Tok::Question => "?",
            Tok::At => "@",
            Tok::Comma => ",",
            Tok::Colon => ":",
            Tok::ColonColon => "::",
            Tok::Semi => ";",
            Tok::Dot => ".",
            Tok::DotDot => "..",
            Tok::DotDotEq => "..=",
            Tok::Arrow => "->",
            Tok::FatArrow => "=>",
            Tok::Eq => "=",
            Tok::EqEq => "==",
            Tok::NotEq => "!=",
            Tok::Lt => "<",
            Tok::Le => "<=",
            Tok::Gt => ">",
            Tok::Ge => ">=",
            Tok::Plus => "+",
            Tok::Minus => "-",
            Tok::Star => "*",
            Tok::Slash => "/",
            Tok::Percent => "%",
            Tok::Bang => "!",
            Tok::Amp => "&",
            Tok::AndAnd => "&&",
            Tok::OrOr => "||",
            Tok::Pipe => "|",
            Tok::Caret => "^",
            Tok::Shl => "<<",
        };
        format!("`{s}`")
    }
}

/// The operator of a compound assignment like `+=`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpEq {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    Xor,
    Shl,
    Shr,
}

impl OpEq {
    pub fn symbol(self) -> &'static str {
        match self {
            OpEq::Add => "+",
            OpEq::Sub => "-",
            OpEq::Mul => "*",
            OpEq::Div => "/",
            OpEq::Rem => "%",
            OpEq::And => "&",
            OpEq::Or => "|",
            OpEq::Xor => "^",
            OpEq::Shl => "<<",
            OpEq::Shr => ">>",
        }
    }
}

/// A piece of a format string, `f".."`: text, or a hole.
#[derive(Debug, Clone, PartialEq)]
pub enum FPiece {
    /// Text, its escapes and `{{`/`}}` worked out.
    Text(String),
    /// `{e}`, `{e:?}`, `{e:x}`, `{e:>8}` ..: the tokens of expression `e`,
    /// ending with an `Eof` where it ends; how it's written; where the
    /// name of its width's variable is, for `{e:>w$}`; and its span, the
    /// braces included.
    Hole(Vec<Token>, crate::ast::FmtSpec, Option<Span>, Span),
}

/// The format string starting with the `f` at `at`: its pieces, and where
/// it ends, after the closing quote (lemma F1 of docs/43.1-formatting.md).
/// Its text is a string literal's, with `{{` and `}}` for braces; a hole
/// is an expression, and `:?` after it for `Debug` (docs/44-runs-and-holes.md).
fn fstring(src: &str, at: usize) -> Result<(Vec<FPiece>, usize), Error> {
    let bytes = src.as_bytes();
    let mut pieces = Vec::new();
    let mut text = Vec::new();
    let mut i = at + 2;
    let flush = |text: &mut Vec<u8>, pieces: &mut Vec<FPiece>| {
        if !text.is_empty() {
            let t = String::from_utf8(std::mem::take(text)).expect("UTF-8");
            pieces.push(FPiece::Text(t));
        }
    };
    loop {
        let Some(c) = src[i..].chars().next() else {
            return Err(Error::syntax(
                Span::new(at, at + 2),
                "this format string never ends",
            ));
        };
        match c {
            '"' => {
                i += 1;
                break;
            }
            '\\' => i = escape(src, i, Quote::Str, &mut text)?,
            '{' if bytes.get(i + 1) == Some(&b'{') => {
                text.push(b'{');
                i += 2;
            }
            '}' if bytes.get(i + 1) == Some(&b'}') => {
                text.push(b'}');
                i += 2;
            }
            '}' => {
                return Err(Error::syntax(
                    Span::new(i, i + 1),
                    "a `}` in a format string closes a hole; write `}}` for the character",
                ));
            }
            '{' => {
                flush(&mut text, &mut pieces);
                let (hole, end) = fstring_hole(src, i)?;
                pieces.push(hole);
                i = end;
            }
            c => {
                let mut buf = [0; 4];
                text.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                i += c.len_utf8();
            }
        }
    }
    flush(&mut text, &mut pieces);
    Ok((pieces, i))
}

/// The hole of a format string starting with the `{` at `at`, and where
/// it ends, after its `}`. Its expression ends at the first `}` or `:`
/// not in brackets, braces or parentheses of its own, but for a `::`; a
/// `:` starts what it says of how it's written, which is only `?` yet. It
/// can't hold a `"`, which would end the format string where it's read
/// by anything that doesn't know holes, nor a comment.
fn fstring_hole(src: &str, at: usize) -> Result<(FPiece, usize), Error> {
    let bytes = src.as_bytes();
    let mut i = at + 1;
    let mut depth = 0usize;
    let never_closed = || {
        Error::syntax(
            Span::new(at, at + 1),
            "this hole is never closed; write `{{` for the character",
        )
    };
    let end = loop {
        let Some(c) = src[i..].chars().next() else {
            return Err(never_closed());
        };
        match c {
            // A `"` that ends the format string, rather than starting a
            // string in the hole: no `}` follows it on the line.
            '"' if depth == 0 && !src[i + 1..].split('\n').next().unwrap_or("").contains('}') => {
                return Err(never_closed());
            }
            '"' => {
                return Err(Error::syntax(
                    Span::new(i, i + 1),
                    "a hole in a format string can't hold a `\"`; work out what needs one in \
                     a `let` first",
                ));
            }
            '/' if bytes.get(i + 1) == Some(&b'/') => {
                return Err(Error::syntax(
                    Span::new(i, i + 2),
                    "a hole in a format string can't hold a comment",
                ));
            }
            '\'' if is_char_literal(src, i) => {
                let (_, end) = quoted(src, i, Quote::Char)?;
                i = end;
                continue;
            }
            '(' | '[' | '{' => depth += 1,
            ')' | ']' if depth > 0 => depth -= 1,
            '}' if depth > 0 => depth -= 1,
            '}' => break i,
            ':' if bytes.get(i + 1) == Some(&b':') => i += 1,
            ':' if depth == 0 => break i,
            _ => {}
        }
        i += c.len_utf8();
    };
    if src[at + 1..end].trim().is_empty() {
        return Err(Error::syntax(
            Span::new(at, end + 1),
            "a hole in a format string says what goes in it, as in `{x}`",
        ));
    }
    let (mut toks, comments) = lex_between(src, at + 1, end)?;
    debug_assert!(comments.is_empty(), "a hole has no comments");
    if toks
        .iter()
        .any(|t| matches!(t.tok, Tok::Doc(_) | Tok::InnerDoc(_)))
    {
        return Err(Error::syntax(
            Span::new(at + 1, end),
            "a hole in a format string can't hold a comment",
        ));
    }
    if let Some(eof) = toks.last_mut() {
        eof.span = Span::new(end, end);
    }
    let mut i = end;
    let (spec, width_at) = match bytes.get(i) {
        Some(b':') => {
            let stop = src[i..].find(['}', '"']).map_or(i + 1, |n| i + n);
            let named = src[at + 1..end].trim();
            let Some(spec) =
                spec(src, i + 1, stop, named)?.filter(|_| bytes.get(stop) == Some(&b'}'))
            else {
                return Err(Error::syntax(
                    Span::new(i, stop),
                    "a hole in a format string can say `:?`, for `Debug`, `:x` or `:08x`, for \
                     hexadecimal, at least 8 digits, `:05`, for decimal, at least 5 characters, \
                     `:.3`, for a float with 3 digits after its point, and `:<8`, `:^8` or `:>8` \
                     for a width, with a fill before the side and `?`, `x` or `.3` after, as in \
                     `:*>8x`, and nothing else",
                ));
            };
            i = stop;
            spec
        }
        _ => (FmtSpec::DISPLAY, None),
    };
    match bytes.get(i) {
        Some(b'}') => Ok((
            FPiece::Hole(toks, spec, width_at, Span::new(at, i + 1)),
            i + 1,
        )),
        _ => Err(never_closed()),
    }
}

/// The spec of a hole of a format string, written from `from` to `stop`
/// after its `:`, in a hole that holds `named`: `[[fill] side width]
/// [? | x | .places]`, or `0` and a width, then `x` or nothing. A width is 1 to
/// 65535, or a variable, `w$`, whose span it gives too. `None` if it's
/// none of those.
fn spec(
    src: &str,
    from: usize,
    stop: usize,
    named: &str,
) -> Result<Option<(FmtSpec, Option<Span>)>, Error> {
    let written = &src[from..stop];
    let digits = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
    let side = |c: char| match c {
        '<' => Some(FmtAlign::Left),
        '^' => Some(FmtAlign::Center),
        '>' => Some(FmtAlign::Right),
        _ => None,
    };
    let mut chars = written.chars();
    // The fill, if it's written, the side, and where the width starts.
    let pad = match (chars.next(), chars.next()) {
        (Some(f), Some(s))
            if !"{}\\".contains(f)
                && let Some(align) = side(s) =>
        {
            Some((Some(f), align, f.len_utf8() + 1))
        }
        (Some(s), _) if let Some(align) = side(s) => Some((None, align, 1)),
        _ => None,
    };
    // `.3`: how many digits after a float's point, at the end.
    let places = |w: &str, at: usize| -> Result<Option<FmtKind>, Error> {
        let Some(n) = w.strip_prefix('.') else {
            return Ok(None);
        };
        if !digits(n) {
            return Ok(None);
        }
        let most = 255;
        match n.parse::<usize>() {
            Ok(n) if n <= most => Ok(Some(FmtKind::Fixed(n))),
            _ => Err(Error::syntax(
                Span::new(at, at + w.len()),
                format!("a float is written with at most {most} digits after its point"),
            )),
        }
    };
    let Some((fill, align, at)) = pad else {
        if let Some(kind) = places(written, from)? {
            return Ok(Some((FmtSpec { kind, pad: None }, None)));
        }
        // `0` and a width, with `x` or not.
        if let Some(w) = written.strip_prefix('0') {
            let (w, hex) = match w.strip_suffix('x') {
                Some(w) => (w, true),
                None => (w, false),
            };
            let Some(n) = Some(w).filter(|w| digits(w)).and_then(|w| w.parse().ok()) else {
                return Ok(None);
            };
            let kind = if hex {
                FmtKind::Hex(n)
            } else {
                FmtKind::Dec(n)
            };
            return Ok(Some((FmtSpec { kind, pad: None }, None)));
        }
        // A width with no side says nothing of where the value goes.
        let n = written.trim_end_matches(['?', 'x']);
        if digits(n) {
            let n = written;
            return Err(Error::syntax(
                Span::new(from, stop),
                format!(
                    "say which side of the width `{named}` goes: `{{{named}:>{n}}}`, \
                     `{{{named}:<{n}}}` or `{{{named}:^{n}}}`"
                ),
            ));
        }
        let kind = match written {
            "?" => FmtKind::Debug,
            "x" => FmtKind::Hex(0),
            _ => return Ok(None),
        };
        return Ok(Some((FmtSpec { kind, pad: None }, None)));
    };
    let rest = &written[at..];
    let start = from + at;
    let (width, width_at, after) = match rest.find('$') {
        // `w$`: a variable's.
        Some(d) => {
            let v = &rest[..d];
            if !is_name(v) {
                return Ok(None);
            }
            let name = Span::new(start, start + v.len());
            (FmtWidth::Var(v.to_string()), Some(name), &rest[d + 1..])
        }
        None => {
            let (w, after) = rest.split_at(rest.bytes().take_while(u8::is_ascii_digit).count());
            let at_w = Span::new(start, start + w.len());
            if digits(w) && w.bytes().all(|b| b == b'0') {
                return Err(Error::syntax(at_w, "a width is at least 1"));
            }
            // `>08` would say both a fill and 0s.
            if !digits(w) || w.starts_with('0') {
                return Ok(None);
            }
            match w.parse::<u64>() {
                Ok(n) if n <= 65535 => (FmtWidth::Lit(n as usize), None, after),
                _ => return Err(Error::syntax(at_w, "a width is at most 65535")),
            }
        }
    };
    let kind = match after {
        "" => FmtKind::Display,
        "?" => FmtKind::Debug,
        "x" => FmtKind::Hex(0),
        _ => match places(after, stop - after.len())? {
            Some(kind) => kind,
            None => return Ok(None),
        },
    };
    let pad = Some(Box::new(FmtPad { fill, align, width }));
    Ok(Some((FmtSpec { kind, pad }, width_at)))
}

/// Is `s` a variable's name: a letter or `_`, then letters, digits and
/// `_`s?
fn is_name(s: &str) -> bool {
    let mut cs = s.chars();
    cs.next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Which kind of quoted literal `quoted` reads.
#[derive(Clone, Copy, PartialEq)]
enum Quote {
    Str,
    Char,
    ByteStr,
    Byte,
    /// `c"hi"`: a string's text, which can't hold a 0, as C's ends there.
    CStr,
}

impl Quote {
    fn bytes(self) -> bool {
        matches!(self, Quote::ByteStr | Quote::Byte)
    }

    /// Is it written after a letter, `b` or `c`, that says what it is?
    fn prefixed(self) -> bool {
        matches!(self, Quote::ByteStr | Quote::Byte | Quote::CStr)
    }

    fn one(self) -> bool {
        matches!(self, Quote::Char | Quote::Byte)
    }
}

/// A floating-point literal at `at`, if there's one there (see
/// docs/101-floats.md): decimal digits, then a fraction, `.` and digits,
/// or an exponent, `e`, a sign or not, and digits, or both, and then a
/// suffix, `f32` or `f64`, or not; or digits and a suffix alone, `1f64`.
/// Its text, without `_`s, the type its suffix says, and where it ends.
///
/// A `.` right after a `.` is a tuple's field, so `t.0.1` is two fields,
/// not `t` and `0.1`; and a `.` not followed by a digit isn't a fraction,
/// so `1..2` is a range and `1.max(2)` a method call.
fn float_literal(
    src: &str,
    at: usize,
    before: Option<&Token>,
) -> Result<Option<(String, Option<FloatTy>, usize)>, Error> {
    let bytes = src.as_bytes();
    let digits = |mut i: usize| {
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
            i += 1;
        }
        i
    };
    if before.is_some_and(|t| t.tok == Tok::Dot) {
        return Ok(None);
    }
    let mut i = digits(at);
    let mut float = false;
    if bytes.get(i) == Some(&b'.') && bytes.get(i + 1).is_some_and(u8::is_ascii_digit) {
        i = digits(i + 1);
        float = true;
    }
    let exponent = |i: usize| match (bytes.get(i), bytes.get(i + 1), bytes.get(i + 2)) {
        (Some(b'e' | b'E'), Some(d), _) if d.is_ascii_digit() => Some(i + 1),
        (Some(b'e' | b'E'), Some(b'+' | b'-'), Some(d)) if d.is_ascii_digit() => Some(i + 2),
        _ => None,
    };
    if let Some(e) = exponent(i) {
        if bytes[i] == b'E' {
            let span = Span::new(i, i + 1);
            return Err(Error::syntax(span, "write the exponent's `e` in lowercase")
                .with_fix(Fix::new("write `e`", vec![Edit::replace(span, "e")])));
        }
        i = digits(e);
        float = true;
    }
    let end_of_word = |i: usize| {
        let mut j = i;
        while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
            j += 1;
        }
        j
    };
    let word_end = end_of_word(i);
    let suffix = match &src[i..word_end] {
        "" => None,
        s if FloatTy::named(s).is_some() => FloatTy::named(s),
        // `5u8`, and `0x`, `5_000`: an integer's.
        _ if !float => return Ok(None),
        s => {
            return Err(Error::syntax(
                Span::new(i, word_end),
                format!(
                    "`{s}` isn't a floating-point type, so it can't be a float literal's \
                     suffix, as `f32` is in `2.5f32`"
                ),
            ));
        }
    };
    if !float && suffix.is_none() {
        return Ok(None);
    }
    let text: String = src[at..i].chars().filter(|&c| c != '_').collect();
    Ok(Some((text, suffix, word_end)))
}

/// Does the `'` at `at` start a character literal, rather than a
/// lifetime? It does if it's followed by one character and a `'`, or by
/// an escape: `'a'`, `'é'`, `'\n'`, as against `'a`.
fn is_char_literal(src: &str, at: usize) -> bool {
    let rest = &src[at + 1..];
    let mut chars = rest.chars();
    match chars.next() {
        Some('\\') => true,
        Some('\'') => true,
        Some(c) => chars.next() == Some('\'') || !(c.is_ascii_alphanumeric() || c == '_'),
        None => false,
    }
}

/// The quoted literal starting with the quote at `at`: what it holds,
/// with its escapes worked out, and where it ends, after the closing
/// quote. Each escape means one thing: `\u{..}` a character, in text,
/// written as UTF-8, and `\x..` a byte, in a byte literal.
fn quoted(src: &str, at: usize, kind: Quote) -> Result<(Vec<u8>, usize), Error> {
    let bytes = src.as_bytes();
    let quote = bytes[at];
    let what = match kind {
        Quote::Str => "string literal",
        Quote::ByteStr => "byte string literal",
        Quote::Char => "character literal",
        Quote::Byte => "byte literal",
        Quote::CStr => "C string literal",
    };
    let start = if kind.prefixed() { at - 1 } else { at };
    let mut out = Vec::new();
    let mut count = 0;
    let mut i = at + 1;
    loop {
        let Some(c) = src[i..].chars().next() else {
            return Err(Error::syntax(
                Span::new(start, start + 1),
                format!("this {what} never ends"),
            ));
        };
        if c as u32 == u32::from(quote) {
            i += 1;
            break;
        }
        if kind.one() && matches!(c, '\n' | '\r' | '\t') {
            return Err(Error::syntax(
                Span::new(i, i + 1),
                format!(
                    "a {what} can't hold a raw tab or line break; write it as an escape, like `\\n`"
                ),
            ));
        }
        count += 1;
        if c != '\\' {
            if kind.bytes() && !c.is_ascii() {
                return Err(Error::syntax(
                    Span::new(i, i + c.len_utf8()),
                    "a byte literal holds only ASCII characters; write other bytes as `\\x..`",
                ));
            }
            if kind == Quote::CStr && c == '\0' {
                return Err(Error::syntax(
                    Span::new(i, i + 1),
                    "a C string literal can't hold a 0: C's string ends at the first, which T \
                     puts after its text",
                ));
            }
            let mut buf = [0; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            i += c.len_utf8();
            continue;
        }
        let esc = i;
        i = escape(src, i, kind, &mut out)?;
        if kind == Quote::CStr && out.last() == Some(&0) {
            return Err(Error::syntax(
                Span::new(esc, i),
                "a C string literal can't hold a 0: C's string ends at the first, which T \
                 puts after its text",
            ));
        }
    }
    if kind.one() && count != 1 {
        return Err(Error::syntax(
            Span::new(start, i),
            format!("a {what} holds exactly one character"),
        ));
    }
    Ok((out, i))
}

/// The escape at `at`, a `\`, in a literal of kind `kind`: what it means
/// is pushed to `out`, and what's given is where it ends.
fn escape(src: &str, at: usize, kind: Quote, out: &mut Vec<u8>) -> Result<usize, Error> {
    let mut i = at;
    let esc = i;
    let Some(e) = src[i + 1..].chars().next() else {
        return Ok(i + 1);
    };
    i += 1 + e.len_utf8();
    let simple = match e {
        'n' => Some(b'\n'),
        'r' => Some(b'\r'),
        't' => Some(b'\t'),
        '\\' => Some(b'\\'),
        '0' => Some(0),
        '\'' => Some(b'\''),
        '"' => Some(b'"'),
        _ => None,
    };
    if let Some(b) = simple {
        out.push(b);
        return Ok(i);
    }
    // A `\` that ends a line of a string, a byte string or a format
    // string goes on to the next, without the line break or the blanks
    // that start it, as Rust's does: a long string written over lines.
    if matches!(e, '\n' | '\r') && !kind.one() {
        if e == '\r' && !src[i..].starts_with('\n') {
            return Err(Error::syntax(
                Span::new(esc, i),
                "a `\\` that ends a line goes on to the next; a `\\r` alone isn't one",
            ));
        }
        let rest = &src[i..];
        let blanks = rest.len() - rest.trim_start_matches([' ', '\t', '\n', '\r']).len();
        return Ok(i + blanks);
    }
    match (e, kind.bytes()) {
        ('x', bytes) => {
            let hex = src
                .get(i..i + 2)
                .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
            let Some(hex) = hex else {
                return Err(Error::syntax(
                    Span::new(esc, i),
                    "`\\x` takes two hexadecimal digits, as in `\\x7F`",
                ));
            };
            let b = u8::from_str_radix(hex, 16).expect("hex digits");
            // In a string or a character, only ASCII, which is a whole
            // character in UTF-8: a byte past it is part of one.
            if !bytes && !b.is_ascii() {
                return Err(Error::syntax(
                    Span::new(esc, i + 2),
                    format!(
                        "`\\x{hex}` isn't ASCII, so it's a byte, not a character; write the \
                         character as `\\u{{{hex}}}`"
                    ),
                ));
            }
            out.push(b);
            i += 2;
        }
        ('u', true) => {
            return Err(Error::syntax(
                Span::new(esc, i),
                "`\\u{..}` escapes are for characters; write a byte as `\\x..`",
            ));
        }
        ('u', false) => {
            let close = src[i..].find('}').map(|n| i + n);
            let digits = match close {
                Some(close) if src[i..].starts_with('{') => &src[i + 1..close],
                _ => "",
            };
            if digits.is_empty()
                || digits.len() > 6
                || !digits.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(Error::syntax(
                    Span::new(esc, i),
                    "`\\u` takes one to six hexadecimal digits in braces, as in `\\u{20AC}`",
                ));
            }
            let end = close.expect("found") + 1;
            let n = u32::from_str_radix(digits, 16).expect("hex digits");
            let Some(ch) = char::from_u32(n) else {
                return Err(Error::syntax(
                    Span::new(esc, end),
                    format!("`\\u{{{digits}}}` isn't a Unicode scalar value"),
                ));
            };
            let mut buf = [0; 4];
            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
            i = end;
        }
        _ => {
            return Err(Error::syntax(
                Span::new(esc, i),
                format!("unknown escape `\\{e}`"),
            ));
        }
    }
    Ok(i)
}

/// Character `c` as a literal: `'a'`, `'\n'`, `'\u{e000}'`.
pub fn char_literal(c: char) -> String {
    match c {
        '"' => "'\"'".to_string(),
        '\0' => "'\\0'".to_string(),
        c => format!("'{}'", c.escape_debug()),
    }
}

/// String `s` as a literal: `"a\tb"`.
pub fn str_literal(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '\'' => out.push('\''),
            '\0' => out.push_str("\\0"),
            c => out.extend(c.escape_debug()),
        }
    }
    out.push('"');
    out
}

/// Byte `b` as a literal: `b'a'`, `b'\xFF'`.
pub fn byte_literal(b: u8) -> String {
    format!("b'{}'", escape_byte(b, b'\''))
}

/// Text `s` as a C string literal: `c"a\tb"`.
pub fn c_str_literal(s: &str) -> String {
    format!("c{}", str_literal(s))
}

/// Bytes `bs` as a byte string literal: `b"a\xFF"`.
pub fn byte_str_literal(bs: &[u8]) -> String {
    let body: String = bs.iter().map(|&b| escape_byte(b, b'"')).collect();
    format!("b\"{body}\"")
}

/// Byte `b` as it's written in a byte literal quoted with `quote`.
fn escape_byte(b: u8, quote: u8) -> String {
    match b {
        b'\n' => "\\n".into(),
        b'\r' => "\\r".into(),
        b'\t' => "\\t".into(),
        b'\\' => "\\\\".into(),
        0 => "\\0".into(),
        b if b == quote => format!("\\{}", b as char),
        b' '..=b'~' => (b as char).to_string(),
        b => format!("\\x{b:02X}"),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

impl Token {
    /// Moves it, and the holes of a format string, to where `at` says each
    /// offset of theirs is in the sources, once it's lexed on its own.
    pub fn moved(&mut self, at: &impl Fn(usize) -> usize) {
        let moved = |s: Span| Span::new(at(s.start), at(s.end));
        self.span = moved(self.span);
        if let Tok::FStr(pieces) = &mut self.tok {
            for p in pieces {
                if let FPiece::Hole(toks, _, width, span) = p {
                    *span = moved(*span);
                    *width = width.map(moved);
                    for t in toks {
                        t.moved(at);
                    }
                }
            }
        }
    }
}

/// A `// ...` comment. The parser never sees these; `t fmt` keeps them.
/// A `///` or `//!` doc comment is a token instead (`Tok::Doc`,
/// `Tok::InnerDoc`).
#[derive(Debug, Clone)]
pub struct Comment {
    pub span: Span,
}

pub fn lex(src: &str) -> Result<Vec<Token>, Error> {
    Ok(lex_with_comments(src)?.0)
}

/// The tokens, and the comments between them, both in order.
pub fn lex_with_comments(src: &str) -> Result<(Vec<Token>, Vec<Comment>), Error> {
    lex_between(src, 0, src.len())
}

/// The tokens of `src` from `from` to `to`, with an `Eof` at `to`, and the
/// comments between them, both in order and where they are in all of
/// `src`. Nothing that starts before `to` goes on past it, for the holes
/// of format strings, which end where a token can't go on.
fn lex_between(src: &str, from: usize, to: usize) -> Result<(Vec<Token>, Vec<Comment>), Error> {
    let bytes = src.as_bytes();
    let mut toks = Vec::new();
    let mut comments = Vec::new();
    let mut i = from;

    while i < to {
        let c = bytes[i];
        let start = i;

        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'/' && bytes.get(i + 1) == Some(&b'/') {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            let end = start + src[start..i].trim_end().len();
            let span = Span::new(start, end);
            // `///`, but not `////`, which is a plain comment, as in Rust.
            let text = &src[start..end];
            match (text.strip_prefix("///"), text.strip_prefix("//!")) {
                (Some(text), _) if !text.starts_with('/') => toks.push(Token {
                    tok: Tok::Doc(text.to_string()),
                    span,
                }),
                (_, Some(text)) => toks.push(Token {
                    tok: Tok::InnerDoc(text.to_string()),
                    span,
                }),
                _ => comments.push(Comment { span }),
            }
            continue;
        }

        let tok = if c.is_ascii_digit() {
            let radix = match (c, bytes.get(i + 1)) {
                (b'0', Some(b'x')) => 16,
                (b'0', Some(b'b')) => 2,
                (b'0', Some(b'o')) => 8,
                (b'0', Some(&p @ (b'X' | b'B' | b'O'))) => {
                    let lower = (p as char).to_ascii_lowercase();
                    let span = Span::new(start, start + 2);
                    return Err(
                        Error::syntax(span, format!("write `0{lower}`, in lowercase")).with_fix(
                            Fix::new(
                                format!("write `0{lower}`"),
                                vec![Edit::replace(span, format!("0{lower}"))],
                            ),
                        ),
                    );
                }
                _ => 10,
            };
            if radix != 10 {
                i += 2;
            }
            if radix == 10
                && let Some((text, suffix, end)) = float_literal(src, i, toks.last())?
            {
                i = end;
                toks.push(Token {
                    tok: Tok::Float(text, suffix),
                    span: Span::new(start, end),
                });
                continue;
            }
            // Its digits: hexadecimal ones for any radix, so that `0b102`
            // says `2` isn't a binary digit rather than that `2` isn't a
            // suffix. A suffix starts with `i` or `u`, which aren't any.
            let at = i;
            while i < bytes.len() && (bytes[i].is_ascii_hexdigit() || bytes[i] == b'_') {
                i += 1;
            }
            let digits: String = src[at..i].chars().filter(|&c| c != '_').collect();
            if digits.is_empty() {
                let prefix = &src[start..at];
                return Err(Error::syntax(
                    Span::new(start, at),
                    format!("`{prefix}` needs digits after it"),
                ));
            }
            if let Some(off) = src[at..i].find(|c: char| !c.is_digit(radix) && c != '_') {
                let d = &src[at + off..at + off + 1];
                let what = match radix {
                    2 => "a binary digit",
                    8 => "an octal digit",
                    _ => "a decimal digit",
                };
                return Err(Error::syntax(
                    Span::new(at + off, at + off + 1),
                    format!("`{d}` isn't {what}"),
                ));
            }
            let n = u64::from_str_radix(&digits, radix)
                .map_err(|_| Error::syntax(Span::new(start, i), "integer literal is too large"))?;
            // A suffix, `255u8`, says which integer type it is.
            let at = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let suffix = match &src[at..i] {
                "" => None,
                s => Some(IntTy::named(s).ok_or_else(|| {
                    Error::syntax(
                        Span::new(at, i),
                        format!(
                            "`{s}` isn't an integer type, so it can't be a literal's suffix, as \
                             `u8` is in `255u8`"
                        ),
                    )
                })?),
            };
            Tok::Int(n, suffix)
        } else if c == b'f' && bytes.get(i + 1) == Some(&b'"') {
            let (pieces, end) = fstring(src, i)?;
            i = end;
            Tok::FStr(pieces)
        } else if c == b'c' && bytes.get(i + 1) == Some(&b'"') {
            let (text, end) = quoted(src, i + 1, Quote::CStr)?;
            i = end;
            Tok::CStr(String::from_utf8(text).expect("UTF-8"))
        } else if c == b'"' {
            let (text, end) = quoted(src, i, Quote::Str)?;
            i = end;
            // Its bytes are those of the source, which is UTF-8, and of
            // escapes of scalar values: UTF-8 too.
            Tok::Str(String::from_utf8(text).expect("UTF-8"))
        } else if c == b'b' && matches!(bytes.get(i + 1), Some(b'"' | b'\'')) {
            let (text, end) = match bytes[i + 1] {
                b'"' => quoted(src, i + 1, Quote::ByteStr)?,
                _ => quoted(src, i + 1, Quote::Byte)?,
            };
            i = end;
            match bytes[start + 1] {
                b'"' => Tok::ByteStr(text),
                _ => Tok::Byte(text[0]),
            }
        } else if c == b'\'' && is_char_literal(src, i) {
            let (text, end) = quoted(src, i, Quote::Char)?;
            i = end;
            let text = String::from_utf8(text).expect("UTF-8");
            Tok::Char(text.chars().next().expect("one character"))
        } else if c.is_ascii_alphabetic() || c == b'_' {
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            match &src[start..i] {
                "fn" => Tok::Fn,
                "let" => Tok::Let,
                "if" => Tok::If,
                "else" => Tok::Else,
                "true" => Tok::True,
                "false" => Tok::False,
                "struct" => Tok::Struct,
                "enum" => Tok::Enum,
                "trait" => Tok::Trait,
                "impl" => Tok::Impl,
                "for" => Tok::For,
                "in" => Tok::In,
                "match" => Tok::Match,
                "mut" => Tok::Mut,
                "move" => Tok::Move,
                "while" => Tok::While,
                "loop" => Tok::Loop,
                "unsafe" => Tok::Unsafe,
                "return" => Tok::Return,
                "break" => Tok::Break,
                "continue" => Tok::Continue,
                "type" => Tok::Type,
                "as" => Tok::As,
                "pub" => Tok::Pub,
                "mod" => Tok::Mod,
                "use" => Tok::Use,
                "crate" => Tok::Crate,
                "super" => Tok::Super,
                "where" => Tok::Where,
                "const" => Tok::Const,
                "static" => Tok::Static,
                "extern" => Tok::Extern,
                name => Tok::Ident(name.to_string()),
            }
        } else if c == b'\'' {
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if i == start + 1 || bytes[start + 1].is_ascii_digit() {
                let span = Span::new(start, start + 1);
                return Err(Error::syntax(
                    span,
                    "expected a lifetime name after `'`, like `'a`",
                ));
            }
            // `'ab'` is no lifetime, but a character literal of two.
            if bytes.get(i) == Some(&b'\'') {
                return Err(Error::syntax(
                    Span::new(start, i + 1),
                    "a character literal holds exactly one character",
                ));
            }
            Tok::Lifetime(src[start..i].to_string())
        } else {
            let next = bytes.get(i + 1).copied();
            let third = bytes.get(i + 2).copied();
            let (tok, len) = match (c, next) {
                (b'.', Some(b'.')) if third == Some(b'=') => (Tok::DotDotEq, 3),
                (b'.', Some(b'.')) => (Tok::DotDot, 2),
                (b'-', Some(b'>')) => (Tok::Arrow, 2),
                (b'=', Some(b'>')) => (Tok::FatArrow, 2),
                (b':', Some(b':')) => (Tok::ColonColon, 2),
                (b'=', Some(b'=')) => (Tok::EqEq, 2),
                (b'!', Some(b'=')) => (Tok::NotEq, 2),
                (b'<', Some(b'=')) => (Tok::Le, 2),
                (b'>', Some(b'=')) => (Tok::Ge, 2),
                (b'&', Some(b'&')) => (Tok::AndAnd, 2),
                (b'|', Some(b'|')) => (Tok::OrOr, 2),
                (b'+', Some(b'=')) => (Tok::OpEq(OpEq::Add), 2),
                (b'-', Some(b'=')) => (Tok::OpEq(OpEq::Sub), 2),
                (b'*', Some(b'=')) => (Tok::OpEq(OpEq::Mul), 2),
                (b'/', Some(b'=')) => (Tok::OpEq(OpEq::Div), 2),
                (b'%', Some(b'=')) => (Tok::OpEq(OpEq::Rem), 2),
                (b'&', Some(b'=')) => (Tok::OpEq(OpEq::And), 2),
                (b'|', Some(b'=')) => (Tok::OpEq(OpEq::Or), 2),
                (b'^', Some(b'=')) => (Tok::OpEq(OpEq::Xor), 2),
                (b'<', Some(b'<')) if third == Some(b'=') => (Tok::OpEq(OpEq::Shl), 3),
                (b'<', Some(b'<')) => (Tok::Shl, 2),
                (b'^', _) => (Tok::Caret, 1),
                (b'&', _) => (Tok::Amp, 1),
                (b'|', _) => (Tok::Pipe, 1),
                (b'(', _) => (Tok::LParen, 1),
                (b')', _) => (Tok::RParen, 1),
                (b'{', _) => (Tok::LBrace, 1),
                (b'}', _) => (Tok::RBrace, 1),
                (b'[', _) => (Tok::LBracket, 1),
                (b']', _) => (Tok::RBracket, 1),
                (b'#', _) => (Tok::Hash, 1),
                (b'?', _) => (Tok::Question, 1),
                (b'@', _) => (Tok::At, 1),
                (b',', _) => (Tok::Comma, 1),
                (b':', _) => (Tok::Colon, 1),
                (b';', _) => (Tok::Semi, 1),
                (b'.', _) => (Tok::Dot, 1),
                (b'=', _) => (Tok::Eq, 1),
                (b'<', _) => (Tok::Lt, 1),
                (b'>', _) => (Tok::Gt, 1),
                (b'+', _) => (Tok::Plus, 1),
                (b'-', _) => (Tok::Minus, 1),
                (b'*', _) => (Tok::Star, 1),
                (b'/', _) => (Tok::Slash, 1),
                (b'%', _) => (Tok::Percent, 1),
                (b'!', _) => (Tok::Bang, 1),
                _ => {
                    let ch = src[start..].chars().next().unwrap();
                    let span = Span::new(start, start + ch.len_utf8());
                    return Err(Error::syntax(span, format!("unexpected character `{ch}`")));
                }
            };
            i += len;
            tok
        };
        toks.push(Token {
            tok,
            span: Span::new(start, i),
        });
    }

    toks.push(Token {
        tok: Tok::Eof,
        span: Span::new(to, to),
    });
    Ok((toks, comments))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A C string literal holds no 0, written or escaped: C's string ends
    /// at the first, which T puts after its text (docs/112-ffi.md). A raw
    /// 0 byte is here, where no file of `tests/t` would show it.
    #[test]
    fn c_strings_hold_no_zero() {
        for bad in [
            "c\"a\0b\"",
            "c\"\\0\"",
            "c\"\\x00\"",
            "c\"\\u{0}\"",
            "c\"\\u{000000}\"",
        ] {
            let e = lex(bad).expect_err(bad);
            assert!(
                e.message.contains("can't hold a 0"),
                "{bad:?}: {}",
                e.message
            );
        }
        let toks = lex("c\"a\\x01\\u{e9}\\\n   b\"").unwrap();
        assert!(matches!(&toks[0].tok, Tok::CStr(s) if s == "a\u{1}\u{e9}b"));
    }
}
