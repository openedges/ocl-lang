# Release Guide

This project publishes two crates: `tree-sitter-ocl` and `ocl`.

## Checklist

- Ensure the worktree is clean and tests are green:
  - `cargo test`
  - `./scripts/tree-sitter-test.sh`
  - `cargo run -p ocl --bin conformance_report`
- Confirm required tooling is available:
  - `./scripts/check-prereqs.sh --strict`
- Or run the combined helper:
  - `./scripts/release-check.sh` (use `--suite NAME`, `--dir PATH`, `CONFORMANCE_DIR`, `CONFORMANCE_SUITE`, `--skip-validation`, `--skip-conformance`, `--skip-conformance-tests`, `--skip-tree-sitter`, `--fail-duplicates`, or `--no-warn-duplicates` as needed)
- Optionally validate packaging:
  - `cargo package -p tree-sitter-ocl --allow-dirty`
  - `cargo package -p ocl --allow-dirty` (requires `tree-sitter-ocl` to exist in the registry)
- Regenerate the parser if the grammar changed:
  - `./scripts/generate-tree-sitter.sh`
- Bump versions in:
  - `crates/tree-sitter-ocl/Cargo.toml`
  - `crates/ocl/Cargo.toml`
  - Root `Cargo.toml` (workspace version if used)
- Update release notes (optional but recommended).
- Confirm crates.io ownership/name availability (the `ocl` crate name already exists).

## Publish Order

1) Publish the tree-sitter grammar crate:
   - `cargo publish -p tree-sitter-ocl`
2) Publish the core library crate:
   - `cargo publish -p ocl`

## Tagging

- Tag the release after publish:
  - `git tag vX.Y.Z`
  - `git push --tags`

## GitHub Actions

- The `Release` workflow publishes on tag push (`v*`).
- Configure `CARGO_REGISTRY_TOKEN` in repository secrets.
