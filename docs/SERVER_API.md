# Server API Reference

The Canopy server exposes a REST API over HTTP. All endpoints are under the `/api/v1/` prefix.

**Base URL:** `http://localhost:8080` (default)

## Authentication

The server supports two authentication modes:

### Bearer token (user auth)

Obtained by logging in via `POST /auth/login`. Used for dashboard and CLI operations.

```
Authorization: Bearer <token>
```

### API key (legacy app auth)

Returned when you create an app via `POST /api/v1/apps`. Used for CI/CD and programmatic access.

```
X-API-Key: cnpy_abc123def456...
```

### Query parameter token

For endpoints that serve downloadable files (exports, artifacts), you can pass the Bearer token as a query parameter when direct header injection is not possible (e.g., browser download links):

```
GET /api/v1/analytics/app/:app_id/export?token=<bearer_token>
```

Unauthenticated requests to protected endpoints receive a `401 Unauthorized` response with no body.

## Endpoints overview

| Method | Path | Auth | Description |
|--------|------|------|-------------|
| GET | `/health` | No | Health check |
| POST | `/auth/register` | No | Register a new user |
| POST | `/auth/login` | No | Login and get Bearer token |
| GET | `/auth/me` | Yes | Get current user |
| POST | `/api/v1/apps` | No | Create a new app |
| GET | `/api/v1/apps` | Yes | List all apps |
| GET | `/api/v1/apps/:app_id` | Yes | Get a single app |
| DELETE | `/api/v1/apps/:app_id` | Yes | Delete an app |
| POST | `/api/v1/releases` | Yes | Create a release |
| GET | `/api/v1/releases/:app_id` | Yes | List releases for an app |
| GET | `/api/v1/release/:release_id` | Yes | Get a single release |
| DELETE | `/api/v1/releases/:release_id` | Yes | Delete a release |
| PUT | `/api/v1/release/:release_id/notes` | Yes | Update release notes |
| GET | `/api/v1/releases/:app_id/:version/:platform/artifact` | Yes | Download release artifact |
| POST | `/api/v1/releases/:app_id/:version/:platform/rollback` | Yes | Rollback latest patch |
| POST | `/api/v1/patches` | Yes | Create a patch |
| GET | `/api/v1/patches/:release_id` | Yes | List patches for a release |
| PATCH | `/api/v1/patches/:patch_id` | Yes | Toggle patch active/inactive |
| GET | `/api/v1/check` | No | Check for available patch (device) |
| GET | `/api/v1/download/:patch_id` | No | Download a patch artifact (device) |
| POST | `/api/v1/analytics` | No | Report a device event |
| GET | `/api/v1/analytics` | Yes | Get aggregated analytics |
| GET | `/api/v1/analytics/app/:app_id` | Yes | Get per-app analytics |
| GET | `/api/v1/analytics/app/:app_id/export` | Yes | Export analytics CSV |
| GET | `/api/v1/devices` | Yes | List devices |
| GET | `/api/v1/flags/:app_id` | No | Get feature flags |

---

## Health check

### `GET /health`

Returns a plain-text health status. Also available at `GET /api/v1/health`.

**Authentication:** None

**Response:**

```
HTTP/1.1 200 OK
Content-Type: text/plain

ok
```

**Example:**

```bash
curl http://localhost:8080/health
```

---

## Auth

### `POST /auth/register`

Register a new user account.

**Authentication:** None

**Request body (JSON):**

