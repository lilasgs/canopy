# Flutter SDK Integration Guide

This guide explains how to integrate the Canopy SDK into your Flutter application to receive over-the-air code push updates.

## 1. Add the dependency

```yaml
dependencies:
  canopy: ^0.1.0
```

Then run:

```bash
flutter pub get
```

## 2. Android setup

### a) Create a custom Application class

Create `android/app/src/main/kotlin/.../CanopyApplication.kt`:

```kotlin
package com.example.yourapp

import android.app.Application
import android.content.Context
import android.util.Log
import dev.canopy.sdk.CanopyFlutterLoader
import dev.canopy.sdk.SnapshotManager
import io.flutter.FlutterInjector

class CanopyApplication : Application() {
    override fun attachBaseContext(base: Context) {
        super.attachBaseContext(base)
        try {
            val snapshotManager = SnapshotManager.getInstance(base)
            val snapshotPath = snapshotManager.getActiveSnapshotPath()
            FlutterInjector.setInstance(
                FlutterInjector.Builder()
                    .setFlutterLoader(CanopyFlutterLoader(snapshotPath))
                    .build()
            )
        } catch (e: Exception) {
            Log.e("CanopyApp", "Init failed: ${e.message}")
        }
    }
}
```

### b) Register it in AndroidManifest.xml

```xml
<application
    android:name=".CanopyApplication"
    android:usesCleartextTraffic="true"
    ...>
```

### c) Update your MainActivity

Edit `android/app/src/main/kotlin/.../MainActivity.kt`:

```kotlin
import dev.canopy.sdk.CanopyFlutterActivity

class MainActivity : CanopyFlutterActivity()
```

### Permissions

The SDK needs internet access (typically already present):

```xml
<uses-permission android:name="android.permission.INTERNET" />
```

## 3. Initialize CanopyUpdater

Add `canopy.yaml` to your Flutter assets in `pubspec.yaml`:

```yaml
flutter:
  assets:
    - canopy.yaml
```

Then initialize in `main.dart` — all config is read from `canopy.yaml`:

```dart
import 'package:canopy/canopy.dart';

void main() async {
  WidgetsFlutterBinding.ensureInitialized();

  // Reads app_id, server_url, public_key from canopy.yaml
  await CanopyUpdater.instance.initFromAsset();

  // Check and apply updates
  final status = await CanopyUpdater.instance.checkForUpdate();
  if (status == UpdateStatus.updateAvailable) {
    await CanopyUpdater.instance.update();
  }

  // Report successful boot (enables crash protection)
  CanopyUpdater.instance.reportBootSuccess();

  runApp(const MyApp());
}
```

You can override the server URL for local development:

```dart
await CanopyUpdater.instance.initFromAsset(
  serverUrl: 'http://192.168.1.4:8080',
);
```

### Parameters for initFromAsset

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| `assetPath` | `String` | No | `'canopy.yaml'` | Path to the bundled config file |
| `serverUrl` | `String?` | No | from yaml | Override server URL (useful for dev) |
| `channel` | `String` | No | `'stable'` | Release channel to track |
| `autoCheck` | `bool` | No | `true` | Automatically check for updates after init |

### Parameters for init (manual)

For advanced use cases, you can initialize with explicit parameters:

```dart
await CanopyUpdater.instance.init(
  serverUrl: 'https://canopy.example.com',
  appId: 'your-app-id',
  publicKey: 'hex-encoded-ed25519-key',
  channel: 'stable',
  autoCheck: true,
);
```

## 4. Check for updates

```dart
final status = await CanopyUpdater.instance.checkForUpdate();

switch (status) {
  case UpdateStatus.updateAvailable:
    print('Update available!');
  case UpdateStatus.upToDate:
    print('App is up to date.');
  case UpdateStatus.error:
    print('Failed to check for updates.');
}
```

## 5. Handle update events

The SDK emits a stream of `UpdateEvent` objects:

```dart
CanopyUpdater.instance.events.listen((event) {
  switch (event) {
    case UpdateAvailableEvent(:final patchNumber, :final sizeBytes):
      print('Patch #$patchNumber available ($sizeBytes bytes)');
    case UpdateDownloadingEvent(:final progress):
      print('Downloading: ${(progress * 100).toStringAsFixed(0)}%');
    case UpdateAppliedEvent(:final patchNumber):
      print('Patch #$patchNumber staged. Restart to apply.');
    case UpdateFailedEvent(:final error):
      print('Update failed: $error');
    case UpdateUpToDateEvent():
      print('Already on the latest version.');
    default:
      break;
  }
});
```

## 6. Download and apply updates

```dart
await CanopyUpdater.instance.update(
  onProgress: (progress) {
    setState(() => _downloadProgress = progress);
  },
);
```

The patch is staged on disk and loaded on the next cold start.

## 7. Report boot success

