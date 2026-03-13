# Contributing to ocl-lang

Thank you for your interest in contributing to ocl-lang!

## How to Contribute

### Reporting Bugs

Open an issue on [GitHub Issues](https://github.com/openedges/ocl-lang/issues) with:

- A clear description of the problem
- Steps to reproduce
- Expected vs actual behavior
- OCL expression and model data (if applicable)

### Submitting Changes

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/my-change`)
3. Make your changes
4. Ensure all checks pass:
   ```bash
   cargo fmt --check
   cargo clippy -- -D warnings
   cargo test
   ```
5. Commit with a clear message
6. Open a Pull Request against `main`

### Development Setup

```bash
git clone https://github.com/openedges/ocl-lang.git
cd ocl-lang
cargo build
cargo test
```

To run the Eclipse OCL conformance tests:

```bash
./scripts/setup-eclipse-ocl.sh   # download test fixtures
cargo test --test conformance
```

### Code Style

- Follow standard Rust conventions (`cargo fmt`)
- All public APIs must have doc comments
- No new `clippy` warnings (`cargo clippy -- -D warnings`)
- Add tests for new functionality

### Commit Messages

- Use clear, descriptive commit messages
- Start with a verb in imperative mood (e.g., "Add", "Fix", "Update")

## License

By contributing, you agree that your contributions will be licensed under the
[Eclipse Public License v. 2.0](LICENSE).
