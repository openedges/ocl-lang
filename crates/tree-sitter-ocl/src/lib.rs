#![doc = include_str!("../README.md")]

use tree_sitter::Language;

#[cfg(ts_has_parser)]
extern "C" {
    fn tree_sitter_ocl() -> Language;
}

#[cfg(ts_has_parser)]
/// Return the tree-sitter language for OCL.
#[must_use]
pub fn language() -> Language {
    unsafe { tree_sitter_ocl() }
}

#[cfg(not(ts_has_parser))]
/// Return the tree-sitter language for OCL.
///
/// # Panics
///
/// Panics when the generated parser is not available.
pub fn language() -> Language {
    panic!("tree-sitter-ocl parser.c missing; run `tree-sitter generate`")
}

/// Return true when the generated parser is available.
#[must_use]
pub const fn has_parser() -> bool {
    cfg!(ts_has_parser)
}
