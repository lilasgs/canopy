# Security Policy

## Supported versions

| Version | Supported |
|---------|-----------|
| 0.1.x | Yes (current) |

As Canopy is pre-1.0, only the latest release receives security updates. We strongly recommend running the latest version at all times.

## Reporting vulnerabilities

If you discover a security vulnerability in Canopy, please report it responsibly.

**Email:** security@canopy.dev

Please include:

- A description of the vulnerability
- Steps to reproduce
- The affected component (server, CLI, SDK, engine)
- Your assessment of severity

**Do not** open a public GitHub issue for security vulnerabilities.

## Response timeline

| Step | Target |
|------|--------|
| Acknowledge receipt | 48 hours |
| Initial assessment | 5 business days |
| Fix development | 14 days for critical, 30 days for others |
| Public disclosure | After fix is released, coordinated with reporter |

We will work with you to understand and validate the issue before developing a fix. You will be credited in the advisory unless you prefer to remain anonymous.

## Security model

Canopy implements defense-in-depth across the update pipeline:

### Patch signing (Ed25519)

Every patch is signed with an Ed25519 private key during `canopy patch`. The corresponding public key is embedded in the app at build time.

- **Key generation:** `canopy init` generates a fresh Ed25519 keypair. The private key is stored at `~/.canopy/keys/<app_id>.pem` and must never be committed to version control.
- **Signing:** `canopy patch` signs the patch artifact with the private key before uploading.
- **Verification:** The SDK verifies the Ed25519 signature against the embedded public key before applying any patch. Patches with invalid or missing signatures are rejected.

### Integrity verification (SHA-256)

All artifacts (releases and patches) are hashed with SHA-256 at upload time. The hash is stored in the database and returned in API responses.

- **Upload:** The server independently computes the SHA-256 hash of uploaded artifacts and stores it alongside the record.
- **Download:** The `X-Artifact-Hash` header is included in all artifact download responses. The SDK verifies the hash of downloaded data against the expected value before staging.
- **CLI:** The CLI computes and verifies hashes when downloading reference artifacts for diff generation.

### Transport security (TLS)

All communication between the SDK and the server, and between the CLI and the server, should use HTTPS in production. The server itself does not terminate TLS -- deploy it behind a reverse proxy (e.g., Nginx, Caddy, Traefik) with a valid TLS certificate.

### Crash protection and automatic rollback

The native Android layer tracks consecutive boot failures. If the app crashes multiple times without calling `reportBootSuccess()`, the SDK automatically rolls back to the previous known-good state (the prior patch or the base release). This prevents a bad patch from bricking the app.

### API key authentication

Server management endpoints (creating releases, uploading patches, rollback) require an `X-API-Key` header. API keys are generated per-app during `canopy init` and follow the format `cnpy_<uuid>`.

Device-facing endpoints (check for update, download patch, analytics, feature flags) do not require API key authentication, as they are called by end-user devices.

## Known limitations

- **No key rotation mechanism:** There is currently no built-in way to rotate the Ed25519 signing keypair without re-initializing the app. Losing the private key means you cannot push new patches to existing app installations until they update to a new release with a new public key.

- **SQLite single-node:** The server uses SQLite, which limits it to a single-node deployment. For high-availability setups, consider placing a load balancer in front of multiple instances with a shared database (PostgreSQL support is planned).

- **No certificate pinning:** The SDK does not implement certificate pinning for server connections. TLS validation relies on the system certificate store.

- **iOS code push constraints:** iOS has stricter limitations on runtime code loading. See `docs/IOS_STRATEGY.md` for the current approach and limitations.

- **No end-to-end encryption:** Patch artifacts are signed and integrity-verified, but not encrypted. An attacker with access to the server storage could read (but not modify without detection) patch contents.

- **Device-facing endpoints are unauthenticated:** The check, download, analytics, and feature flag endpoints do not require authentication. An attacker could enumerate app IDs and download patches. Patches are binary diffs that are not useful without the base release, and signature verification prevents tampering, but this should be considered in your threat model.

## Best practices

1. **Never commit private keys.** The `.gitignore` already excludes `*.pem` and `*.key`. Verify this before pushing.

2. **Use HTTPS in production.** Always deploy the server behind a TLS-terminating reverse proxy.

3. **Restrict server access.** Use firewall rules or network policies to limit who can reach the management API endpoints.

4. **Call `reportBootSuccess()` reliably.** This enables the crash-loop rollback safety net. Call it only after the app is in a known-good state.

5. **Monitor patch adoption.** Use `canopy status` and the analytics endpoint to track rollout health. Roll back immediately if adoption drops or failure rates spike.

6. **Back up your signing keys.** Store the private key securely (e.g., in a secrets manager or encrypted backup). Losing it requires re-initializing the app and publishing a new release through the app store.
