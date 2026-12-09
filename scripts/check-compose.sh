#!/usr/bin/env bash
# What Athena writes must work in Docker, not only look right:
#   1. every examples/*.ath gives a file `docker compose config` accepts;
#   2. tests/fixtures/compose_smoke.ath starts and every default healthcheck passes.
# Also prints, per example, how many lines the .ath saves over the Compose file it replaces
# (to $GITHUB_STEP_SUMMARY in CI). Without Docker, only the table is printed.
# Usage: scripts/check-compose.sh   (after cargo build)
set -euo pipefail
shopt -s inherit_errexit  # a failed build inside $(...) must stop the script
athena=$PWD/target/debug/athena
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
docker=false
if command -v docker > /dev/null; then docker=true; else echo "No Docker: table only" >&2; fi

# Lines a person writes and reads: no blank lines, no comments
count() { grep -cvE '^[[:space:]]*($|#|//)' "$1"; }

# Builds $1 into $out/<name>/docker-compose.yml, with its build contexts (Compose needs them)
build() {
    local dir=$out/$(basename "$1" .ath)
    mkdir -p "$dir"
    "$athena" build "$1" -o "$dir/docker-compose.yml" > /dev/null
    sed -n 's/^ *context: //p' "$dir/docker-compose.yml" | (cd "$dir" && xargs -r mkdir -p)
    echo "$dir/docker-compose.yml"
}

# Compose's own validation of $1 (built from $2). Its output, mostly warnings about host
# variables the examples leave unset, is shown only on failure.
compose_config() {
    local log
    log=$(docker compose -f "$1" config --quiet 2>&1) || {
        echo "::error file=$2::$2: docker compose config rejects the generated file" >&2
        echo "$log" >&2
        return 1
    }
}

# Validates every example and prints the Markdown table
check_examples() {
    local total_ath=0 total_yml=0 compose ath yml
    echo "| Example | .ath lines | Compose lines | Lines saved |"
    echo "|---|---:|---:|---:|"
    for file in examples/*.ath; do
        compose=$(build "$file")
        if $docker; then compose_config "$compose" "$file"; fi
        ath=$(count "$file") yml=$(count "$compose")
        total_ath=$((total_ath + ath)) total_yml=$((total_yml + yml))
        echo "| $(basename "$file") | $ath | $yml | $((100 - 100 * ath / yml))% |"
    done
    echo "| **Total** | $total_ath | $total_yml | $((100 - 100 * total_ath / total_yml))% |"
}
check_examples | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"

$docker || exit 0
smoke=$(build tests/fixtures/compose_smoke.ath)
if ! docker compose -f "$smoke" up --detach --wait --wait-timeout 180; then
    docker compose -f "$smoke" ps --all
    docker compose -f "$smoke" logs
    docker compose -f "$smoke" down --volumes
    exit 1
fi
docker compose -f "$smoke" down --volumes
echo "Smoke stack started healthy"
