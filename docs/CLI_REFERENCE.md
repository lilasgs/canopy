# CLI Reference

The Canopy CLI (`canopy`) is a Dart command-line tool for managing releases, patches, and project configuration. It communicates with the Canopy server over HTTP.

## Global behavior

- Configuration is read from `canopy.yaml` in the current directory (created by `canopy init`)
- Credentials are stored in `~/.canopy/credentials.json` (created by `canopy login`)
- Signing keys are stored in `~/.canopy/keys/<app_id>.pem`

## Exit codes

| Code | Meaning |
|------|---------|
| `0` | Success |
| `64` | Usage error (bad arguments, missing required options) |
| `70` | Software error (server error, missing config, failed build) |

---

## `canopy init`

Initialize Canopy in a Flutter project. Registers the app on the server, generates a signing keypair, and creates `canopy.yaml`.

### Synopsis

```
canopy init [--server <url>] [--name <app_name>]
```

### Options

| Option | Abbr | Default | Description |
|--------|------|---------|-------------|
| `--server` | `-s` | `http://localhost:8080` | Canopy server URL |
| `--name` | `-n` | *(prompt)* | App name. Prompts interactively if not provided |

### Description

1. Verifies the current directory contains a `pubspec.yaml` (must be a Flutter project)
2. Checks if `canopy.yaml` already exists (prompts to overwrite if so)
3. Requires authentication -- run `canopy login` first
4. Calls `POST /api/v1/apps` to register the app
5. Generates an Ed25519 keypair for patch signing
6. Saves private key to `~/.canopy/keys/<app_id>.pem`
7. Writes `canopy.yaml` with `app_id`, `app_name`, `server_url`, and `public_key`

### Example

```bash
canopy init --server https://canopy.example.com --name "My App"
```

### Exit codes

- `0` -- Initialized successfully
- `64` -- Not in a Flutter project or empty app name
- `70` -- Not logged in, server registration failed

---

## `canopy login`

Store API credentials for the Canopy server.

### Synopsis

```
canopy login [--api-key <key>]
```

### Options

| Option | Abbr | Default | Description |
|--------|------|---------|-------------|
| `--api-key` | `-k` | *(prompt)* | API key. Prompts interactively if not provided |

### Description

1. Prompts for an API key if not passed via `--api-key`
2. Optionally prompts for an email address
3. Saves credentials to `~/.canopy/credentials.json`

The API key is the `cnpy_...` key returned when you create an app via `canopy init` or the server API.

### Example

```bash
# Interactive
canopy login

# Non-interactive (e.g., CI)
canopy login --api-key cnpy_abc123def456
```

### Exit codes

- `0` -- Credentials saved
- `64` -- Empty API key
- `70` -- Failed to write credentials file

---

## `canopy release`

Build and upload a new release for code push.

### Synopsis

```
canopy release --platform <android|ios> [--version <version>] [--skip-build]
```

### Options

| Option | Abbr | Default | Description |
|--------|------|---------|-------------|
| `--platform` | `-p` | *(required)* | Target platform: `android` or `ios` |
| `--version` | `-v` | pubspec version | Release version string (e.g., `1.0.0`). Defaults to the `version` field in `pubspec.yaml`, stripped of build metadata |
| `--skip-build` | | `false` | Skip `flutter build` and use existing build artifacts |

### Description

1. Loads `canopy.yaml` and credentials
2. Resolves version from `--version` flag or `pubspec.yaml`
3. Runs `flutter build` for the target platform (unless `--skip-build`)
4. Locates the build artifact on disk
5. Computes a SHA-256 hash of the artifact
6. Uploads the artifact to the server via `POST /api/v1/releases` (multipart)

A release is the baseline against which future patches are diffed. You create one release per (version, platform) pair.

### Example

```bash
# Build and upload Android release
canopy release --platform android

# Use existing build, specify version explicitly
canopy release --platform ios --version 2.1.0 --skip-build
```

### Exit codes

- `0` -- Release created
- `64` -- Could not determine version
- `70` -- Not logged in, build failed, artifact not found, upload failed

---

## `canopy patch`

Create and upload a binary diff patch against an existing release.

### Synopsis

```
canopy patch --platform <android|ios> --release <version> [--skip-build]
```

### Options

| Option | Abbr | Default | Description |
|--------|------|---------|-------------|
| `--platform` | `-p` | *(required)* | Target platform: `android` or `ios` |
| `--release` | `-r` | *(required)* | Base release version to patch against (e.g., `1.0.0`) |
| `--skip-build` | | `false` | Skip `flutter build` and use existing build artifacts |

