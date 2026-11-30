# Builds the shared Rust core and the generated code each shell needs.
# Requires: rustup targets for iOS and Android, `cargo install boltffi_cli
# --version '=0.29.3' --locked`, xcodegen, jq, and the Android NDK.

ANDROID_NDK_HOME ?= $(lastword $(sort $(wildcard $(ANDROID_HOME)/ndk/*)))
export ANDROID_NDK_HOME

ADB = $(ANDROID_HOME)/platform-tools/adb

# The observ.ing server the apps talk to; https://observ.ing when unset. For a
# local appview, use http://127.0.0.1:3000 (not localhost: sign-in returns to
# 127.0.0.1), and for Android first run `adb reverse tcp:3000 tcp:3000`.
OBSERVING_URL ?=
# Exported so `make ios OBSERVING_URL=...` reaches xcodegen, which reads it
# from the environment into the generated project.
export OBSERVING_URL
GRADLE_URL = $(if $(OBSERVING_URL),-PobservingUrl=$(OBSERVING_URL))
XCODE_URL = $(if $(OBSERVING_URL),OBSERVING_URL=$(OBSERVING_URL))
CODEGEN = cargo run --quiet --package shared --bin codegen --features codegen --

# The team used to sign a device build, taken from the Apple Development
# certificate unless IOS_TEAM names another.
IOS_TEAM ?= $(shell security find-certificate -c "Apple Development" -p 2>/dev/null \
	| openssl x509 -noout -subject 2>/dev/null \
	| sed -n 's/.*OU=\([^,]*\).*/\1/p' | head -n 1)

# UDIDs of connected physical iOS devices, one per line.
IOS_DEVICES = xcrun devicectl list devices --json-output - 2>/dev/null \
	| jq -r '.result.devices[] | select(.properties.hardware.platform == "iOS" \
		and .properties.hardware.reality == "physical" \
		and .properties.connection.state == "connected") \
		| .properties.hardware.udid'

# Maestro, from PATH or where its installer puts it. Its analytics are off.
MAESTRO ?= $(or $(shell command -v maestro),$(HOME)/.maestro/bin/maestro)
export MAESTRO_CLI_NO_ANALYTICS = 1
export MAESTRO_CLI_ANALYSIS_NOTIFICATION_DISABLED = true

.PHONY: test ios ios-install ios-device android android-install android-device \
	fake-appview openapi e2e-android e2e-ios

test:
	cargo test --package shared --package fake-appview

# Swift types, the Rust library as a Swift package, and the Xcode project.
ios:
	$(CODEGEN) --language swift --output-dir ios/generated
	cd shared && boltffi pack apple --release
	cd ios && xcodegen

# Build the app for a device and install it on every connected device, or only
# on the one whose UDID is in IOS_DEVICE. Check for a device first so a missing
# one fails before the slow build.
ios-install: ios-device ios
	@test -n "$(IOS_TEAM)" || { echo "No Apple Development signing identity found." \
		"Sign in to Xcode with an Apple ID, or set IOS_TEAM." >&2; exit 1; }
	xcodebuild -project ios/Observing.xcodeproj -scheme Observing -configuration Debug \
		-destination 'generic/platform=iOS' -derivedDataPath ios/build \
		-allowProvisioningUpdates CODE_SIGN_STYLE=Automatic DEVELOPMENT_TEAM=$(IOS_TEAM) \
		$(XCODE_URL) build
	@set -e; \
	app=ios/build/Build/Products/Debug-iphoneos/Observing.app; \
	if [ -n "$(IOS_DEVICE)" ]; then devices="$(IOS_DEVICE)"; \
	else devices="$$($(IOS_DEVICES))"; fi; \
	for device in $$devices; do \
		echo "Installing on $$device"; \
		xcrun devicectl device install app --device "$$device" "$$app"; \
	done

ios-device:
	@connected="$$($(IOS_DEVICES))"; \
	if [ -n "$(IOS_DEVICE)" ]; then \
		echo "$$connected" | grep -qxF "$(IOS_DEVICE)" \
			|| { echo "No iOS device $(IOS_DEVICE) is connected." \
				"Plug it in, trust this Mac, and turn on Developer Mode." >&2; exit 1; }; \
	else \
		[ -n "$$connected" ] \
			|| { echo "No iOS device is connected." \
				"Plug one in, trust this Mac, and turn on Developer Mode." >&2; exit 1; }; \
	fi

# Kotlin types, the Rust library for each Android ABI, and a debug APK in
# android/app/build/outputs/apk/debug.
android:
	$(CODEGEN) --language kotlin --output-dir android/generated
	cd shared && boltffi pack android --release
	cd android && ./gradlew $(GRADLE_URL) :app:assembleDebug

# Install the debug app on every connected device or running emulator, or only
# on the one named by ANDROID_SERIAL. Check for a device first so a missing one
# fails before the slow build.
android-install: android-device android
	cd android && ./gradlew $(GRADLE_URL) :app:installDebug

android-device:
	@$(ADB) devices | awk -v serial="$$ANDROID_SERIAL" \
		'NR > 1 && $$2 == "device" && (serial == "" || $$1 == serial) { found = 1 } \
		END { exit !found }' \
		|| { echo "No Android device$${ANDROID_SERIAL:+ $$ANDROID_SERIAL} is connected." \
			"Plug one in with USB debugging on, or start an emulator." >&2; exit 1; }

# The fake appview the end-to-end tests run against, on 127.0.0.1:8787, for
# looking around signed in. Launch a debug build with the arguments in
# e2e/subflows/launch-signed-in.yaml to use it.
fake-appview:
	cargo run --package fake-appview

# Refresh the appview's OpenAPI spec that the fake is checked against. The
# vendored one stays unless the new one downloads and parses.
openapi:
	@set -e; \
	spec=$$(curl -fsS $(or $(OBSERVING_URL),https://observ.ing)/api/openapi.json); \
	printf '%s\n' "$$spec" | jq -e . > fake-appview/openapi.json.tmp \
		|| { rm -f fake-appview/openapi.json.tmp; exit 1; }; \
	mv fake-appview/openapi.json.tmp fake-appview/openapi.json

# End-to-end flows in e2e/ against the fake appview, on the "Observing_E2E"
# emulator, created and booted if need be, since they wipe the app's data.
# ANDROID_SERIAL runs them on another device or emulator instead.
# E2E_RETRIES runs the flows that fail again, up to that many more times.
e2e-android: android
	@set -e; \
	serial=$${ANDROID_SERIAL:-$$(e2e/android-emulator.sh)}; \
	$(ADB) -s "$$serial" install -r android/app/build/outputs/apk/debug/app-debug.apk; \
	$(ADB) -s "$$serial" reverse tcp:8787 tcp:8787; \
	e2e/run.sh e2e/test.sh $(MAESTRO) --platform android --udid "$$serial"

# The same on the "Observing E2E" simulator, created if there isn't one. It's
# booted again after the build, since it has shut down during a long one on
# GitHub's runners.
e2e-ios: ios
	@set -e; \
	udid=$$(e2e/ios-simulator.sh); \
	xcodebuild -project ios/Observing.xcodeproj -scheme Observing -configuration Debug \
		-destination "id=$$udid" -derivedDataPath ios/build -quiet build; \
	xcrun simctl bootstatus "$$udid" -b >/dev/null; \
	xcrun simctl install "$$udid" ios/build/Build/Products/Debug-iphonesimulator/Observing.app; \
	e2e/run.sh e2e/test.sh $(MAESTRO) --platform ios --udid "$$udid"
