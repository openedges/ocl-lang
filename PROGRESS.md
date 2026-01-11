# Progress Status

Last updated: 2025-02-14

## Overall

- Estimated completion: ~40%
- Remaining: ~60% (context-aware resolution, conformance coverage, performance gates, docs)

## Completed

- tree-sitter grammar covers literals, collections, iterators, type ops, message expressions.
- Call precedence fixed so property/iterator/type calls bind tighter than binary ops.
- AST includes iterator accumulators, message expressions, and spans.
- Parser supports:
  - standalone expressions
  - OCL documents with package/context declarations
  - constraint parsing with context metadata
  - `def` operation/attribute definitions
- Evaluator supports:
  - core expressions, collections, iterators (collect, collectNested, sortedBy, closure, iterate)
  - implicit collect with flatten semantics
  - typed iterator/accumulator bindings
  - message expressions evaluated as Invalid
- Helper API applies document `def` operations/attributes into environment.
- Bench harness and comparison script exist (baseline Eclipse OCL CLI).

## In Progress / Next

- Resolve operations/attributes by context owner (not name-only).
- Apply context metadata during evaluation (self/operation context).
- Expand conformance fixtures and reach 90%+ pass rate.
- Tighten OCL null/invalid propagation rules in edge cases.
- Confirm closure collection-kind semantics (currently Set).
- Improve performance measurement precision and gating in CI.

## Not Started (Major)

- Full Eclipse OCL test suite import + tracking dashboard.
- Performance gate enforcement across all benchmark cases.
- Public API docs and release workflow (crates.io + CI).

## Recent Changes (Highlights)

- Added document parsing with definitions and context metadata.
- Implemented iterate accumulator and closure iterator semantics.
- Added message expression parsing and Invalid evaluation.
- Added tests for iterators, message expressions, definitions, and context parsing.

## Key Files

- Grammar: `crates/tree-sitter-ocl/grammar.js`
- AST: `crates/ocl/src/ast.rs`
- Parser: `crates/ocl/src/parser.rs`
- Evaluator: `crates/ocl/src/eval/evaluator.rs`
- Environment: `crates/ocl/src/environment.rs`
- Definition model: `crates/ocl/src/definition.rs`
- Document model: `crates/ocl/src/document.rs`
- Plan: `AGENTS.md`

## Tests

- `cargo test`
- `./scripts/tree-sitter-test.sh`
