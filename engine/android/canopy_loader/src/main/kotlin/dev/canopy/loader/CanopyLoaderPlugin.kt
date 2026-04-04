package dev.canopy.loader

import android.app.Activity
import android.app.Application
import android.content.Context
import android.os.Bundle
import android.util.Log
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.embedding.engine.plugins.activity.ActivityAware
import io.flutter.embedding.engine.plugins.activity.ActivityPluginBinding
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.io.File

/**
 * CanopyLoaderPlugin provides a Dart-side API for managing AOT snapshot patches.
 *
 * This plugin exposes methods to the Dart side via a MethodChannel, allowing
 * the Flutter app to:
 *   - Query the current patch status
 *   - Stage a downloaded snapshot for activation
 *   - Activate a staged snapshot (takes effect on next cold restart)
 *   - Rollback to the bundled snapshot
 *   - Mark boot as successful (resets crash counter)
 *
 * ## Dart Usage
 *
 * ```dart
 * import 'package:canopy_loader/canopy_loader.dart';
 *
 * // Check current patch version
 * final version = await CanopyLoader.currentPatchVersion;
 *
 * // Stage a downloaded snapshot
 * await CanopyLoader.stageSnapshot(
 *   filePath: downloadedFilePath,
 *   sha256: expectedHash,
 *   patchVersion: '1.2.3+4',
 *   engineVersion: 'canopy-3.22.0-1',
 * );
 *
 * // Activate (takes effect on next restart)
 * await CanopyLoader.activateStaged();
 *
 * // Rollback
 * await CanopyLoader.rollback();
 * ```
 *
 * ## Registration
 *
 * This plugin self-registers via the Flutter plugin system. However, the
 * snapshot loading itself happens BEFORE plugin registration (during engine
 * creation). The plugin is only for Dart-side management operations.
 *
 * The actual snapshot interception must be set up in the host app's
 * Application or Activity class using [CanopyEngine].
 */
class CanopyLoaderPlugin : FlutterPlugin, MethodChannel.MethodCallHandler, ActivityAware {

    companion object {
        private const val TAG = "CanopyLoader"
        private const val CHANNEL_NAME = "dev.canopy/loader"
    }

    private lateinit var channel: MethodChannel
    private lateinit var snapshotManager: SnapshotManager
    private var activity: Activity? = null

    // --- FlutterPlugin interface ---

    override fun onAttachedToEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        channel = MethodChannel(binding.binaryMessenger, CHANNEL_NAME)
        channel.setMethodCallHandler(this)
        snapshotManager = SnapshotManager(binding.applicationContext)

        // Register crash detection via Activity lifecycle
        registerCrashDetection(binding.applicationContext)

        Log.d(TAG, "Plugin attached to engine")
    }

    override fun onDetachedFromEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        channel.setMethodCallHandler(null)
        Log.d(TAG, "Plugin detached from engine")
    }

    // --- MethodCallHandler ---

    override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "getPatchInfo" -> handleGetPatchInfo(result)
            "stageSnapshot" -> handleStageSnapshot(call, result)
            "activateStaged" -> handleActivateStaged(result)
            "rollback" -> handleRollback(result)
            "markBootSuccessful" -> handleMarkBootSuccessful(result)
            "getDeviceAbi" -> result.success(snapshotManager.getDeviceAbi())
            "hasActiveSnapshot" -> result.success(snapshotManager.hasActiveSnapshot())
            "hasStagedSnapshot" -> result.success(snapshotManager.hasStagedSnapshot())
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

    private fun handleGetPatchInfo(result: MethodChannel.Result) {
        val info = mapOf(
            "hasActiveSnapshot" to snapshotManager.hasActiveSnapshot(),
            "hasStagedSnapshot" to snapshotManager.hasStagedSnapshot(),
            "currentPatchVersion" to snapshotManager.getCurrentPatchVersion(),
            "deviceAbi" to snapshotManager.getDeviceAbi()
        )
        result.success(info)
    }

    private fun handleStageSnapshot(call: MethodCall, result: MethodChannel.Result) {
        val filePath = call.argument<String>("filePath")
        val sha256 = call.argument<String>("sha256")
        val patchVersion = call.argument<String>("patchVersion")
        val engineVersion = call.argument<String>("engineVersion")

        if (filePath == null || sha256 == null || patchVersion == null || engineVersion == null) {
            result.error(
                "INVALID_ARGS",
                "Required: filePath, sha256, patchVersion, engineVersion",
                null
            )
            return
        }

        val sourceFile = File(filePath)
        val success = snapshotManager.stageSnapshot(sourceFile, sha256, patchVersion, engineVersion)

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

    private fun handleMarkBootSuccessful(result: MethodChannel.Result) {
        snapshotManager.markBootSuccessful()
        result.success(true)
    }

    // --- Crash detection ---

    /**
     * Registers an Activity lifecycle callback to detect crashes.
     *
     * If the app is destroyed abnormally (without going through onStop -> onDestroy
     * gracefully), the [SnapshotManager] records it as a potential crash.
     *
     * After [SnapshotManager.MAX_CRASH_COUNT] consecutive crashes within the
     * crash window, the patched snapshot is automatically rolled back.
     */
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

                // If all activities are stopped and it is not a configuration change,
                // the app is going to the background. Mark boot successful since
                // the app survived past the crash window.
                if (activityCount == 0 && !isChangingConfiguration) {
                    snapshotManager.markBootSuccessful()
                }
            }

            override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) {}

            override fun onActivityDestroyed(activity: Activity) {}
        })

        // Install an UncaughtExceptionHandler that records the crash
        val defaultHandler = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, throwable ->
            Log.e(TAG, "Uncaught exception detected, recording potential snapshot crash")
            snapshotManager.recordPotentialCrash()
            // Delegate to the default handler (which usually terminates the process)
            defaultHandler?.uncaughtException(thread, throwable)
        }
    }
}
