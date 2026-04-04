# Canopy

**Open-source code push for Flutter. All platforms.**

Push Dart code and asset updates to your Flutter apps instantly — without waiting for app store reviews. Self-hosted, multi-platform, and fully open-source.

---

## Why Canopy?

| Feature | Shorebird | Canopy |
|---|---|---|
| Pricing | Freemium / Proprietary | **Free & open-source** |
| Hosting | Cloud-only | **Self-hosted + cloud** |
| Platforms | iOS + Android | **iOS, Android, Web, macOS, Windows, Linux** |
| Rollouts | All-or-nothing | **Staged rollouts, canary, segmentation** |
| Assets | Dart code only | **Dart code + assets** |
| Dashboard | Basic | **Analytics, rollback, feature flags** |

## How It Works

```
Developer                          Server                           Device
   |                                 |                                |
   |  canopy release                 |                                |
   |  (build + upload snapshot)      |                                |
   |  -----------------------------> |                                |
   |                                 |  stores release artifacts      |
   |                                 |                                |
   |  canopy patch                   |                                |
   |  (diff + sign + upload)         |                                |
   |  -----------------------------> |                                |
   |                                 |  stores patch                  |
   |                                 |                                |
   |                                 |  <--- check for update -----  |
   |                                 |  --- patch URL + hash ------>  |
   |                                 |                                |
   |                                 |         download, verify,      |
   |                                 |         apply on next restart  |
```

---

## E2E Flow — Tested on Real Device

This is a real code push flow, tested on a Pixel 9a running Android 16. The entire update cycle completes in under 400ms.

### Steps

1. **Build the app** in release mode and upload `libapp.so` as the release artifact
2. **Make a code change** (e.g. change primary color from orange `#FF4400` to blue `#2563EB`)
3. **Rebuild and upload as a patch** against the existing release
4. **Open the app on the device** — the SDK automatically detects, downloads, and stages the patch
5. **Kill and reopen** — the new code is loaded. Color changes instantly, no Play Store needed.

### Server Logs (actual timestamps)

```
09:43:31.273  POST /api/v1/analytics        → app_open         (201, 18ms)
09:43:31.273  GET  /api/v1/check            → patch #3 found   (200, 1ms)
09:43:31.289  GET  /api/v1/download/7bfa... → 7.5 MB streamed  (200, 1ms)
09:43:31.586  POST /api/v1/analytics        → patch_downloaded  (201, 9ms)
09:43:31.628  POST /api/v1/analytics        → update_applied    (201, 3ms)
09:43:31.628  POST /api/v1/analytics        → boot_success      (201, 10ms)
```

**Total time from app open to patch applied: 355ms.**

### Dashboard After Update

The Insights tab for the release shows real data from the device:

- **Active Devices**: 1
- **Patch Success Rate**: 100% (3 applied, 0 failed)
- **Devices per Patch**: bar chart showing device distribution across Patch #1, #2, #3
- **Devices by Architecture**: `arm64-v8a 100%` (collected from the Pixel 9a)

---

## Architecture

Canopy is a monorepo with 5 components:

```
canopy/
  cli/          # Developer CLI (Dart) — build, diff, push, rollback
  server/       # Distribution server (Rust) — API, storage, rollout engine
  sdk/          # Flutter package (Dart) — programmatic update control
  updater/      # Native updater (Rust) — patch download, verify, apply
  dashboard/    # Web dashboard (React) — analytics, releases, feature flags
  docs/         # Documentation
```

### Component Overview

**CLI** (`canopy` command)
- `canopy init` — initialize a Flutter project for Canopy
- `canopy release` — build and upload a release snapshot
- `canopy patch` — generate a diff patch and push it
- `canopy rollback` — revert to a previous version
- `canopy status` — check deployment status
- `canopy doctor` — verify environment setup

**Server** (Rust, Axum)
- REST API for CLI uploads and device patch checks
- S3-compatible storage (local, AWS, GCS, MinIO)
- Release management with channels (stable, beta, canary)
- Staged rollout engine (percentage-based, geo, device criteria)
- Feature flag system
- Webhook notifications

