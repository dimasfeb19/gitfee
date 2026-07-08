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
export GITFEE_PUSH_USER := "dev"
export GITFEE_PUSH_TOKEN := "dev" # local-only dev push credential
export GITFEE_PUSH_CREATE := "true" # push to a new <owner>/<repo> creates it
export GITFEE_WEB_AUTHOR_NAME := "gitfee-web"
export GITFEE_WEB_AUTHOR_EMAIL := "web@gitfee.local" # author for commits made in the web editor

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

# Start the postgres dev database (compose.yml).
[group("infra")]
db-up:
    @docker compose up -d

# Stop the postgres dev database.
[group("infra")]
db-down:
    @docker compose down

# Seed a demo bare repo at data/repos/<owner>/<name>.git for local browsing.
[group("infra")]
seed OWNER="demo" NAME="hello":
    #!/usr/bin/env bash
    set -euo pipefail
    repo="data/repos/{{ OWNER }}/{{ NAME }}.git"
    if [ -d "$repo" ]; then echo "$repo already exists"; exit 0; fi
    mkdir -p "data/repos/{{ OWNER }}"
    git init -q --bare "$repo"
    tmp="$(mktemp -d)"
    git clone -q "$repo" "$tmp"
    cd "$tmp"
    printf '# %s\n\nSeeded demo repo.\n' "{{ NAME }}" > README.md
    git add .
    git -c user.email=demo@gitfee.dev -c user.name=Demo commit -q -m "initial commit"
    git branch -M main
    git push -q origin main
    echo "seeded $repo"
