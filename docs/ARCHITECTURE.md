# Canopy — Architecture Technique

## Vue d'ensemble

```
┌──────────────────────────────────────────────────────────────────┐
│                        DEVELOPER SIDE                            │
│                                                                  │
│  ┌─────────────────────────────────────────────────────────┐     │
│  │                    Canopy CLI (Dart)                     │     │
│  │                                                         │     │
│  │  canopy release        canopy patch        canopy       │     │
│  │  ┌──────────────┐      ┌──────────────┐   rollback     │     │
│  │  │ flutter build│      │ flutter build│   ┌──────────┐ │     │
│  │  │ snapshot     │      │ bidiff       │   │ API call  │ │     │
│  │  │ upload       │      │ sign (Ed25519│   │ revert    │ │     │
│  │  └──────────────┘      │ upload       │   └──────────┘ │     │
│  │                        └──────────────┘                 │     │
│  └────────────────────────────┬────────────────────────────┘     │
│                               │ HTTPS                            │
└───────────────────────────────┼──────────────────────────────────┘
                                │
┌───────────────────────────────┼──────────────────────────────────┐
│                        CANOPY SERVER (Rust)                      │
│                               │                                  │
│  ┌────────────────────────────▼───────────────────────────────┐  │
│  │                     API Layer (Axum)                        │  │
│  │                                                             │  │
│  │  /api/v1/releases    POST   Upload release artifacts        │  │
│  │  /api/v1/patches     POST   Upload patch                    │  │
│  │  /api/v1/check       GET    Device patch check              │  │
│  │  /api/v1/download    GET    Patch download (signed URL)     │  │
│  │  /api/v1/analytics   POST   Device telemetry                │  │
│  │  /api/v1/flags       GET    Feature flags for app           │  │
│  └────────┬──────────┬──────────┬──────────┬─────────────────┘  │
│           │          │          │          │                      │
│  ┌────────▼───┐ ┌────▼────┐ ┌──▼───────┐ ┌▼──────────────────┐  │
│  │  Release   │ │ Storage │ │ Rollout  │ │ Analytics Engine  │  │
│  │  Manager   │ │ Backend │ │ Engine   │ │                   │  │
│  │            │ │         │ │          │ │ - adoption rate   │  │
│  │ - versions │ │ - S3    │ │ - % based│ │ - crash rate      │  │
│  │ - channels │ │ - GCS   │ │ - geo    │ │ - auto-rollback   │  │
│  │ - metadata │ │ - MinIO │ │ - device │ │ - feature flags   │  │
│  │ - audit    │ │ - local │ │ - canary │ │                   │  │
│  └────────────┘ └─────────┘ └──────────┘ └───────────────────┘  │
│                                                                  │
│  ┌─────────────────────────────────────────────────────────────┐ │
│  │                      Database (SQLite/Postgres)              │ │
│  │  apps | releases | patches | rollouts | analytics | flags   │ │
│  └─────────────────────────────────────────────────────────────┘ │
└───────────────────────────────┬──────────────────────────────────┘
                                │
                                │ HTTPS (patch check + download)
                                │
┌───────────────────────────────┼──────────────────────────────────┐
│                         DEVICE SIDE                              │
│                               │                                  │
│  ┌────────────────────────────▼───────────────────────────────┐  │
│  │              Canopy SDK (Dart Flutter package)              │  │
│  │                                                             │  │
│  │  CanopyUpdater                                              │  │
│  │  ├── checkForUpdate() → UpdateStatus                        │  │
│  │  ├── update() → downloads and stages patch                  │  │
│  │  ├── currentPatch → int?                                    │  │
│  │  ├── currentChannel → String                                │  │
│  │  └── onUpdateAvailable / onUpdateApplied / onError          │  │
│  └────────────────────────────┬───────────────────────────────┘  │
│                               │ FFI (dart:ffi)                   │
│  ┌────────────────────────────▼───────────────────────────────┐  │
│  │              Canopy Updater (Rust — libcanopy.a)            │  │
│  │                                                             │  │
│  │  ┌─────────────┐  ┌───────────────┐  ┌──────────────────┐  │  │
│  │  │ Boot State  │  │ Update State  │  │ Patch Applier    │  │  │
│  │  │ Machine     │  │ Machine       │  │                  │  │  │
│  │  │             │  │               │  │ - bidiff apply   │  │  │
│  │  │ Ready →     │  │ Idle →        │  │ - zstd decompress│  │  │
│  │  │ Booting →   │  │ Checking →    │  │ - hash verify    │  │  │
│  │  │ Success /   │  │ Downloading → │  │ - sig verify     │  │  │
│  │  │ Failure     │  │ Applying →    │  │ - atomic swap    │  │  │
│  │  │             │  │ Done          │  │                  │  │  │
│  │  └─────────────┘  └───────────────┘  └──────────────────┘  │  │
│  │                                                             │  │
│  │  ┌──────────────────────────────────────────────────────┐   │  │
│  │  │ Crash Loop Protection                                │   │  │
│  │  │ boot_count++ → if crash before success → mark bad    │   │  │
│  │  │ bad patches never loaded again → fallback to release │   │  │
│  │  └──────────────────────────────────────────────────────┘   │  │
│  └─────────────────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────────────────┘
```

