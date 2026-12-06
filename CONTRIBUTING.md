# Contributing to Remote Control

Thank you for considering contributing to **Remote Control**! Whether you are fixing a bug, adding a feature, or improving documentation, your help is appreciated.

## Ways to Contribute

- **Report bugs:** Open a [Bug Report](https://github.com/TBG101/Remote-Desktop-Shutdown-Windows/issues/new?template=bug_report.yml).
- **Suggest features:** Open a [Feature Request](https://github.com/TBG101/Remote-Desktop-Shutdown-Windows/issues/new?template=feature_request.yml).
- **Submit pull requests:** Fix issues, add enhancements, or improve docs.

> For security vulnerabilities, please follow [SECURITY.md](SECURITY.md) instead of opening a public issue.

## Development Setup

### Prerequisites

- **Node.js** (v20 or later) and `npm`
- **Rust** (stable toolchain via [rustup](https://rustup.rs/))
- **Tauri v2 system dependencies** — see the [Tauri Prerequisites Guide](https://v2.tauri.app/start/prerequisites/) for your OS
- *(Optional, for Android builds)* **Android Studio / SDK / NDK** and Java 17+

### Getting Started

1. Fork the repository and clone your fork:
   ```bash
   git clone https://github.com/<your-username>/Remote-Desktop-Shutdown-Windows.git
   cd Remote-Desktop-Shutdown-Windows
   ```
2. Install frontend dependencies:
   ```bash
   npm install
   ```
3. Run the desktop app in development mode:
   ```bash
   npm run tauri dev
   ```

## Verification & Code Quality

Before opening a pull request, please ensure all checks pass locally:

```bash
# TypeScript type-check + Vite production build
npm run build

# Rust formatting, linting, and unit tests
cd src-tauri
cargo fmt --check
cargo clippy --all-targets
cargo test
```

## Pull Request Process

1. Create a feature or fix branch from `main`:
   ```bash
   git checkout -b feat/short-description
   ```
2. Follow [Conventional Commits](https://www.conventionalcommits.org/) for commit messages (e.g., `feat: add ...`, `fix: resolve ...`, `docs: update ...`).
3. Keep pull requests focused and reasonably sized.
4. Fill out the pull request template and reference any related issue (e.g., `Closes #123`).

## Community

By participating in this project, you agree to abide by our [Code of Conduct](CODE_OF_CONDUCT.md).
