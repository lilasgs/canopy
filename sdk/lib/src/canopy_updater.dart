import 'dart:async';

import 'package:flutter/services.dart' show rootBundle;
import 'package:yaml/yaml.dart';

import 'analytics/analytics_reporter.dart';
import 'canopy_config.dart';
import 'platform/updater_platform.dart';
import 'state/boot_tracker.dart';
import 'update_event.dart';
import 'update_status.dart';

/// The main entry point for the Canopy code-push SDK.
///
/// ```dart
/// await CanopyUpdater.instance.init(
///   serverUrl: 'https://canopy.example.com',
///   appId: 'com.example.myapp',
/// );
///
/// final status = await CanopyUpdater.instance.checkForUpdate();
/// if (status == UpdateStatus.updateAvailable) {
///   await CanopyUpdater.instance.update();
/// }
///
/// CanopyUpdater.instance.reportBootSuccess();
/// ```
class CanopyUpdater {
  CanopyUpdater._();

  /// Singleton instance.
  static final CanopyUpdater instance = CanopyUpdater._();

  final StreamController<UpdateEvent> _eventController =
      StreamController<UpdateEvent>.broadcast();

  CanopyConfig? _config;
  UpdaterPlatform? _platform;
  bool _initialised = false;

  UpdateCheckResult? _lastCheck;

  // ---------------------------------------------------------------------------
  // Initialisation
  // ---------------------------------------------------------------------------

  /// Initialise the updater.
  ///
  /// Must be called once before any other method. Typically called early in
  /// `main()` or `initState()` of the root widget.
  ///
  /// - [serverUrl] -- Base URL of the Canopy server.
  /// - [appId] -- Your application identifier as registered on the server.
  /// - [publicKey] -- Optional hex-encoded Ed25519 public key for signature
  ///   verification.
  /// - [channel] -- Release channel to track (default: `stable`).
  /// - [autoCheck] -- When `true` an update check is performed immediately
  ///   after initialisation.
  Future<void> init({
    required String serverUrl,
    required String appId,
    String? publicKey,
    String channel = 'stable',
    bool autoCheck = true,
  }) async {
    if (_initialised) return;

    _config = CanopyConfig(
      serverUrl: serverUrl,
      appId: appId,
      publicKey: publicKey,
      channel: channel,
      autoCheck: autoCheck,
    );

    _platform = UpdaterPlatform.create(_config!);
    await _platform!.init(_config!);
    await AnalyticsReporter.instance.init(_config!);
    _initialised = true;

    // Track app open
    AnalyticsReporter.instance.reportAppOpen(_platform!.currentPatch);

    if (autoCheck) {
      // Fire and forget so init doesn't block on network.
      unawaited(checkForUpdate());
    }
  }

  /// Initialise from a bundled `canopy.yaml` asset.
  ///
  /// Reads `serverUrl`, `appId`, and `publicKey` from the YAML file so you
  /// don't have to hardcode them in `main.dart`.
  ///
  /// ```dart
  /// await CanopyUpdater.instance.initFromAsset(
  ///   assetPath: 'canopy.yaml',
  ///   serverUrl: 'http://192.168.1.4:8080', // optional override
  /// );
  /// ```
  Future<void> initFromAsset({
    String assetPath = 'canopy.yaml',
    String? serverUrl,
    String channel = 'stable',
    bool autoCheck = true,
  }) async {
    final yamlStr = await rootBundle.loadString(assetPath);
    final yaml = loadYaml(yamlStr) as YamlMap;

    await init(
      serverUrl: serverUrl ?? yaml['server_url'] as String,
      appId: yaml['app_id'] as String,
      publicKey: yaml['public_key'] as String?,
      channel: channel,
      autoCheck: autoCheck,
    );
  }

  // ---------------------------------------------------------------------------
  // Public getters
  // ---------------------------------------------------------------------------

