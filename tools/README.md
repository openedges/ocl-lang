# tools/

This directory is used for locally bootstrapped tooling and upstream checkouts.
It is ignored by default; only this README is tracked.

Common contents created by scripts:
- `eclipse-ocl-tests/`: Eclipse OCL test suite checkout (imported by `./scripts/setup-eclipse-ocl.sh`).
- `Eclipse.app/` or plugin folders: optional local Eclipse install for plugin runs.

Helpful scripts:
- `./scripts/setup-eclipse-ocl.sh --import` to fetch and import fixtures.
- `./scripts/install-eclipse-ocl-plugins.sh` to install plugins into a local Eclipse app.
