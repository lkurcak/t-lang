//! A program with its names written as one of T's own keywords
//! (`lexer::WORDS`), which are names wherever a name can be
//! (docs/125-keywords-as-names.md): the tests that a parser reads them so.

use t_lang::error::Span;
use t_lang::lexer::{Tok, Token, WORDS};

/// The names in `toks` to write as a word: each that starts with a
/// lowercase letter, but those the parser reads by their spelling (`self`,
/// `_` and the words themselves) and those in attributes, which name lints
/// and traits. One that starts with an uppercase letter is left as it is,
/// as the words don't: in a pattern, the case of a name says whether it's
/// a variable.
pub fn names(toks: &[Token]) -> Vec<Span> {
    let mut names = Vec::new();
    // How many brackets deep in an attribute, after its `#`.
    let (mut attribute, mut hash) = (0, false);
    for t in toks {
        match &t.tok {
            Tok::Hash => hash = true,
            Tok::LBracket if hash || attribute > 0 => (attribute, hash) = (attribute + 1, false),
            Tok::RBracket if attribute > 0 => attribute -= 1,
            Tok::Ident(n)
                if attribute == 0
                    && !n.starts_with(|c: char| c.is_ascii_uppercase())
                    && !matches!(n.as_str(), "self" | "_")
                    && !WORDS.contains(&n.as_str()) =>
            {
                names.push(t.span)
            }
            _ => {}
        }
    }
    names
}

/// `src` with each of `names` written as `word`.
pub fn renamed(src: &str, names: &[Span], word: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    for s in names {
        out.push_str(&src[at..s.start]);
        out.push_str(word);
        at = s.end;
    }
    out.push_str(&src[at..]);
    out
}
