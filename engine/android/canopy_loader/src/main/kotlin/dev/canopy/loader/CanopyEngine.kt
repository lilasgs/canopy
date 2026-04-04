package dev.canopy.loader

import android.content.Context
import android.util.Log
import io.flutter.FlutterInjector
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.embedding.engine.FlutterEngineGroup
import io.flutter.embedding.engine.FlutterJNI
import io.flutter.embedding.engine.dart.DartExecutor
import io.flutter.embedding.engine.loader.FlutterLoader

/**
 * CanopyEngine wraps Flutter engine creation to inject a patched AOT snapshot.
 *
 * ## How it works
 *
 * Flutter's [FlutterEngine] constructor accepts `dartVmArgs`, an array of strings
 * that are passed to the Dart VM during initialization. These args are appended to
 * the shell arguments in `FlutterLoader.ensureInitializationComplete()`.
 *
 * The Flutter engine processes ALL `--aot-shared-library-name` arguments and tries
 * them in order via `dlopen()`. By injecting our patched snapshot path as an
 * additional `--aot-shared-library-name` argument, the engine will attempt to load
 * it. If our snapshot loads successfully, it takes precedence. If it fails (corrupt,
 * wrong ABI, missing), the engine falls back to the bundled `libapp.so`.
 *
 * ## Usage
 *
 * In your `Application` class or custom `FlutterActivity`:
 *
 * ```kotlin
 * class MyApplication : FlutterApplication() {
 *     val canopyEngine by lazy { CanopyEngine(this) }
 * }
 *
 * class MainActivity : FlutterActivity() {
 *     override fun provideFlutterEngine(context: Context): FlutterEngine? {
 *         val app = applicationContext as MyApplication
 *         return app.canopyEngine.createEngine(this)
 *     }
 * }
 * ```
 *
 * ## Important notes
 *
 * - This MUST be called before the default FlutterEngine is created.
 * - The patched libapp.so must be placed in the canopy active directory
 *   BEFORE engine creation (i.e., before the Activity's onCreate).
 * - On a fresh install or after rollback, the bundled snapshot is used.
 */
class CanopyEngine(private val context: Context) {

    companion object {
        private const val TAG = "CanopyEngine"
    }

    private val snapshotManager = SnapshotManager(context)
    private var engine: FlutterEngine? = null

    /**
     * Creates a [FlutterEngine] configured to load the active patched snapshot
     * if one is available.
     *
     * @param context Activity or application context
     * @param entrypoint Dart entrypoint function name (default: "main")
     * @param initialRoute Initial route for the Flutter navigator
     * @param automaticallyRegisterPlugins Whether to auto-register plugins
     * @return Configured FlutterEngine
     */
    fun createEngine(
        context: Context,
        entrypoint: String = "main",
        initialRoute: String? = null,
        automaticallyRegisterPlugins: Boolean = true
    ): FlutterEngine {
        // Check for active patched snapshot
        val patchedPath = snapshotManager.getActiveSnapshotPath()
        val dartVmArgs: Array<String>

        if (patchedPath != null) {
            Log.i(TAG, "Creating engine with patched snapshot: $patchedPath")
            // Inject the patched snapshot path as an --aot-shared-library-name arg.
            // The engine will try this path first via dlopen(). If it succeeds,
            // the patched snapshot is used. If it fails, the default bundled
            // libapp.so is loaded as fallback.
            dartVmArgs = arrayOf(
                "--aot-shared-library-name=$patchedPath"
            )
        } else {
            Log.i(TAG, "Creating engine with bundled snapshot (no patch active)")
            dartVmArgs = emptyArray()
        }

        val flutterLoader = FlutterInjector.instance().flutterLoader()

        // Ensure the Flutter native library is loaded
        if (!flutterLoader.initialized()) {
            flutterLoader.startInitialization(context.applicationContext)
            flutterLoader.ensureInitializationComplete(
                context.applicationContext,
                dartVmArgs
            )
        }

        val newEngine = FlutterEngine(
            context,
            flutterLoader,
            FlutterJNI(),
            dartVmArgs,
            automaticallyRegisterPlugins
        )

        // Configure entrypoint
        val dartEntrypoint = DartExecutor.DartEntrypoint(
            flutterLoader.findAppBundlePath(),
            entrypoint
        )

        if (initialRoute != null) {
            newEngine.navigationChannel.setInitialRoute(initialRoute)
        }

        newEngine.dartExecutor.executeDartEntrypoint(dartEntrypoint)

        engine = newEngine
        return newEngine
    }

    /**
     * Creates a [FlutterEngine] using [FlutterEngineGroup] for resource sharing.
     *
     * Use this when running multiple Flutter engines (e.g., add-to-app scenarios)
     * where you want engines to share resources.
     *
     * @param engineGroup The engine group to create the engine from
     * @param context Activity or application context
     * @param entrypoint Dart entrypoint
     * @param initialRoute Initial route
     * @return Configured FlutterEngine from the group
     */
    fun createEngineFromGroup(
        engineGroup: FlutterEngineGroup,
        context: Context,
        entrypoint: String = "main",
        initialRoute: String? = null
    ): FlutterEngine {
        val patchedPath = snapshotManager.getActiveSnapshotPath()

        val dartVmArgs = if (patchedPath != null) {
            Log.i(TAG, "Creating grouped engine with patched snapshot: $patchedPath")
            listOf("--aot-shared-library-name=$patchedPath")
        } else {
            Log.i(TAG, "Creating grouped engine with bundled snapshot")
            emptyList()
        }

        val options = FlutterEngineGroup.Options(context)
            .setDartEntrypoint(DartExecutor.DartEntrypoint.createDefault())
            .setDartVmArgs(dartVmArgs)

        if (initialRoute != null) {
            options.setInitialRoute(initialRoute)
        }

        val newEngine = engineGroup.createAndRunEngine(options)
        engine = newEngine
        return newEngine
    }

    /**
     * Returns the [SnapshotManager] for external access to snapshot operations
     * (staging, activation, rollback, etc.).
     */
    fun getSnapshotManager(): SnapshotManager = snapshotManager

    /**
     * Call this when the first frame is rendered to mark the boot as successful.
     * This resets the crash counter.
     */
    fun markBootSuccessful() {
        snapshotManager.markBootSuccessful()
    }

    /**
     * Returns true if the engine is currently running with a patched snapshot.
     */
    fun isRunningPatchedSnapshot(): Boolean {
        return snapshotManager.hasActiveSnapshot()
    }

    /**
     * Returns the current patch version string, or null if running the bundled snapshot.
     */
    fun getCurrentPatchVersion(): String? {
        return snapshotManager.getCurrentPatchVersion()
    }

    /**
     * Destroys the Flutter engine and cleans up resources.
     */
    fun destroy() {
        engine?.destroy()
        engine = null
    }
}
