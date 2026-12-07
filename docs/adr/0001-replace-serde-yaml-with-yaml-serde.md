# 0001. Replace `serde_yaml` with `yaml_serde`

- Date: 2026-12-07
- Status: Accepted

## Context

`serde_yaml` was archived by its author in March 2024 (last release 0.9.34). It still works, but it gets no fixes.
Athena only serializes its own structs to YAML, and tests parse the result back into a `Value`.

## Decision

Use `yaml_serde` 0.10, the successor maintained by the YAML Organization ([yaml/yaml-serde](https://github.com/yaml/yaml-serde)).
It is a drop-in replacement, renamed in `Cargo.toml` so the code still says `serde_yaml`:

```toml
serde_yaml = { package = "yaml_serde", version = "0.10" }
```

Rejected:
- `serde_norway`: same API, but a community fork, not the official successor.
- `serde-saphyr`: maintained, but a different API, so a bigger change.
- `serde_yml`: abandoned.

## Consequences

- No Rust code changed. The output of `examples/*.ath` is byte-identical to the `serde_yaml` 0.9 output.
- `unsafe-libyaml` is replaced by `libyaml-rs` in `Cargo.lock`.
- `version = "0.10"` accepts any 0.10.x release: a release could change the formatting without a build error. The formatting tests should catch it. Pin `=0.10.x` if that becomes a problem.
