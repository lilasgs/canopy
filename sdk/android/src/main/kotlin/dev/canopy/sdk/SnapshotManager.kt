package dev.canopy.sdk

import android.content.Context
import android.content.SharedPreferences
import android.os.Build
import android.util.Log
import java.io.File
import java.io.FileInputStream
import java.security.MessageDigest

/**
 * Manages patched AOT snapshots (libapp.so) on disk.
 *
 * Directory layout under {filesDir}/canopy/:
 *
 *   canopy/
 *     active/
 *       libapp.so          -- Currently active patched snapshot
 *     staging/
 *       libapp.so          -- Downloaded but not yet activated
 *
 * Lifecycle:
 *   1. Download patch -> write to staging/
 *   2. Verify staging snapshot (SHA-256, ELF magic)
 *   3. Activate: move staging/ -> active/
 *   4. On next app launch, CanopyInitProvider detects active/libapp.so
 *   5. If crash loop detected (crash_count >= MAX_CRASHES), rollback: delete active/
 */
class SnapshotManager(private val context: Context) {

    companion object {
        private const val TAG = "CanopySnapshot"
        private const val PREFS_NAME = "canopy_snapshot_prefs"
        private const val KEY_PATCH_VERSION = "patch_version"
        private const val KEY_ENGINE_VERSION = "engine_version"
        private const val KEY_SHA256 = "sha256"
        private const val KEY_CRASH_COUNT = "crash_count"
        private const val KEY_LAST_BOOT_TIMESTAMP = "last_boot_timestamp"
        private const val KEY_BOOT_SUCCESSFUL = "boot_successful"

        /** Maximum consecutive crashes before automatic rollback. */
        const val MAX_CRASH_COUNT = 2

        /** If the app crashes within this window (ms) after boot, it counts as snapshot-related. */
        const val CRASH_WINDOW_MS = 10_000L

        const val SNAPSHOT_FILENAME = "libapp.so"

        @Volatile
        private var instance: SnapshotManager? = null

        /**
         * Returns the singleton instance, creating it if necessary.
         * Must be called with an application context first.
         */
        fun getInstance(context: Context): SnapshotManager {
            return instance ?: synchronized(this) {
                // Use applicationContext if available, otherwise use the context directly
                // (needed for Application.attachBaseContext where applicationContext is null)
                val ctx = context.applicationContext ?: context
                instance ?: SnapshotManager(ctx).also { instance = it }
            }
        }
    }

    private val canopyDir: File = File(context.filesDir, "canopy")
    private val activeDir: File = File(canopyDir, "active")
    private val stagingDir: File = File(canopyDir, "staging")
    private val prefs: SharedPreferences =
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    /**
     * Returns the absolute path to the active patched snapshot, or null if none
     * is available or if rollback was triggered.
     */
    fun getActiveSnapshotPath(): String? {
        val activeSnapshot = File(activeDir, SNAPSHOT_FILENAME)

        if (!activeSnapshot.exists()) {
            Log.d(TAG, "No active patched snapshot found")
            return null
        }

        // Check crash count -- rollback if too many crashes
        val crashCount = prefs.getInt(KEY_CRASH_COUNT, 0)
        if (crashCount >= MAX_CRASH_COUNT) {
            Log.w(TAG, "Crash count ($crashCount) >= max ($MAX_CRASH_COUNT), rolling back")
            rollback()
            return null
        }

        // Record boot timestamp for crash detection
        prefs.edit()
            .putLong(KEY_LAST_BOOT_TIMESTAMP, System.currentTimeMillis())
            .putBoolean(KEY_BOOT_SUCCESSFUL, false)
            .apply()

        Log.i(TAG, "Active patched snapshot: ${activeSnapshot.absolutePath}")
        return activeSnapshot.absolutePath
    }

    /** Returns the device's primary ABI (e.g., "arm64-v8a"). */
    fun getDeviceAbi(): String = Build.SUPPORTED_ABIS[0]

    /**
     * Stages a downloaded snapshot for activation on next boot.
     *
     * @param sourceFile Path to the downloaded libapp.so
     * @param expectedSha256 Expected SHA-256 hash of the file
     * @param patchVersion Patch version identifier
     * @param engineVersion Engine version this snapshot was compiled with
     * @return true if staging succeeded
     */
    fun stageSnapshot(
        sourceFile: File,
        expectedSha256: String,
        patchVersion: String,
        engineVersion: String
    ): Boolean {
        if (!sourceFile.exists()) {
            Log.e(TAG, "Source file does not exist: ${sourceFile.absolutePath}")
            return false
        }

        Log.i(TAG, "Staging snapshot: source=${sourceFile.absolutePath}, size=${sourceFile.length()}, expectedSha=$expectedSha256")

        // Verify SHA-256
        val actualSha256 = computeSha256(sourceFile)
        Log.i(TAG, "Computed SHA-256: $actualSha256")
        if (!actualSha256.equals(expectedSha256, ignoreCase = true)) {
            Log.e(TAG, "SHA-256 mismatch: expected=$expectedSha256, actual=$actualSha256")
            return false
        }
        Log.i(TAG, "SHA-256 verified OK")

        // Verify this is a valid ELF file
        val elfValid = isValidElf(sourceFile)
        Log.i(TAG, "ELF validation: $elfValid")
        if (!elfValid) {
            Log.e(TAG, "File is not a valid ELF shared library")
            return false
        }

        stagingDir.mkdirs()
        val stagedFile = File(stagingDir, SNAPSHOT_FILENAME)

        return try {
            // If source is already in staging dir, no need to copy
            if (sourceFile.absolutePath != stagedFile.absolutePath) {
                sourceFile.copyTo(stagedFile, overwrite = true)
            }

            prefs.edit()
                .putString(KEY_PATCH_VERSION, patchVersion)
                .putString(KEY_ENGINE_VERSION, engineVersion)
                .putString(KEY_SHA256, expectedSha256)
                .apply()

            Log.i(TAG, "Snapshot staged: version=$patchVersion, engine=$engineVersion")
            true
        } catch (e: Exception) {
            Log.e(TAG, "Failed to stage snapshot", e)
            stagedFile.delete()
            false
        }
    }

