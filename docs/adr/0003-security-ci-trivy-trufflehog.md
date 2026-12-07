# 0003. Security CI with Trivy and TruffleHog, actions pinned by SHA

- Date: 2026-12-07
- Status: Accepted

## Context

CI only built and tested. Nothing checked the dependencies for known CVEs, or the commits for
leaked secrets. In March 2026, `aquasecurity/trivy-action` tags were hijacked in a supply-chain
attack: workflows using a tag ran attacker code.

## Decision

Add `.github/workflows/security.yml`, on push and PR to `main`, every Monday, and on demand:
- **Trivy** scans `Cargo.lock` and fails on fixable HIGH/CRITICAL CVEs.
- **TruffleHog** scans the commits of the push or PR (full history on schedule) and fails on
  verified or unverifiable secrets.

Every third-party action (`trivy-action`, `trufflehog`, `rust-cache`) is pinned to a full commit
SHA, with the version in a comment. The TruffleHog Docker image is pinned too (`version:`).
The token is read-only (`permissions: contents: read`).

Rejected:
- Tags (`@v0.36.0`, `@main`): can be moved to malicious code, as happened to trivy-action.
- Trivy secret scanning: TruffleHog verifies secrets against their APIs, so fewer false alarms.
- SARIF upload to GitHub code scanning: needs `security-events: write`; a failing job is enough here.

## Consequences

- A new CVE in a dependency can fail CI without a code change (Monday run): update `Cargo.lock`.
- Pinned versions do not update themselves: bump SHA and comment together, checking the release
  notes first.
