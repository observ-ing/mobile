# Observ.ing mobile

iOS and Android apps for [observ.ing](https://observ.ing). The two apps share
one Rust core built with [Crux](https://redbadger.github.io/crux/); each has
its own native UI (SwiftUI, Jetpack Compose with Material 3).

## Layout

- `shared/`: the core. All state and decisions live here: drafts and their
  upload queue, explore filters, the saved explore list, sessions. It does no
  I/O itself; it asks the shell for it through effects (HTTP, key-value
  storage, device location, photo uploads).
- `ios/`: SwiftUI shell. `Observing/Core.swift` carries out the effects.
- `android/`: Compose shell. `app/.../Core.kt` carries out the effects.

The Swift and Kotlin versions of the core's types, and the compiled Rust
libraries, are generated into `ios/generated` and `android/generated` and are
not checked in.

## Building

```bash
make test             # core unit tests
make ios              # generate code and ios/Observing.xcodeproj, then build in Xcode
make ios-install      # build and install on connected devices (or IOS_DEVICE)
make android          # generate code and build android/app/build/outputs/apk/debug
make android-install  # build and install on connected devices (or ANDROID_SERIAL)
```

## How things work

- **Offline recording.** A new observation is a draft held by the core and
  saved to the device on every change. Photos are copied into app storage as
  JPEGs. Submitting a draft queues it; the queue uploads one draft at a time
  whenever the device is online and signed in.
- **Sign-in.** observ.ing accepts its session token as a Bearer header but
  only issues it as a cookie, so the app shows the sign-in in a web view and
  reads the `session` cookie afterwards.
- **Explore.** The feed takes taxon and date filters on the server. The
  bounding-box endpoint takes none, so map-area results are filtered in the
  core. The last results are saved and shown when offline.
- **Maps.** MapLibre Native with the website's basemaps. Tiles that have been
  viewed stay in MapLibre's cache (raised to 256 MB) and draw offline.
