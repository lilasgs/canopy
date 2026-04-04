# Canopy iOS — Dart VM Fork Plan

## Objectif

Implémenter le code push iOS pour Canopy en forkant le Dart VM pour réintroduire un interpréteur en mode release. Approche identique à Shorebird, avec les différenciateurs Canopy (self-hosted, gratuit, dashboard riche, pas de fork Android).

---

## Architecture Shorebird (référence)

Shorebird a pris **9 mois** pour construire leur interpréteur. Voici ce qu'ils ont fait :

### 4 repos forkés

| Repo original | Fork Shorebird | Rôle |
|---|---|---|
| `dart-lang/sdk` | **Privé** (le plus critique) | Interpréteur Dart + linker dans le VM |
| `flutter/engine` | `shorebirdtech/engine` | Link l'updater dans libflutter.so |
| `flutter/buildroot` | `shorebirdtech/buildroot` | Expose les symboles updater |
| `flutter/flutter` | `shorebirdtech/flutter` | Flags de compilation custom |

### Exécution mixte AOT + Interpréteur

```
App iOS avec Shorebird
┌──────────────────────────────────────┐
│ App.framework (AOT, code-signed)     │
│                                      │
│  fonction_A() → code ARM64 natif     │  98% du code = vitesse native
│  fonction_B() → code ARM64 natif     │
│  fonction_C() → ???                  │──── Le dispatch vérifie
│                                      │     si un patch existe
│  ┌────────────────────────────┐      │
│  │ Interpréteur Dart          │      │
│  │ (compilé dans l'app)       │      │
│  │                            │      │  2% du code = 100x plus lent
│  │ fonction_C() modifiée      │      │  mais imperceptible
│  │ → exécute bytecode         │      │
│  └────────────────────────────┘      │
│                                      │
│  dlc.vmcode ← patch téléchargé       │
└──────────────────────────────────────┘
```

### Pipeline de patch

```
Release Build                              Patch Build
┌─────────────┐                           ┌──────────────┐
│ Code Dart    │                           │ Code modifié │
│ original     │                           │              │
│      │       │                           │      │       │
│      ▼       │                           │      ▼       │
│ gen_snapshot  │                           │ gen_snapshot  │
│      │       │                           │ (avec hints) │
│      ▼       │                           │      │       │
│ base.aot     │                           │      ▼       │
│ (libapp.so)  │                           │ patch.aot    │
└──────┬───────┘                           └──────┬───────┘
       │                                          │
       │    ┌──────────────────────────┐          │
       └───►│ analyze_snapshot         │◄─────────┘
            │ --dump_link_data         │
            │ --no-pp-hash             │
            │                          │
            │ Compare per-function     │
            │ Décide: AOT ou interprété│
            │                          │
            │      ▼                   │
            │ aot_tools link           │
            │ --base=base.aot          │
            │ --patch=patch.aot        │
            │      │                   │
            │      ▼                   │
            │  output.vmcode           │
            └──────────────────────────┘
                   │
                   ▼
              bidiff + zstd
                   │
                   ▼
              patch.diff (quelques KB)
              → uploadé au serveur
```

### Format du patch

- **4 blobs** : VM data, VM instructions, isolate data, isolate instructions
- Format **ELF** même sur iOS (pragmatique — Dart a déjà le tooling ELF)
- Stocké comme `dlc.vmcode` sur le device
- Taille : ~10 MB décompressé, quelques KB en diff compressé

---

## Ce que Canopy doit construire

### Phase 1 — Fork et build system (2-4 semaines)

**Objectif** : Pouvoir compiler un Flutter engine custom pour iOS.

1. **Forker les 4 repos**
   ```
   canopy-flutter/dart-sdk     ← fork de dart-lang/sdk
   canopy-flutter/engine       ← fork de flutter/engine
   canopy-flutter/buildroot    ← fork de flutter/buildroot
   canopy-flutter/flutter      ← fork de flutter/flutter
   ```