---

## 1. CLI (Dart)

### Responsabilites
- Interface developpeur pour interagir avec Canopy
- Wraps `flutter build` pour generer les snapshots
- Genere les diffs binaires (bidiff)
- Signe les patches (Ed25519)
- Upload vers le serveur via API REST

### Structure

```
cli/
  bin/
    canopy.dart                 # Entrypoint
  lib/
    src/
      commands/
        init_command.dart       # canopy init
        release_command.dart    # canopy release
        patch_command.dart      # canopy patch
        rollback_command.dart   # canopy rollback
        status_command.dart     # canopy status
        doctor_command.dart     # canopy doctor
        login_command.dart      # canopy login
      core/
        config.dart             # canopy.yaml parsing
        flutter_tools.dart      # flutter build wrapper
        diff_engine.dart        # bidiff generation (via FFI to Rust)
        signer.dart             # Ed25519 signing
        api_client.dart         # HTTP client for Canopy server
        artifact_manager.dart   # Download/cache release artifacts
      models/
        release.dart
        patch.dart
        app.dart
        channel.dart
  pubspec.yaml
```

### Commandes detaillees

**`canopy init`**
1. Cree `canopy.yaml` dans le projet Flutter
2. Enregistre l'app aupres du serveur (POST /api/v1/apps)
3. Genere une paire de cles Ed25519 (stockee localement)

**`canopy release --platform <web|android|ios|macos|windows|linux>`**
1. Execute `flutter build` pour la plateforme cible
2. Collecte les artifacts (snapshot AOT, assets, metadata)
3. Calcule le hash SHA-256 de chaque artifact
4. Upload vers le serveur (POST /api/v1/releases)
5. Le serveur stocke et retourne un release_id

**`canopy patch --platform <platform> --release <version>`**
1. Telecharge les artifacts de la release de reference
2. Execute `flutter build` avec la meme version Flutter
3. Genere le diff binaire (bidiff entre ancien et nouveau snapshot)
4. Compresse avec zstd
5. Signe le patch avec la cle privee Ed25519
6. Upload vers le serveur (POST /api/v1/patches)

**`canopy rollback --release <version>`**
1. Desactive le patch actif pour cette release
2. Les devices reviennent au dernier patch valide ou a la release originale

---

## 2. Server (Rust — Axum)

### Responsabilites
- API REST pour le CLI et les devices
- Stockage des artifacts (S3-compatible ou local)
- Gestion des releases, patches, channels
- Moteur de rollout progressif
- Analytics et auto-rollback
- Feature flags

### Structure

