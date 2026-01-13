# OCL Lang Implementation Plan

Pure Rust implementation of Object Constraint Language (OCL) 2.4.

---

## 1. Goals

- Eclipse OCL compatible semantics in pure Rust.
- Public API mirrors Eclipse OCL (Ocl, OclHelper, Query, Environment).
- tree-sitter parser with incremental parsing and error recovery.
- Eclipse OCL test suite adapted; extracted evaluation fixtures pass 100% (1,983 tests in `tests/conformance/eclipse`).
- Performance gates: Rust must be faster than Eclipse OCL on tracked benchmarks.

---

## 2. Big Plan (Ordered)

1. Parser foundation
   - Grammar, corpus tests, parser generation tooling.
   - Parse both full documents and standalone expressions.
2. AST and parser API
   - Stable AST model with spans and structured errors.
   - Constraint parsing with context metadata.
3. Type system and environment
   - OclType/OclValue with null/invalid propagation.
   - Metamodel-driven type conformance and lookup.
4. Core evaluation
   - Expressions, property/operation calls, if/let, type operations.
   - Iterator scoping and collection semantics.
5. Standard library and collections
   - OCL 2.4 collection ops and iterator semantics.
   - Ordered/unique behavior preserved across operations.
6. Conformance and performance
   - Eclipse OCL test suite import and 90%+ pass target.
   - Benchmark harness with performance gates.
7. Documentation and release
   - API docs, examples, CI, and crates.io release flow.

---

## 3. API Alignment (Eclipse OCL Parity)

- Ocl facade: parse, create queries, evaluate, check constraints.
- OclHelper: context-aware parsing and operation/attribute definitions.
- Query: evaluation environment plus evaluate/check/select helpers.
- Constraint: kind + optional context (classifier/operation/property).
- Environment: parse-time bindings and user-defined operations/attributes.
- EvalContext: runtime bindings with optional type hints (iterators/iterate).
- Errors carry stable source spans for tooling.

---

## 4. Parser (tree-sitter)

- `source_file` accepts full OCL documents or a single expression.
- Context declarations parsed into constraint context metadata.
- Grammar covers literals, collections, tuples, calls, iterators (incl. iterate/closure),
  if/let, type operations, and message expressions.
- AST conversion preserves spans and reports recoverable errors.

---

## 5. Type System and Evaluation

- OclType: primitives, special types, collections, tuples, classifiers.
- OclValue: runtime values with Eclipse OCL null/invalid propagation.
- Collections preserve ordering and uniqueness; implicit collect and flatten follow spec.
- Iterator evaluation respects scoping and typed bindings; iterate uses accumulator.

---

## 6. Testing and Performance

- tree-sitter corpus tests for grammar stability.
- Unit/integration tests for parser and evaluator behavior.
- Eclipse OCL conformance suite adapted (JSON fixtures), extracted evaluation fixtures pass 100%.
- Benchmarks compare to Eclipse OCL; CI blocks slower results.

---

## 7. Project Structure

```
ocl-lang/
├── Cargo.toml
├── README.md
├── LICENSE
├── crates/
│   ├── tree-sitter-ocl/       # OCL grammar for tree-sitter
│   │   ├── grammar.js
│   │   ├── src/
│   │   ├── corpus/
│   │   └── bindings/rust/
│   └── ocl/                    # Core OCL library
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs
│           ├── parser.rs
│           ├── ast.rs
│           ├── types.rs
│           ├── environment.rs
│           ├── query.rs
│           ├── eval/
│           └── stdlib/
├── tests/
│   ├── conformance/            # Eclipse OCL conformance tests
│   └── integration/
```

---

## 8. Dependencies

- tree-sitter 0.26 (matches generated parser ABI).
- serde/serde_json for test fixtures and tooling.
- thiserror for error types.
- criterion for benchmarks.

---

## 9. Implementation Notes

- tree-sitter CLI lives under `tools/` and is used by scripts.
- Generated parser sources (`parser.c`, `node-types.json`, `grammar.json`) are committed.
- Use `./scripts/generate-tree-sitter.sh` and `./scripts/tree-sitter-test.sh` for workflows.