2. **Mettre en place le build system**
   - Installer `depot_tools`
   - Configurer `.gclient` pour pointer vers nos forks
   - Compiler le Flutter engine iOS :
     ```bash
     ./flutter/tools/gn --ios --runtime-mode=release
     ninja -C out/ios_release
     ```
   - Vérifier qu'un build vanilla fonctionne avant toute modification

3. **Intégrer l'updater Canopy dans l'engine**
   - Compiler `updater/` en `libupdater.a` (static lib pour iOS)
   - Modifier le buildroot pour linker libupdater dans libflutter.so
   - Exposer les symboles C de l'updater via le FFI

**Livrable** : Un Flutter engine custom qui build pour iOS, avec l'updater linké, mais sans interpréteur encore.

### Phase 2 — Interpréteur Dart (2-4 mois)

**Objectif** : Permettre l'exécution de bytecode Dart en mode release sur iOS.

C'est le coeur du travail. Fichiers du Dart VM à modifier :

```
dart-sdk/runtime/vm/
├── dart.cc                    ← Init du VM — charger le patch .vmcode
├── interpreter.cc             ← L'interpréteur bytecode (existe en debug,
│                                 il faut le réactiver en release)
├── object.cc                  ← Système d'objets — bridge AOT ↔ interprété
├── stub_code.cc               ← Trampolines d'appel — router vers l'interpréteur
├── compiler/
│   └── aot/
│       └── precompiler.cc     ← Ajout du linker (AOT vs interprété)
└── snapshot/
    └── snapshot.cc            ← Lecture/écriture des 4 blobs

dart-sdk/pkg/
└── aot_tools/
    └── bin/
        └── aot_tools.dart     ← Outil de linking (nouveau)
```

**Sous-étapes** :

a. **Réactiver l'interpréteur en mode release**
   - Le Dart VM a déjà un interpréteur (`interpreter.cc`) utilisé en debug/JIT
   - En release (AOT), il est désactivé par des `#ifdef`
   - Il faut le réactiver conditionnellement quand un patch est présent

b. **Modifier le dispatch des appels de fonctions**
   - Dans `stub_code.cc`, ajouter un check au point d'entrée de chaque fonction
   - Si la fonction est patchée → router vers l'interpréteur
   - Sinon → exécuter le code AOT natif
   - Le "check" utilise une table de correspondance chargée depuis le `.vmcode`

c. **Gérer le pool d'objets partagé**
   - Le code AOT et le code interprété doivent partager le même object pool
   - Les pointeurs de pool doivent être compatibles entre les deux modes
   - C'est la partie la plus délicate (utiliser `--no-pp-hash` pour le linking)

d. **Implémenter le chargement du `.vmcode`**
   - Au boot, vérifier si un `dlc.vmcode` existe dans le cache
   - Si oui, charger les 4 blobs et initialiser l'interpréteur
   - Sinon, boot normal (100% AOT)

### Phase 3 — Linker (2-4 semaines)

**Objectif** : Pouvoir comparer deux builds et produire un `.vmcode` minimal.

1. **Modifier `analyze_snapshot`** pour dumper les link data
   - Hash chaque fonction (SubgraphHasher)
   - Ignorer les pointeurs de pool (`--no-pp-hash`)
   - Produire un fichier `.link` avec les correspondances

2. **Modifier `gen_snapshot`** pour consommer les link data
   - Flag `--base_link_data` pour le snapshot de référence
   - Flag `--patch_link_data` pour le nouveau snapshot
   - Réarranger le pool d'objets pour maximiser la similarité

3. **Créer `aot_tools link`** (Dart CLI)
   - Compare base.aot et patch.aot
   - Produit le `.vmcode` final avec seulement les fonctions modifiées
   - Le reste pointe vers le code AOT du binaire original

### Phase 4 — Intégration CLI + SDK (2 semaines)

**Objectif** : Le développeur tape `canopy patch --platform ios` et ça marche.

1. **CLI — `canopy release --platform ios`**
   - Build avec le Flutter engine custom
   - Upload le snapshot AOT comme artifact de release