```
server/
  src/
    main.rs
    config.rs                   # Configuration (env vars, TOML)
    api/
      mod.rs
      releases.rs               # POST/GET releases
      patches.rs                # POST/GET patches
      check.rs                  # GET patch check (device-facing)
      download.rs               # GET patch download (signed URLs)
      analytics.rs              # POST device telemetry
      flags.rs                  # GET feature flags
      apps.rs                   # App registration
      auth.rs                   # API key / JWT auth
    storage/
      mod.rs
      s3.rs                     # AWS S3 / MinIO
      gcs.rs                    # Google Cloud Storage
      local.rs                  # Local filesystem
    rollout/
      mod.rs
      engine.rs                 # Rollout logic (percentage, geo, device)
      criteria.rs               # Targeting criteria
    analytics/
      mod.rs
      collector.rs              # Receive device reports
      rollback_trigger.rs       # Auto-rollback on crash spike
    models/
      app.rs
      release.rs
      patch.rs
      channel.rs
      device.rs
      flag.rs
    db/
      mod.rs
      migrations/
      sqlite.rs                 # SQLite (self-hosted simple)
      postgres.rs               # Postgres (production scale)
  Cargo.toml
  Dockerfile
  docker-compose.yml
```

### Base de donnees — schema principal

```sql
-- Applications enregistrees
CREATE TABLE apps (
    id          UUID PRIMARY KEY,
    name        TEXT NOT NULL,
    created_at  TIMESTAMP NOT NULL
);

-- Releases (builds de reference)
CREATE TABLE releases (
    id          UUID PRIMARY KEY,
    app_id      UUID REFERENCES apps(id),
    version     TEXT NOT NULL,           -- ex: "1.2.0+42"
    platform    TEXT NOT NULL,           -- web, android, ios, macos, windows, linux
    flutter_version TEXT NOT NULL,       -- version Flutter utilisee
    artifact_path   TEXT NOT NULL,       -- chemin dans le storage
    artifact_hash   TEXT NOT NULL,       -- SHA-256
    public_key      TEXT,                -- Ed25519 public key (si signing actif)
    created_at  TIMESTAMP NOT NULL,
    UNIQUE(app_id, version, platform)
);

-- Patches
CREATE TABLE patches (
    id          UUID PRIMARY KEY,
    release_id  UUID REFERENCES releases(id),
    number      INTEGER NOT NULL,        -- patch sequentiel (1, 2, 3...)
    artifact_path   TEXT NOT NULL,
    artifact_hash   TEXT NOT NULL,        -- SHA-256
    signature       TEXT,                 -- Ed25519 signature
    size_bytes      BIGINT NOT NULL,
    channel         TEXT NOT NULL DEFAULT 'stable',
    created_at  TIMESTAMP NOT NULL,
    active      BOOLEAN NOT NULL DEFAULT true,
    UNIQUE(release_id, number)
);

-- Rollout rules
CREATE TABLE rollouts (
    id          UUID PRIMARY KEY,
    patch_id    UUID REFERENCES patches(id),
    percentage  INTEGER NOT NULL DEFAULT 100,  -- 0-100
    criteria    JSONB,                          -- {"country": ["FR"], "os_version": ">=14"}
    created_at  TIMESTAMP NOT NULL
);

-- Device analytics
CREATE TABLE device_reports (
    id          UUID PRIMARY KEY,
    app_id      UUID REFERENCES apps(id),
    device_id   TEXT NOT NULL,
    platform    TEXT NOT NULL,
    release_version TEXT NOT NULL,
    patch_number    INTEGER,
    event_type  TEXT NOT NULL,           -- 'boot_success', 'boot_failure', 'update_applied', 'update_failed'
    metadata    JSONB,
    created_at  TIMESTAMP NOT NULL
);

-- Feature flags
CREATE TABLE feature_flags (
    id          UUID PRIMARY KEY,
    app_id      UUID REFERENCES apps(id),
    key         TEXT NOT NULL,
    enabled     BOOLEAN NOT NULL DEFAULT false,
    criteria    JSONB,                   -- targeting rules (same as rollouts)
    created_at  TIMESTAMP NOT NULL,
    UNIQUE(app_id, key)
);
```

### Endpoint: Patch Check (critique — appele par chaque device)

```
GET /api/v1/check?app_id={}&platform={}&release_version={}&patch_number={}&device_id={}

Response 200 (update available):
{
  "patch_available": true,
  "patch_number": 3,
  "download_url": "https://storage.../patch-3.bin",
  "hash": "sha256:abc123...",
  "size_bytes": 45200
}

Response 200 (no update):
{
  "patch_available": false
}
```

Cet endpoint doit etre **ultra rapide** (<50ms) car il est appele a chaque lancement d'app.
Strategy: cache Redis/in-memory pour les lookups frequents.

