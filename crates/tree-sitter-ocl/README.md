# tree-sitter-ocl

tree-sitter grammar for Object Constraint Language (OCL) 2.4.

## Usage

```rust
let mut parser = tree_sitter::Parser::new();
parser.set_language(&tree_sitter_ocl::language()).unwrap();
let tree = parser.parse("1 + 2", None).unwrap();
```

`tree_sitter_ocl::has_parser()` returns `false` if the generated `parser.c` is
missing. Parser sources are committed in this repository; regenerate them only
after grammar changes:

```bash
tree-sitter generate
```

From the workspace root you can also run:

```bash
./scripts/generate-tree-sitter.sh
```

## Corpus tests

Run the tree-sitter corpus tests:

```bash
./scripts/tree-sitter-test.sh
```

You can override the tree-sitter CLI with `TREE_SITTER_BIN=/path/to/tree-sitter`.
