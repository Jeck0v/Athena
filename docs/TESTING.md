# Testing

## Commands

```bash
cargo test                                          # everything (unit + integration)
cargo test --lib                                    # unit tests in src/
cargo test --test integration_tests structural      # fast subset
cargo test --test integration_tests <test_name>     # one test
cargo clippy --all-targets -- -D warnings           # CI lint, tests included
cargo fmt --check
```

CI (`.github/workflows/test.yml`) runs `fmt --check`, `clippy` and `cargo test` on Ubuntu and Windows.
Its `compose` job runs `scripts/check-compose.sh`: every example through `docker compose config`,
and `tests/fixtures/compose_smoke.ath` started for real ([ADR 0006](adr/0006-run-generated-files-in-docker-in-ci.md)).
The job summary shows the lines each `.ath` saves over its Compose file.
`.github/workflows/security.yml` runs Trivy (CVEs in `Cargo.lock`) and TruffleHog (leaked secrets),
also every Monday ([ADR 0003](adr/0003-security-ci-trivy-trufflehog.md)).

## Layout

```
src/**                     unit tests (#[cfg(test)]): parser, defaults, compose, dockerfile
tests/integration_tests.rs entry point of the integration crate
tests/integration/
  common.rs                shared helpers (below)
  cli_commands_test.rs     commands, flags, auto-detection, overwrite protection
  docker_compose_generation_test.rs  YAML output, every examples/*.ath builds
  error_handling_test.rs, enhanced_error_handling_test.rs  error messages
  build_args_cli_tests.rs  BUILD-ARGS and BUILD-CONTEXT against Dockerfiles
  swarm_features_test.rs   Swarm directives (calls the library, not the binary)
  structural/              one file per topic: structure, services, networking,
                           policies, formatting, comments, complex scenarios
tests/fixtures/            .ath files (and Dockerfiles) used by the tests
```

## Writing a test

- One test per visible behavior: a YAML output or an error message.
- Use `tests/integration/common.rs`. It runs the binary in a fresh tempdir, so tests never touch
  the repo:
  - `build_yaml(ath) -> Value` / `build_text(ath) -> String`: build must succeed.
  - `build_err(ath) -> String`: build must fail, returns stderr.
  - `athena()` + `write_file(dir, name, content)`: for other commands or flags.
    Always pass `-o <tempdir>/…` or `.current_dir(tempdir)`.
- An `.ath` longer than ~10 lines goes in `tests/fixtures/` (`include_str!`).
- Check what matters (`assert_eq!(web["restart"], "always")`), not whole files: no snapshots.
- Do not test the path prefix: Windows prints `.\app.ath`, Unix `./app.ath`.
- Clippy applies to tests too: functions ≤ 20 lines. Move long inputs to fixtures and long
  expected lists to a `const`.

## Output stability

The generated YAML must stay byte-identical for the same input. When changing the generator or
a dependency (see [ADR 0001](adr/0001-replace-serde-yaml-with-yaml-serde.md)), build every
`examples/*.ath` before and after, and `diff` the results.
