#!/usr/bin/env bash
# Print the serial of the "Observing_E2E" emulator, booted, creating its AVD
# first if there isn't one. End-to-end runs wipe the app's data, so they get
# an emulator of their own, run without a window and left running for the
# next run.
set -euo pipefail
name="Observing_E2E"

sdk="${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK}"
adb="$sdk/platform-tools/adb"
emulator="$sdk/emulator/emulator"
avdmanager="$sdk/cmdline-tools/latest/bin/avdmanager"
# One directory for avdmanager to make AVDs in and the emulator to look in.
# Otherwise avdmanager puts them under
# XDG_CONFIG_HOME when that's set, as it is on GitHub's runners, but the
# emulator doesn't look there. avdmanager ignores the setting unless the
# directory exists.
export ANDROID_AVD_HOME="${ANDROID_AVD_HOME:-$HOME/.android/avd}"
mkdir -p "$ANDROID_AVD_HOME"

# The serial of a running emulator of this AVD, if there is one.
running() {
  local serial
  for serial in $("$adb" devices | awk 'NR > 1 && $1 ~ /^emulator-/ { print $1 }'); do
    # The console answers with the name, then "OK".
    if [ "$("$adb" -s "$serial" emu avd name 2>/dev/null | head -n 1 | tr -d '\r')" = "$name" ]
    then
      echo "$serial"
      return
    fi
  done
}

serial=$(running)
booting=
if [ -z "$serial" ]; then
  if ! "$emulator" -list-avds | grep -qxF "$name"; then
    [ -x "$avdmanager" ] || {
      echo "Creating the $name emulator needs the Android SDK Command-line Tools;" \
        "install them from Android Studio's SDK Manager." >&2
      exit 1
    }
    case "$(uname -m)" in
      arm64 | aarch64) abi=arm64-v8a ;;
      *) abi=x86_64 ;;
    esac
    # A phone image (not a tablet, watch, TV, or car one) on the newest
    # installed API level.
    image=$(cd "$sdk" && find system-images -mindepth 3 -maxdepth 3 -type d -name "$abi" \
      | awk -F/ '$3 !~ /tablet|wear|tv|automotive|desktop|xr/ {
          level = $2; sub(/^android-/, "", level)
          split(level, parts, "."); printf "%d %d %s\n", parts[1], parts[2], $0
        }' \
      | sort -n -k1,1 -k2,2 | tail -n 1 | cut -d' ' -f3 | tr / ';')
    [ -n "$image" ] || {
      echo "No Android phone system image for $abi is installed. Install one, for example:" >&2
      echo "  sdkmanager 'system-images;android-36;google_apis;$abi'" >&2
      exit 1
    }
    echo "Creating the $name emulator from $image" >&2
    # "no" to making a custom hardware profile.
    echo no | "$avdmanager" --silent create avd --name "$name" --package "$image" \
      --device pixel_7 >&2
  fi

  # The first console port no device is using, which names its serial.
  port=5554
  while "$adb" devices | grep -q "^emulator-${port}[[:space:]]"; do
    port=$((port + 2))
  done
  serial="emulator-$port"
  log="${TMPDIR:-/tmp}"; log="${log%/}/observing-e2e-emulator.log"
  echo "Booting the $name emulator as $serial (log: $log)" >&2
  nohup "$emulator" -avd "$name" -port "$port" -no-window -no-audio -no-boot-anim \
    -no-snapshot-save >"$log" 2>&1 &
  booting=$!
fi

# Up to five minutes for a first boot.
for _ in $(seq 300); do
  if [ -n "$booting" ] && ! kill -0 "$booting" 2>/dev/null; then
    echo "The $name emulator stopped while booting:" >&2
    cat "$log" >&2
    exit 1
  fi
  if [ "$("$adb" -s "$serial" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]
  then
    # No "isn't responding" dialogs. On a slow first boot, as on GitHub's
    # runners, Pixel Launcher can stop responding, and its dialog then covers
    # the app for every flow.
    "$adb" -s "$serial" shell settings put global hide_error_dialogs 1
    echo "$serial"
    exit 0
  fi
  sleep 1
done
echo "The $name emulator ($serial) didn't finish booting." >&2
exit 1
