# Athena

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

Athena turns a short, readable `.ath` file into a complete `docker-compose.yml`.
You describe the services; Athena adds the defaults you would otherwise copy-paste
(healthchecks, restart policies, network, labels, dependency order) and catches mistakes
(port conflicts, unknown or circular dependencies, BUILD-ARGS missing from the Dockerfile)
before any file is written.

One binary, no network, no state: it reads a file and writes a file.

## Example

`app.ath`:

```
DEPLOYMENT-ID MY_APP

SERVICES SECTION

SERVICE backend
PORT-MAPPING 8000 TO 8000
ENV-VARIABLE {{DATABASE_URL}}
DEPENDS-ON database
END SERVICE

SERVICE database
IMAGE-ID postgres:15
END SERVICE
```

`athena build app.ath` writes (excerpt):

```yaml
services:
  database:
    image: postgres:15
    healthcheck:
      test:
      - CMD-SHELL
      - pg_isready -U $${POSTGRES_USER:-postgres}
      interval: 10s
      retries: 5
    restart: always
    networks:
    - my_app_network

  backend:
    build:              # no IMAGE-ID: built from ./Dockerfile
      context: .
      dockerfile: Dockerfile
    ports:
    - 8000:8000
    environment:
    - DATABASE_URL=${DATABASE_URL}
    depends_on:
    - database
    restart: unless-stopped
```

Everything Athena adds is in the output: review it, commit it, run `docker compose up`.
The same `.ath` always produces the same bytes.

## Installation

Requires [Rust](https://rustup.rs/) (stable).

```bash
git clone https://github.com/Jeck0v/Athena
cd Athena
cargo install --path .
```

Windows: same commands in PowerShell, or `.\build.ps1 install` (see [README-Windows.md](README-Windows.md)).

## Usage

```bash
athena build app.ath              # write docker-compose.yml
athena build app.ath -o prod.yml  # choose the output file
athena validate app.ath           # run every check, write nothing
athena info --directives          # list the DSL directives
```

With no file given, Athena uses the single `.ath` file in the current directory.
It refuses to overwrite a `docker-compose.yml` it did not generate.

## Documentation

- [DSL Reference](docs/DSL_REFERENCE.md): every directive, Docker Swarm included
- [Features](docs/FEATURES.md): what Athena adds and checks
- [Examples](examples/): ready-to-build `.ath` files
- [Error Handling](docs/ERROR_HANDLING.md) · [Installation](docs/INSTALLATION.md) · [Development](docs/DEVELOPMENT.md)
- [Architecture](docs/ARCHITECTURE.md) · [Testing](docs/TESTING.md) · [Decisions (ADR)](docs/adr/)

## License

MIT. See [LICENSE](LICENSE).
