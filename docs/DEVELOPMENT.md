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

## Shortcuts

| Makefile (Linux/macOS) | build.ps1 (Windows) | Does |
|---|---|---|
| `make build` | `.\build.ps1 build` | release build |
| `make test` | `.\build.ps1 test` | `cargo test` |
| `make dev` | `.\build.ps1 dev` | build, test, `athena info` |
| `make install` | `.\build.ps1 install` | `cargo install --path .` |
| `make demo` | `.\build.ps1 demo` | install, then build a demo `.ath` in the current directory |
| `make check-install` | `.\build.ps1 check-install` | is `athena` on the PATH? |
| `make clean` / `make uninstall` | `.\build.ps1 clean` / `uninstall` | |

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