**SDK** (Flutter/Dart package)
- `CanopyUpdater` class for programmatic control
- Automatic background update checks
- Update tracks/channels support
- Event callbacks (onUpdateAvailable, onUpdateApplied, onError)

**Updater** (Rust, statically linked)
- Binary diff application (bidiff + zstd)
- SHA-256 integrity verification
- Ed25519 patch signature verification
- Crash loop protection (auto-rollback on boot failure)
- Fail-open design (network failure = run last known good state)

**Dashboard** (React + TypeScript)
- Release and patch management
- Real-time adoption metrics
- Crash rate monitoring with auto-rollback triggers
- Feature flag management
- Audit log

## Platform Strategy

| Platform | Patch Mechanism | Engine Fork Required |
|---|---|---|
| **Web** | Replace `main.dart.js` bundle | No |
| **Android** | Replace AOT snapshot (`libapp.so`) | Yes (minimal) |
| **macOS** | Replace AOT snapshot + assets | Yes (minimal) |
| **Windows** | Replace AOT snapshot + assets | Yes (minimal) |
| **Linux** | Replace AOT snapshot + assets | Yes (minimal) |
| **iOS** | Interpreter for changed functions | Yes (deep — Dart VM fork) |

Web and Desktop are the easiest targets. Android requires engine integration but not Dart VM changes. iOS is the hardest due to Apple's restrictions on dynamic code execution.

## Roadmap

### Phase 1 — Foundation (Web + CLI + Server)
- [x] CLI: `init`, `release`, `patch`, `status`
- [x] Server: REST API, local file storage, release management
- [x] SDK: basic update check and download
- [ ] Web platform: replace `main.dart.js` remotely
- [x] Patch generation: bidiff + zstd compression
- [x] Ed25519 patch signing and verification

### Phase 2 — Desktop
- [ ] macOS, Windows, Linux snapshot replacement
- [ ] Asset patching (images, translations, configs)
- [x] Updater: crash loop protection, fail-open
- [x] Staged rollouts (percentage-based)

### Phase 3 — Android
- [x] Flutter engine fork (minimal — snapshot loading)
- [x] `libapp.so` patching
- [ ] CI/CD integrations (GitHub Actions, GitLab CI)

### Phase 4 — Dashboard & Analytics
- [x] Web dashboard (React)
- [x] Real-time adoption metrics
- [ ] Auto-rollback on crash rate spike
- [x] Feature flags
- [ ] Audit log

### Phase 5 — iOS
- [ ] Dart VM fork with custom interpreter
- [ ] Per-function linker
- [ ] Object pool stabilization
- [ ] App Store compliance validation

## Tech Stack

| Component | Technology | Why |
|---|---|---|
| CLI | Dart | Same ecosystem as Flutter developers |
| Server | Rust (Axum) | Performance, single binary, memory safety |
| Updater | Rust | Statically linked into engine, no runtime deps |
| SDK | Dart | Flutter package, pub.dev distribution |
| Dashboard | React + TypeScript | Widely adopted, rich ecosystem |
| Diff Engine | bidiff + zstd | Proven, small patches, fast decompression |
| Signing | Ed25519 | Modern, fast, small signatures (vs RSA) |
| Storage | S3-compatible | Works with AWS, GCS, MinIO, local FS |

## Security

- **Ed25519 patch signing** — developer signs patches with their private key, device verifies with embedded public key
- **SHA-256 integrity** — every patch hash-verified before and after application
- **TLS everywhere** — all communication over HTTPS
- **Crash loop protection** — bad patches auto-rollback, never loaded again
- **Audit log** — full history of who pushed what, when
- **Self-hosted** — your code never leaves your infrastructure

## Getting Started

```bash
# Install the CLI
dart pub global activate canopy_cli

# Initialize your project
canopy init

# Create a release
canopy release --platform android

# Push an update
canopy patch --platform android
```

See [docs/GETTING_STARTED.md](docs/GETTING_STARTED.md) for the full guide.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

## License

Canopy is released under the [Apache License 2.0](LICENSE).
