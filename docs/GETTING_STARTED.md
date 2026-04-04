# Getting Started with Canopy

This guide walks you through setting up Canopy from scratch: running the server, installing the CLI, integrating the SDK into your Flutter app, and pushing your first over-the-air patch.

## Prerequisites

| Tool | Minimum version | Purpose |
|------|----------------|---------|
| **Rust** | 1.75+ | Build and run the Canopy server |
| **Dart SDK** | 3.0+ | Run the Canopy CLI |
| **Flutter** | 3.19+ | Build your app and use the SDK |
| **Node.js** | 18+ | Only if using the dashboard (optional) |
| **Docker** | 20+ | Alternative to building the server from source |

Verify your environment:

```bash
rustc --version
dart --version
flutter --version
```

## 1. Clone the repository

```bash
git clone https://gitlab.com/Lilas7/canopy.git
cd canopy
```

## 2. Start the server

### Option A: Run from source

```bash
cd server
cargo run --release
```

The server starts on `http://localhost:8080` by default. Configuration is via environment variables:

| Variable | Default | Description |
|----------|---------|-------------|
| `HOST` | `0.0.0.0` | Bind address |
| `PORT` | `8080` | Listen port |
| `DATABASE_URL` | `sqlite:canopy.db?mode=rwc` | SQLite database path |
| `STORAGE_PATH` | `./storage` | Directory for release and patch artifacts |

Example with custom settings:

```bash
PORT=9000 STORAGE_PATH=/var/canopy/storage cargo run --release
```

### Option B: Docker Compose

```bash
docker-compose up -d
```

This starts the server with a persistent SQLite database and artifact storage volume.

### Verify the server is running

```bash
curl http://localhost:8080/health
# Expected output: ok
```

## 3. Install the CLI

The CLI is a Dart package. Activate it globally with `dart pub global activate`:

```bash
cd cli
dart pub global activate --source path .
```

Or install from pub.dev once published:

```bash
dart pub global activate canopy_cli
```

Make sure the Dart global bin directory is on your PATH:

```bash
# Add to your shell profile (.bashrc, .zshrc, etc.)
export PATH="$PATH:$HOME/.pub-cache/bin"
```

Verify the CLI is installed:

```bash
canopy --help
```

## 4. Log in

Store your API credentials so the CLI can authenticate with the server:

```bash
canopy login
```

You will be prompted for your API key. If this is a fresh server, you will receive an API key when you initialize your first project in the next step.

## 5. Initialize a Flutter project

Navigate to your Flutter project root (where `pubspec.yaml` lives) and run:

```bash
canopy init --server http://localhost:8080 --name "My App"
```

This does three things:

1. Registers the app on the Canopy server and returns an API key
2. Generates an Ed25519 signing keypair (private key stored in `~/.canopy/keys/`)
3. Creates a `canopy.yaml` config file in your project root

The output looks like:

```
Canopy initialized successfully!

  App ID:      a1b2c3d4-...
  App Name:    My App
  Server:      http://localhost:8080
  Public Key:  3f2a1b9c7d8e4f...
  Private Key: /Users/you/.canopy/keys/a1b2c3d4-....pem

Next steps:
  1. Add canopy.yaml to version control
  2. Do NOT commit your private key (~/.canopy/keys/)
  3. Run "canopy release --platform android" to create your first release
```

**Important:** Add `canopy.yaml` to version control. Never commit the private key.

## 6. Create your first release

A release captures the full build artifact for a specific platform and version. All future patches are diffs against this baseline.

```bash
canopy release --platform android
```

This will:

1. Run `flutter build` for the target platform
2. Locate the build artifact
3. Compute a SHA-256 hash
4. Upload the artifact to the Canopy server

Use `--version` to override the version from `pubspec.yaml`, or `--skip-build` to use existing artifacts:

```bash
canopy release --platform android --version 1.0.0 --skip-build
```

## 7. Make a code change

Edit your Flutter code. For example, change a text string or fix a bug. This is the change you want to push over-the-air without going through the app store.

## 8. Push your first patch

Create and upload a binary diff against the release you just created:

```bash
canopy patch --platform android --release 1.0.0
```

This will:

1. Download the reference release artifact from the server
2. Build the current Flutter project
3. Generate a binary diff (using bidiff+zstd if available, or a full copy)
4. Sign the patch with your Ed25519 private key
5. Upload the signed patch to the server

Output:

```
Patch created successfully!

  Patch Number: 1
  Release:      v1.0.0
  Platform:     android
  Size:         245.3 KB
  Hash:         a3f8c1d2e7b9...
  Signature:    9e4f2a1b7c8d...
```

## 9. Verify on device

If you have already integrated the Canopy SDK into your app (see the [SDK Guide](SDK_GUIDE.md)), the app will check for updates on launch.

1. Open your app on a device or emulator running the release build
2. The SDK calls `GET /api/v1/check` with the app ID, platform, and current release version
3. The server responds with the available patch details
4. The SDK downloads, verifies, and stages the patch
5. On next app restart, the patched code is loaded

You can check the current status of your releases and patches at any time:

```bash
canopy status
```

## Next steps

- [CLI Reference](CLI_REFERENCE.md) -- Full documentation for every CLI command
- [Server API](SERVER_API.md) -- REST API reference for the Canopy server
- [SDK Guide](SDK_GUIDE.md) -- Integrate the Flutter SDK into your app
- [Architecture](ARCHITECTURE.md) -- How Canopy works under the hood
