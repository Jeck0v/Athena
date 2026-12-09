# 0006. Run the generated files in Docker in CI

- Date: 2026-12-09
- Status: Accepted

## Context

Tests check the YAML Athena writes (keys, values), not that Docker accepts it. A wrong Compose
key, a context that breaks `docker compose`, or a default healthcheck that never passes in its
image would ship unnoticed: the user finds out at `docker compose up`.

## Decision

The `compose` job in `test.yml` (Ubuntu, Docker preinstalled) runs `scripts/check-compose.sh`:

- `docker compose config --quiet` on the output of every `examples/*.ath` (the Compose schema);
- `docker compose up --wait` on `tests/fixtures/compose_smoke.ath` (postgres, mariadb, redis,
  nginx depending on them): every default probe must pass, `service_healthy` must resolve.

The script also writes a table to the job summary: per example, lines of `.ath` against lines of
the Compose file (blank lines and comments excluded), and the share saved.

Rejected:
- Validate against the Compose JSON schema in a Rust test: a new dependency, and it would not
  catch a probe that fails in its image.
- `up` every example: they build from Dockerfiles that do not exist and pull dozens of images.

## Consequences

- A new probe in `KNOWN_IMAGES` should get a service in `compose_smoke.ath`, or it is not run.
- Only Ubuntu runs it (Windows runners have no Linux containers). Locally, the script needs
  Docker; without it, it prints the table only.
- The "lines saved" figure compares with a hand-written file with the same content. Someone who
  writes no healthchecks or labels would write fewer lines.