After the app is in a known-good state, call `reportBootSuccess()`:

```dart
CanopyUpdater.instance.reportBootSuccess();
```

This resets the crash counter. If the app crashes twice in a row after a patch, the SDK rolls back automatically to the bundled version.

## 7b. Analytics events

The SDK automatically collects device information and reports events to the server:

### Automatic events

| Event | When | Data collected |
|-------|------|----------------|
| `app_open` | On `init()` / `initFromAsset()` | Device ID, arch, OS version, model |
| `boot_success` | On `reportBootSuccess()` | Current patch number |
| `update_applied` | After successful `update()` | New patch number |
| `update_failed` | On `update()` error | Error message |
| `patch_downloaded` | After download, before apply | Patch number |
| `patch_rollback` | On automatic rollback (3 crash threshold) | Rolled-back patch number |

### Device information collected

The SDK uses `device_info_plus` to collect:

| Field | Android | iOS |
|-------|---------|-----|
| `device_id` | `androidInfo.id` | `iosInfo.identifierForVendor` |
| `arch` | `supportedAbis[0]` (e.g., arm64-v8a) | `arm64` |
| `os_version` | `Android ${version.release}` | `${systemName} ${systemVersion}` |
| `device_model` | `${manufacturer} ${model}` | `utsname.machine` |

All analytics are fire-and-forget (failures are silently ignored). No user data or PII is collected beyond the device identifier.

## 8. Push updates with the CLI

```bash
# Login or create account
canopy login --register

# Initialize your project
canopy init

# Create your first release
canopy release --platform android

# Make code changes, then push a patch
canopy patch --platform android --release 1.0.0
```

## 8b. iOS code push with CanopyPatch

On iOS, Apple's W^X policy prevents loading downloaded native code. Canopy uses **dart_eval** — a pure Dart interpreter — to run updated code at runtime without forking the Flutter engine.

### How it works

| | Android | iOS |
|---|---|---|
| **Mechanism** | Replace `libapp.so` (full binary swap) | Interpret `.evc` bytecode (dart_eval) |
| **Scope** | Entire app updated | Designated widgets updated |
| **Performance** | Native speed | 10-50x slower for interpreted code (UI framework stays native) |
| **Developer effort** | Zero (transparent) | Wrap updateable widgets with `CanopyPatch` |

### Mark updateable widgets

Use `CanopyPatch` to designate which parts of your app can be updated OTA on iOS:

```dart
import 'package:canopy/canopy.dart';

class MyApp extends StatelessWidget {
  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      home: CanopyPatch(
        id: 'home_screen',
        fallback: HomeScreen(), // default AOT widget
      ),
    );
  }
}
```

- **On Android/Web**: `CanopyPatch` is transparent — always renders the `fallback`. Code push replaces the entire binary, so all widgets are updated automatically.
- **On iOS**: If a patch `.evc` contains an override for `home_screen`, it renders the interpreted widget. Otherwise, renders the `fallback`.

### Create an iOS patch

Write the override in a separate Dart file:

```dart
// patch/overrides.dart
import 'package:flutter/material.dart';

class override_home_screen extends StatelessWidget {
  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text('Updated Home!')),
      body: Center(child: Text('This was pushed via Canopy')),
    );
  }
}
```

Compile and upload:

```bash
# Compile to .evc bytecode
dart_eval compile -o patch.evc

# Upload as patch with format=evc
curl -X POST http://localhost:8080/api/v1/patches \
  -H "Authorization: Bearer <token>" \
  -F 'metadata={"release_id":"...","channel":"stable","format":"evc"}' \
  -F "artifact=@patch.evc"
```

### Limitations on iOS

- Only widgets wrapped in `CanopyPatch` can be updated
- No support for mixins, extension methods, or generators in patch code
- No Provider/Riverpod/Bloc bindings (use simple StatefulWidget/setState)
- Interpreted code is slower than AOT (but Flutter framework runs natively)
- Patches must be compiled with matching dart_eval version

## 9. Platform support

| Platform | Update mechanism | Status |
|----------|-----------------|--------|
| Android | Native Kotlin plugin + FlutterLoader injection | Supported |
| iOS | dart_eval interpreter + CanopyPatch widget | Supported (partial) |
| Web | HTTP-based with Service Worker | Experimental |

## 10. Troubleshooting

### Patch downloaded but not applied

On Android, patches are applied on the next **cold start** (full process restart). Hot restart/reload is not sufficient. Kill and relaunch the app.

### Crash loop after patch

If the app crashes twice without calling `reportBootSuccess()`, the patched snapshot is rolled back automatically.

### "Cleartext HTTP traffic not permitted"

Add `android:usesCleartextTraffic="true"` to your `AndroidManifest.xml` `<application>` tag for local development over HTTP.

### Signature verification fails

Verify that the `public_key` in `canopy.yaml` matches the key generated by `canopy init`.
