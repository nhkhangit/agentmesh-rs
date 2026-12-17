# GitFlow Release Process (`v0.1.0` -> `v0.100.0`)

This repository follows strict **GitFlow** across all 100 minor releases:
1. Long-lived branches: `main` (tagged production releases `v0.1.0`..`v0.100.0`) and `develop` (integration branch).
2. Every feature is built on `feature/<slug>`, merged into `develop` via `git merge --no-ff`.
3. Every minor release opens `release/v0.N.0`, bumps `Cargo.toml` workspace version and `CHANGELOG.md`, merges `--no-ff` into `main` with an annotated tag `v0.N.0`, and back-merges `--no-ff` into `develop`.
