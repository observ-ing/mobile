#!/usr/bin/env bash
# Run the flows in e2e/ with Maestro, given as the first argument, passing it
# the rest of the arguments, then run the ones that failed again, up to
# E2E_RETRIES more times (none unless it's set). On a slow emulator or
# simulator, as on CI, a flow can fail with no fault in the app.
set -euo pipefail
cd "$(dirname "$0")/.."
maestro=$1
shift
retries=${E2E_RETRIES:-0}

# A template rather than -t, which GNU mktemp reads differently.
report=$(mktemp "${TMPDIR:-/tmp}/maestro-report.XXXXXX")
trap 'rm -f "$report"' EXIT

flows=(e2e)
attempt=0
while true; do
  if "$maestro" test "$@" --format junit --output "$report" "${flows[@]}"; then
    exit 0
  fi
  [ "$attempt" -lt "$retries" ] || exit 1
  attempt=$((attempt + 1))

  # The files of the flows that didn't succeed. Without any, as when Maestro
  # stopped before writing its report, the same flows run again.
  failed=()
  while read -r file; do
    failed+=("$file")
  done < <(sed -n 's/.*<testcase [^>]*file="\([^"]*\)"[^>]*status="\([A-Z_]*\)".*/\2 \1/p' \
    "$report" | awk '$1 != "SUCCESS" { print $2 }')
  if [ ${#failed[@]} -gt 0 ]; then
    flows=("${failed[@]}")
  fi
  echo "Running ${#flows[@]} failed flow(s) again (retry $attempt of $retries)" >&2
done
