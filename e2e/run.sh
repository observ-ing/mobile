#!/usr/bin/env bash
# Run a command, normally `maestro test ...`, with the fake appview serving
# on 127.0.0.1:8787, and stop the fake afterwards. Its log is kept when the
# command fails.
set -euo pipefail
cd "$(dirname "$0")/.."

if curl -fsS -o /dev/null http://127.0.0.1:8787/ 2>/dev/null \
  || lsof -nP -iTCP:8787 -sTCP:LISTEN >/dev/null; then
  echo "Something is already serving on port 8787; stop it first." >&2
  exit 1
fi
cargo build --quiet --package fake-appview
# A template rather than -t, which GNU mktemp reads differently.
log=$(mktemp "${TMPDIR:-/tmp}/fake-appview.XXXXXX")
"${CARGO_TARGET_DIR:-target}/debug/fake-appview" --port 8787 2>"$log" &
fake=$!
trap 'kill "$fake" 2>/dev/null || true' EXIT

ready=false
for _ in $(seq 50); do
  kill -0 "$fake" 2>/dev/null || { cat "$log" >&2; exit 1; }
  if curl -fsS -o /dev/null http://127.0.0.1:8787/fake/state 2>/dev/null; then
    ready=true
    break
  fi
  sleep 0.1
done
if ! $ready; then
  echo "The fake appview didn't answer on port 8787:" >&2
  cat "$log" >&2
  exit 1
fi

if "$@"; then
  rm -f "$log"
else
  status=$?
  echo "The fake appview's log is in $log" >&2
  exit "$status"
fi