  /// The patch number currently running, or `null` if the original release
  /// bundle is active (no patches applied).
  int? get currentPatch {
    _ensureInitialised();
    return _platform!.currentPatch;
  }

  /// The release channel the updater is tracking.
  String get currentChannel {
    _ensureInitialised();
    return _config!.channel;
  }

  /// A broadcast stream of [UpdateEvent]s that describe the update lifecycle.
  Stream<UpdateEvent> get events => _eventController.stream;

  // ---------------------------------------------------------------------------
  // Update flow
  // ---------------------------------------------------------------------------

  /// Checks the server for a newer patch.
  ///
  /// Returns [UpdateStatus.updateAvailable] if a newer patch exists, or
  /// [UpdateStatus.upToDate] if the app is current.
  Future<UpdateStatus> checkForUpdate({String? channel}) async {
    _ensureInitialised();
    _eventController.add(const UpdateCheckingEvent());

    try {
      _lastCheck = await _platform!.checkUpdate(channel: channel);

      switch (_lastCheck!.status) {
        case UpdateStatus.updateAvailable:
          _eventController.add(UpdateAvailableEvent(
            patchNumber: _lastCheck!.patchNumber!,
            sizeBytes: _lastCheck!.sizeBytes ?? 0,
          ));
        case UpdateStatus.upToDate:
          _eventController.add(const UpdateUpToDateEvent());
        case UpdateStatus.error:
          _eventController.add(UpdateFailedEvent(
            error: _lastCheck!.error ?? 'Unknown error',
          ));
      }

      return _lastCheck!.status;
    } catch (e) {
      final error = e.toString();
      _eventController.add(UpdateFailedEvent(error: error));
      return UpdateStatus.error;
    }
  }

  /// Downloads and stages the latest available patch.
  ///
  /// The patch will be applied on the next app restart (or immediately on
  /// web). Call [checkForUpdate] first, or this method will check
  /// automatically.
  ///
  /// [onProgress] receives values from 0.0 to 1.0 during the download.
  Future<void> update({
    String? channel,
    void Function(double progress)? onProgress,
  }) async {
    _ensureInitialised();

    try {
      final patchNumber = await _platform!.update(
        channel: channel,
        onProgress: (progress) {
          onProgress?.call(progress);
          _eventController.add(UpdateDownloadingEvent(progress: progress));
        },
      );

      AnalyticsReporter.instance.reportPatchDownloaded(patchNumber);
      _eventController.add(UpdateAppliedEvent(patchNumber: patchNumber));
      AnalyticsReporter.instance.reportUpdateApplied(patchNumber);
    } catch (e) {
      _eventController.add(UpdateFailedEvent(error: e.toString()));
      AnalyticsReporter.instance.reportUpdateFailed(_platform?.currentPatch, e.toString());
      rethrow;
    }
  }

  /// Reports that the app has booted successfully.
  ///
  /// Call this once the app is in a known-good state (e.g. after the home
  /// screen is visible). This resets the boot failure counter so the SDK
  /// doesn't roll back a healthy patch.
  void reportBootSuccess() {
    _ensureInitialised();
    _platform!.reportBootSuccess();
    BootTracker.instance.reportBootSuccess();
    AnalyticsReporter.instance.reportBootSuccess(_platform!.currentPatch);
  }

  // ---------------------------------------------------------------------------
  // Cleanup
  // ---------------------------------------------------------------------------

  /// Releases all resources held by the updater.
  void dispose() {
    _platform?.dispose();
    AnalyticsReporter.instance.dispose();
    _platform = null;
    _config = null;
    _initialised = false;
    _eventController.close();
  }

  // ---------------------------------------------------------------------------
  // Helpers
  // ---------------------------------------------------------------------------

  void _ensureInitialised() {
    if (!_initialised) {
      throw StateError(
        'CanopyUpdater.init() must be called before using other methods.',
      );
    }
  }
}
