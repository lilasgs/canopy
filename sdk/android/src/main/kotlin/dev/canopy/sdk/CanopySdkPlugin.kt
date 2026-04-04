package dev.canopy.sdk

import android.app.Activity
import android.app.Application
import android.content.Context
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.embedding.engine.plugins.activity.ActivityAware
import io.flutter.embedding.engine.plugins.activity.ActivityPluginBinding
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.io.File
import java.util.concurrent.Executors

/**
 * Main Flutter plugin class for the Canopy SDK.
 *
 * Registers a MethodChannel "dev.canopy/updater" that bridges between the Dart
 * SDK and the native Android snapshot management, download, and crash detection.
 *
 * ## Handled methods:
 * - `checkForUpdate` -- Queries the server for available patches
 * - `update` -- Downloads and stages a patch for next boot
 * - `currentPatch` -- Returns the active patch version
 * - `reportBootSuccess` -- Marks boot as successful (resets crash counter)
 * - `getConfig` -- Returns device info and snapshot status
 * - `stageSnapshot` -- Stages a previously downloaded snapshot
 * - `activateStaged` -- Activates a staged snapshot
 * - `rollback` -- Reverts to bundled snapshot
 */
class CanopySdkPlugin : FlutterPlugin, MethodChannel.MethodCallHandler, ActivityAware {

    companion object {
        private const val TAG = "CanopySdk"
        private const val CHANNEL_NAME = "dev.canopy/updater"
    }

    private lateinit var channel: MethodChannel
    private lateinit var snapshotManager: SnapshotManager
    private lateinit var patchDownloader: PatchDownloader
    private var applicationContext: Context? = null
    private var activity: Activity? = null

    private val executor = Executors.newSingleThreadExecutor()
    private val mainHandler = Handler(Looper.getMainLooper())

    // --- FlutterPlugin interface ---

    override fun onAttachedToEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        applicationContext = binding.applicationContext
        channel = MethodChannel(binding.binaryMessenger, CHANNEL_NAME)
        channel.setMethodCallHandler(this)

        snapshotManager = SnapshotManager.getInstance(binding.applicationContext)
        patchDownloader = PatchDownloader(snapshotManager)

        registerCrashDetection(binding.applicationContext)

