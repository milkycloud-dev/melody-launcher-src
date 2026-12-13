# Contributing to NoteBuns Launcher

Thank you for your interest in contributing to **NoteBuns Launcher**! We welcome bug reports, documentation improvements, security reviews, and pull requests.

## Development Setup

### Prerequisites

- **Node.js** 20 or newer (`npm ci`)
- **Rust** 1.77.2 or newer (stable toolchain via `rustup`)
- Platform-specific [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/)

### Clone and Install

```bash
git clone https://github.com/milkycloud-dev/melody-launcher-src.git
cd melody-launcher-src
npm ci
```

### Running Locally

```bash
# Start Tauri development app with hot reload
npx tauri dev

# Build frontend production bundle
npm run build

# Build full desktop bundle
npx tauri build
```

## Testing

All pull requests must pass both the frontend and Rust test suites before merge:

```bash
# Frontend unit & component tests (Vitest)
npm test

# TypeScript typecheck & Vite build
npm run build

# Rust backend & integrity tests
cargo test --manifest-path src-tauri/Cargo.toml
```

## Code Style & Commit Messages

- Follow [Conventional Commits](https://www.conventionalcommits.org/) in English (e.g., `feat(sync): ...`, `fix(launch): ...`, `docs: ...`, `ci: ...`).
- Keep TypeScript strictly typed (`tsc` must pass without errors).
- Format Rust code with `cargo fmt` and keep compiler warnings clean.
- Never commit secrets, signing keys, certificates, or local `.env` files.

## Pull Request Process

1. Fork the repository and create a branch from `main`.
2. Make focused, well-tested changes with clear commit messages.
3. Update `README.md` or `CHANGELOG.md` if your change affects user-facing behaviour or architecture.
4. Open a Pull Request using the PR template and describe how you verified your changes.
5. Maintainers review PRs on a rolling basis and verify CI status before merging.

## Reporting Bugs & Security Issues

- For normal bugs and feature requests, use the [Issue Templates](.github/ISSUE_TEMPLATE).
- For security vulnerabilities, please follow [SECURITY.md](SECURITY.md) instead of opening a public issue.
