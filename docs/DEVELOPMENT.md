# Development

## Before pushing

Run what CI runs (Ubuntu and Windows):

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Clippy is strict (`pedantic`): functions ≤ 20 lines, cognitive complexity ≤ 15, ≤ 4 parameters,
no `unwrap`/`expect`/`panic!`/indexing in `src/`. Design for it up front.

Install your local build with `cargo install --path .`.

## Releasing

1. Set `version` in `Cargo.toml` (semver: a removed directive or flag is a major bump) and run `cargo build` to update `Cargo.lock`.
2. Merge to `main`, then tag that commit: `git tag v2.0.0 && git push origin v2.0.0`.
3. `release.yml` builds Linux, macOS and Windows binaries and publishes the GitHub release.
   It fails if the tag differs from the `Cargo.toml` version.

## Adding or changing a directive

Always these places, in this order:
1. `src/athena/parser/grammar.pest`: a **named** rule (a pest literal creates no inner pair).
2. `src/athena/parser/ast.rs`: the field.
3. `src/athena/parser/parser.rs`: `parse_service_item` (or the environment section).
4. `src/athena/generator/defaults.rs`: the Compose output.
5. `const DIRECTIVES` in `src/cli/commands.rs`, [DSL Reference](DSL_REFERENCE.md), and an
   integration test (see [Testing](TESTING.md)).

## Contributing

1. Branch from `main`.
2. Change the code with its tests; every file in `examples/` must still build.
3. A notable technical decision gets an ADR in `docs/adr/` (English, from `0000-template.md`).
4. Open a pull request: CI must pass.
