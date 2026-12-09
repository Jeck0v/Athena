# 0004. Publish prebuilt binaries on each version tag

- Date: 2026-12-09
- Status: Accepted

## Context

Installing Athena required Rust, a clone and `cargo install`, plus a `Makefile` (Linux/macOS)
and a `build.ps1` (Windows) that wrapped the same `cargo` commands. Most people trying a CLI stop
there. `Cargo.toml` said `0.1.0` while the tags were already at `v1.0.5`.

## Decision

`.github/workflows/release.yml` runs on a `v*` tag: it builds `x86_64-unknown-linux-musl`,
`aarch64-apple-darwin`, `x86_64-apple-darwin` and `x86_64-pc-windows-msvc` (`+crt-static`), and
publishes them with a `SHA256SUMS` file as a GitHub release. The job fails if the tag differs from
the `Cargo.toml` version. Asset names carry no version, so `releases/latest/download/<name>`
always works. `Makefile`, `build.ps1` and `README-Windows.md` are removed. Version set to `2.0.0`:
ADR 0002 removed directives and flags.

Rejected:
- `cargo-dist`: generates a large workflow and installers we do not need yet.
- Third-party actions (toolchain, release upload): `rustup` and `gh` are preinstalled on runners,
  so nothing to pin (ADR 0003).
- glibc Linux build: tied to the runner's glibc; musl is static and runs on any distribution.
- Publishing to crates.io: the name `athena` is taken; revisit with another package name.

## Consequences

- Releasing = bump `Cargo.toml`, merge, push the tag (see `docs/DEVELOPMENT.md`).
- No Linux ARM binary: add `ubuntu-24.04-arm` / `aarch64-unknown-linux-musl` if someone asks.
- The workflow cannot be tested locally: the first tag is its first run.
