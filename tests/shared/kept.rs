//! What the C compiler makes of a generated family's programs, kept from
//! one run of CI to the next where it says, `$FORGE_TEST_CACHE` (forge's
//! `test-cache`), as `compiled.rs` keeps its programs' (`keep_in`): a
//! family's programs are the same in every run, as its random ones come of
//! seeds it says, so their C is the same until what's made of them
//! changes.

/// Keeps what the C compiler makes from here on, for the rest of the
/// process, if CI says where. The first call says where; any after it
/// changes nothing, so the families of one binary share one directory.
/// Each binary of them declares this module once, at its root, and its
/// families call it as `crate::kept`.
pub fn keep_what_the_compiler_makes() {
    if let Some(dir) = std::env::var_os("FORGE_TEST_CACHE") {
        t_lang::cgen::keep_in(std::path::PathBuf::from(dir).join("generated"));
    }
}
