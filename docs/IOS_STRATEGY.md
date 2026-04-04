# Canopy iOS Strategy: Code Push on iOS

> The hardest problem in Flutter code push. This document covers Apple's rules,
> the state of the art, and a phased strategy for Canopy to deliver Dart code
> updates on iOS without going through the App Store.

---

## Table of Contents

1. [Apple's Rules on Dynamic Code](#1-apples-rules-on-dynamic-code)
2. [How Flutter Runs on iOS](#2-how-flutter-runs-on-ios)
3. [State of the Art: Shorebird](#3-state-of-the-art-shorebird)
4. [Alternative Approaches Evaluated](#4-alternative-approaches-evaluated)
5. [Our Strategy: Three Phases](#5-our-strategy-three-phases)
6. [Phase A: Non-Invasive (Feature Flags + Assets)](#6-phase-a-non-invasive)
7. [Phase B: Dart Kernel Interpreter](#7-phase-b-dart-kernel-interpreter)
8. [Phase C: Shorebird-Style SDK Fork](#8-phase-c-shorebird-style-sdk-fork)
9. [Recommendation](#9-recommendation)
10. [Timeline for a Solo Developer](#10-timeline-for-a-solo-developer)

---

## 1. Apple's Rules on Dynamic Code

### The Core Restrictions

Apple enforces two key provisions that govern code push on iOS:

**Guideline 2.5.2 (App Store Review Guidelines):**

> Apps should be self-contained in their bundles, and may not read or write
> data outside the designated container area, nor may they download, install,
> or execute code which introduces or changes features or functionality of
> the app, including other apps.

**Section 3.3.2 (Apple Developer Program License Agreement):**

This section distinguishes between two types of code:

- **Executable code**: compiled binary files that can be run directly (machine
  code, native binaries). Apps may NOT download executable code.
- **Interpreted code**: code that requires an interpreter to execute (JavaScript,
  Lua, Python, etc.). This is where the exception lives.

### The Interpreted Code Exception

The critical exception reads (paraphrased from Section 3.3.1(B)):

Interpreted code may be downloaded to an application, but only so long as
such code:

1. Does not change the primary purpose of the application
2. Does not provide features or functionality inconsistent with the
   intended and advertised purpose of the app as submitted to the App Store
3. Does not circumvent the App Store review process

Additionally, scripts and code downloaded and run by Apple's built-in WebKit
framework or JavaScriptCore are explicitly permitted, provided they do not
change the app's primary purpose.

### What This Means in Practice

| Allowed | Not Allowed |
|---------|-------------|
| Downloading JavaScript and running it via JavaScriptCore or WKWebView | Downloading compiled ARM64 machine code and executing it |
| Downloading interpreted bytecode and running it through a bundled interpreter | Replacing the main binary of the app |
| Server-side feature flags that toggle existing functionality | Using JIT compilation to generate native code at runtime |
| Asset updates (images, JSON, configuration files) | Using `mmap` with `PROT_EXEC` to execute downloaded memory |
| Bug fixes that don't change the app's core purpose | Changes that fundamentally alter what the app does |

### Key Constraint: No JIT on iOS

iOS enforces W^X (Write XOR Execute) memory protection. A memory page can be
writable OR executable, but never both simultaneously. This means:

- **No JIT compilation**: you cannot generate machine code at runtime
- **No dynamic code loading via `dlopen`**: unlike Android, you cannot load
  a new `.dylib` or framework at runtime from the app's data directory
- **No `mmap` with `PROT_EXEC`** on downloaded files

This is the fundamental reason iOS code push is orders of magnitude harder than
Android. On Android, Canopy simply replaces `libapp.so` and calls `dlopen`. On
iOS, that is impossible.

### Precedents and Rejections

**Microsoft CodePush (React Native)**: After years of operation, Apple
significantly tightened enforcement starting in 2024. Apps using CodePush were
rejected under Guideline 2.3.1 (Performance) with reviewers citing "hidden
features." The Microsoft CodePush repositories were archived on May 20, 2025,
effectively ending the project.

**Shorebird (Flutter)**: Has been operating on the App Store since 2023 without
rejections. Their approach uses interpretation of changed code rather than
downloading executable code, which falls within the interpreted code exception.

**React Native (general)**: JavaScript bundle updates via OTA (e.g., Expo Updates)
continue to work because JavaScript is explicitly allowed under the
JavaScriptCore exception.

### Why Shorebird Gets Away With It

Shorebird's approach is technically compliant because:

1. The interpreter is **bundled in the app binary** (shipped to App Store review)
2. Downloaded patches contain **data, not executable code** -- they are
   interpreted, not executed directly
3. The patches do not change the app's primary purpose
4. No JIT compilation occurs -- pure interpretation
5. Unchanged code continues running as AOT-compiled native code

This is analogous to how a Lua game engine can download new Lua scripts --
the interpreter is bundled, and the scripts are interpreted data.

---

## 2. How Flutter Runs on iOS

### The Compilation Pipeline

```
Dart Source Code
       |
       v
  Dart CFE (Common Front-End)
       |  Parses and type-checks
       v
  Kernel IR (.dill file)
       |  Serialized AST in binary format
       v
  gen_snapshot (AOT compiler)
       |  Compiles to ARM64 machine code
       v
  App.framework
       |  Contains 4 snapshot symbols
       v
  Xcode bundles into .ipa
```

### App.framework Structure

On iOS, all compiled Dart code is packaged into `App.framework`, a static
framework containing four symbols:

| Symbol | Content | Memory Segment |
|--------|---------|----------------|
| `kDartVmSnapshotData` | Initial state of the Dart heap shared between isolates | `.rodata` (read-only data) |
| `kDartVmSnapshotInstructions` | AOT instructions for common VM routines and stubs | `.text` (executable code) |
| `kDartIsolateSnapshotData` | Initial state of the Dart heap for the main isolate | `.rodata` |
| `kDartIsolateSnapshotInstructions` | AOT-compiled application code | `.text` |

**Critical difference from Android**: On Android, these symbols live in
`libapp.so`, a shared library loaded via `dlopen` at runtime. On iOS, they are
compiled into `App.framework` and statically linked. The Flutter engine cannot
mark a memory page as executable at runtime on iOS, so it cannot load new
native code after launch.

### gen_snapshot and AOT Compilation

`gen_snapshot` is the tool that transforms Dart kernel IR into native machine
code. It runs on the build host (not the device) and produces architecture-
specific output:

- Input: `.dill` file (Dart Kernel binary)
- Output: Four blob files (VM data, VM instructions, isolate data, isolate
  instructions)
- These blobs are compiled into `App.framework` using Xcode's native toolchain

Each target architecture (arm64 for devices, x86_64 for simulator) requires a
different `gen_snapshot` binary.

### The Snapshot Format

Dart's AOT snapshot format is highly optimized for fast startup:

- It is essentially a serialized object graph -- a list of objects and
  instructions for how to connect them together
- The VM can spin up an isolate by quickly unpacking the snapshot rather than
  parsing source code
- The format uses "clustered serialization" (similar to the Parcels/Fuel
  academic papers) for efficient storage
- Snapshot data includes constant pools, class metadata, and function entry points

### Why This Makes Code Push Hard

On iOS, `App.framework` is:
1. **Code-signed** by Apple's code signing infrastructure
2. **Sealed** inside the app bundle -- cannot be modified after installation
3. **Loaded at fixed addresses** -- the executable code pages are mapped
   read-only + executable, never writable

You literally cannot change a single byte of the compiled Dart code at runtime
on iOS. Any code push solution must work around this by running new code through
an interpreter, not by replacing the compiled code.

---

## 3. State of the Art: Shorebird

Shorebird is the only production-ready code push solution for Flutter on iOS.
Understanding their approach in depth is essential.

### Architecture Overview

```
Release Build:
  Dart Source → CFE → Kernel IR → gen_snapshot → App.framework (AOT, full speed)
                                                    + Interpreter runtime bundled

Patch Build:
  Modified Dart Source → CFE → Kernel IR → Modified gen_snapshot
       |                                        |
       v                                        v
  New Kernel IR                           Per-function analysis:
                                          "What changed since release?"
                                                    |
                                                    v
                                          Patch artifact:
                                          - Changed function bytecodes
                                          - New constants
                                          - Linker metadata

Runtime (patched):
  For each function call:
    Linker decides → changed? → Interpreter (slow, ~100x)
                   → unchanged? → AOT native (full speed)
```

### The Custom Dart Interpreter

Shorebird built a custom interpreter because Dart did not have a production-
ready one. Key details:

- **Written in C++** within the Dart VM runtime
- **Not Dart's JIT**: Shorebird explicitly does NOT use Dart's JIT compiler.
  Using JIT would violate Apple's rules because JIT generates executable code
  at runtime
- **Pure interpretation**: each bytecode instruction is dispatched through a
  function pointer or switch statement, never compiled to native code
- **Performance**: approximately 100x slower than AOT-compiled code
- **Apple-compliant**: interpretation is explicitly allowed under the
  interpreted code exception

### The Per-Function Linker

This is Shorebird's most novel innovation:

1. During patch creation, the modified `gen_snapshot` takes TWO inputs:
   - The release build output (the "base")
   - The new build output (the "patch")

2. The linker compares the two at a **per-function level**:
   - If a function is identical between base and patch, it is marked as
     "use AOT" -- it will run from the original native code in `App.framework`
   - If a function has changed, it is marked as "use interpreter" -- the new
     bytecode version will be interpreted

3. At runtime, every function call goes through the linker decision:
   ```
   call_function(f):
     if linker_table[f] == AOT:
       jump to native code address (full speed)
     else:
       interpret bytecode for f (slow, but works)
   ```

4. **Typical result**: 98%+ of function calls use AOT native code. Only the
   handful of functions that actually changed use the interpreter.

This means a patched app runs at effectively the same speed as the original,
because the performance-critical code (the Flutter framework itself, most
application logic) remains unchanged and runs natively.

### Object Pool Stabilization

This solves a subtle but critical problem:

**The problem**: Dart uses object pools (constant pools) to hold constant
references used within functions. In Dart's JIT mode, each function has its own
object pool with indexed slots. When you update code and add new constants, new
slots are needed. If a new slot is inserted in the middle, all subsequent
indices shift, breaking every reference into the latter half of the pool.

**Shorebird's solution**: They taught the Dart compiler to construct the object
pool in a "stable ordered fashion" when processing a patch. The compiler
assigns pool indices to be maximally similar to the base release, only
appending new entries at the end rather than inserting them. This ensures that
unchanged functions can still reference constants by the same indices.

### Files Modified in dart-lang/sdk

Shorebird's Dart SDK fork is currently private, but based on their public
documentation and architecture descriptions, the modifications likely touch:

| Area | Purpose |
|------|---------|
| `runtime/vm/interpreter*.cc/h` | New interpreter implementation |
| `runtime/vm/object_pool.cc` | Stable pool ordering |
| `runtime/vm/compiler/` | Modified AOT pipeline to accept base + patch inputs |
| `runtime/vm/clustered_snapshot.cc` | Modified snapshot serialization for patch format |
| `runtime/vm/dart_api_impl.cc` | New API for interpreter entry points |
| `runtime/vm/stub_code*.cc` | Modified stubs for interpreter dispatch |
| `pkg/vm/lib/transformations/` | Kernel transformations for patch analysis |
| `tools/sdks/dart-sdk/` | Modified gen_snapshot binary |

### Effort Estimate for Shorebird's Approach

Shorebird was founded by Eric Seidel (former VP of Engineering at Flutter/Google)
with a team of Dart VM experts. Their implementation represents approximately:

- 18+ months of development by a specialized team
- Deep knowledge of Dart VM internals
- Ongoing maintenance burden for every Flutter/Dart SDK update

---

## 4. Alternative Approaches Evaluated

### 4.1 dart:mirrors / dart:developer

**Verdict: Not viable**

- `dart:mirrors` is not available in AOT-compiled Flutter apps (only in JIT mode)
- `dart:developer` provides debugging tools, not code execution capabilities
- Neither can load or execute new code

### 4.2 dart_eval (Pure Dart Interpreter)

**Verdict: Interesting but limited**

`dart_eval` is a Dart package that implements a bytecode compiler and runtime
entirely in Dart. It compiles Dart source into its own bytecode format and
interprets it.

**Pros**:
- No native code modifications needed
- Works on all platforms including iOS
- 10-50x slower than AOT (faster than Shorebird's interpreter for some operations)
- Has `flutter_eval` bridge for Flutter widget interpretation
- Sandboxed execution environment

**Cons**:
- Does not implement the full Dart spec (missing generators, extension methods,
  some generics patterns)
- Cannot access the Flutter framework's internal APIs (only bridged classes)
- Interop with AOT code requires manual binding generation
- Not suitable for patching arbitrary application code -- only for isolated
  dynamic widgets
- Would require the developer to write code specifically for the interpreter

**Conclusion**: Useful for specific use cases (server-driven UI), but not a
general code push solution. Cannot transparently patch existing code.

### 4.3 WASM as Intermediate Format

**Verdict: Theoretically interesting, practically blocked**

The idea: compile Dart to WebAssembly, ship WASM modules, interpret them on
the device using a WASM interpreter like wasmi.

**The good**:
- `dart2wasm` exists and compiles Dart to WASM
- wasmi is an efficient pure-interpretation WASM runtime (no JIT) that works
  on iOS
- The wasm_run Dart package provides FFI bindings to wasmi via flutter_rust_bridge
- WASM is a well-defined, portable bytecode format

**The blockers**:
- `dart2wasm` targets WasmGC, which requires a garbage-collected WASM runtime.
  Only V8 (Chrome/Edge 119+) supports WasmGC. wasmi does NOT support WasmGC.
- iOS browsers are limited to WebKit, which also lacks WasmGC support
- The compiled WASM output targets JavaScript environments, not standalone
  WASM runtimes like wasmi or wasmtime
- Flutter's rendering pipeline is deeply integrated with the Dart VM's object
  model -- running Dart-compiled WASM would need a completely different
  rendering bridge
- No path to interop between AOT-compiled Dart and WASM-interpreted Dart
  in the same process

**Conclusion**: A dead end with current tooling. dart2wasm is designed for web
browsers, not for embedded interpretation. The WasmGC dependency makes it
unusable with any iOS-compatible WASM runtime.

### 4.4 Dart Kernel Format (.dill) Interpretation

**Verdict: Most promising alternative approach**

This is our Phase B strategy. See Section 7 for the full deep dive.

The idea: use `dart compile kernel` to produce `.dill` files (Dart Kernel IR),
then build or use a kernel interpreter to execute them on the device.

**Why it's promising**:
- Dart Kernel is a well-specified, stable binary format
- It is architecture-independent (no ARM64/x86 concern)
- The Dart VM already knows how to load and process kernel files
- `dart compile kernel` is an official, supported tool
- The format is more like a serialized AST than bytecode -- rich type information
- Interpretation of kernel IR falls under Apple's interpreted code exception

### 4.5 Dart VM's Built-in Interpreter Modes

**Verdict: Not directly usable on iOS**

The Dart VM has had experimental interpreter/bytecode modes:

- **DBC (Dart Bytecode)**: Used during Flutter iOS development. Removed.
- **KBC (Kernel Bytecode)**: A more classical bytecode format that was in
  development. Never shipped for production use.
- **`--enable-interpreter`**: An experimental flag. Not production-ready.
  The Dart team has not committed to supporting it.

The Dart VM's interpreter work was deprioritized because AOT compilation
provided better performance and the team focused on that path. Shorebird
essentially picked up where the Dart team left off and built their own.

---

## 5. Our Strategy: Three Phases

```
Phase A                    Phase B                      Phase C
(Weeks 1-4)                (Months 2-6)                 (Months 7-12+)

Feature Flags              Kernel Interpreter           Shorebird-Style
+ Asset Updates            + Dart Kernel Patches        SDK Fork

Zero risk                  Medium risk                  High complexity
Immediate value            Novel approach               Production-grade
Apple-safe                 Apple-compliant              Apple-compliant
No code updates            Partial code updates         Full code updates
                           (interpreted functions)       (per-function mixed)
```

### Decision Criteria for Phase Progression

| Criterion | Phase A → B | Phase B → C |
|-----------|-------------|-------------|
| Need | "I need to push logic changes, not just flags" | "Kernel interpreter is too slow for my use case" |
| Risk tolerance | "I'm willing to invest in experimental tech" | "I need production-grade performance" |
| Effort available | "I have 2-4 months to dedicate" | "I have 6-12 months and Dart VM expertise" |

---

## 6. Phase A: Non-Invasive

### What It Does

Phase A provides value immediately without any risk of App Store rejection:

1. **Server-side feature flags**: Toggle features on/off remotely. The features
   are already built into the app binary; the server controls which are active.

2. **Remote configuration**: Push JSON configuration that changes app behavior
   (thresholds, URLs, strings, layout parameters).

3. **Asset updates**: Update images, translations, and other non-code assets
   over the air.

4. **Server-driven UI**: Define UI layouts in JSON/protobuf format, interpret
   them on the device to render widgets.

### Implementation

This is already partially built into Canopy's architecture:

```
GET /api/v1/flags?app_id={}&device_id={}
Response: { "new_checkout_flow": true, "max_retries": 5, "welcome_text": "..." }
```

The SDK checks flags at startup and the app reads them:

```dart
if (CanopyFlags.isEnabled('new_checkout_flow')) {
  return NewCheckoutScreen();
} else {
  return OldCheckoutScreen();
}
```

### Limitations

- Cannot fix bugs in existing code
- Cannot add truly new functionality
- All code paths must be pre-built and shipped through App Store review
- Feature flags add complexity to the codebase (dead code, conditional paths)

### Apple Compliance: Zero Risk

Feature flags and remote configuration are universally accepted. Every major
app uses them (Firebase Remote Config, LaunchDarkly, etc.).

---

## 7. Phase B: Dart Kernel Interpreter

> This is Canopy's most promising unique approach for iOS code push.

### Concept

Instead of modifying the Dart VM to add a custom interpreter (Shorebird's
approach), we:

1. Compile changed Dart code to **Dart Kernel format** (`.dill` files) on the
   server
2. Ship `.dill` files to the device as patches
3. Interpret the kernel IR on the device using a **kernel interpreter** bundled
   in the app

The key insight is that Dart Kernel is an **architecture-independent
intermediate representation** that Apple should consider "interpreted code"
under their guidelines, since it requires an interpreter to execute.

### How Dart Kernel Format Works

Dart Kernel (also called Kernel IR) is specified in `pkg/kernel/binary.md` in
the Dart SDK repository. It is a binary serialization of the Dart program's
abstract syntax tree.

**Key characteristics**:
- Contains full type information, method bodies, constants, and metadata
- Architecture-independent (no ARM64/x86 specifics)
- Can be produced by `dart compile kernel <source.dart>` which outputs a
  `.dill` file
- The format is well-documented and has a stable (versioned) binary spec
- The Dart VM can load `.dill` files natively (it is the standard input format
  before AOT compilation)

**Structure of a .dill file**:
```
Magic number (0x90ABCDEF)
Version
Libraries[]
  Classes[]
    Fields[]
    Procedures[]
      Function bodies (expression trees)
  Top-level procedures[]
Constants pool
String table
Source map (optional)
```

### Building the Kernel Interpreter

There are two sub-approaches:

#### Option B1: Pure Dart Interpreter

Write a Dart Kernel IR interpreter entirely in Dart. This runs as AOT-compiled
Dart code that reads and interprets `.dill` files.

```dart
class KernelInterpreter {
  final Component component; // parsed .dill file

  /// Load a kernel binary
  void loadKernel(Uint8List dillBytes) {
    component = loadComponentFromBytes(dillBytes);
  }

  /// Execute a function by name
  dynamic invoke(String libraryUri, String functionName, List args) {
    final library = component.libraries
        .firstWhere((l) => l.importUri.toString() == libraryUri);
    final procedure = library.procedures
        .firstWhere((p) => p.name.text == functionName);
    return _evaluateFunction(procedure.function, args);
  }

  /// Recursive expression evaluator
  dynamic _evaluateExpression(Expression expr, Environment env) {
    if (expr is IntLiteral) return expr.value;
    if (expr is StringLiteral) return expr.value;
    if (expr is MethodInvocation) return _evaluateMethodInvocation(expr, env);
    if (expr is ConstructorInvocation) return _evaluateConstructor(expr, env);
    if (expr is ConditionalExpression) {
      return _evaluateExpression(expr.condition, env) as bool
          ? _evaluateExpression(expr.then, env)
          : _evaluateExpression(expr.otherwise, env);
    }
    // ... handle all expression types
  }
}
```

**Pros**:
- No native code modifications at all
- No engine fork needed
- The interpreter is pure Dart, runs at AOT speed (the interpreter itself is
  fast; the interpreted code is slow)
- Uses the official `package:kernel` library for parsing `.dill` files
- Easy to test and iterate

**Cons**:
- Must implement the entire Dart language semantics (classes, generics, async,
  closures, null safety, etc.)
- Interop between interpreted code and AOT code is complex (how does an
  interpreted function call a Flutter framework method?)
- Estimated 50-200x slower than AOT for the interpreted portions
- Large surface area for bugs

#### Option B2: C++ Interpreter in the Engine

Fork the Flutter engine and add a C++ kernel interpreter that runs alongside
the AOT code.

This is closer to Shorebird's approach but uses Dart Kernel IR as the
bytecode format instead of a custom format. The advantage is that the Dart
SDK already has infrastructure for producing and consuming kernel IR.

**Pros**:
- Better performance than a pure Dart interpreter (C++ interpretation)
- Can leverage existing Dart VM infrastructure for object layout, GC, etc.
- Tighter integration with the Flutter engine

**Cons**:
- Requires a Flutter engine fork (maintenance burden)
- Still slower than Shorebird's approach (kernel IR is higher-level than their
  custom bytecode)
- Complex to implement correctly

### The Interop Problem

The biggest challenge for Phase B is interoperability between interpreted and
AOT code. When interpreted code calls `Navigator.push(...)`, it needs to invoke
the AOT-compiled Flutter framework code. This requires a bridge:

```
Interpreted Dart (from .dill)     AOT Dart (from App.framework)
        |                                    |
        |  bridge: invoke AOT function       |
        +----------------------------------->|
        |                                    |
        |  bridge: return value              |
        |<-----------------------------------+
```

**For Option B1 (Pure Dart)**, this bridge can use `dart:ffi` or direct
function references if the interpreter is written in Dart and runs in the same
isolate. The interpreter can hold references to AOT-compiled objects and call
methods on them directly.

**For Option B2 (C++ in engine)**, the bridge is at the VM level -- the
interpreter can directly access the Dart VM's object model and call AOT-
compiled code through the VM's dispatch mechanism.

### Patch Workflow

```
Developer runs: canopy patch --platform ios

1. Dart source (changed files) → dart compile kernel → changed.dill
2. Diff analysis: compare changed.dill with release.dill
3. Extract only the changed libraries/procedures
4. Package as patch: { changed_functions.dill, metadata.json }
5. Sign with Ed25519
6. Upload to Canopy server

Device receives patch:

1. Download changed_functions.dill
2. Verify signature and hash
3. Store in app sandbox
4. On next launch, kernel interpreter loads .dill
5. For patched functions: route through interpreter
6. For unchanged functions: use AOT code normally
```

### Apple Compliance Assessment

**Strong case for compliance**:
- The `.dill` file is data, not executable code
- It requires an interpreter (bundled in the app) to execute
- Analogous to downloading Lua scripts for a game engine
- The interpreter itself passes App Store review
- Does not use JIT, `mmap(PROT_EXEC)`, or any native code generation

**Risk factors**:
- Apple's guidelines are intentionally vague
- If Apple decides to crack down on all code push (not just executable code),
  this approach could be affected
- No precedent specifically for Dart kernel interpretation (Shorebird is the
  closest precedent)

### Performance Expectations

| Scenario | Estimated Speed |
|----------|----------------|
| Interpreted function (Option B1, pure Dart) | 50-200x slower than AOT |
| Interpreted function (Option B2, C++ engine) | 20-100x slower than AOT |
| Unchanged function (AOT native) | Full speed |
| Typical patched app (5% functions changed) | 95-99% native speed |

The key insight is the same as Shorebird's: most code does not change between
patches, so most code runs at full AOT speed.

---

## 8. Phase C: Shorebird-Style SDK Fork

> Full Dart SDK fork with custom interpreter, per-function linker, and object
> pool stabilization. The "do what Shorebird did" approach.

### Overview

Phase C replicates Shorebird's architecture within Canopy. This is the most
capable approach but also the most complex.

### What Needs to Be Forked

| Repository | Changes | Purpose |
|-----------|---------|---------|
| `dart-lang/sdk` | Major modifications to `runtime/vm/` | Custom interpreter, per-function linker, object pool stabilization |
| `flutter/engine` | Integration of interpreter + updater | Load patched snapshots, route to interpreter |
| `flutter/buildroot` | Build system changes | Link updater, expose symbols |
| `flutter/flutter` | Modified build tools | Ship custom engine, modified gen_snapshot |

### The Interpreter Implementation

**Location**: `runtime/vm/` in the Dart SDK

The interpreter must handle all Dart language features:
- Method dispatch (static, dynamic, virtual)
- Field access
- Object allocation (coordinated with the GC)
- Exception handling (try/catch/finally)
- Async/await (Future, Stream, generators)
- Closures and captured variables
- Null safety (sound null safety checks)
- Type tests and casts
- Generic instantiation

**Implementation approach** (based on Shorebird's public descriptions):

```cpp
// Simplified interpreter dispatch loop
void Interpreter::Execute(const Function& function) {
  const auto& bytecode = function.interpreted_bytecode();
  uint8_t* pc = bytecode.PayloadStart();

  while (true) {
    const auto op = static_cast<Opcode>(*pc++);
    switch (op) {
      case Opcode::kLoadConstant: {
        auto index = ReadUint16(pc);
        Push(object_pool_.ObjectAt(index));
        break;
      }
      case Opcode::kInvokeMethod: {
        auto selector = ReadSelector(pc);
        auto receiver = Peek(0);
        auto target = LookupMethod(receiver, selector);
        if (target.is_interpreted()) {
          Execute(target);  // recursive interpretation
        } else {
          CallAOT(target);  // jump to native code
        }
        break;
      }
      case Opcode::kReturn: {
        return;
      }
      // ... hundreds more opcodes
    }
  }
}
```

### The Per-Function Linker

**Purpose**: Given the release build and the patch build, determine which
functions can use the original AOT code and which must use the interpreter.

**Algorithm**:

```
Input: release_snapshot, patch_snapshot
Output: linker_table (function → AOT | Interpreted)

For each function F in patch_snapshot:
  F_release = find_corresponding_function(release_snapshot, F)

  if F_release does not exist:
    // New function
    linker_table[F] = Interpreted

  else if F.body == F_release.body AND
          F.constants == F_release.constants AND
          F.type_signature == F_release.type_signature:
    // Unchanged function
    linker_table[F] = AOT(address_in_release)

  else:
    // Changed function
    linker_table[F] = Interpreted(bytecode)
```

The comparison must be deep -- not just source text, but the compiled
representation including constant references, type checks, and metadata.

### Object Pool Stabilization Algorithm

**Problem**: When the compiler generates the object pool for the patch, new
constants may be needed. If they are inserted at arbitrary positions, all
existing AOT code that references pool entries by index will break.

**Solution**:

```
Input: release_pool, patch_source
Output: patch_pool (index-compatible with release_pool)

1. Start with release_pool as the base
2. For each constant in patch that already exists in release_pool:
     Assign it the SAME index as in release_pool
3. For each NEW constant in patch:
     Append it at the END of the pool (new index > max(release_pool))
4. For constants in release_pool that are no longer needed:
     Keep the slot occupied (dead entry) to preserve indices
```

This ensures that any AOT code referencing pool entry N will still find the
correct constant at index N, even after patching.

### Modified gen_snapshot Pipeline

The standard `gen_snapshot` pipeline:
```
.dill → [Frontend] → [TFA] → [IL] → [Register Allocation] → [Code Generation] → Snapshot
```

The Shorebird-modified pipeline adds:
```
.dill + base_snapshot → [Frontend] → [TFA] → [IL] → [Diff Analysis]
                                                         |
                                         ┌───────────────┴───────────────┐
                                         |                               |
                                   Unchanged functions:            Changed functions:
                                   Keep base AOT code              Generate interpreter
                                   Keep base pool indices          bytecode, append pool
                                         |                               |
                                         └───────────────┬───────────────┘
                                                         |
                                                   [Linker Table]
                                                         |
                                                   Patch Artifact
```

### Estimated Effort

For a solo developer with strong C++ and Dart VM knowledge:

| Component | Estimated Time | Difficulty |
|-----------|---------------|------------|
| Understand Dart VM internals deeply | 1-2 months | Study |
| Basic interpreter (subset of Dart) | 2-3 months | High |
| Full interpreter (all Dart features) | 3-4 months | Very High |
| Per-function linker | 1-2 months | High |
| Object pool stabilization | 1 month | Medium |
| Modified gen_snapshot | 1-2 months | High |
| Integration with Flutter engine | 1 month | Medium |
| Testing and hardening | 2-3 months | Medium |
| **Total** | **12-18 months** | **Very High** |

This assumes deep familiarity with compilers, virtual machines, and the Dart
codebase. Without that background, add 3-6 months of ramp-up time.

---

## 9. Recommendation

### For Canopy: Phase A now, Phase B next, Phase C only if needed

**Start with Phase A** (feature flags + assets). This provides immediate iOS
value with zero risk. It can be built in 2-4 weeks and covers 60-70% of the
"I need to push an update" use cases (toggling features, fixing configuration,
updating text/images).

**Invest in Phase B** (Dart Kernel interpreter) as the primary iOS strategy.
This is where Canopy can differentiate from Shorebird:

- It does not require a Dart SDK fork (or requires a much smaller one)
- It uses the official Dart Kernel format, which is stable and well-documented
- The interpreter can be built incrementally (start with a subset of Dart,
  expand over time)
- Apple compliance argument is strong (same as Shorebird: bundled interpreter +
  downloaded data)

**Phase C** (full Shorebird-style SDK fork) should only be pursued if:
1. Phase B proves too slow for the target use cases
2. There is a clear commercial justification for the 12-18 month investment
3. Dart VM expertise is available (hire or partner)

### Why Not Just Use Shorebird?

Canopy is a self-hosted alternative. The reasons to build our own:

| Factor | Shorebird | Canopy |
|--------|-----------|--------|
| Hosting | SaaS (their servers) | Self-hosted (your servers) |
| Pricing | Per-update fees at scale | One-time build cost |
| Customization | Limited to their API | Full control |
| Vendor lock-in | Dependent on Shorebird's future | Independent |
| iOS approach | Production-ready now | Phase B: 4-6 months out |

**If time-to-market matters most**, consider using Shorebird for iOS in the
short term while building Canopy's Phase B for the long term.

---

## 10. Timeline for a Solo Developer

### Realistic Milestones

```
Month 1:        Phase A — Feature Flags + Assets
                ├── Server: /api/v1/flags endpoint       (1 week)
                ├── SDK: CanopyFlags class                (1 week)
                ├── Asset update pipeline                 (1 week)
                └── Testing + documentation               (1 week)

Months 2-3:     Phase B — Kernel Interpreter Prototype
                ├── Parse .dill files using package:kernel (2 weeks)
                ├── Basic expression evaluator             (2 weeks)
                ├── Method dispatch + object allocation    (2 weeks)
                └── Interop bridge (interpreted ↔ AOT)    (2 weeks)

Months 4-5:     Phase B — Language Feature Coverage
                ├── Classes, inheritance, mixins           (2 weeks)
                ├── Async/await, Futures, Streams          (2 weeks)
                ├── Generics and type system               (2 weeks)
                └── Null safety, error handling            (2 weeks)

Month 6:        Phase B — Integration and Testing
                ├── Patch workflow (CLI: canopy patch ios)  (1 week)
                ├── Device-side patch loading               (1 week)
                ├── Function routing (interpreted vs AOT)   (1 week)
                └── App Store submission test               (1 week)

Months 7-8:     Phase B — Hardening
                ├── Performance optimization               (2 weeks)
                ├── Edge case handling                      (2 weeks)
                ├── Crash protection for interpreted code   (1 week)
                └── Documentation + developer guide         (1 week)

Months 9-12:    Phase B — Production
(if needed)     ├── Flutter framework interop coverage     (4 weeks)
                ├── Real-world app testing                  (2 weeks)
                ├── Incremental Dart spec coverage          (2 weeks)
                └── Performance profiling + optimization    (2 weeks)
```

### Risk Mitigation

| Risk | Mitigation |
|------|------------|
| Apple rejects the interpreter approach | Phase A provides fallback value. The interpreter approach has Shorebird as precedent. |
| Kernel interpreter too slow | Start with non-UI logic patches. Profile and optimize hot paths. Consider Phase C if critical. |
| Dart Kernel format changes between versions | Version-lock the kernel reader. The format has a version field and is relatively stable. |
| Interop complexity explodes | Limit Phase B to "whole function replacement" rather than arbitrary code patching. |
| Solo developer burnout | Phase A delivers value in month 1. Phase B can be paused and resumed. |

### What Success Looks Like

**Phase A success** (month 1): Feature flags work on iOS. Assets update OTA.
No App Store risk.

**Phase B success** (month 6): A Flutter app on iOS can receive a patch that
changes the implementation of a Dart function. The patched function runs via
interpretation at 50-200x slower speed (acceptable for non-hot-path code like
business logic, screen transitions, data transformations). Unchanged code runs
at full AOT speed. Apple approves the app.

**Phase C success** (month 12+, if pursued): Full Shorebird-parity performance
with 98%+ native speed on patched apps. Custom interpreter, per-function linker,
and object pool stabilization. Complete Dart language coverage.

---

## Appendix A: Dart Kernel Binary Format Reference

The official specification is at `pkg/kernel/binary.md` in the Dart SDK.
Key structures:

```
Component (top-level)
  ├── libraries: Library[]
  │     ├── importUri
  │     ├── classes: Class[]
  │     │     ├── name
  │     │     ├── fields: Field[]
  │     │     ├── constructors: Constructor[]
  │     │     └── procedures: Procedure[]
  │     │           └── function: FunctionNode
  │     │                 ├── positionalParameters
  │     │                 ├── namedParameters
  │     │                 ├── returnType
  │     │                 └── body: Statement
  │     └── procedures: Procedure[] (top-level)
  ├── constants: Constant[]
  └── metadata: Metadata[]
```

Expressions include: `MethodInvocation`, `PropertyGet`, `PropertySet`,
`StaticInvocation`, `ConstructorInvocation`, `ConditionalExpression`,
`LogicalExpression`, `Let`, `BlockExpression`, `FunctionExpression`, etc.

Statements include: `ExpressionStatement`, `Block`, `ReturnStatement`,
`IfStatement`, `WhileStatement`, `ForStatement`, `TryCatch`, `TryFinally`,
`VariableDeclaration`, etc.

## Appendix B: Relevant Source Code Locations in Dart SDK

| Path | Purpose |
|------|---------|
| `pkg/kernel/` | Kernel IR in-memory representation and binary format |
| `pkg/kernel/lib/ast.dart` | Complete AST node definitions |
| `pkg/kernel/binary.md` | Binary format specification |
| `pkg/front_end/` | The Common Front-End (CFE) that produces kernel IR |
| `runtime/vm/` | Dart VM runtime (C++) |
| `runtime/vm/compiler/` | AOT and JIT compilers |
| `runtime/vm/clustered_snapshot.cc` | Snapshot serialization/deserialization |
| `runtime/vm/object_pool.cc` | Object pool implementation |
| `runtime/vm/dart_api_impl.cc` | Dart C API implementation |
| `tools/sdks/dart-sdk/bin/` | Dart SDK tools (gen_snapshot, etc.) |

## Appendix C: Apple Compliance Comparison

| Approach | Compliance Level | Precedent |
|----------|-----------------|-----------|
| Feature flags (Phase A) | Safe (universal practice) | Firebase Remote Config, LaunchDarkly |
| Asset updates (Phase A) | Safe (data, not code) | Every app with CDN assets |
| JavaScript via JSCore | Explicitly allowed by Apple | React Native, Expo |
| Interpreted bytecode (Phase B) | Strong case, Shorebird-validated | Shorebird (2023+), Lua game engines |
| Custom interpreter (Phase C) | Strong case, Shorebird-validated | Shorebird (2023+) |
| JIT compilation | NOT ALLOWED | CodePush rejections |
| dlopen of downloaded code | NOT ALLOWED | N/A |
| Replacing App.framework | NOT ALLOWED | N/A |

## Appendix D: References

- Apple App Store Review Guidelines: https://developer.apple.com/app-store/review/guidelines/
- Shorebird: How We Built Code Push: https://shorebird.dev/blog/how-we-built-code-push
- Shorebird System Architecture: https://docs.shorebird.dev/code-push/system-architecture/
- Shorebird Patch Performance: https://docs.shorebird.dev/code-push/performance/
- Shorebird GitHub (interpreter discussion): https://github.com/shorebirdtech/shorebird/issues/1871
- Dart Kernel Binary Format: https://github.com/dart-lang/sdk/blob/main/pkg/kernel/binary.md
- Dart Kernel AST: https://github.com/dart-lang/sdk/blob/main/pkg/kernel/lib/ast.dart
- Introduction to Dart VM: https://mrale.ph/dartvm/
- Flutter Engine AOT Mode: https://github.com/flutter/flutter/wiki/Flutter-engine-operation-in-AOT-Mode
- dart_eval Package: https://pub.dev/packages/dart_eval
- flutter_eval Package: https://pub.dev/packages/flutter_eval
- wasm_run (wasmi for Dart): https://github.com/juancastillo0/wasm_run
- wasmi WASM Interpreter: https://github.com/wasmi-labs/wasmi
- Dart compile kernel: https://dart.dev/tools/dart-compile
- Fixing Section 2.5.2 (Apple guidelines analysis): https://saagarjha.com/blog/2020/11/08/fixing-section-2-5-2/
- Microsoft CodePush (archived): https://github.com/microsoft/code-push
