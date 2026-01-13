# Scripts

Quick reference for helper scripts in this repository.

## Setup

- `setup-eclipse-ocl.sh`: clone Eclipse OCL tests + CLI repos into `tools/` and optionally import/build.
  - Defaults to `https://github.com/eclipse-ocl/org.eclipse.ocl.git` for tests and `https://github.com/eclipse/ocl-cli.git` for CLI.
  - Override URLs/paths/refs with `ECLIPSE_OCL_TESTS_REPO`, `ECLIPSE_OCL_CLI_REPO`,
    `ECLIPSE_OCL_TESTS_DIR`, `ECLIPSE_OCL_CLI_DIR`, `ECLIPSE_OCL_TESTS_REF`, `ECLIPSE_OCL_CLI_REF`.
  - Use `--import`, `--build`, or `--all` to run follow-up steps; add `--clean` to wipe old fixtures.
- `eclipse-ocl-env.sh`: source to export default `ECLIPSE_OCL_TESTS`, `ECLIPSE_OCL_CLI_DIR`, and `ECLIPSE_OCL_JAR`.
- `install-eclipse-ocl-plugins.sh`: install Eclipse OCL plugins into an Eclipse install using p2 director.
  - Defaults to `tools/Eclipse.app` on macOS and installs `org.eclipse.ocl.examples.feature.group`.
  - Override paths with `ECLIPSE_APP`, `ECLIPSE_HOME`, or `ECLIPSE_BIN`.
  - Override update sites with `ECLIPSE_OCL_REPO`, `ECLIPSE_RELEASE_REPO`, `ECLIPSE_EXTRA_REPOS`.
  - Override installable units with `ECLIPSE_OCL_IUS`.
- `run-eclipse-ocl-cli.sh`: run the Eclipse OCL standalone application using an Eclipse `plugins/` directory.
  - Provide `--plugins /path/to/eclipse/plugins` or set `ECLIPSE_HOME`/`ECLIPSE_OCL_PLUGINS`.
  - Use `--query "2+3"` for a quick check, or pass `execute -query "2+3"` directly.
  - Set `ECLIPSE_OCL_CLASSPATH` to reuse `./scripts/eclipse-ocl-classpath.sh` output.
- `eclipse-ocl-classpath.sh`: build a filtered classpath from an Eclipse `plugins/` directory.
  - De-duplicates plugin versions and skips source bundles to avoid signer conflicts.
  - Provide `--plugins /path/to/eclipse/plugins` or set `ECLIPSE_HOME`/`ECLIPSE_OCL_PLUGINS`.

## Tree-sitter

- `generate-tree-sitter.sh`: run tree-sitter code generation in `crates/tree-sitter-ocl`.
  - Override CLI path with `TREE_SITTER_BIN=/path/to/tree-sitter`.
- `tree-sitter-test.sh`: run corpus tests for the grammar.
  - Override CLI path with `TREE_SITTER_BIN=/path/to/tree-sitter`.

## Conformance

- `conformance-report.sh`: list fixture counts (add `--suite NAME` to filter, `--dir PATH` or `CONFORMANCE_DIR` to override location, `CONFORMANCE_SUITE` for default filtering).
- `validate-conformance.sh`: validate conformance JSON structure (add `--suite NAME`, `--dir PATH`, or set `CONFORMANCE_DIR`/`CONFORMANCE_SUITE`).
  - Emits warnings for duplicate test names by default (extractor suffixes duplicates, so warnings should be rare).
  - Use `--fail-duplicates` to treat duplicates as errors or `--no-warn-duplicates` to silence warnings.
- `import-eclipse-tests.sh`: extract the Eclipse OCL Java tests into JSON fixtures.
  - Provide source path as the first argument or via `--source` or `ECLIPSE_OCL_TESTS=/path/to/eclipse-ocl-tests`.
  - Override output directory with `--output /path/to/conformance` or `CONFORMANCE_OUTPUT=/path/to/conformance`.
  - Add `--clean` to remove existing `tests/conformance/eclipse` output first.
- `CONFORMANCE_SUITE` can be set when running `cargo test -p ocl-lang` to filter suites.
- `extract-eclipse-tests.py`: lower-level extractor used by the import script.

## Benchmarks

- `benchmark-compare.sh`: compare Rust vs Eclipse OCL.
  - Inputs: `ECLIPSE_OCL_JAR`, `ECLIPSE_OCL_MODE`, `ECLIPSE_OCL_PLUGINS`, `ECLIPSE_HOME`,
    `ECLIPSE_OCL_CLASSPATH`, `ECLIPSE_OCL_OUTPUT`, `OCL_EVAL_BIN`, `EXPRESSIONS_FILE`,
    `JAVA_BIN`, `JAVA_OPTS`.
  - Tuning: `ITERATIONS` (default 50), `WARMUP` (default 1), `REPEATS` (default 3),
    `PERF_TOLERANCE` (default 0), `SLEEP_BETWEEN` (default 0), `SLEEP_BETWEEN_EXPR` (default 0),
    `EXPR_FILTER`, `EXPR_LIMIT`, `TIME_BIN` (auto-detects).
  - CLI: `--expressions`, `--expr-filter`, `--expr-limit`, `--list`, `--iterations`, `--warmup`,
    `--repeats`, `--perf-tolerance`, `--sleep-between`, `--sleep-between-expr`, `--eclipse-jar`,
    `--eclipse-mode`, `--plugins`, `--eclipse-output`, `--ocl-eval-bin`, `--time-bin`,
    `--java-bin`, `--java-opts`.
  - Default plugin output file: `target/eclipse-ocl-output.txt`.
  - Use `--list` to print the selected expressions and exit without running comparisons.
  - Fails if no expressions match the selection.

## Release

- `release-check.sh`: run cargo tests, tree-sitter corpus tests, and the conformance report.
  - Runs `check-prereqs.sh --strict` before executing the checks.
  - Add `--suite NAME` to filter conformance runs.
  - Use `--skip-conformance` to skip report runs, or `--skip-validation` to skip fixture checks.
  - Use `--skip-conformance-tests` to skip running the conformance test during `cargo test`.
  - Use `--skip-tree-sitter` to skip tree-sitter corpus tests.
  - Override fixture root with `--dir PATH` or `CONFORMANCE_DIR=/path/to/conformance`.
  - Set `CONFORMANCE_SUITE` to provide the default suite filter when `--suite` is omitted.
  - Pass `--fail-duplicates` or `--no-warn-duplicates` to control validation warnings.
- `build-eclipse-ocl-cli.sh`: build the Eclipse OCL CLI jar from `tools/eclipse-ocl-cli`.
  - Use `MAVEN_OFFLINE=1` to build with a local Maven cache.
  - Override the checkout path with `ECLIPSE_OCL_CLI_DIR=/path/to/eclipse-ocl-cli`.
  - Pass custom Maven flags with `MVN_FLAGS="..."`.

## Prerequisites

- `check-prereqs.sh`: report availability of cargo/rustc/python3/java/mvn/tree-sitter.
  - Marks optional tools separately; add `--strict` to fail if required tools are missing.
  - Add `--versions` to print tool version lines.
  - Uses `TREE_SITTER_BIN` or `tools/bin/tree-sitter` if present.
  - Prints a success line when all prerequisites are available.
