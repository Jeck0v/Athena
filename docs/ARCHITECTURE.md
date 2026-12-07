# Architecture

One binary, no state, no network: read a `.ath` file, write a Compose file.

## Data flow

```
.ath ─> parser/grammar.pest (pest) ─> parser/parser.rs ─> parser/ast.rs (AthenaFile)
     ─> generator/compose.rs   validate: duplicates, dependencies, cycles, ports, BUILD-ARGS
                               + topological sort of the services
     ─> generator/defaults.rs  compose_service: AST Service -> ComposeService
                               (healthcheck, restart, labels, deploy)
     ─> yaml_serde ─> blank lines between services + header comment ─> file
```

## Source layout

```
src/
├── main.rs              entry point: runs the CLI, prints errors with a hint
├── lib.rs               the crate: cli + athena modules
├── cli/
│   ├── args.rs          clap definitions (build, validate, info, -v)
│   ├── commands.rs      command dispatch; reads the .ath and the Dockerfile, writes the output
│   └── utils.rs         auto-detection of the .ath file in the current directory
└── athena/
    ├── parser/          grammar.pest, ast.rs, parser.rs (pest pairs -> AST, error hints)
    ├── generator/       compose.rs (validate, sort, render), defaults.rs (per-service defaults)
    ├── dockerfile.rs    ARG names of a Dockerfile's content, for the BUILD-ARGS check
    └── error.rs         AthenaError, ParseError (line/column + suggestion), ValidationError
```

Tests: see [Testing](TESTING.md). Decisions and their reasons: [ADRs](adr/).

## Design rules

- **The generator never touches the disk.** The CLI reads the `.ath` file and the `Dockerfile` next
  to the output (where Compose resolves `build.context: .`) and passes their content.
- **One validation.** `build` and `validate` call the same `compose::validate`.
- **Deterministic output.** Serialized maps are `BTreeMap` or `IndexMap`, never `HashMap`; no dates.
- **Tables, not `match` chains.** Image types and probes (`KNOWN_IMAGES`), parse error hints
  (`RULE_HINTS`): adding a case is one line.
- **Enums through serde.** DSL keywords and Compose values are the same enum, read and written with
  `#[serde(rename_all)]`, never converted by hand.
- **Enforced by tooling.** `clippy::pedantic` with `-D warnings`: functions ≤ 20 lines, ≤ 4
  parameters, no `unwrap`/`expect`/`panic!`/indexing outside tests (`Cargo.toml` `[lints]`, `clippy.toml`).

## Dependencies

`clap` (CLI), `pest` (grammar), `serde` + `yaml_serde` (YAML, imported as `serde_yaml`),
`indexmap` (ordered services), `thiserror` (errors). Tests: `assert_cmd`, `predicates`,
`tempfile`, `pretty_assertions`.
