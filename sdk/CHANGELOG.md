# Changelog

## 0.1.0

- Initial release
- Android code push via AOT snapshot replacement (no engine fork)
- `CanopyUpdater.initFromAsset()` — initialize from bundled `canopy.yaml`
- `CanopyUpdater.init()` — initialize with explicit parameters
- `CanopyFlutterActivity` — drop-in replacement for `FlutterActivity`
- `CanopyInitProvider` — early boot snapshot resolution
- SHA-256 + Ed25519 signature verification
- Crash-loop detection with automatic rollback
- Event stream for update lifecycle tracking
- HTTP-based updater fallback for non-Android platforms