2. **CLI — `canopy patch --platform ios`**
   - Télécharge le snapshot de release depuis le serveur
   - Build un nouveau snapshot avec le code modifié
   - Execute le pipeline linker
   - Produit le `.vmcode`
   - Applique bidiff + zstd
   - Upload le diff compressé

3. **SDK — IosUpdater (Dart FFI)**
   - Appelle l'updater natif via FFI
   - Télécharge le diff, décompresse, applique bipatch
   - Stocke le `.vmcode` résultant
   - Au prochain boot, l'engine charge le patch

### Phase 5 — Tests et App Store (2-4 semaines)

1. **Tests sur devices réels**
   - iPhone récent (ARM64)
   - iPad
   - Vérifier les performances (mesurer le ralentissement 100x sur le code interprété)

2. **Soumission App Store**
   - Build une app de test avec le code push
   - Soumettre à la review Apple
   - Documenter la conformité guideline 3.3.1b

3. **CI/CD**
   - GitHub Actions pour build l'engine custom
   - Artefacts pré-compilés pour que les devs n'aient pas à build l'engine

---

## Ce que Canopy a déjà

| Composant | Shorebird équivalent | Status Canopy |
|---|---|---|
| Serveur de distribution | Cloud privé | **Done** (Rust/Axum, self-hosted) |
| Updater natif (Rust) | `shorebirdtech/updater` | **Partiellement** (bidiff+zstd, pas le .vmcode) |
| Diff binaire | `bipatch` + `comde` | **Done** (`tools/diff/`) |
| SDK Dart | `shorebird_code_push` | **Done** (Dart FFI, analytics) |
| CLI | `shorebird` CLI | **Done** (Dart, 7 commandes) |
| Dashboard | Basique | **Avancé** (charts, insights, devices, CSV) |
| Analytics | Minimal | **Avancé** (6 events, arch/OS/model) |
| Feature flags | Non | **Done** |
| Fork Dart VM | 9 mois | **À faire** |
| Linker | Inclus dans le fork | **À faire** |
| Fork Engine | Oui | **À faire** |

---

## Timeline estimée

| Phase | Durée | Prérequis |
|---|---|---|
| 1. Fork + build system | 2-4 semaines | Aucun |
| 2. Interpréteur Dart VM | 2-4 mois | Phase 1 |
| 3. Linker | 2-4 semaines | Phase 2 |
| 4. Intégration CLI + SDK | 2 semaines | Phase 3 |
| 5. Tests + App Store | 2-4 semaines | Phase 4 |
| **Total** | **4-7 mois** | |

### Risques

| Risque | Impact | Mitigation |
|---|---|---|
| L'interpréteur est plus complexe que prévu | +2-3 mois | Commencer par un subset du langage Dart |
| Apple rejette l'app | Bloquant | Soumettre une app test tôt (Phase 2) |
| Maintenance à chaque release Flutter | Continu | Automatiser le rebase, tester en CI |
| Performance inacceptable | UX dégradée | 98%+ du code reste AOT — impact minimal |
| Incompatibilité object pool | Crashes | Tests extensifs avec le fuzzer Dart |

### Compétences requises

- **C++ avancé** — le Dart VM est du C++ complexe (~500K lignes)
- **Compilation Dart** — comprendre AOT, snapshots, le pool d'objets
- **Build systems** — GN/Ninja, Cargo, depot_tools
- **iOS development** — Xcode, code signing, App Store submission

---

## Prochaines étapes immédiates

1. **Forker les 4 repos** sur GitHub/GitLab
2. **Installer depot_tools** et vérifier qu'on peut build le Flutter engine vanilla
3. **Étudier `runtime/vm/interpreter.cc`** dans le Dart SDK — comprendre comment l'interpréteur fonctionne en debug
4. **Prototyper** la réactivation de l'interpréteur en mode release — le minimum : exécuter un `print("hello")` interprété dans une app release iOS