---

## 3. SDK Flutter (Dart)

### Responsabilites
- Package que le dev ajoute a `pubspec.yaml`
- Fournit une API Dart pour controler les updates
- Communique avec l'updater natif via FFI

### Structure

```
sdk/
  lib/
    canopy.dart                     # Public API export
    src/
      canopy_updater.dart           # Main class
      update_status.dart            # Enum: upToDate, updateAvailable, error
      update_track.dart             # Channel/track selection
      canopy_config.dart            # Runtime config
      ffi/
        bindings.dart               # dart:ffi bindings to libcanopy
        native_updater.dart         # FFI wrapper
      web/
        web_updater.dart            # Web-specific implementation (no FFI)
  pubspec.yaml
```

### API publique

```dart
class CanopyUpdater {
  /// Singleton instance
  static final CanopyUpdater instance = CanopyUpdater._();

  /// Current patch number (null = running original release)
  int? get currentPatch;

  /// Current channel
  String get currentChannel;

  /// Check if an update is available
  Future<UpdateStatus> checkForUpdate({String? channel});

  /// Download and stage the update (applied on next restart)
  Future<void> update({String? channel});

  /// Callbacks
  Stream<UpdateEvent> get events;
}

enum UpdateStatus {
  upToDate,
  updateAvailable,
  error,
}

sealed class UpdateEvent {
  UpdateAvailableEvent(int patchNumber, int sizeBytes);
  UpdateDownloadingEvent(double progress);
  UpdateAppliedEvent(int patchNumber);
  UpdateFailedEvent(String error);
}
```

### Implementation par plateforme

**Web**: pas de FFI. Le SDK telecharge directement le nouveau `main.dart.js` via HTTP
et le stocke dans le Service Worker cache. Au prochain refresh, le nouveau bundle est charge.

**Mobile/Desktop**: FFI vers `libcanopy.a` (Rust). L'updater natif gere tout le cycle
(download, verify, apply). Le SDK Dart est juste un wrapper FFI.

---

## 4. Updater Natif (Rust)

### Responsabilites
- Statiquement linke dans le Flutter engine (ou charge dynamiquement sur desktop)
- Telecharge les patches
- Verifie integrite (SHA-256) et signature (Ed25519)
- Applique le diff binaire (bidiff + zstd)
- Gere le crash loop protection
- Expose une API C pour le FFI Dart

### Structure

```
updater/
  src/
    lib.rs
    updater.rs              # Core update logic
    network.rs              # HTTPS client (reqwest)
    patch_applier.rs        # bidiff apply + zstd decompress
    verifier.rs             # SHA-256 hash + Ed25519 signature
    state/
      boot_state.rs         # Boot state machine
      update_state.rs       # Update check/download state machine
      persistence.rs        # JSON state file on disk
    crash_protection.rs     # Detect crash loops, mark bad patches
    config.rs               # Runtime configuration
    c_api.rs                # extern "C" functions for FFI
  Cargo.toml
```

### State machines

**Boot State Machine** (persiste sur disque)
```
                ┌─────────┐
                │  Ready  │
                └────┬────┘
                     │ app starts
                ┌────▼────┐
                │ Booting │  boot_count++
                └────┬────┘
               ╱            ╲
         success              crash (boot_count > threshold)
        ╱                          ╲
┌──────▼──────┐            ┌────────▼────────┐
│   Success   │            │    Failure      │
│ reset count │            │ mark patch bad  │
└─────────────┘            │ fallback        │
                           └─────────────────┘
```

**Update State Machine** (en memoire)
```
┌──────┐     ┌──────────┐     ┌─────────────┐     ┌──────────┐     ┌──────┐
│ Idle │────>│ Checking │────>│ Downloading │────>│ Applying │────>│ Done │
└──────┘     └──────────┘     └─────────────┘     └──────────┘     └──────┘
                  │                   │                  │
                  └───────────────────┴──────────────────┘
                              on error → Idle (log + retry later)
```

### C API (pour FFI)

