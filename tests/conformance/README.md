Conformance test data lives here.

- Import Eclipse OCL test cases and convert them to JSON fixtures.
- `tests/conformance/eclipse` is generated from the Eclipse OCL test suite.
- Target 90%+ pass rate with documented deviations.
- Set `CONFORMANCE_DIR` to point `cargo test -p ocl-lang` at external fixtures.
- Set `CONFORMANCE_SUITE` to filter suites by name during `cargo test -p ocl-lang`.
- Use `python3 scripts/extract-eclipse-tests.py --source tools/eclipse-ocl-tests --output tests/conformance/eclipse` to refresh fixtures.
- Use `ECLIPSE_OCL_TESTS=/path/to/eclipse-ocl-tests ./scripts/import-eclipse-tests.sh` to refresh fixtures (requires `python3`, add `--output` or `--clean` as needed).
- The Eclipse OCL sources live at `https://github.com/eclipse-ocl/org.eclipse.ocl.git` (set `ECLIPSE_OCL_TESTS` to your checkout).
- Extractor suffixes duplicate test names with `#N` to keep fixture names unique.
- Use `./scripts/conformance-report.sh` for a quick fixture count summary (add `--suite NAME` to filter, `--dir` to override the root, or set `CONFORMANCE_SUITE`).
- Use `./scripts/validate-conformance.sh` to validate fixture JSON structure before running the report (add `--dir` or set `CONFORMANCE_DIR`/`CONFORMANCE_SUITE`; use `--fail-duplicates` or `--no-warn-duplicates` to control duplicate warnings).
- Use `cargo run -p ocl-lang --bin conformance_report` to compute pass rate (add `--suite NAME`, `--dir PATH`, or set `CONFORMANCE_DIR`).

Fixture format notes:
- Primitive expectations use `{"type": "Integer", "value": 1}` and similar.
- Null/Invalid/UnlimitedNatural/collections/tuples use typed objects, e.g. `{"type": "Null"}`, `{"type": "Tuple", "value": {"a": 1}}`, `{"type": "Sequence", "value": [1, {"type": "Null"}]}`.
- Enum literals use `{"type": "EnumLiteral", "type_name": "MyEnum", "literal": "VALUE"}`.
