package dev.canopy.sdk

import android.content.Context
import android.util.Log
import io.flutter.embedding.engine.loader.FlutterLoader
import java.io.File

/**
 * Custom [FlutterLoader] that injects the patched `libapp.so` path as the
 * FIRST `--aot-shared-library-name` argument.
 *
 * The Flutter engine iterates all `--aot-shared-library-name` entries and uses
 * the first one that `dlopen()` loads successfully. By prepending our patched
 * path before the default entries, we ensure the patched snapshot is loaded
 * when it exists. If it's missing or corrupt, `dlopen()` fails silently and
 * the engine falls back to the bundled `libapp.so`.
 */
class CanopyFlutterLoader(
    private val patchedSnapshotPath: String?
) : FlutterLoader() {

    companion object {
        private const val TAG = "CanopyLoader"
    }

    override fun ensureInitializationComplete(
        applicationContext: Context,
        args: Array<String>?
    ) {
        if (patchedSnapshotPath != null && File(patchedSnapshotPath).exists()) {
            Log.i(TAG, "Injecting patched snapshot: $patchedSnapshotPath")

            val customArgs = mutableListOf(
                "--aot-shared-library-name=$patchedSnapshotPath"
            )
            if (args != null) {
                customArgs.addAll(args)
            }
            super.ensureInitializationComplete(applicationContext, customArgs.toTypedArray())
        } else {
            if (patchedSnapshotPath != null) {
                Log.w(TAG, "Patched snapshot not found at $patchedSnapshotPath, using bundled")
            }
            super.ensureInitializationComplete(applicationContext, args)
        }
    }
}