    /**
     * Activates the staged snapshot. The old active snapshot is replaced.
     * @return true if activation succeeded
     */
    fun activateStagedSnapshot(): Boolean {
        val stagedFile = File(stagingDir, SNAPSHOT_FILENAME)
        if (!stagedFile.exists()) {
            Log.w(TAG, "No staged snapshot to activate")
            return false
        }

        return try {
            if (activeDir.exists()) {
                activeDir.deleteRecursively()
            }
            activeDir.mkdirs()

            val activeFile = File(activeDir, SNAPSHOT_FILENAME)

            if (stagedFile.renameTo(activeFile)) {
                prefs.edit().putInt(KEY_CRASH_COUNT, 0).apply()
                stagingDir.deleteRecursively()
                Log.i(TAG, "Snapshot activated: ${activeFile.absolutePath}")
                true
            } else {
                // renameTo can fail across filesystem boundaries; fall back to copy
                stagedFile.copyTo(activeFile, overwrite = true)
                stagedFile.delete()
                stagingDir.deleteRecursively()
                prefs.edit().putInt(KEY_CRASH_COUNT, 0).apply()
                Log.i(TAG, "Snapshot activated (via copy): ${activeFile.absolutePath}")
                true
            }
        } catch (e: Exception) {
            Log.e(TAG, "Failed to activate snapshot", e)
            false
        }
    }

    /** Removes the active patch, reverting to the bundled libapp.so on next boot. */
    fun rollback() {
        Log.w(TAG, "Rolling back to bundled snapshot")
        activeDir.deleteRecursively()
        stagingDir.deleteRecursively()
        prefs.edit()
            .remove(KEY_PATCH_VERSION)
            .remove(KEY_ENGINE_VERSION)
            .remove(KEY_SHA256)
            .putInt(KEY_CRASH_COUNT, 0)
            .apply()
    }

    /** Called when the app exits or crashes. Increments crash counter if within crash window. */
    fun recordPotentialCrash() {
        val bootTimestamp = prefs.getLong(KEY_LAST_BOOT_TIMESTAMP, 0)
        val bootSuccessful = prefs.getBoolean(KEY_BOOT_SUCCESSFUL, false)
        val elapsed = System.currentTimeMillis() - bootTimestamp

        if (bootTimestamp > 0 && !bootSuccessful && elapsed < CRASH_WINDOW_MS && hasActiveSnapshot()) {
            val newCount = prefs.getInt(KEY_CRASH_COUNT, 0) + 1
            prefs.edit().putInt(KEY_CRASH_COUNT, newCount).apply()
            Log.w(TAG, "Potential snapshot crash detected (count=$newCount, elapsed=${elapsed}ms)")
        }
    }

    /** Marks the current boot as successful. Resets the crash counter. */
    fun markBootSuccessful() {
        if (hasActiveSnapshot()) {
            prefs.edit()
                .putInt(KEY_CRASH_COUNT, 0)
                .putBoolean(KEY_BOOT_SUCCESSFUL, true)
                .apply()
            Log.d(TAG, "Boot marked as successful, crash counter reset")
        }
    }

    /** Returns true if there is an active patched snapshot on disk. */
    fun hasActiveSnapshot(): Boolean = File(activeDir, SNAPSHOT_FILENAME).exists()

    /** Returns true if there is a staged snapshot ready for activation. */
    fun hasStagedSnapshot(): Boolean = File(stagingDir, SNAPSHOT_FILENAME).exists()

    /** Returns the current patch version, or null if no patch is active. */
    fun getCurrentPatchVersion(): String? = prefs.getString(KEY_PATCH_VERSION, null)

    /** Returns the path to the staging directory (for PatchDownloader to write into). */
    fun getStagingDir(): File {
        stagingDir.mkdirs()
        return stagingDir
    }

    /** Computes SHA-256 hash of a file. */
    fun computeSha256(file: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        FileInputStream(file).use { fis ->
            val buffer = ByteArray(8192)
            var bytesRead: Int
            while (fis.read(buffer).also { bytesRead = it } != -1) {
                digest.update(buffer, 0, bytesRead)
            }
        }
        return digest.digest().joinToString("") { "%02x".format(it) }
    }

    /** Basic ELF header validation. Checks for the ELF magic bytes. */
    private fun isValidElf(file: File): Boolean {
        if (file.length() < 16) return false
        return try {
            FileInputStream(file).use { fis ->
                val magic = ByteArray(4)
                fis.read(magic)
                magic[0] == 0x7f.toByte() &&
                    magic[1] == 'E'.code.toByte() &&
                    magic[2] == 'L'.code.toByte() &&
                    magic[3] == 'F'.code.toByte()
            }
        } catch (e: Exception) {
            false
        }
    }
}
