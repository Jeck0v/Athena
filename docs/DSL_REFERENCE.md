# DSL Reference

`athena info --directives` prints the same list from the binary.

## File Structure

```
DEPLOYMENT-ID my_project        // optional: project name (default athena-project)
VERSION-ID 1.0.0                // optional: written in the header comment only

ENVIRONMENT SECTION             // optional
NETWORK-NAME app_net            // services join the first network declared
VOLUME db_data                  // named volume, local driver

SERVICES SECTION                // required

SERVICE api
IMAGE-ID node:20-alpine
END SERVICE
```

Comments: `// line` and `/* block */`. Lines starting with `#` are not comments.

The Compose project `name:` is `DEPLOYMENT-ID` in lowercase with `_` → `-`.
Without `NETWORK-NAME`, every service joins a bridge network `<project>_network`.

## Environment Section

| Directive | Example |
|---|---|
| `NETWORK-NAME <name> [options]` | `NETWORK-NAME app_net DRIVER OVERLAY ATTACHABLE TRUE` |
| `VOLUME <name>` | `VOLUME db_data` |

Network options: `DRIVER BRIDGE|OVERLAY|HOST|NONE` (default `BRIDGE`),
`ATTACHABLE TRUE|FALSE`, `ENCRYPTED TRUE|FALSE` (`driver_opts: {encrypted: "true"}`),
`INGRESS FALSE`. `INGRESS TRUE` is an error: Compose cannot create an ingress network, and Swarm
already routes published ports through its own.

## Service Directives

| Directive | Example | Compose output |
|---|---|---|
| `IMAGE-ID` | `IMAGE-ID postgres:15` | `image:`. Without it: `build: .` from `./Dockerfile` |
| `BUILD-ARGS` | `BUILD-ARGS NODE_ENV="production" PORT="3000"` | `build.args` (the image, if any, is ignored) |
| `BUILD-CONTEXT` | `BUILD-CONTEXT ./api` | `build.context: ./api`: builds `./api/Dockerfile`, relative to the generated file (the image, if any, is ignored) |
| `PORT-MAPPING` | `PORT-MAPPING 53 TO 53 (udp)` | `53:53/udp`. Protocol optional, `tcp` by default |
| `ENV-VARIABLE` | `ENV-VARIABLE {{DATABASE_URL}}` | `DATABASE_URL=${DATABASE_URL}` (from the host) |
| `ENV-VARIABLE` | `ENV-VARIABLE "LOG_LEVEL=debug"` | `LOG_LEVEL=debug`. `NAME=` is required |
| `COMMAND` | `COMMAND "npm start"` | `command:` |
| `VOLUME-MAPPING` | `VOLUME-MAPPING "./conf" TO "/etc/app" (ro)` | `./conf:/etc/app:ro`. Options `ro`, `rw`, `z`, `Z`. A source that is not a path (`db_data`) is a named volume: declare it with `VOLUME` |
| `DEPENDS-ON` | `DEPENDS-ON database` | `depends_on:` (one directive per dependency). Waits for `service_healthy` when the dependency has a healthcheck |
| `HEALTH-CHECK` | `HEALTH-CHECK "curl -f http://localhost/health"` | `healthcheck:` with `CMD-SHELL` |
| `RESTART-POLICY` | `RESTART-POLICY on-failure` | `always`, `unless-stopped`, `on-failure`, `no` |
| `RESOURCE-LIMITS` | `RESOURCE-LIMITS CPU "0.5" MEMORY "512M"` | `deploy.resources.limits` |

Values: quote them when they contain spaces, or when they would be a keyword (`TO`, `END`...).
`BUILD-ARGS` names must be declared by an `ARG` in the service's `Dockerfile` (next to the generated
file, or in its `BUILD-CONTEXT` directory);
no Dockerfile there means no check.

## Docker Swarm Directives

| Directive | Example |
|---|---|
| `REPLICAS` | `REPLICAS 3` |
| `UPDATE-CONFIG` | `UPDATE-CONFIG PARALLELISM 1 DELAY 10s FAILURE-ACTION ROLLBACK MONITOR 60s MAX-FAILURE-RATIO 0.2` |
| `SWARM-LABELS` | `SWARM-LABELS tier="api" env="prod"` |

All `UPDATE-CONFIG` options are optional. `FAILURE-ACTION`: `CONTINUE`, `PAUSE`, `ROLLBACK`.
Any Swarm directive also adds `deploy.restart_policy` (`on-failure`, 5s delay, 3 attempts, 120s window).

## Defaults by Service Type

| Service Type | Image base names | Restart Policy | Healthcheck interval / timeout / retries / start |
|---|---|---|---|
| **Database** | `postgres`, `mysql`, `mariadb`, `mongo`, `mongodb-community-server` | `always` | 10s / 5s / 5 / 60s |
| **Cache** | `redis`, `memcached` | `always` | 15s / 3s / 3 / 20s |
| **Proxy** | `nginx`, `httpd`, `apache`, `traefik`, `haproxy` | `always` | 20s / 5s / 3 / 30s |
| **WebApp** | `node`, `python`, `php`, `ruby`, `golang`, `openjdk` | `unless-stopped` | 30s / 10s / 3 / 40s |
| **Generic** | anything else, or no image | `unless-stopped` | 30s / 10s / 3 / 40s |

Detection compares the image's base name exactly: registry, namespace, tag and digest are
ignored (`docker.io/library/postgres:15` → `postgres`), so `postgres-exporter` is Generic.
`RESTART-POLICY` overrides the default.

Automatic healthchecks are only generated for images whose probe tool is known:
`postgres` (`pg_isready`), `mysql` (`mysqladmin ping`), `mariadb` (`mariadb-admin ping`),
`redis` (`redis-cli ping`) and `mongo` (`mongosh`). Other services get one only from an explicit
`HEALTH-CHECK`, with the timings of their type.

Every service also gets the labels `athena.project`, `athena.service` and `athena.type`.