### Description

1. Loads `canopy.yaml`, credentials, and signing key
2. Downloads the reference release artifact from the server
3. Builds the current Flutter project (unless `--skip-build`)
4. Generates a binary diff between the old and new artifacts
   - Uses `bidiff+zstd` compression when available
   - Falls back to a full artifact copy otherwise
5. Signs the patch with the Ed25519 private key
6. Computes the SHA-256 hash of the patch
7. Uploads the signed patch via `POST /api/v1/patches` (multipart)

Patches are auto-numbered incrementally per release (1, 2, 3, ...) and activated immediately with a 100% rollout.

### Example

```bash
# Patch against release 1.0.0 for Android
canopy patch --platform android --release 1.0.0

# Using pre-built artifacts
canopy patch --platform ios --release 2.1.0 --skip-build
```

### Exit codes

- `0` -- Patch created
- `70` -- Not logged in, signing key missing, build failed, diff failed, upload failed

---

## `canopy rollback`

Deactivate the latest patch for a release, causing devices to revert to the previous patch or the base release.

### Synopsis

```
canopy rollback --release <version> --platform <android|ios>
```

### Options

| Option | Abbr | Default | Description |
|--------|------|---------|-------------|
| `--release` | `-r` | *(required)* | Release version to rollback |
| `--platform` | `-p` | *(required)* | Target platform: `android` or `ios` |

### Description

1. Loads `canopy.yaml` and credentials
2. Displays a warning and asks for confirmation
3. Calls `POST /api/v1/releases/:app_id/:version/:platform/rollback`
4. The server sets `active = 0` on the latest active patch for that release

After rollback, devices checking for updates will either receive the previous active patch or no patch (reverting to the base release).

### Example

```bash
canopy rollback --release 1.0.0 --platform android
```

### Exit codes

- `0` -- Rollback complete (or cancelled by user)
- `70` -- Not logged in, config invalid, server error

---

## `canopy status`

Show releases and patch adoption status.

### Synopsis

```
canopy status
```

### Options

None.

### Description

1. Loads `canopy.yaml` and credentials
2. Calls `GET /api/v1/releases/:app_id` to fetch all releases
3. Displays each release with its patches, showing:
   - Release version, platform, ID, hash, size, creation date
   - For each patch: number, active/inactive status, size, download count, adoption rate, creation date

### Example

```bash
canopy status
```

Output:

```
App: My App (a1b2c3d4-...)
============================================================

Release v1.0.0 (android)
  ID:      e5f6a7b8-...
  Hash:    3f2a1b9c7d8e4f...
  Size:    15.2 MB
  Created: 2025-01-15 14:30
  Patches:
    #2 [active] 312.5 KB | 1842 downloads | 87.3% adopted | 2025-01-18 09:15
    #1 [inactive] 245.3 KB | 3201 downloads | 95.1% adopted | 2025-01-16 11:00
```

### Exit codes

- `0` -- Status displayed (even if no releases exist)
- `70` -- Not logged in, config invalid, server error

---

## `canopy doctor`

Check environment setup for Canopy.

### Synopsis

```
canopy doctor
```

### Options

None.

### Description

Runs a series of diagnostic checks and reports the result of each:

| Check | Status | Notes |
|-------|--------|-------|
| Flutter installed | OK/FAIL | Checks PATH and reports version |
| Dart SDK | OK/FAIL | Reports Dart version |
| `canopy.yaml` found | OK/WARN | Reports app name if found |
| Signing key | OK/FAIL | Checks `~/.canopy/keys/<app_id>.pem` |
| Server reachable | OK/WARN | Pings the configured server URL |
| Credentials configured | OK/WARN | Checks `~/.canopy/credentials.json` |
| `bsdiff` available | OK/WARN | Optional; enables optimal binary diffing |

### Example

```bash
canopy doctor
```

Output:

```
Canopy Doctor
========================================

[OK] Flutter installed (3.22.1)
[OK] Dart SDK (3.4.1)
[OK] canopy.yaml found (app: My App)
[OK] Signing key found
[OK] Server reachable (http://localhost:8080)
[OK] Credentials configured (user@example.com)
[WARN] bsdiff not found (patches will use full artifacts)

Some checks failed. See above for details.
```

### Exit codes

- `0` -- Always exits with 0 (even when checks fail). Check the output for warnings.
