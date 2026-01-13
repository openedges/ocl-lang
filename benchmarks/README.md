# Benchmarks

`benchmarks/expressions.txt` is the shared source of OCL expressions for:

- Criterion benchmarks (`cargo bench -p ocl-lang`).
- Eclipse comparison runs (`./scripts/benchmark-compare.sh`).

Format:

- One expression per line.
- Blank lines and lines starting with `#` are ignored.

## Criterion

- Run: `cargo bench -p ocl-lang`
- Filter expressions: `OCL_BENCH_FILTER=collect cargo bench -p ocl-lang`
- Limit expressions: `OCL_BENCH_LIMIT=50 cargo bench -p ocl-lang`
- Override expressions file: `OCL_BENCH_FILE=/path/to/expressions.txt cargo bench -p ocl-lang`

## Eclipse comparison

`./scripts/benchmark-compare.sh` compares Rust vs Eclipse OCL using either the CLI jar
or an Eclipse `plugins/` directory (standalone application).

Inputs and knobs:

- `ECLIPSE_OCL_JAR`: path to the Eclipse OCL CLI jar.
- `ECLIPSE_OCL_MODE`: `auto` (default), `jar`, or `plugins`.
- `ECLIPSE_OCL_PLUGINS`: path to the Eclipse `plugins/` directory (plugin mode).
- `ECLIPSE_OCL_CLASSPATH`: precomputed classpath for plugin mode (use `./scripts/eclipse-ocl-classpath.sh`).
- `ECLIPSE_HOME`: Eclipse install root used to derive `ECLIPSE_OCL_PLUGINS`.
- `ECLIPSE_OCL_OUTPUT`: output file for plugin mode (defaults to `target/eclipse-ocl-output.txt`).
- `OCL_EVAL_BIN`: optional prebuilt `ocl_eval` path (defaults to `target/release/ocl_eval`).
- `EXPRESSIONS_FILE`: override the expression list (defaults to `benchmarks/expressions.txt`).
- `ITERATIONS`: iterations per expression (default: 50).
- `WARMUP`: warmup iterations (default: 1).
- `REPEATS`: median-of-repeats count (default: 3).
- `PERF_TOLERANCE`: allowed slower ratio (default: 0, meaning Rust must be faster).
- `SLEEP_BETWEEN`: optional pause (seconds) between repeats to reduce noise (default: 0).
- `SLEEP_BETWEEN_EXPR`: optional pause (seconds) between expressions (default: 0).
- `EXPR_FILTER`: substring filter for expressions (default: empty, run all).
- `EXPR_LIMIT`: max number of expressions to run after filtering (default: 0, run all).
  - The script exits with an error if no expressions match the selection.
- `TIME_BIN`: path to the `time` binary (auto-detects `/usr/bin/time`, else falls back to a PATH binary).
- `JAVA_BIN`: Java executable for Eclipse comparisons (default: `java` on PATH).
- `JAVA_OPTS`: extra JVM options for Eclipse comparisons (e.g. `-Xms1g -Xmx1g`).

Command-line equivalents:

- `--expressions PATH`
- `--expr-filter STR`
- `--expr-limit N`
- `--list` (print selected expressions and exit)
- `--iterations N`
- `--warmup N`
- `--repeats N`
- `--perf-tolerance N`
- `--sleep-between SEC`
- `--sleep-between-expr SEC`
- `--eclipse-jar PATH`
- `--eclipse-mode MODE`
- `--plugins PATH`
- `--eclipse-output PATH`
- `--ocl-eval-bin PATH`
- `--time-bin PATH`
- `--java-bin PATH`
- `--java-opts STR`

Plugin setup helpers:

- `./scripts/install-eclipse-ocl-plugins.sh` installs OCL plugins into an Eclipse app (defaults to `tools/Eclipse.app`).
- `ECLIPSE_OCL_CLASSPATH="$(./scripts/eclipse-ocl-classpath.sh --plugins /path/to/eclipse/plugins)"` caches a filtered classpath.
