#!/bin/sh
# Builds the Worker for `wrangler deploy` (wrangler.toml's [build] command runs this).
# Cloudflare's build image has no Rust, so on Workers Builds (it sets WORKERS_CI=1) this installs it first.
# Anywhere else a missing cargo is an error: this never installs a toolchain on your own machine.
set -eu
cd "$(dirname "$0")"

if ! command -v cargo >/dev/null 2>&1; then
  if [ "${WORKERS_CI:-}" != 1 ]; then
    echo "cargo not found: install Rust from https://rustup.rs, then try again" >&2
    exit 1
  fi
  installer=$(mktemp)
  # To a file first: in a pipe, sh would hide a failed or cut-off download.
  curl --proto '=https' --tlsv1.2 -sSf --retry 3 https://sh.rustup.rs -o "$installer"
  sh "$installer" -y --profile minimal --default-toolchain stable --target wasm32-unknown-unknown
  rm -f "$installer"
  . "${CARGO_HOME:-$HOME/.cargo}/env"
fi

cargo install -q worker-build@0.8.7 --locked
worker-build --release
