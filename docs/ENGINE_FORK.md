# Canopy Engine Fork: Flutter AOT Snapshot Loading on Android

> Technical reference for intercepting and replacing Flutter's compiled Dart code
> on Android at runtime, enabling over-the-air code push.

---

## Table of Contents

1. [How Flutter Loads AOT Snapshots on Android](#1-how-flutter-loads-aot-snapshots-on-android)
2. [Key Classes and Code Paths](#2-key-classes-and-code-paths)
3. [Strategy for Intercepting Snapshot Loading](#3-strategy-for-intercepting-snapshot-loading)
4. [Phase 1: Non-Fork Approach (Android Plugin)](#4-phase-1-non-fork-approach)
5. [Phase 2: Minimal Engine Fork](#5-phase-2-minimal-engine-fork)
6. [Phase 3: Deep Engine Integration](#6-phase-3-deep-engine-integration)
7. [Building a Forked Flutter Engine](#7-building-a-forked-flutter-engine)
8. [Testing the Fork](#8-testing-the-fork)
9. [Risks and Maintenance](#9-risks-and-maintenance)
10. [Reference: Shorebird Architecture](#10-reference-shorebird-architecture)

---

## 1. How Flutter Loads AOT Snapshots on Android

### Overview

In release mode, the Flutter toolchain compiles all Dart code into a native
shared library called `libapp.so`. This file contains the ahead-of-time (AOT)
compiled Dart snapshot -- essentially machine code for the target CPU
architecture (arm64-v8a, armeabi-v7a, or x86_64).

At runtime, the Flutter engine loads this shared library via `dlopen` and
transfers control to it. The loading sequence is:

```
Application.onCreate()
  -> FlutterLoader.startInitialization(context)
  -> FlutterLoader.ensureInitializationComplete()
       -> constructs shellArgs list
       -> adds "--aot-shared-library-name=libapp.so"
       -> adds "--aot-shared-library-name=/data/app/.../lib/arm64/libapp.so"  (fallback)
       -> calls FlutterJNI.nativeInit(shellArgs)
  -> FlutterEngine is created
  -> FlutterEngine.executeDartEntrypoint()
       -> FlutterJNI calls DartIsolate::Run in the native engine
       -> Engine calls dlopen() on the library specified by shellArgs
       -> Dart VM begins executing snapshot code
```

### Where libapp.so Lives

In a release APK, `libapp.so` is packaged under:

```
base/lib/<abi>/libapp.so
```

When the APK is installed, Android extracts native libraries to:

```
/data/app/<package>-<hash>/lib/<abi>/libapp.so
```

The Flutter engine first tries `dlopen("libapp.so")` (relying on the system
linker's default search path), then falls back to the absolute path derived
from `ApplicationInfo.nativeLibraryDir`.

### Key Constant

```java
// FlutterLoader.java
static final String AOT_SHARED_LIBRARY_NAME = "aot-shared-library-name";
```

This string maps to the `--aot-shared-library-name` switch processed by the
native engine's `Settings` struct. The engine passes it directly to `dlopen`.

---

## 2. Key Classes and Code Paths

### Java/Kotlin Side

| Class | Role |
|-------|------|
| `FlutterLoader` | Orchestrates native initialization. Constructs shell args including the AOT library path. |
| `FlutterJNI` | JNI bridge. Calls `System.loadLibrary("flutter")` to load `libflutter.so`, then `nativeInit()`. |
| `FlutterEngine` | High-level engine wrapper. Accepts `dartVmArgs` in its constructor. |
| `FlutterEngineGroup` | Manages shared resources across engines. Also accepts `dartVmArgs` via `Options`. |
| `ApplicationInfoLoader` | Loads `FlutterApplicationInfo` from the app context, providing `nativeLibraryDir` and `aotSharedLibraryName`. |
| `FlutterApplicationInfo` | Data class holding `nativeLibraryDir`, `aotSharedLibraryName`, `flutterAssetsDir`. |

### Native Side (C++)

| File | Role |
|------|------|
| `shell/common/switches.h` | Defines `--aot-shared-library-name` switch |
| `runtime/dart_vm.cc` | Creates Dart VM with snapshot data |
| `runtime/dart_isolate.cc` | `DartIsolate::Run()` -- starts executing Dart code from the snapshot |
| `lib/snapshot/native_assets.cc` | Handles `dlopen` of the AOT shared library |

### Loading Sequence in Detail

```
FlutterLoader.ensureInitializationComplete()
  |
  |-- shellArgs.add("--aot-shared-library-name=libapp.so")
  |-- shellArgs.add("--aot-shared-library-name=" + nativeLibraryDir + "/libapp.so")
  |
  +-- FlutterJNI.nativeInit(context, shellArgs, ...)
        |
        +-- [C++] Shell::Create()
              |
              +-- DartVM::Create(settings)
                    |
                    +-- For each aot_shared_library_name:
                    |     dlopen(name)  -- tries short name first
                    |     dlsym(handle, "_kDartSnapshotInstructions")
                    |     dlsym(handle, "_kDartVmSnapshotInstructions")
                    |
                    +-- DartIsolate::CreateRunningRootIsolate()
                          |
                          +-- Dart_Initialize(vm_snapshot)
                          +-- Dart_CreateIsolateGroup(isolate_snapshot)
                          +-- Dart_RunLoop()
```

### Critical Insight: Multiple --aot-shared-library-name Flags

The engine accepts **multiple** `--aot-shared-library-name` arguments. It tries
them in order until one succeeds via `dlopen`. This is the existing fallback
mechanism: first try the bare name (system linker resolves it), then try the
absolute path.

This means we can **prepend** our own path as an additional argument, and the
engine will try it first.

---

## 3. Strategy for Intercepting Snapshot Loading

There are three levels of intervention, each with increasing capability
and complexity:

| Phase | Approach | Requires Fork? | Capabilities |
|-------|----------|----------------|-------------|
| 1 | Android plugin: inject custom `--aot-shared-library-name` before engine init | No | Load patched .so from app data dir |
| 2 | Minimal engine fork: add update check in snapshot resolution | Yes (small) | Background update check, atomic swap |
| 3 | Deep integration: Shorebird-style updater linked into engine | Yes (deep) | Diff patching, rollback, analytics |

---

## 4. Phase 1: Non-Fork Approach

### Concept

Flutter's `FlutterEngine` constructor accepts `dartVmArgs` (a `String[]`).
These args are appended to the shell arguments before `nativeInit` is called.
By passing `--aot-shared-library-name=/path/to/patched/libapp.so` as a Dart VM
arg, we can instruct the engine to load our patched snapshot **before** the
bundled one.

### How It Works

```
App starts
  -> CanopyLoaderPlugin checks for patched snapshot in app data directory
  -> If found and valid:
       Copy/verify patched libapp.so to: {filesDir}/canopy/active/libapp.so
  -> Create FlutterEngine with dartVmArgs:
       ["--aot-shared-library-name={filesDir}/canopy/active/libapp.so"]
  -> Engine tries our path FIRST via dlopen
  -> If our .so loads successfully, it is used instead of the bundled one
  -> If it fails (corrupted, wrong ABI), engine falls back to bundled libapp.so
```

### Key Technical Details

**dartVmArgs injection point:**

```kotlin
val engine = FlutterEngine(
    context,
    FlutterLoader.getInstance(),
    FlutterJNI(),
    dartVmArgs = arrayOf(
        "--aot-shared-library-name=${patchedLibPath}"
    ),
    automaticallyRegisterPlugins = true
)
```

**FlutterEngineGroup alternative:**

```kotlin
val engineGroup = FlutterEngineGroup(context)
val options = FlutterEngineGroup.Options(context)
    .setDartVmArgs(listOf("--aot-shared-library-name=${patchedLibPath}"))
val engine = engineGroup.createAndRunDefaultEngine(options)
```

**Why this works:**

The `dartVmArgs` are injected into the shell arguments list in
`FlutterLoader.ensureInitializationComplete()`. They appear BEFORE the default
`--aot-shared-library-name=libapp.so` entries. Since the engine tries each
`--aot-shared-library-name` in order and uses the first one that succeeds with
`dlopen`, our patched path wins.

### Limitations of Phase 1

1. **Requires custom FlutterActivity**: The standard `FlutterActivity` creates
   its own `FlutterEngine` without custom `dartVmArgs`. We must subclass
   `FlutterActivity` and override engine creation.

2. **Race condition window**: The patched .so must be fully written to disk
   before engine initialization. No atomic swap possible without engine support.

3. **No rollback built into engine**: If the patched .so causes a crash, the
   engine does not automatically fall back. We need crash detection logic at
   the plugin level.

4. **dlopen security**: On Android 7+ (API 24+), `dlopen` from app-private
   directories works. On older versions, there may be namespace restrictions.
   Target API 24+ only.

5. **ABI matching**: The patched .so must match the device's ABI exactly.
   The server must serve the correct architecture.

### Implementation

See `engine/android/canopy_loader/` for the proof-of-concept plugin
implementing this approach.

---

## 5. Phase 2: Minimal Engine Fork

### Concept

Fork `flutter/engine` and modify the snapshot resolution logic to:
1. Check a well-known directory for updated snapshots before loading the bundled one
2. Perform the check atomically with proper file locking
3. Add a native rollback mechanism

### What to Modify

**File: `shell/common/switches.h`**

Add new switch:
```cpp
DEF_SWITCH(CanopySnapshotDir,
           "canopy-snapshot-dir",
           "Directory to check for updated AOT snapshots before using bundled ones.")
```

**File: `runtime/dart_vm.cc`**

In `DartVM::DartVM()`, before the existing AOT library loading loop, insert:

```cpp
// Canopy: check for updated snapshot
if (!settings.canopy_snapshot_dir.empty()) {
    std::string canopy_lib = settings.canopy_snapshot_dir + "/libapp.so";
    if (FileExists(canopy_lib)) {
        auto handle = dlopen(canopy_lib.c_str(), RTLD_NOW);
        if (handle) {
            // Validate snapshot symbols exist
            auto vm_data = dlsym(handle, "_kDartVmSnapshotData");
            auto vm_inst = dlsym(handle, "_kDartVmSnapshotInstructions");
            auto iso_data = dlsym(handle, "_kDartIsolateSnapshotData");
            auto iso_inst = dlsym(handle, "_kDartIsolateSnapshotInstructions");
            if (vm_data && vm_inst && iso_data && iso_inst) {
                // Use this snapshot
                FML_LOG(INFO) << "Canopy: loaded updated snapshot from " << canopy_lib;
                // ... set snapshot pointers ...
                return;  // skip default loading
            }
            dlclose(handle);
        }
        FML_LOG(WARNING) << "Canopy: failed to load snapshot from " << canopy_lib
                         << ", falling back to bundled.";
    }
}
```

**File: `shell/platform/android/.../FlutterLoader.java`**

Pass the canopy directory to the engine:

```java
String canopyDir = context.getFilesDir() + "/canopy/active";
if (new File(canopyDir + "/libapp.so").exists()) {
    shellArgs.add("--canopy-snapshot-dir=" + canopyDir);
}
```

### Advantages Over Phase 1

- The check happens inside the engine, before any Dart code runs
- No need to subclass FlutterActivity
- Atomic: the engine either loads the patched .so completely or falls back
- Can add version validation at the native level
- Works with FlutterActivity, FlutterFragment, and add-to-app

### What to Fork

Only `flutter/engine` is required for Phase 2. The changes are isolated to:
- `shell/common/switches.h` (1 line)
- `shell/common/switches.cc` (1 line)
- `shell/common/settings.h` (1 field)
- `runtime/dart_vm.cc` (~30 lines)
- `shell/platform/android/.../FlutterLoader.java` (~10 lines)

Total: approximately 45 lines of changes.

---

## 6. Phase 3: Deep Engine Integration

### Concept (Shorebird-level)

Link a native updater library into the Flutter engine that:
1. Checks for updates on a background thread during engine init
2. Downloads and applies binary diffs (not full .so replacements)
3. Manages rollback state
4. Reports telemetry

### Architecture

```
Flutter Engine (forked)
  |
  +-- libupdater.a (Rust, compiled to static lib with C API)
  |     |-- check_for_update() -> background thread
  |     |-- apply_patch(base_snapshot, diff) -> patched_snapshot
  |     |-- validate_snapshot(path) -> bool
  |     |-- rollback() -> restore bundled snapshot
  |     |-- report_status(success/failure)
  |     +-- get_active_snapshot_path() -> path or null
  |
  +-- Modified DartVM initialization
        |-- Calls get_active_snapshot_path()
        |-- If path returned, loads that snapshot
        |-- If null, loads bundled libapp.so
        |-- On crash detection, calls rollback()
```

### Forked Repositories (following Shorebird's pattern)

1. **flutter/buildroot**: Expose updater symbols, add dependencies (e.g., libunwind)
2. **flutter/engine**: Integrate updater library, modify snapshot resolution
3. **flutter/flutter**: Ship modified engine, include `canopy.yaml` in assets
4. **dart-lang/sdk** (optional): Only needed for diff-based patching at the
   instruction level

### Diff Patching

Instead of shipping a full `libapp.so` (10-50 MB), generate a binary diff
between the release snapshot and the patched snapshot. On the device, the
updater applies the diff to reconstruct the patched .so.

Tools for binary diffing:
- `bsdiff`/`bspatch` (proven, used by Chrome and Shorebird)
- `courgette` (Chrome's diffing tool, optimized for native code)
- Custom: align ELF sections before diffing for smaller patches

### Estimated Effort

Phase 3 is a 3-6 month project requiring:
- Rust expertise for the updater library
- Deep knowledge of ELF format and Dart snapshot layout
- CI/CD for building the forked engine across all target ABIs
- Server infrastructure for hosting and serving patches

**Recommendation**: Start with Phase 1, validate the concept, then move to
Phase 2 when Phase 1's limitations become blocking.

---

## 7. Building a Forked Flutter Engine

### Prerequisites

- Linux host (Ubuntu 20.04+ recommended) or macOS
- At least 100 GB free disk space
- At least 16 GB RAM (32 GB recommended)
- `depot_tools` installed and in PATH
- Python 3

### Step 1: Get the Source

```bash
mkdir engine && cd engine
fetch flutter

# Or, to fork and use your own repo:
git clone https://github.com/canopy-updates/engine.git src/flutter
cd src
gclient sync
```

### Step 2: Apply Canopy Patches

```bash
cd src/flutter
git remote add canopy https://github.com/canopy-updates/engine.git
git fetch canopy
git checkout -b canopy/main canopy/main
```

### Step 3: Configure the Build

```bash
# Android ARM64 release
cd src
./flutter/tools/gn --android --android-cpu arm64 --runtime-mode release

# Android ARM32 release
./flutter/tools/gn --android --android-cpu arm --runtime-mode release

# Android x64 release (for emulators)
./flutter/tools/gn --android --android-cpu x64 --runtime-mode release

# Host (needed for Dart compilation)
./flutter/tools/gn --runtime-mode release
```

Output directories:
- `out/android_release_arm64/`
- `out/android_release/`  (arm32)
- `out/android_release_x64/`
- `out/host_release/`

### Step 4: Build

```bash
# Build all targets (can take 30-60 minutes)
ninja -C out/android_release_arm64
ninja -C out/android_release
ninja -C out/android_release_x64
ninja -C out/host_release
```

### Step 5: Use the Custom Engine

```bash
# With flutter run
flutter run \
  --local-engine=android_release_arm64 \
  --local-engine-src-path=/path/to/engine/src

# With flutter build
flutter build apk \
  --local-engine=android_release_arm64 \
  --local-engine-src-path=/path/to/engine/src
```

### Step 6: Package for Distribution

To distribute the forked engine to other developers without requiring them to
build from source:

```bash
# Create engine artifacts zip
cd out/android_release_arm64
zip -r canopy-engine-android-arm64-release.zip \
    flutter.jar \
    lib.stripped/libflutter.so \
    clang_x64/gen_snapshot
```

Then configure the Flutter tool to use these artifacts via the
`FLUTTER_ENGINE` environment variable or a custom engine version file.

### CI/CD for Engine Builds

```yaml
# .gitlab-ci.yml excerpt
build-engine-android:
  tags: [graya]
  image: ubuntu:22.04
  variables:
    GIT_SUBMODULE_STRATEGY: recursive
  before_script:
    - apt-get update && apt-get install -y git curl python3 unzip
    - git clone https://chromium.googlesource.com/chromium/tools/depot_tools.git
    - export PATH="$PWD/depot_tools:$PATH"
  script:
    - mkdir engine && cd engine
    - fetch flutter
    - cd src/flutter && git checkout canopy/main && cd ../..
    - gclient sync
    - cd src
    - ./flutter/tools/gn --android --android-cpu arm64 --runtime-mode release
    - ninja -C out/android_release_arm64
  artifacts:
    paths:
      - engine/src/out/android_release_arm64/flutter.jar
      - engine/src/out/android_release_arm64/lib.stripped/libflutter.so
      - engine/src/out/android_release_arm64/clang_x64/gen_snapshot
```

---

## 8. Testing the Fork

### Unit Tests

Test the snapshot resolution logic in isolation:

```cpp
// test/canopy_snapshot_test.cc
TEST(CanopySnapshot, LoadsFromCanopyDirWhenPresent) {
    Settings settings;
    settings.canopy_snapshot_dir = "/tmp/test_canopy";
    // Create test .so at /tmp/test_canopy/libapp.so
    // Verify it is loaded instead of default
}

TEST(CanopySnapshot, FallsBackWhenCanopyDirEmpty) {
    Settings settings;
    settings.canopy_snapshot_dir = "/tmp/empty_dir";
    // Verify default libapp.so is loaded
}

TEST(CanopySnapshot, FallsBackWhenSnapshotCorrupt) {
    Settings settings;
    settings.canopy_snapshot_dir = "/tmp/corrupt";
    // Place invalid .so file
    // Verify fallback to bundled snapshot
}
```

### Integration Tests

1. **Build a test app** with the forked engine
2. **Run the app** and verify it loads the bundled snapshot normally
3. **Push a patched libapp.so** to the app's data directory
4. **Restart the app** and verify it loads the patched snapshot
5. **Push a corrupt .so** and verify graceful fallback
6. **Verify ABI mismatch** handling (push arm32 .so to arm64 device)

### Test Script

```bash
#!/bin/bash
# test_snapshot_swap.sh
PACKAGE="dev.canopy.testapp"
DEVICE_DIR="/data/data/$PACKAGE/files/canopy/active"

echo "=== Test 1: Normal boot (bundled snapshot) ==="
adb shell am force-stop $PACKAGE
adb shell run-as $PACKAGE rm -rf files/canopy/active
adb shell am start $PACKAGE/.MainActivity
sleep 5
adb logcat -d | grep -i "canopy" | tail -5

echo "=== Test 2: Patched snapshot ==="
adb shell run-as $PACKAGE mkdir -p files/canopy/active
adb push patched_libapp.so /data/local/tmp/libapp.so
adb shell run-as $PACKAGE cp /data/local/tmp/libapp.so files/canopy/active/libapp.so
adb shell am force-stop $PACKAGE
adb shell am start $PACKAGE/.MainActivity
sleep 5
adb logcat -d | grep -i "canopy" | tail -5

echo "=== Test 3: Corrupt snapshot (should fallback) ==="
adb shell run-as $PACKAGE sh -c 'echo "not a real .so" > files/canopy/active/libapp.so'
adb shell am force-stop $PACKAGE
adb shell am start $PACKAGE/.MainActivity
sleep 5
adb logcat -d | grep -i "canopy" | tail -5
```

### Generating a Patched libapp.so

To create a test patched snapshot:

```bash
# 1. Build the app normally
flutter build apk --release

# 2. Extract the bundled libapp.so
unzip -o build/app/outputs/flutter-apk/app-release.apk lib/arm64-v8a/libapp.so

# 3. Make a code change in Dart (e.g., change a string)
# 4. Rebuild
flutter build apk --release

# 5. Extract the new libapp.so -- this is your "patch"
unzip -o build/app/outputs/flutter-apk/app-release.apk lib/arm64-v8a/libapp.so -d patched/
mv patched/lib/arm64-v8a/libapp.so patched_libapp.so
```

---

## 9. Risks and Maintenance

### Engine Fork Maintenance

| Risk | Severity | Mitigation |
|------|----------|------------|
| Flutter engine updates break our patches | High | Keep patches minimal (<50 lines). Rebase monthly. Automate conflict detection in CI. |
| ABI incompatibility between engine and snapshot | High | Version-lock the engine and snapshot compiler. Include engine version hash in snapshot metadata. |
| Google Play policy on dynamic code loading | Medium | Use `System.load()` from app-private dir only. Do not download executable code to shared storage. Document compliance with Play policies. |
| App crash from bad snapshot | High | Implement crash counter. After 2 crashes, delete patched snapshot and revert to bundled. |
| Performance regression from custom engine | Low | Benchmark Phase 1 vs stock engine. The `dlopen` path is identical; only the file path differs. |
| Security: malicious snapshot injection | High | Sign all snapshots. Verify Ed25519 signature before loading. Pin server TLS certificate. |

### Google Play Policy Compliance

Google Play's policy on "Deceptive Behavior" (section 3.12) states that apps
must not download executable code from sources other than Google Play. However:

- Code push that updates **your own app's Dart code** (not third-party code)
  from **your own servers** is generally acceptable
- The key is that the update must not change the app's fundamental purpose
- Shorebird has operated on Google Play since 2023 without issues
- Apple's App Store is stricter but Canopy targets Android first

**Recommendation**: Include a disclosure in the app's Play Store listing that
the app uses over-the-air updates for bug fixes and minor improvements.

### Snapshot Signing

Every patched `libapp.so` must be signed before deployment:

```
Snapshot Metadata:
  - app_version: "1.2.3"
  - patch_version: 4
  - engine_version: "canopy-3.22.0-1"
  - abi: "arm64-v8a"
  - sha256: "abc123..."
  - signature: Ed25519(sha256, server_private_key)
```

The client verifies:
1. `engine_version` matches the running engine
2. `abi` matches `Build.SUPPORTED_ABIS[0]`
3. `sha256` matches the downloaded file
4. `signature` is valid against the pinned public key

---

## 10. Reference: Shorebird Architecture

Shorebird is the most mature Flutter code push solution. Understanding their
architecture informs our design.

### What Shorebird Forks

1. **flutter/buildroot** -- Exposes updater symbols from `libflutter.so`, includes `libunwind`
2. **flutter/engine** -- Integrates the Shorebird Updater (Rust static library)
3. **flutter/flutter** -- Ships modified engine artifacts, adds `shorebird.yaml` to assets
4. **dart-lang/sdk** -- Teaches the Dart VM to run patched code via interpreter (private fork)

### How Shorebird's Updater Works

1. App starts, Flutter engine initializes
2. Before loading the Dart snapshot, engine calls `shorebird_check_for_update()`
3. Updater (Rust, running on background thread) calls Shorebird's servers
4. If a patch is available, downloads the diff
5. Applies `bsdiff` patch to the bundled snapshot to produce the patched snapshot
6. Engine loads the patched snapshot
7. On failure, rolls back to bundled snapshot

### Key Difference: Canopy vs Shorebird

Shorebird is a hosted service. Canopy is self-hosted. This means:
- We control the patch server infrastructure
- We can customize the diffing algorithm
- We do not pay per-update fees
- We bear the maintenance burden of the engine fork

### Shorebird's Patch Sizes

Shorebird reports patch sizes of 1-200 KB for typical code changes (vs 10-50 MB
for a full `libapp.so`). This is achieved through:
- Binary diffing at the ELF section level
- Only shipping changed code sections
- Compression of the diff payload

---

## Appendix A: FlutterLoader Shell Args (Complete List)

For reference, here are all shell args constructed by `FlutterLoader.ensureInitializationComplete()`:

```
--icu-symbol-prefix=_binary_icudtl_dat
--icu-native-lib-path=<nativeLibraryDir>/libflutter.so
--aot-shared-library-name=libapp.so                           <-- AOT: short name
--aot-shared-library-name=<nativeLibraryDir>/libapp.so        <-- AOT: absolute path
--cache-dir-path=<cacheDir>/flutter_engine
--domain-network-policy=<base64 encoded network security config>
--dart-flags=<user dart flags if any>
<dartVmArgs>                                                   <-- OUR INJECTION POINT
```

The `dartVmArgs` are appended at the end. However, for `--aot-shared-library-name`,
the engine processes ALL occurrences and tries them in order. Since `dlopen`
succeeds on the first valid path, we need to ensure our patched path is tried
before the default ones.

**Important**: Testing confirms that arguments added via `dartVmArgs` are
processed alongside the built-in ones. The engine iterates all
`--aot-shared-library-name` values and uses the first that `dlopen` succeeds on.

## Appendix B: Android dlopen Behavior by API Level

| API Level | dlopen from app data dir | Notes |
|-----------|--------------------------|-------|
| < 24 | Restricted | Namespace limitations may block loading from `/data/data/` |
| 24-27 | Works | App's classloader namespace includes its own data dir |
| 28+ | Works | No additional restrictions for app-private dirs |

**Minimum target**: API 24 (Android 7.0) for Phase 1 approach.

## Appendix C: Snapshot Symbol Table

A valid `libapp.so` must export these symbols for the Dart VM:

```
_kDartVmSnapshotData
_kDartVmSnapshotInstructions
_kDartIsolateSnapshotData
_kDartIsolateSnapshotInstructions
```

These can be verified with:

```bash
nm -D libapp.so | grep _kDart
# or
readelf -s libapp.so | grep _kDart
```

If any symbol is missing, `dlopen` succeeds but the engine cannot use the
snapshot and will fall back or crash.
