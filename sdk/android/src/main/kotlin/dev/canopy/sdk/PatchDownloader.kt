package dev.canopy.sdk

import android.util.Log
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL

/**
 * Downloads patch artifacts from the Canopy server.
 *
 * Writes the downloaded file to the staging directory managed by [SnapshotManager].
 * Supports progress callbacks and SHA-256 verification after download.
 */
class PatchDownloader(private val snapshotManager: SnapshotManager) {

    companion object {
        private const val TAG = "CanopyDownloader"
        private const val CONNECT_TIMEOUT_MS = 15_000
        private const val READ_TIMEOUT_MS = 60_000
        private const val BUFFER_SIZE = 8192
    }

    /**
     * Result of a download operation.
     */
    data class DownloadResult(
        val success: Boolean,
        val file: File? = null,
        val error: String? = null
    )

    /**
     * Downloads a patch from [url] to the staging directory.
     *
     * @param url The URL to download the patch from
     * @param expectedSha256 Expected SHA-256 hash for verification after download
     * @param onProgress Callback invoked with progress from 0.0 to 1.0
     * @return [DownloadResult] with the downloaded file on success, or error details on failure
     */
    fun download(
        url: String,
        expectedSha256: String?,
        onProgress: ((Double) -> Unit)? = null
    ): DownloadResult {
        var connection: HttpURLConnection? = null

        try {
            Log.i(TAG, "Starting patch download from: $url")

            connection = URL(url).openConnection() as HttpURLConnection
            connection.connectTimeout = CONNECT_TIMEOUT_MS
            connection.readTimeout = READ_TIMEOUT_MS
            connection.requestMethod = "GET"
            connection.connect()

            val responseCode = connection.responseCode
            if (responseCode != HttpURLConnection.HTTP_OK) {
                return DownloadResult(
                    success = false,
                    error = "Server returned HTTP $responseCode"
                )
            }

            val totalBytes = connection.contentLengthLong
            val stagingDir = snapshotManager.getStagingDir()
            val outputFile = File(stagingDir, SnapshotManager.SNAPSHOT_FILENAME)

            connection.inputStream.use { inputStream ->
                FileOutputStream(outputFile).use { outputStream ->
                    val buffer = ByteArray(BUFFER_SIZE)
                    var bytesRead: Int
                    var totalRead = 0L

                    while (inputStream.read(buffer).also { bytesRead = it } != -1) {
                        outputStream.write(buffer, 0, bytesRead)
                        totalRead += bytesRead

                        if (onProgress != null && totalBytes > 0) {
                            onProgress(totalRead.toDouble() / totalBytes.toDouble())
                        }
                    }

                    outputStream.flush()
                }
            }

            Log.i(TAG, "Download complete: ${outputFile.absolutePath} (${outputFile.length()} bytes)")

            // Verify SHA-256 if provided
            if (expectedSha256 != null) {
                val actualSha256 = snapshotManager.computeSha256(outputFile)
                if (!actualSha256.equals(expectedSha256, ignoreCase = true)) {
                    Log.e(TAG, "SHA-256 mismatch after download: expected=$expectedSha256, actual=$actualSha256")
                    outputFile.delete()
                    return DownloadResult(
                        success = false,
                        error = "SHA-256 verification failed: expected=$expectedSha256, actual=$actualSha256"
                    )
                }
                Log.i(TAG, "SHA-256 verified: $actualSha256")
            }

            return DownloadResult(success = true, file = outputFile)
        } catch (e: Exception) {
            Log.e(TAG, "Download failed", e)
            return DownloadResult(success = false, error = e.message ?: "Unknown download error")
        } finally {
            connection?.disconnect()
        }
    }
}
