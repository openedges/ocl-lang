# Eclipse Fixtures

This directory contains JSON fixtures imported from the Eclipse OCL test suite.

- Do not edit these files manually.
- Regenerate them with `./scripts/import-eclipse-tests.sh` (use `--clean` to remove old files).
- Use `ECLIPSE_OCL_TESTS=/path/to/eclipse-ocl-tests` to point the importer at your checkout.
- Duplicate test names are suffixed with `#N` during extraction to keep names unique.