```c
// Initialisation
int canopy_init(const char* config_json);

// Verification de mise a jour
int canopy_check_update(char* result_buf, int buf_len);

// Telechargement et application
int canopy_update(void (*progress_cb)(float));

// Info sur le patch courant
int canopy_current_patch();

// Signaler un boot reussi
void canopy_report_boot_success();

// Cleanup
void canopy_destroy();
```

---

## 5. Dashboard (React + TypeScript)

### Responsabilites
- Interface web pour gerer les releases et patches
- Monitoring en temps reel (adoption, crashes)
- Gestion des rollouts et feature flags
- Audit log

### Fonctionnalites principales

1. **Releases** — liste, detail, artifacts par plateforme
2. **Patches** — liste, adoption rate, activate/deactivate
3. **Rollouts** — creer des regles (%, geo, device), visualiser la progression
4. **Analytics** — graphes d'adoption, crash rate, comparaison avant/apres patch
5. **Auto-rollback** — configurer des seuils (ex: rollback si crash rate > 5%)
6. **Feature flags** — CRUD, targeting rules, toggle on/off
7. **Audit log** — qui a fait quoi, quand
8. **Settings** — API keys, storage config, team members

---

## 6. Securite

### Modele de menace

| Menace | Protection |
|---|---|
| Patch modifie en transit | TLS + SHA-256 hash verification |
| Serveur compromis | Ed25519 — seul le dev a la cle privee |
| Patch corrompu | SHA-256 pre/post application |
| Patch qui crash l'app | Crash loop protection + auto-rollback |
| Replay attack (ancien patch) | Numero de patch monotone croissant |
| Man-in-the-middle | TLS pinning optionnel dans l'updater |

### Choix Ed25519 vs RSA

Shorebird utilise RSA PKCS#1 v1.5. Nous choisissons Ed25519 car :
- Signatures 64 bytes vs 256 bytes (RSA-2048)
- Verification ~30x plus rapide
- Cles plus courtes (32 bytes vs 256 bytes)
- Standard moderne (pas de padding oracle attacks)
- Utilise par: SSH, Signal, WireGuard, age

---

## 7. Strategie de patch par plateforme

### Web
```
Release: flutter build web → main.dart.js (+ assets)
Patch:   bidiff(old_main.dart.js, new_main.dart.js) → patch.bin
Apply:   Service Worker intercept → apply patch → cache new bundle
         OR: direct download of new main.dart.js (si petit)
```

Pas de fork engine necessaire. Le Service Worker gere le cache et le swap.

### Android
```
Release: flutter build apk → libapp.so (AOT snapshot)
Patch:   bidiff(old_libapp.so, new_libapp.so) → patch.bin
Apply:   updater telecharge → applique bidiff → ecrit dans app_data
         Au prochain lancement, le engine charge le snapshot patche
```

Necessite un fork minimal du Flutter engine pour chercher un snapshot alternatif
dans `getApplicationDocumentsDirectory()` au lieu du bundle.

### Desktop (macOS/Windows/Linux)
```
Release: flutter build <platform> → app.so / App.framework (AOT snapshot)
Patch:   bidiff(old_snapshot, new_snapshot) → patch.bin
Apply:   meme logique qu'Android — snapshot alternatif dans app data
```

### iOS
```
Release: flutter build ios → App.framework (AOT snapshot)
Patch:   compile changed functions to interpreter bytecode
         bidiff(old_App.framework, new_with_interpreter) → patch.bin
Apply:   unchanged code → AOT natif, changed code → interpreter
```

Necessite un fork profond du Dart SDK pour :
1. L'interpreteur custom dans la Dart VM
2. Le linker per-function
3. La stabilisation du pool d'objets

C'est la phase la plus complexe et la derniere du roadmap.

---

## 8. Considerations de performance

### Taille des patches
- Typiquement **5-500 KB** selon l'ampleur des changements
- bidiff + zstd produit des diffs tres compacts
- Objectif: patch download < 1 seconde sur 3G

### Temps d'application
- bidiff apply: < 100ms pour un patch typique
- Hash verification: < 10ms
- Ed25519 verification: < 1ms
- Total overhead au boot: < 200ms

### Endpoint /check
- Doit repondre en < 50ms (p99)
- Cache in-memory pour les apps actives
- Pas de DB hit pour les cas "no update"
