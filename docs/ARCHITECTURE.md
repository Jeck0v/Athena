# Architecture

## Core Components

```
athena/
├── src/
│   ├── cli/                    # Command-line interface
│   │   ├── args.rs            # Argument parsing
│   │   ├── commands.rs        # Command implementations  
│   │   └── utils.rs           # CLI utilities
│   ├── athena/                # Core functionality
│   │   ├── parser/            # DSL parsing
│   │   │   ├── grammar.pest   # COBOL-inspired grammar
│   │   │   ├── ast.rs         # Abstract syntax tree
│   │   │   └── parser.rs      # Parser implementation
│   │   ├── generator/         # Docker Compose generation
│   │   │   ├── compose.rs     # validate() + generate_docker_compose()
│   │   │   └── defaults.rs    # compose_service(): AST service -> ComposeService
│   │   ├── dockerfile.rs      # ARG names of a Dockerfile, for BUILD-ARGS checks
│   │   └── error.rs           # AthenaError, ParseError, ValidationError
│   ├── lib.rs                 # The crate (cli + athena modules)
│   └── main.rs                # Entrypoint: uses the lib
├── docs/                      # Documentation
├── tests/                     # Comprehensive test suite
│   ├── integration/           # Integration tests organized by functionality
│   │   ├── common.rs                 # Shared helpers (build_yaml, build_err...)
│   │   ├── cli_commands_test.rs      # CLI command tests
│   │   ├── docker_compose_generation_test.rs # YAML generation tests
│   │   ├── error_handling_test.rs    # Error scenario tests
│   │   └── structural/              # Lightweight structural tests
│   │       ├── basic_structure.rs   # YAML structure validation
│   │       ├── service_configuration.rs # Service config tests
│   │       ├── networking.rs        # Network and dependency tests
│   │       ├── policies.rs          # Restart and health check tests
│   │       ├── formatting.rs        # YAML validity tests
│   │       └── complex_scenarios.rs # Microservices scenarios
│   └── fixtures/              # Test .ath files and configurations
└── examples/                  # Example configurations
```

## Performance Features
- **Fast parsing** using Pest grammar (<1ms)
- **Topological sorting** for dependency resolution, which also detects cycles (no recursion)
- **Memory-efficient** AST representation
- **Deterministic YAML generation**: same input, same bytes (`BTreeMap`/`IndexMap`, no timestamps)

## Security Features
- **Input validation** at parser level
- **No code injection** in generated YAML
- **Safe file handling** with proper error propagation
- **Secure defaults** in generated configurations

## Project Standards
- **Rust 2021 Edition** with latest stable compiler
- **Error handling** using `thiserror` for typed errors
- **CLI framework** using `clap` v4 with derive macros
- **Parsing** using `pest` for grammar-based parsing
- **YAML generation** using `serde_yaml` for safe serialization
- **Testing** using comprehensive integration tests with GitHub Actions CI/CD
- **Test structure** organized by functionality (structural, CLI, error handling)
- **Lightweight testing** approach focusing on logic over format