```json
{
  "email": "user@example.com",
  "password": "securepassword"
}
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `email` | string | Yes | User email address |
| `password` | string | Yes | User password |

**Response (201 Created):**

```json
{
  "id": "u1a2b3c4-...",
  "email": "user@example.com",
  "created_at": "2025-01-15T14:30:00+00:00"
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 201 | User created |
| 400 | Invalid request body |
| 409 | Email already registered |
| 500 | Internal server error |

**Example:**

```bash
curl -X POST http://localhost:8080/auth/register \
  -H "Content-Type: application/json" \
  -d '{"email": "user@example.com", "password": "securepassword"}'
```

---

### `POST /auth/login`

Authenticate and receive a Bearer token.

**Authentication:** None

**Request body (JSON):**

```json
{
  "email": "user@example.com",
  "password": "securepassword"
}
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `email` | string | Yes | User email address |
| `password` | string | Yes | User password |

**Response (200 OK):**

```json
{
  "token": "eyJhbGciOiJIUzI1NiIs...",
  "user": {
    "id": "u1a2b3c4-...",
    "email": "user@example.com"
  }
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Login successful |
| 400 | Invalid request body |
| 401 | Invalid email or password |
| 500 | Internal server error |

**Example:**

```bash
curl -X POST http://localhost:8080/auth/login \
  -H "Content-Type: application/json" \
  -d '{"email": "user@example.com", "password": "securepassword"}'
```

---

### `GET /auth/me`

Get the currently authenticated user.

**Authentication:** Required (Bearer token)

**Response (200 OK):**

```json
{
  "id": "u1a2b3c4-...",
  "email": "user@example.com",
  "created_at": "2025-01-15T14:30:00+00:00"
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Success |
| 401 | Missing or invalid token |
| 500 | Internal server error |

**Example:**

```bash
curl http://localhost:8080/auth/me \
  -H "Authorization: Bearer eyJhbGciOiJIUzI1NiIs..."
```

---

## Apps

### `POST /api/v1/apps`

Create a new application. Returns the generated API key that must be used for all subsequent authenticated requests.

**Authentication:** None

**Request body (JSON):**

```json
{
  "name": "My Flutter App"
}
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `name` | string | Yes | Human-readable app name |

**Response (201 Created):**

```json
{
  "id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
  "name": "My Flutter App",
  "api_key": "cnpy_abc123def456789012345678901234",
  "created_at": "2025-01-15T14:30:00+00:00"
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 201 | App created |
| 400 | Invalid request body |
| 500 | Internal server error |

**Example:**

```bash
curl -X POST http://localhost:8080/api/v1/apps \
  -H "Content-Type: application/json" \
  -d '{"name": "My Flutter App"}'
```

---

### `GET /api/v1/apps`

List all registered apps. API keys are redacted in the response (only the first 12 characters are shown).

**Authentication:** Required

**Response (200 OK):**

```json
[
  {
    "id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
    "name": "My Flutter App",
    "api_key": "cnpy_abc123d...",
    "created_at": "2025-01-15T14:30:00+00:00"
  }
]
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Success |
| 401 | Missing or invalid API key |
| 500 | Internal server error |

**Example:**

```bash
curl http://localhost:8080/api/v1/apps \
  -H "X-API-Key: cnpy_abc123def456"
```

---

### `GET /api/v1/apps/:app_id`

Get a single app by ID.

**Authentication:** Required

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `app_id` | Application ID |

**Response (200 OK):**

```json
{
  "id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
  "name": "My Flutter App",
  "api_key": "cnpy_abc123d...",
  "created_at": "2025-01-15T14:30:00+00:00"
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Success |
| 401 | Missing or invalid API key |
| 404 | App not found |
| 500 | Internal server error |

**Example:**

```bash
curl http://localhost:8080/api/v1/apps/a1b2c3d4-... \
  -H "X-API-Key: cnpy_abc123def456"
```

---

### `DELETE /api/v1/apps/:app_id`

Delete an app and all its associated releases, patches, and analytics data.

**Authentication:** Required

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `app_id` | Application ID |

**Response (200 OK):**

```json
{
  "status": "ok"
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | App deleted |
| 401 | Missing or invalid API key |
| 404 | App not found |
| 500 | Internal server error |

**Example:**

```bash
curl -X DELETE http://localhost:8080/api/v1/apps/a1b2c3d4-... \
  -H "X-API-Key: cnpy_abc123def456"
```

---

## Releases

### `POST /api/v1/releases`

Create a new release by uploading a build artifact. Uses multipart form data.

**Authentication:** Required

**Request (multipart/form-data):**

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `metadata` | text (JSON) | Yes | Release metadata (see below) |
| `artifact` | file | Yes | The build artifact (e.g., `.zip`, `.aab`) |

**Metadata JSON:**

```json
{
  "app_id": "a1b2c3d4-...",
  "version": "1.0.0",
  "platform": "android",
  "flutter_version": "3.22.1",
  "public_key": "3f2a1b9c7d8e4f..."
}
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `app_id` | string | Yes | Application ID |
| `version` | string | Yes | Semver version string |
| `platform` | string | Yes | `android` or `ios` |
| `flutter_version` | string | Yes | Flutter SDK version used for the build |
| `public_key` | string | No | Hex-encoded Ed25519 public key for signature verification |

**Response (201 Created):**

```json
{
  "id": "r1a2b3c4-...",
  "app_id": "a1b2c3d4-...",
  "version": "1.0.0",
  "platform": "android",
  "flutter_version": "3.22.1",
  "artifact_path": "a1b2c3d4-.../releases/artifact.zip",
  "artifact_hash": "e3b0c44298fc1c149afb...",
  "public_key": "3f2a1b9c7d8e4f...",
  "created_at": "2025-01-15T14:30:00+00:00"
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 201 | Release created |
| 400 | Missing metadata or artifact field, invalid JSON |
| 401 | Missing or invalid API key |
| 409 | Release with this app_id+version+platform already exists |
| 500 | Internal server error |

**Example:**

```bash
curl -X POST http://localhost:8080/api/v1/releases \
  -H "X-API-Key: cnpy_abc123def456" \
  -F 'metadata={"app_id":"a1b2c3d4-...","version":"1.0.0","platform":"android","flutter_version":"3.22.1"}' \
  -F "artifact=@build/app-release.zip"
```

---

### `GET /api/v1/releases/:app_id`

List all releases for an application, ordered by creation date (newest first).

**Authentication:** Required

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `app_id` | Application ID |

**Response (200 OK):**

```json
[
  {
    "id": "r1a2b3c4-...",
    "app_id": "a1b2c3d4-...",
    "version": "1.0.0",
    "platform": "android",
    "flutter_version": "3.22.1",
    "artifact_path": "a1b2c3d4-.../releases/artifact.zip",
    "artifact_hash": "e3b0c44298fc1c149afb...",
    "public_key": "3f2a1b9c7d8e4f...",
    "created_at": "2025-01-15T14:30:00+00:00"
  }
]
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Success (may be an empty array) |
| 401 | Missing or invalid API key |
| 500 | Internal server error |

**Example:**

```bash
curl http://localhost:8080/api/v1/releases/a1b2c3d4-... \
  -H "X-API-Key: cnpy_abc123def456"
```

---

### `GET /api/v1/release/:release_id`

Get a single release by ID.

**Authentication:** Required

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `release_id` | Release ID |

**Response (200 OK):**

```json
{
  "id": "r1a2b3c4-...",
  "app_id": "a1b2c3d4-...",
  "version": "1.0.0",
  "platform": "android",
  "flutter_version": "3.22.1",
  "artifact_path": "a1b2c3d4-.../releases/artifact.zip",
  "artifact_hash": "e3b0c44298fc1c149afb...",
  "public_key": "3f2a1b9c7d8e4f...",
  "created_at": "2025-01-15T14:30:00+00:00"
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Success |
| 401 | Missing or invalid API key |
| 404 | Release not found |
| 500 | Internal server error |

**Example:**

```bash
curl http://localhost:8080/api/v1/release/r1a2b3c4-... \
  -H "X-API-Key: cnpy_abc123def456"
```

---

### `DELETE /api/v1/releases/:release_id`

Delete a release and all its associated patches.

**Authentication:** Required

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `release_id` | Release ID |

**Response (200 OK):**

```json
{
  "status": "ok"
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Release deleted |
| 401 | Missing or invalid API key |
| 404 | Release not found |
| 500 | Internal server error |

**Example:**

```bash
curl -X DELETE http://localhost:8080/api/v1/releases/r1a2b3c4-... \
  -H "X-API-Key: cnpy_abc123def456"
```

---

### `PUT /api/v1/release/:release_id/notes`

Update the release notes for a release.

**Authentication:** Required

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `release_id` | Release ID |

**Request body (JSON):**

```json
{
  "release_notes": "Bug fixes and improvements"
}
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `release_notes` | string | Yes | Release notes text |

**Response (200 OK):**

```json
{
  "status": "ok"
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Notes updated |
| 400 | Invalid request body |
| 401 | Missing or invalid API key |
| 404 | Release not found |
| 500 | Internal server error |

**Example:**

```bash
curl -X PUT http://localhost:8080/api/v1/release/r1a2b3c4-.../notes \
  -H "X-API-Key: cnpy_abc123def456" \
  -H "Content-Type: application/json" \
  -d '{"release_notes": "Bug fixes and improvements"}'
```

---

### `GET /api/v1/releases/:app_id/:version/:platform/artifact`

Download the release artifact as a streaming binary file.

**Authentication:** Required

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `app_id` | Application ID |
| `version` | Release version string |
| `platform` | `android` or `ios` |

**Response (200 OK):**

Binary file stream with headers:

```
Content-Type: application/octet-stream
Content-Length: 15234567
Content-Disposition: attachment; filename="release_<app_id>_<version>_<platform>.zip"
X-Artifact-Hash: e3b0c44298fc1c149afb...
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Artifact stream |
| 401 | Missing or invalid API key |
| 404 | Release not found |
| 500 | Artifact file missing from disk |

**Example:**

```bash
curl -o release.zip \
  http://localhost:8080/api/v1/releases/a1b2c3d4-.../1.0.0/android/artifact \
  -H "X-API-Key: cnpy_abc123def456"
```

---

## Patches

### `POST /api/v1/patches`

Create a patch by uploading a diff artifact. Uses multipart form data.

**Authentication:** Required

**Request (multipart/form-data):**

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `metadata` | text (JSON) | Yes | Patch metadata (see below) |
| `artifact` | file | Yes | The patch diff file |

**Metadata JSON:**

```json
{
  "release_id": "r1a2b3c4-...",
  "channel": "stable",
  "signature": "9e4f2a1b7c8d..."
}
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `release_id` | string | Yes | ID of the base release this patch targets |
| `channel` | string | No | Release channel (default: `stable`) |
| `signature` | string | No | Hex-encoded Ed25519 signature of the patch artifact |

**Response (201 Created):**

```json
{
  "id": "p1a2b3c4-...",
  "release_id": "r1a2b3c4-...",
  "number": 1,
  "artifact_path": "a1b2c3d4-.../patches/patch_1.zip",
  "artifact_hash": "abc123def456...",
  "signature": "9e4f2a1b7c8d...",
  "size_bytes": 251234,
  "channel": "stable",
  "created_at": "2025-01-16T11:00:00+00:00",
  "active": true
}
```

The `number` field is auto-incremented per release. A default 100% rollout is created automatically.

**Status codes:**

| Code | Description |
|------|-------------|
| 201 | Patch created |
| 400 | Missing metadata or artifact, invalid JSON |
| 401 | Missing or invalid API key |
| 404 | Release not found |
| 500 | Internal server error |

**Example:**

```bash
curl -X POST http://localhost:8080/api/v1/patches \
  -H "X-API-Key: cnpy_abc123def456" \
  -F 'metadata={"release_id":"r1a2b3c4-...","channel":"stable","signature":"9e4f2a1b7c8d..."}' \
  -F "artifact=@patch.bin"
```

---

### `GET /api/v1/patches/:release_id`

List all patches for a release, ordered by patch number (newest first).

**Authentication:** Required

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `release_id` | Release ID |

**Response (200 OK):**

```json
[
  {
    "id": "p1a2b3c4-...",
    "release_id": "r1a2b3c4-...",
    "number": 2,
    "artifact_path": "a1b2c3d4-.../patches/patch_2.zip",
    "artifact_hash": "def456abc789...",
    "signature": "7c8d9e4f2a1b...",
    "size_bytes": 312500,
    "channel": "stable",
    "created_at": "2025-01-18T09:15:00+00:00",
    "active": true
  }
]
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Success |
| 401 | Missing or invalid API key |
| 500 | Internal server error |

**Example:**

```bash
curl http://localhost:8080/api/v1/patches/r1a2b3c4-... \
  -H "X-API-Key: cnpy_abc123def456"
```

---

### `PATCH /api/v1/patches/:patch_id`

Toggle a patch between active and inactive states. Inactive patches are not served to devices.

**Authentication:** Required

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `patch_id` | Patch ID |

**Request body (JSON):**

```json
{
  "active": false
}
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `active` | boolean | Yes | Whether the patch should be active |

**Response (200 OK):**

```json
{
  "status": "ok",
  "active": false
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Patch updated |
| 400 | Invalid request body |
| 401 | Missing or invalid API key |
| 404 | Patch not found |
| 500 | Internal server error |

**Example:**

```bash
curl -X PATCH http://localhost:8080/api/v1/patches/p1a2b3c4-... \
  -H "X-API-Key: cnpy_abc123def456" \
  -H "Content-Type: application/json" \
  -d '{"active": false}'
```

---

### `POST /api/v1/releases/:app_id/:version/:platform/rollback`

Deactivate the latest active patch for a release. Devices will fall back to the previous active patch or the base release.

**Authentication:** Required

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `app_id` | Application ID |
| `version` | Release version string |
| `platform` | `android` or `ios` |

**Response (200 OK):**

```json
{
  "message": "Patch deactivated",
  "patch_id": "p1a2b3c4-...",
  "release_id": "r1a2b3c4-..."
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Patch deactivated |
| 401 | Missing or invalid API key |
| 404 | Release not found, or no active patch |
| 500 | Internal server error |

**Example:**

```bash
curl -X POST http://localhost:8080/api/v1/releases/a1b2c3d4-.../1.0.0/android/rollback \
  -H "X-API-Key: cnpy_abc123def456"
```

---

## Device endpoints

These endpoints are called by the Canopy SDK running on user devices. They do not require API key authentication.

### `GET /api/v1/check`

Check whether a newer patch is available for the current release.

**Authentication:** None

**Query parameters:**

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| `app_id` | string | Yes | Application ID |
| `platform` | string | Yes | `android` or `ios` |
| `release_version` | string | Yes | The release version the device is running |
| `device_id` | string | Yes | Unique device identifier (used for rollout targeting) |
| `patch_number` | integer | No | Current patch number on the device (0 or omitted if none) |
| `channel` | string | No | Release channel (default: `stable`) |

**Response (200 OK) -- update available:**

```json
{
  "patch_available": true,
  "patch_number": 3,
  "download_url": "/api/v1/download/p1a2b3c4-...",
  "hash": "abc123def456...",
  "size_bytes": 312500
}
```

**Response (200 OK) -- no update:**

```json
{
  "patch_available": false
}
```

The server evaluates rollout percentage and criteria rules before returning a patch. A device may not receive a patch even if one exists, depending on the rollout configuration.

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Check complete (patch may or may not be available) |
| 500 | Internal server error |

**Example:**

```bash
curl "http://localhost:8080/api/v1/check?app_id=a1b2c3d4-...&platform=android&release_version=1.0.0&device_id=device123&patch_number=0"
```

---

### `GET /api/v1/download/:patch_id`

Download a patch artifact as a streaming binary file.

**Authentication:** None

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `patch_id` | Patch ID (from the `download_url` in the check response) |

**Response (200 OK):**

Binary file stream with headers:

```
Content-Type: application/octet-stream
Content-Length: 312500
Content-Disposition: attachment; filename="patch_<patch_id>.zip"
X-Artifact-Hash: abc123def456...
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Patch artifact stream |
| 404 | Patch not found or not active |
| 500 | Artifact file missing from disk |

**Example:**

```bash
curl -o patch.bin http://localhost:8080/api/v1/download/p1a2b3c4-...
```

---

### `POST /api/v1/analytics`

Report a device event (app open, update applied, boot success, failure, etc.).

**Authentication:** None

**Request body (JSON):**

```json
{
  "app_id": "a1b2c3d4-...",
  "device_id": "device123",
  "platform": "android",
  "release_version": "1.0.0",
  "patch_number": 1,
  "event_type": "boot_success",
  "arch": "arm64-v8a",
  "os_version": "Android 14",
  "device_model": "Pixel 9a",
  "flutter_engine": "3.22.1",
  "metadata": {
    "boot_time_ms": 1234
  }
}
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `app_id` | string | Yes | Application ID |
| `device_id` | string | Yes | Unique device identifier |
| `platform` | string | Yes | `android` or `ios` |
| `release_version` | string | Yes | Release version the device is running |
| `patch_number` | integer | No | Current patch number (null if on base release) |
| `event_type` | string | Yes | One of: `app_open`, `boot_success`, `update_applied`, `update_failed`, `patch_downloaded`, `patch_rollback` |
| `arch` | string | No | CPU architecture (e.g., `arm64-v8a`, `armeabi-v7a`, `x86_64`) |
| `os_version` | string | No | OS version (e.g., `Android 14`, `iOS 17.2`) |
| `device_model` | string | No | Device model (e.g., `Pixel 9a`) |
| `flutter_engine` | string | No | Flutter engine version |
| `metadata` | object | No | Arbitrary JSON metadata for the event |

**Response:** `201 Created` with no body.

**Status codes:**

| Code | Description |
|------|-------------|
| 201 | Event recorded |
| 400 | Invalid request body |
| 500 | Internal server error |

**Example:**

```bash
curl -X POST http://localhost:8080/api/v1/analytics \
  -H "Content-Type: application/json" \
  -d '{
    "app_id": "a1b2c3d4-...",
    "device_id": "device123",
    "platform": "android",
    "release_version": "1.0.0",
    "patch_number": 1,
    "event_type": "boot_success",
    "arch": "arm64-v8a",
    "os_version": "Android 14",
    "device_model": "Pixel 9a"
  }'
```

---

## Analytics (Authenticated)

These endpoints return aggregated analytics data for the authenticated user. They require a Bearer token or API key.

### `GET /api/v1/analytics`

Returns aggregated stats across all apps for the authenticated user.

**Authentication:** Required

**Response (200 OK):**

```json
{
  "total_apps": 2,
  "total_releases": 5,
  "total_patches": 12,
  "total_devices": 340,
  "devices_by_arch": [
    { "arch": "arm64-v8a", "count": 280 }
  ],
  "devices_by_release": [
    { "version": "1.0.0", "count": 200 }
  ],
  "adoption_timeline": [
    { "date": "2026-04-01", "patches": { "1": 80, "2": 20 }, "devices": 100 }
  ],
  "recent_activity": [
    { "id": "...", "type": "update_applied", "description": "...", "timestamp": "..." }
  ],
  "patch_success_rate": {
    "applied": 450,
    "failed": 12
  },
  "health_status": {
    "server": "healthy",
    "storage": "healthy",
    "uptime": 99.9,
    "version": "0.2.0"
  }
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Success |
| 401 | Missing or invalid token |
| 500 | Internal server error |

**Example:**

```bash
curl http://localhost:8080/api/v1/analytics \
  -H "Authorization: Bearer eyJhbGciOiJIUzI1NiIs..."
```

---

### `GET /api/v1/analytics/app/:app_id`

Returns aggregated stats scoped to a single app. Same response shape as `GET /api/v1/analytics`.

**Authentication:** Required

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `app_id` | Application ID |

**Response (200 OK):**

Same structure as `GET /api/v1/analytics`, but scoped to the specified app.

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Success |
| 401 | Missing or invalid token |
| 404 | App not found |
| 500 | Internal server error |

**Example:**

```bash
curl http://localhost:8080/api/v1/analytics/app/a1b2c3d4-... \
  -H "Authorization: Bearer eyJhbGciOiJIUzI1NiIs..."
```

---

### `GET /api/v1/analytics/app/:app_id/export`

Export raw analytics data as a CSV file. Supports `?token=<bearer_token>` query parameter for direct browser download links.

**Authentication:** Required (Bearer token, API key, or `?token=` query parameter)

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `app_id` | Application ID |

**Response (200 OK):**

```
Content-Type: text/csv
Content-Disposition: attachment; filename="analytics_<app_id>.csv"
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | CSV file stream |
| 401 | Missing or invalid token |
| 404 | App not found |
| 500 | Internal server error |

**Example:**

```bash
curl -o analytics.csv \
  http://localhost:8080/api/v1/analytics/app/a1b2c3d4-.../export \
  -H "Authorization: Bearer eyJhbGciOiJIUzI1NiIs..."
```

Or via query parameter for browser download links:

```
http://localhost:8080/api/v1/analytics/app/a1b2c3d4-.../export?token=eyJhbGciOiJIUzI1NiIs...
```

---

## Devices

### `GET /api/v1/devices`

List unique devices with their latest known state. Results are paginated.

**Authentication:** Required

**Query parameters:**

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| `page` | integer | No | 1 | Page number |
| `per_page` | integer | No | 50 | Results per page |
| `platform` | string | No | | Filter by platform (`android` or `ios`) |
| `arch` | string | No | | Filter by CPU architecture |
| `app_id` | string | No | | Filter by application ID |

**Response (200 OK):**

```json
{
  "devices": [
    {
      "device_id": "...",
      "platform": "android",
      "arch": "arm64-v8a",
      "os_version": "Android 14",
      "device_model": "Pixel 9a",
      "release_version": "1.0.0",
      "patch_number": 2,
      "last_seen": "...",
      "app_id": "..."
    }
  ],
  "total": 340,
  "page": 1,
  "per_page": 50
}
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Success |
| 401 | Missing or invalid token |
| 500 | Internal server error |

**Example:**

```bash
curl "http://localhost:8080/api/v1/devices?page=1&per_page=50&platform=android" \
  -H "Authorization: Bearer eyJhbGciOiJIUzI1NiIs..."
```

---

### `GET /api/v1/flags/:app_id`

Get all feature flags for an application.

**Authentication:** None

**Path parameters:**

| Parameter | Description |
|-----------|-------------|
| `app_id` | Application ID |

**Response (200 OK):**

```json
[
  {
    "key": "new_onboarding",
    "enabled": true
  },
  {
    "key": "dark_mode_v2",
    "enabled": false
  }
]
```

**Status codes:**

| Code | Description |
|------|-------------|
| 200 | Success (may be an empty array) |
| 500 | Internal server error |

**Example:**

```bash
curl http://localhost:8080/api/v1/flags/a1b2c3d4-...
```
