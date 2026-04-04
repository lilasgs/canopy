# Contributing to Canopy

Thank you for your interest in contributing to Canopy! This document provides guidelines for contributing.

## Project Structure

Canopy is a monorepo with 5 components:

| Directory | Language | Description |
|---|---|---|
| `cli/` | Dart | Developer CLI tool |
| `server/` | Rust | Distribution server |
| `sdk/` | Dart | Flutter package for apps |
| `updater/` | Rust | Native updater library |
| `dashboard/` | React/TS | Web management dashboard |

## Getting Started

### Prerequisites

- **Dart SDK** >= 3.0
- **Rust** >= 1.75 (with `cargo`)
- **Flutter** >= 3.19
- **Node.js** >= 20 (for dashboard)
- **Docker** (optional, for running the server)

### Setup

```bash
# Clone the repo
git clone https://gitlab.com/Lilas7/canopy.git
cd canopy

# CLI
cd cli && dart pub get

# Server
cd server && cargo build

# SDK
cd sdk && dart pub get

# Updater
cd updater && cargo build

# Dashboard
cd dashboard && npm install
```

## Development Workflow

1. **Fork** the repository
2. **Create a branch** from `main` (`feat/my-feature` or `fix/my-bug`)
3. **Make your changes** with tests
4. **Run tests** for the affected component
5. **Submit a PR** against `main`

### Running Tests

```bash
# CLI
cd cli && dart test

# Server
cd server && cargo test

# SDK
cd sdk && dart test

# Updater
cd updater && cargo test

# Dashboard
cd dashboard && npm test
```

## Code Style

- **Dart**: Follow [Effective Dart](https://dart.dev/effective-dart) guidelines. Run `dart analyze`.
- **Rust**: Follow standard Rust conventions. Run `cargo clippy`.
- **TypeScript**: ESLint + Prettier configured in the dashboard.

## Commit Messages

Use [Conventional Commits](https://www.conventionalcommits.org/):

```
feat(cli): add rollback command
fix(server): handle empty patch uploads
docs: update architecture diagram
test(updater): add crash loop protection tests
```

## Areas Where Help Is Needed

- **Testing** — more test coverage across all components
- **Documentation** — tutorials, guides, API docs
- **Platform support** — Windows/Linux desktop testing
- **CI/CD integrations** — GitHub Actions, GitLab CI, Bitrise
- **Translations** — CLI messages, dashboard UI

## Code of Conduct

Be respectful. Be constructive. We're all here to build something great.

## License

By contributing, you agree that your contributions will be licensed under the Apache License 2.0.
