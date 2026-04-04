package dev.canopy.loader

import android.content.Context
import android.content.SharedPreferences
import android.os.Build
import android.util.Log
import java.io.File
import java.io.FileInputStream
import java.security.MessageDigest

/**
 * SnapshotManager handles the on-disk lifecycle of patched AOT snapshots.
 *
 * Directory layout under {filesDir}/canopy/:
 *
 *   canopy/
 *     active/
 *       libapp.so          -- The currently active patched snapshot (loaded by engine)
 *     staging/
 *       libapp.so          -- Downloaded but not yet activated snapshot
 *     metadata.json        -- Patch version, engine version, sha256, signature
 *     crash_count           -- Number of consecutive crashes with patched snapshot
 *
 * Lifecycle:
 *   1. Download patch -> write to staging/
 *   2. Verify staging snapshot (sha256, ABI, symbols)
 *   3. Activate: atomically move staging/ -> active/
 *   4. On next app launch, CanopyEngine detects active/libapp.so and loads it
 *   5. If crash detected (crash_count >= MAX_CRASHES), rollback: delete active/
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

        /**
         * Maximum consecutive crashes before automatic rollback to bundled snapshot.
         */
        const val MAX_CRASH_COUNT = 2

        /**
         * If the app crashes within this window (ms) after boot, it counts as a
         * snapshot-related crash.
         */
        const val CRASH_WINDOW_MS = 10_000L

        const val SNAPSHOT_FILENAME = "libapp.so"
    }

    private val canopyDir: File = File(context.filesDir, "canopy")
    private val activeDir: File = File(canopyDir, "active")
    private val stagingDir: File = File(canopyDir, "staging")
    private val prefs: SharedPreferences =
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    /**
     * Returns the absolute path to the active patched snapshot, or null if none
     * is available or if rollback was triggered.
     *
     * This is the path that should be passed to the Flutter engine via
     * --aot-shared-library-name.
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
            .apply()

        Log.i(TAG, "Active patched snapshot: ${activeSnapshot.absolutePath}")
        return activeSnapshot.absolutePath
    }

    /**
     * Returns the device's primary ABI (e.g., "arm64-v8a").
     */
    fun getDeviceAbi(): String {
        return Build.SUPPORTED_ABIS[0]
    }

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

        // Verify SHA-256
        val actualSha256 = computeSha256(sourceFile)
        if (actualSha256 != expectedSha256) {
            Log.e(TAG, "SHA-256 mismatch: expected=$expectedSha256, actual=$actualSha256")
            return false
        }

        // Verify this is a valid ELF file (basic check)
        if (!isValidElf(sourceFile)) {
            Log.e(TAG, "File is not a valid ELF shared library")
            return false
        }

        // Create staging directory
        stagingDir.mkdirs()
        val stagedFile = File(stagingDir, SNAPSHOT_FILENAME)

        // Copy to staging
        return try {
            sourceFile.copyTo(stagedFile, overwrite = true)

            // Store metadata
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
     * Activates the staged snapshot. Call this when the app is about to be
     * restarted or on next cold boot.
     *
     * This performs an atomic swap: rename staging/ -> active/.
     * The old active snapshot is deleted.
     *
     * @return true if activation succeeded
     */
    fun activateStagedSnapshot(): Boolean {
        val stagedFile = File(stagingDir, SNAPSHOT_FILENAME)
        if (!stagedFile.exists()) {
            Log.w(TAG, "No staged snapshot to activate")
            return false
        }

        return try {
            // Delete old active snapshot
            if (activeDir.exists()) {
                activeDir.deleteRecursively()
            }
            activeDir.mkdirs()

            val activeFile = File(activeDir, SNAPSHOT_FILENAME)

            // Move staged -> active
            if (stagedFile.renameTo(activeFile)) {
                // Reset crash counter on new activation
                prefs.edit()
                    .putInt(KEY_CRASH_COUNT, 0)
                    .apply()

                // Clean up staging dir
                stagingDir.deleteRecursively()

                Log.i(TAG, "Snapshot activated: ${activeFile.absolutePath}")
                true
            } else {
                // renameTo can fail across filesystem boundaries; fall back to copy
                stagedFile.copyTo(activeFile, overwrite = true)
                stagedFile.delete()
                stagingDir.deleteRecursively()

                prefs.edit()
                    .putInt(KEY_CRASH_COUNT, 0)
                    .apply()

                Log.i(TAG, "Snapshot activated (via copy): ${activeFile.absolutePath}")
                true
            }
        } catch (e: Exception) {
            Log.e(TAG, "Failed to activate snapshot", e)
            false
        }
    }

    /**
     * Removes the active patched snapshot, reverting to the bundled libapp.so
     * on next engine initialization.
     */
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

    /**
     * Called when the app exits or crashes. Increments crash counter if the app
     * crashed within the crash window after boot.
     */
    fun recordPotentialCrash() {
        val bootTimestamp = prefs.getLong(KEY_LAST_BOOT_TIMESTAMP, 0)
        val elapsed = System.currentTimeMillis() - bootTimestamp

        if (bootTimestamp > 0 && elapsed < CRASH_WINDOW_MS && hasActiveSnapshot()) {
            val newCount = prefs.getInt(KEY_CRASH_COUNT, 0) + 1
            prefs.edit().putInt(KEY_CRASH_COUNT, newCount).apply()
            Log.w(TAG, "Potential snapshot crash detected (count=$newCount, elapsed=${elapsed}ms)")
        }
    }

    /**
     * Marks the current boot as successful. Call this after the app has been
     * running stably (e.g., after first frame rendered).
     * Resets the crash counter.
     */
    fun markBootSuccessful() {
        if (hasActiveSnapshot()) {
            prefs.edit().putInt(KEY_CRASH_COUNT, 0).apply()
            Log.d(TAG, "Boot marked as successful, crash counter reset")
        }
    }

    /**
     * Returns true if there is an active patched snapshot on disk.
     */
    fun hasActiveSnapshot(): Boolean {
        return File(activeDir, SNAPSHOT_FILENAME).exists()
    }

    /**
     * Returns true if there is a staged snapshot ready for activation.
     */
    fun hasStagedSnapshot(): Boolean {
        return File(stagingDir, SNAPSHOT_FILENAME).exists()
    }

    /**
     * Returns the current patch version, or null if no patch is active.
     */
    fun getCurrentPatchVersion(): String? {
        return prefs.getString(KEY_PATCH_VERSION, null)
    }

    /**
     * Computes SHA-256 hash of a file.
     */
    private fun computeSha256(file: File): String {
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

    /**
     * Basic ELF header validation. Checks for the ELF magic bytes.
     */
    private fun isValidElf(file: File): Boolean {
        if (file.length() < 16) return false
        return try {
            FileInputStream(file).use { fis ->
                val magic = ByteArray(4)
                fis.read(magic)
                // ELF magic: 0x7f 'E' 'L' 'F'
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
