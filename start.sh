#!/usr/bin/env bash
# ketzero (alias qsim4) is a CLI: no server, no database. start.sh builds it, runs the self-check and reports DONE.
# CLI_PORT is reserved and unused (nothing listens): ${CLI_PORT:-18700}
set -e
cd "$(dirname "$0")"
ROOT="$PWD"
if [ -n "${QSIM4_BIN:-}" ]; then
  case "$QSIM4_BIN" in /*) BIN="$QSIM4_BIN" ;; *) BIN="$ROOT/$QSIM4_BIN" ;; esac
else
  export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}"
  cargo build --release --offline --quiet || cargo build --release --quiet
  case "$CARGO_TARGET_DIR" in /*) T="$CARGO_TARGET_DIR" ;; *) T="$ROOT/$CARGO_TARGET_DIR" ;; esac
  BIN="$T/release/ketzero"
fi
"$BIN" examples check
echo "DONE cli README.md"
