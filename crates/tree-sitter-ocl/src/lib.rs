use tree_sitter::Language;

#[cfg(ts_has_parser)]
extern "C" {
    fn tree_sitter_ocl() -> Language;
}

#[cfg(ts_has_parser)]
pub fn language() -> Language {
    unsafe { tree_sitter_ocl() }
}

#[cfg(not(ts_has_parser))]
pub fn language() -> Language {
    panic!("tree-sitter-ocl parser.c missing; run `tree-sitter generate`")
}

pub fn has_parser() -> bool {
    cfg!(ts_has_parser)
}
