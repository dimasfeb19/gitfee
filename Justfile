# Gitfee dev commands. Run `just` (or `just --list`) to see everything.
set unstable

# --- config ---

WEB_PACKAGE_MANAGER := "bun" # web package manager
WEB_PACKAGE_XMANAGER := "bunx" # web package runner (npx-equivalent)
API_PACKAGE_MANAGER := "cargo" # api package manager

HOST := "127.0.0.1"
API_PORT := "4483" # uncommon dev port for the Rust API server
WEB_PORT := "4484" # uncommon dev port for the Next.js web server

# Environment shared by every recipe. Real env vars take precedence over
# web/.env.local, so `just` keeps web -> api wired on the ports above.
export GITFEE_ADDR := HOST + ":" + API_PORT
export GITFEE_REPOS_ROOT := "./data/repos"
export GITFEE_API_URL := "http://" + HOST + ":" + API_PORT
export GITFEE_CLONE_BASE_URL := "http://" + HOST + ":" + API_PORT
export PORT := WEB_PORT # Next.js dev/start binds this
export GITFEE_PUSH_CREATE := "true" # git push to a new <owner>/<repo> creates it (owned by the token user)
export GITFEE_DATABASE_URL := "sqlite://./data/gitfee.db?mode=rwc"
export GITFEE_SESSION_BACKEND := "sql" # sql | redis
export GITFEE_REDIS_URL := "redis://" + HOST + ":6399"
export GITFEE_SESSION_TTL_SECS := "604800" # 7 days; also the web session-cookie max-age
export GITFEE_SSH_ADDR := HOST + ":4487" # uncommon dev port for the embedded ssh server
export GITFEE_SSH_HOST_KEY_PATH := "data/ssh/host_ed25519"
export GITFEE_SSH_CLONE_BASE := "ssh://git@" + HOST + ":4487"

# Run the API and web dev servers together.
[parallel]
default: api web-with-wait-for-api

# --- web (Next.js) ---

# Run a web package.json script (default: dev). Binds PORT (see config above).
[group("web")]
web TARGET="dev" *FLAGS:
    @cd web && {{ WEB_PACKAGE_MANAGER }} run {{ TARGET }} {{ FLAGS }}

# Run the web dev server with `wait-for` to ensure the API is ready.
[group("web")]
web-with-wait-for-api:
    #!/usr/bin/env bash

    if command -v nc >/dev/null 2>&1; then
        until nc -z {{ HOST }} {{ API_PORT }} >/dev/null 2>&1; do
            sleep 1
        done
    elif command -v lsof >/dev/null 2>&1; then
        until lsof -iTCP:{{ API_PORT }} -sTCP:LISTEN >/dev/null 2>&1; do
            sleep 1
        done
    else
        sleep 2
    fi
    just web

# Typecheck the web app (no build needed).
[group("web")]
web-check:
    @cd web && {{ WEB_PACKAGE_XMANAGER }} tsc --noEmit

# --- api (Rust) ---

# Run a workspace crate (default: gitfee-server) with `cargo <target>` (default: run).
# `PACKAGE=server` is an alias for `gitfee-server`.
[group("api")]
api PACKAGE="server" TARGET="run" *FLAGS:
    @{{ API_PACKAGE_MANAGER }} {{ TARGET }} -p {{ if PACKAGE == "server" { "gitfee-server" } else { PACKAGE } }} {{ FLAGS }}

# --- workspace checks ---

# Run the rust test suite.
[group("check")]
test *FLAGS:
    @cargo test {{ FLAGS }}

# Run the gitfee-db suite against a real postgres (everything else is sqlite).
# Needs docker. The db is dropped and recreated each run.
[group("check")]
test-pg: db-up
    # -h forces TCP. Without it pg_isready answers over the unix socket, which
    # the image's init-time temporary server also listens on - so a cold volume
    # would report ready while the real server is still restarting.
    @until docker compose exec -T postgres pg_isready -h 127.0.0.1 -U gitfee -q; do sleep 0.3; done
    @docker compose exec -T postgres psql -U gitfee -d postgres -q -c 'DROP DATABASE IF EXISTS gitfee_test'
    @docker compose exec -T postgres psql -U gitfee -d postgres -q -c 'CREATE DATABASE gitfee_test'
    @GITFEE_TEST_DATABASE_URL='postgres://gitfee:gitfee@127.0.0.1:5437/gitfee_test' cargo test -p gitfee-db

# Lint every crate and target with clippy.
[group("check")]
lint:
    @cargo clippy --workspace --all-targets

# Format the whole workspace.
[group("check")]
fmt:
    @cargo fmt --all

# Run the full gate: rust tests + clippy + web typecheck.
[group("check")]
check: test lint web-check

# --- infra / helpers ---

# Start the dev databases (postgres + redis) from compose.yml.
[group("infra")]
db-up:
    @docker compose up -d

# Stop the dev databases (postgres + redis) from compose.yml.
[group("infra")]
db-down:
    @docker compose down

# Seed a demo user + repo via the authenticated API, then push an initial commit.
# Requires the API to be running (`just api`) and `jq`/`curl` on PATH.
[group("infra")]
seed OWNER="demo" NAME="hello":
    #!/usr/bin/env bash
    set -euo pipefail
    api="${GITFEE_API_URL:-http://127.0.0.1:4483}"
    curl -sf -X POST "$api/auth/register" -H 'content-type: application/json' \
      -d '{"username":"{{ OWNER }}","email":"{{ OWNER }}@gitfee.dev","password":"demo-password"}' \
      >/dev/null 2>&1 || true
    token="$(curl -sf -X POST "$api/auth/login" -H 'content-type: application/json' \
      -d '{"username":"{{ OWNER }}","password":"demo-password"}' | jq -r .token)"
    if [ -z "${token:-}" ] || [ "$token" = "null" ]; then
        echo "login failed - is the API running? (run 'just api' first)"; exit 1
    fi
    code="$(curl -s -o /dev/null -w '%{http_code}' -X POST "$api/api/repos" \
      -H "authorization: Bearer $token" -H 'content-type: application/json' \
      -d '{"name":"{{ NAME }}"}')"
    if [ "$code" != "201" ] && [ "$code" != "409" ]; then
        echo "create repo failed (HTTP $code)"; exit 1
    fi
    pat="$(curl -sf -X POST "$api/auth/tokens" \
      -H "authorization: Bearer $token" -H 'content-type: application/json' \
      -d '{"name":"seed"}' | jq -r .token)"
    if [ -z "${pat:-}" ] || [ "$pat" = "null" ]; then
        echo "token creation failed - is the API running?"; exit 1
    fi
    clone_url="$api/{{ OWNER }}/{{ NAME }}.git"
    push_url="$(printf '%s' "$api" | sed "s#://#://x-access-token:$pat@#")/{{ OWNER }}/{{ NAME }}.git"
    tmp="$(mktemp -d)"
    git clone -q "$clone_url" "$tmp"
    cd "$tmp"
    if git rev-parse HEAD >/dev/null 2>&1; then echo "{{ OWNER }}/{{ NAME }} already seeded"; exit 0; fi
    printf '# %s\n\nSeeded demo repo.\n' "{{ NAME }}" > README.md
    git add .
    git -c user.email={{ OWNER }}@gitfee.dev -c user.name={{ OWNER }} commit -q -m "initial commit"
    git branch -M main
    git push -q "$push_url" main
    echo "seeded {{ OWNER }}/{{ NAME }}"
