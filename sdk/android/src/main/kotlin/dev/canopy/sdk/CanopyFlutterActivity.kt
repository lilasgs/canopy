package dev.canopy.sdk

import android.content.Context
import android.util.Log
import io.flutter.FlutterInjector
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.embedding.engine.FlutterJNI
import io.flutter.embedding.engine.dart.DartExecutor

/**
 * A [FlutterActivity] subclass that loads patched AOT snapshots from Canopy.
 *
 * ## Usage
 *
 * In your app's `MainActivity`, extend [CanopyFlutterActivity]:
 *
 * ```kotlin
 * class MainActivity : CanopyFlutterActivity()
 * ```
 *
 * ## How it works
 *
 * Overrides [provideFlutterEngine] to pass the patched `libapp.so` path
 * as `--aot-shared-library-name` BEFORE Flutter's default initialization.
 * This ensures the patched snapshot is the first library `dlopen()` tries.
 *
 * If no patch is active, the standard bundled `libapp.so` is used.
 */
open class CanopyFlutterActivity : FlutterActivity() {

    companion object {
        private const val TAG = "CanopyActivity"
    }

    override fun provideFlutterEngine(context: Context): FlutterEngine? {
        val patchedPath = CanopyInitProvider.activeSnapshotPath

        if (patchedPath == null) {
            Log.i(TAG, "No patched snapshot, using default engine")
            return null // Let FlutterActivity create the default engine
        }

        Log.i(TAG, "Creating engine with patched snapshot: $patchedPath")

        val shellArgs = arrayOf("--aot-shared-library-name=$patchedPath")

        val flutterLoader = FlutterInjector.instance().flutterLoader()
        val alreadyInitialized = flutterLoader.initialized()
        Log.i(TAG, "FlutterLoader already initialized: $alreadyInitialized")

        if (!alreadyInitialized) {
            flutterLoader.startInitialization(context.applicationContext)
            flutterLoader.ensureInitializationComplete(context.applicationContext, shellArgs)
            Log.i(TAG, "FlutterLoader initialized with patched args")
        } else {
            Log.w(TAG, "FlutterLoader already initialized - custom snapshot may not load!")
        }

        return FlutterEngine(
            context,
            flutterLoader,
            FlutterJNI(),
            shellArgs,
            true // automaticallyRegisterPlugins
        )
    }
}
