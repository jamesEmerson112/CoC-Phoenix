#!/usr/bin/env bash
# Starts Postgres and the play table so phones on the same local network can join.
#
# Settings come from the environment. BIND_ADDR is 0.0.0.0:8080 when unset, which accepts
# connections from the local network. KEEPER_KEY is the key for the Keeper's screen. When it
# is unset the server makes a new one at every start and prints it. RUST_LOG is info when
# unset, which keeps the two screens' requests out of the log.

set -euo pipefail

cd "$(dirname "$0")/.."
docker compose up -d --wait
export BIND_ADDR="${BIND_ADDR:-0.0.0.0:8080}"
export RUST_LOG="${RUST_LOG:-info}"
exec cargo run --bin coc-phoenix-backend
