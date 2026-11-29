# Releasing `arduino-router`

Releases are published to [crates.io](https://crates.io/crates/arduino-router) via GitHub Actions using **crates.io Trusted Publishing** (OIDC short-lived tokens, no long-lived API tokens stored in GitHub Secrets).

## How the Workflow Works

- [`.github/workflows/publish.yml`](../.github/workflows/publish.yml) triggers on any semver tag push matching `v*.*.*`.
- **Job 1 (`ci`):** Calls [`.github/workflows/ci.yml`](../.github/workflows/ci.yml) (`workflow_call`) to run `cargo fmt --check`, `cargo clippy --all-features --all-targets -- -D warnings`, feature matrix checks, tests, and `RUSTDOCFLAGS="-D warnings" cargo doc`.
- **Job 2 (`publish`):** Runs in the `crates-io` GitHub Environment with minimal permissions (`contents: read`, `id-token: write`):
  1. Verifies that the pushed tag (stripped of `v`) matches `version` in [`Cargo.toml`](../Cargo.toml).
  2. Exchanges the GitHub OIDC token for a short-lived crates.io token via `rust-lang/crates-io-auth-action@v1` (auto-revoked in the action's post step).
  3. Runs `cargo publish` *(without `--locked`, since `Cargo.lock` is gitignored)*.
- **Job 3 (`github-release`):** After `publish` succeeds, creates the matching GitHub Release (`arduino-router vX.Y.Z`) with auto-generated release notes and a crates.io link (`permissions: contents: write`).

## Release Checklist

1. Run local checks:
   ```sh
   cargo fmt --check
   cargo clippy --all-features --all-targets -- -D warnings
   cargo test --no-default-features
   cargo test --all-features
   RUSTDOCFLAGS="-D warnings" cargo doc --no-default-features --no-deps
   RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
   RUSTDOCFLAGS="-D warnings" cargo doc --all-features --no-deps
   ```
2. Bump `version` in [`Cargo.toml`](../Cargo.toml).
3. Commit to `main`, create a matching tag, and push both:
   ```sh
   git add Cargo.toml
   git commit -m "chore: bump vX.Y.Z"
   git tag vX.Y.Z
   git push origin main vX.Y.Z
   ```
4. Monitor the workflow run in GitHub Actions (`Publish to crates.io`).

## Trusted Publishing Configuration Reference

- **GitHub Environment:** `crates-io` (Settings → Environments → `crates-io`; optionally restrict deployment tags to `v*.*.*`).
- **crates.io Trusted Publishing:**
  - Repository owner: `manchoz`
  - Repository name: `arduino-router-rs`
  - Workflow filename: `publish.yml`
  - Environment name: `crates-io`
