# 0002. Refactor after the 2026-12-06 audit

- Date: 2026-12-07
- Status: Accepted

## Context

An audit found bugs that produced wrong output or lost data, plus code that was hard to change:
44 of 88 functions in `src/` over 20 lines, setup code copied across tests, the generator
reading files from disk, and enums converted by hand in both directions.

## Decision

Fix the bugs first, then make the rules enforceable by tooling.

**Behavior changes (visible to users)**
- The output is deterministic: no `athena.generated` date label, maps are `BTreeMap`/`IndexMap`. Same `.ath`, same bytes.
- Healthchecks are added only for images with a known probe (`pg_isready`, `redis-cli ping`, `mysqladmin`, `mongosh`...). Web apps and proxies get one only from `HEALTH-CHECK`: `curl` is missing from most slim images.
- The image type comes from the exact base name (`docker.io/library/postgres:15` → `postgres`), not a substring (`mongo` was detected as `go`).
- `build` without `-o` refuses to overwrite a `docker-compose.yml` that Athena did not generate.
- New errors: duplicate `SERVICE` names, `ENV-VARIABLE "x"` without `NAME=`, `BUILD-ARGS` missing from the Dockerfile next to the output.
- Fixed: `PORT-MAPPING … (udp)` always failed; TCP and UDP on the same port are no longer a conflict.
- Removed: `SECRET` (a plaintext secret in a `.ath` is bad practice), options on named `VOLUME`, `--quiet`, `--validate-only`, the `chrono` dependency.

**Code rules**
- Functions ≤ 20 lines of code, cognitive complexity ≤ 15, ≤ 4 parameters, no `unwrap`/`expect`/`panic!`/indexing in `src/`: `clippy::pedantic` with `-D warnings`, tests included.
- CI runs `fmt --check`, `clippy` and tests on Ubuntu and Windows.
- The generator never touches the disk: the CLI reads the `.ath` and the Dockerfile and passes their content.
- `build` and `validate` share one `compose::validate`. Dependency order and cycle detection use one Kahn sort.
- DSL keywords ↔ enums go through serde `rename_all`. Text → data mappings are `const` tables (`KNOWN_IMAGES`, `RULE_HINTS`).
- Tests use `tests/integration/common.rs` (`build_yaml`, `build_err`) in a tempdir. A long `.ath` goes in `tests/fixtures/`. Every file in `examples/` must build.

Rejected:
- Traits for the generator or the defaults: one implementation each, they would add nothing.
- A rewrite: each fix was a small step, checked by tests.

## Consequences

- Upgrading from before the refactor changes the generated file once (labels, healthchecks, no more `container_name`). Containers are recreated one time by `docker compose up`.
- Breaking for `.ath` files using `SECRET`, `VOLUME <name> (ro)` or a bare `ENV-VARIABLE "value"`: they now get a parse error with a suggestion.
- New code that breaks a rule fails CI, so the codebase cannot drift back.
- `serde_yaml` was later replaced: see ADR 0001.