        Log.d(TAG, "Plugin attached to engine")
    }

    override fun onDetachedFromEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        channel.setMethodCallHandler(null)
        applicationContext = null
        Log.d(TAG, "Plugin detached from engine")
    }

    // --- MethodCallHandler ---

    override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "checkForUpdate" -> handleCheckForUpdate(call, result)
            "update" -> handleUpdate(call, result)
            "currentPatch" -> handleCurrentPatch(result)
            "reportBootSuccess" -> handleReportBootSuccess(result)
            "getConfig" -> handleGetConfig(result)
            "stageSnapshot" -> handleStageSnapshot(call, result)
            "activateStaged" -> handleActivateStaged(result)
            "rollback" -> handleRollback(result)
            else -> result.notImplemented()
        }
    }

    // --- ActivityAware interface ---

    override fun onAttachedToActivity(binding: ActivityPluginBinding) {
        activity = binding.activity
    }

    override fun onDetachedFromActivityForConfigChanges() {
        activity = null
    }

    override fun onReattachedToActivityForConfigChanges(binding: ActivityPluginBinding) {
        activity = binding.activity
    }

    override fun onDetachedFromActivity() {
        activity = null
    }

    // --- Method handlers ---

    private fun handleCheckForUpdate(call: MethodCall, result: MethodChannel.Result) {
        // The actual server check is done on the Dart side via HTTP.
        // This method returns the native snapshot state so Dart can
        // determine whether a patch needs to be applied.
        val info = mapOf(
            "hasActiveSnapshot" to snapshotManager.hasActiveSnapshot(),
            "hasStagedSnapshot" to snapshotManager.hasStagedSnapshot(),
            "currentPatchVersion" to snapshotManager.getCurrentPatchVersion(),
            "deviceAbi" to snapshotManager.getDeviceAbi()
        )
        result.success(info)
    }

    private fun handleUpdate(call: MethodCall, result: MethodChannel.Result) {
        val downloadUrl = call.argument<String>("downloadUrl")
        val expectedSha256 = call.argument<String>("sha256")
        val patchVersion = call.argument<String>("patchVersion")
        val engineVersion = call.argument<String>("engineVersion") ?: "unknown"

        if (downloadUrl == null || patchVersion == null) {
            result.error("INVALID_ARGS", "Required: downloadUrl, patchVersion", null)
            return
        }

        // Run download on background thread
        executor.execute {
            val downloadResult = patchDownloader.download(
                url = downloadUrl,
                expectedSha256 = expectedSha256,
                onProgress = { progress ->
                    mainHandler.post {
                        channel.invokeMethod("onProgress", progress)
                    }
                }
            )

            if (!downloadResult.success) {
                mainHandler.post {
                    result.error("DOWNLOAD_FAILED", downloadResult.error, null)
                }
                return@execute
            }

            // Stage and activate
            val staged = snapshotManager.stageSnapshot(
                sourceFile = downloadResult.file!!,
                expectedSha256 = expectedSha256 ?: snapshotManager.computeSha256(downloadResult.file),
                patchVersion = patchVersion,
                engineVersion = engineVersion
            )

            if (!staged) {
                mainHandler.post {
                    result.error("STAGE_FAILED", "Failed to stage snapshot", null)
                }
                return@execute
            }

            val activated = snapshotManager.activateStagedSnapshot()

            mainHandler.post {
                if (activated) {
                    result.success(mapOf(
                        "success" to true,
                        "patchVersion" to patchVersion,
                        "requiresRestart" to true
                    ))
                } else {
                    result.error("ACTIVATE_FAILED", "Failed to activate staged snapshot", null)
                }
            }
        }
    }

    private fun handleCurrentPatch(result: MethodChannel.Result) {
        val version = snapshotManager.getCurrentPatchVersion()
        result.success(version)
    }

    private fun handleReportBootSuccess(result: MethodChannel.Result) {
        snapshotManager.markBootSuccessful()
        result.success(true)
    }

    private fun handleGetConfig(result: MethodChannel.Result) {
        result.success(mapOf(
            "hasActiveSnapshot" to snapshotManager.hasActiveSnapshot(),
            "hasStagedSnapshot" to snapshotManager.hasStagedSnapshot(),
            "currentPatchVersion" to snapshotManager.getCurrentPatchVersion(),
            "deviceAbi" to snapshotManager.getDeviceAbi(),
            "activeSnapshotPath" to snapshotManager.getActiveSnapshotPath()
        ))
    }

    private fun handleStageSnapshot(call: MethodCall, result: MethodChannel.Result) {
        val filePath = call.argument<String>("filePath")
        val sha256 = call.argument<String>("sha256")
        val patchVersion = call.argument<String>("patchVersion")
        val engineVersion = call.argument<String>("engineVersion")

        if (filePath == null || sha256 == null || patchVersion == null || engineVersion == null) {
            result.error("INVALID_ARGS", "Required: filePath, sha256, patchVersion, engineVersion", null)
            return
        }

        val success = snapshotManager.stageSnapshot(File(filePath), sha256, patchVersion, engineVersion)
        if (success) {
            result.success(true)
        } else {
            result.error("STAGE_FAILED", "Failed to stage snapshot. Check logs for details.", null)
        }
    }

    private fun handleActivateStaged(result: MethodChannel.Result) {
        val success = snapshotManager.activateStagedSnapshot()
        if (success) {
            result.success(true)
        } else {
            result.error("ACTIVATE_FAILED", "No staged snapshot or activation failed.", null)
        }
    }

    private fun handleRollback(result: MethodChannel.Result) {
        snapshotManager.rollback()
        result.success(true)
    }

    // --- Crash detection ---

    private fun registerCrashDetection(context: Context) {
        val app = context.applicationContext as? Application ?: return

        app.registerActivityLifecycleCallbacks(object : Application.ActivityLifecycleCallbacks {
            private var activityCount = 0
            private var isChangingConfiguration = false

            override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) {}

            override fun onActivityStarted(activity: Activity) {
                activityCount++
            }

            override fun onActivityResumed(activity: Activity) {}
            override fun onActivityPaused(activity: Activity) {}

            override fun onActivityStopped(activity: Activity) {
                isChangingConfiguration = activity.isChangingConfigurations
                activityCount--

                if (activityCount == 0 && !isChangingConfiguration) {
                    snapshotManager.markBootSuccessful()
                }
            }

            override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) {}
            override fun onActivityDestroyed(activity: Activity) {}
        })

        // Install UncaughtExceptionHandler for crash loop detection
        val defaultHandler = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, throwable ->
            Log.e(TAG, "Uncaught exception detected, recording potential snapshot crash")
            snapshotManager.recordPotentialCrash()
            defaultHandler?.uncaughtException(thread, throwable)
        }
    }
}
