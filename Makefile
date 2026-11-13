# Builds the shared Rust core and the generated code each shell needs.
# Requires: rustup targets for iOS and Android, `cargo install boltffi_cli
# --version '=0.29.3' --locked`, xcodegen, and the Android NDK.

ANDROID_NDK_HOME ?= $(lastword $(sort $(wildcard $(ANDROID_HOME)/ndk/*)))
export ANDROID_NDK_HOME

CODEGEN = cargo run --quiet --package shared --bin codegen --features codegen --

.PHONY: test ios android

test:
	cargo test --package shared

# Swift types, the Rust library as a Swift package, and the Xcode project.
ios:
	$(CODEGEN) --language swift --output-dir ios/generated
	cd shared && boltffi pack apple --release
	cd ios && xcodegen

# Kotlin types and the Rust library for each Android ABI, then a debug APK.
android:
	$(CODEGEN) --language kotlin --output-dir android/generated
	cd shared && boltffi pack android --release
	cd android && ./gradlew :app:assembleDebug
