# Builds the shared Rust core and the generated code each shell needs.
# Requires: rustup targets for iOS and Android, `cargo install boltffi_cli
# --version '=0.29.3' --locked`, xcodegen, and the Android NDK.

ANDROID_NDK_HOME ?= $(lastword $(sort $(wildcard $(ANDROID_HOME)/ndk/*)))
export ANDROID_NDK_HOME

ADB = $(ANDROID_HOME)/platform-tools/adb
CODEGEN = cargo run --quiet --package shared --bin codegen --features codegen --

# `install` is a separate goal that acts on the platform named alongside it,
# as in `make android install`.
INSTALLING := $(filter install,$(MAKECMDGOALS))

.PHONY: test ios android android-device install

test:
	cargo test --package shared

# Swift types, the Rust library as a Swift package, and the Xcode project.
ios:
	$(CODEGEN) --language swift --output-dir ios/generated
	cd shared && boltffi pack apple --release
	cd ios && xcodegen

# Kotlin types, the Rust library for each Android ABI, and a debug APK in
# android/app/build/outputs/apk/debug. When installing, check for a device
# first so a missing one fails before the slow build.
android: $(if $(INSTALLING),android-device)
	$(CODEGEN) --language kotlin --output-dir android/generated
	cd shared && boltffi pack android --release
	cd android && ./gradlew :app:assembleDebug

# `make android install`: install the debug app on every connected device or
# running emulator, or only on the one named by ANDROID_SERIAL.
install:
ifneq ($(filter android,$(MAKECMDGOALS)),)
	cd android && ./gradlew :app:installDebug
else
	@echo "Name the app to install: make android install" >&2; exit 1
endif

android-device:
	@$(ADB) devices | awk -v serial="$$ANDROID_SERIAL" \
		'NR > 1 && $$2 == "device" && (serial == "" || $$1 == serial) { found = 1 } \
		END { exit !found }' \
		|| { echo "No Android device$${ANDROID_SERIAL:+ $$ANDROID_SERIAL} is connected." \
			"Plug one in with USB debugging on, or start an emulator." >&2; exit 1; }
