package dev.canopy.sdk

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.net.Uri
import android.util.Log
import io.flutter.FlutterInjector

/**
 * ContentProvider that auto-initializes Canopy before the Flutter engine starts.
 *
 * ## Why a ContentProvider?
 *
 * Android initializes ContentProviders before Application.onCreate(). This gives
 * us a hook to inject a custom [CanopyFlutterLoader] via [FlutterInjector.setInstance]
 * BEFORE the Flutter engine is created.
 *
 * ## How patching works
 *
 * 1. This provider runs at app start, before any Activity
 * 2. [SnapshotManager] checks for an active patched snapshot on disk
 * 3. If found, a [CanopyFlutterLoader] is injected that prepends the patched
 *    `libapp.so` path as the first `--aot-shared-library-name` argument
 * 4. The Flutter engine tries `dlopen()` on each path in order — our patched
 *    version loads first. If it's missing/corrupt, the bundled version is used.
 * 5. Crash-loop detection: if too many crashes occurred, the patch is rolled back.
 */
class CanopyInitProvider : ContentProvider() {

    companion object {
        private const val TAG = "CanopyInit"

        /**
         * The resolved active snapshot path, available after [onCreate].
         */
        @Volatile
        var activeSnapshotPath: String? = null
            private set
    }

    override fun onCreate(): Boolean {
        val ctx = context ?: return false

        try {
            val snapshotManager = SnapshotManager.getInstance(ctx)

            // Evaluate the active snapshot (handles crash-loop rollback)
            activeSnapshotPath = snapshotManager.getActiveSnapshotPath()

            // Note: FlutterInjector.setInstance() should be called in the host app's
            // Application.attachBaseContext() to ensure it runs before any ContentProvider.
            // See CanopyApplication for the recommended pattern.

            if (activeSnapshotPath != null) {
                Log.i(TAG, "Canopy initialized with patched snapshot: $activeSnapshotPath")
            } else {
                Log.d(TAG, "Canopy initialized, using bundled snapshot")
            }
        } catch (e: IllegalStateException) {
            // FlutterInjector.setInstance() throws if instance was already accessed
            Log.w(TAG, "FlutterInjector already initialized: ${e.message}")
            // Still try to set the path for CanopyFlutterActivity fallback
            try {
                val snapshotManager = SnapshotManager.getInstance(ctx)
                activeSnapshotPath = snapshotManager.getActiveSnapshotPath()
            } catch (_: Exception) {}
        } catch (e: Exception) {
            Log.e(TAG, "Failed to initialize Canopy", e)
            activeSnapshotPath = null
        }

        return true
    }

    // --- ContentProvider stubs (we store no data) ---

    override fun query(
        uri: Uri, projection: Array<out String>?,
        selection: String?, selectionArgs: Array<out String>?,
        sortOrder: String?
    ): Cursor? = null

    override fun getType(uri: Uri): String? = null

    override fun insert(uri: Uri, values: ContentValues?): Uri? = null

    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?): Int = 0

    override fun update(
        uri: Uri, values: ContentValues?,
        selection: String?, selectionArgs: Array<out String>?
    ): Int = 0
}
