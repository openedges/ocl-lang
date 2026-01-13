# tools/

This directory is used for locally bootstrapped tooling and upstream checkouts.
It is ignored by default; only this README is tracked.

Common contents created by scripts:
- `eclipse-ocl-tests/`: Eclipse OCL test suite checkout (imported by `./scripts/setup-eclipse-ocl.sh`).
- `eclipse-ocl-cli/`: Eclipse OCL CLI project (built by `./scripts/build-eclipse-ocl-cli.sh`).
- `Eclipse.app/` or plugin folders: optional local Eclipse install for plugin runs.

Helpful scripts:
- `./scripts/setup-eclipse-ocl.sh --import` to fetch and import fixtures.
- `./scripts/build-eclipse-ocl-cli.sh` to build the CLI jar.
- `./scripts/install-eclipse-ocl-plugins.sh` to install plugins into a local Eclipse app.
