#!/usr/bin/env bash
# Print the UDID of the "Observing E2E" simulator, booted, creating it first
# if there isn't one. End-to-end runs wipe the app's data, so they get a
# simulator of their own.
set -euo pipefail
name="Observing E2E"

udid=$(xcrun simctl list devices --json \
  | jq -r --arg name "$name" \
    '[.devices[][] | select(.name == $name and .isAvailable)][0].udid // empty')
if [ -z "$udid" ]; then
  # A numbered iPhone on the newest runtime that has one.
  read -r device_type runtime <<<"$(xcrun simctl list runtimes --json | jq -r '
    [.runtimes[] | select(.platform == "iOS" and .isAvailable)
      | {runtime: .identifier, type: ([.supportedDeviceTypes[]
          | select(.name | test("^iPhone [0-9]+( Pro)?$"))][0].identifier)}
      | select(.type)]
    | last | "\(.type) \(.runtime)"')"
  udid=$(xcrun simctl create "$name" "$device_type" "$runtime")
fi
xcrun simctl bootstatus "$udid" -b >/dev/null
echo "$udid"
