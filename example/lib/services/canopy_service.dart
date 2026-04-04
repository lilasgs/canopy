import 'dart:async';

import 'package:canopy/canopy.dart';
import 'package:flutter/foundation.dart';
import 'package:package_info_plus/package_info_plus.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// A single log entry recorded by the service.
class CanopyLogEntry {
  CanopyLogEntry({
    required this.timestamp,
    required this.message,
    this.isError = false,
  });

  final DateTime timestamp;
  final String message;
  final bool isError;
}

/// High-level wrapper around [CanopyUpdater] that adds configuration
/// persistence, event logging, and convenience getters for the UI.
class CanopyService extends ChangeNotifier {
  CanopyService._();

  static final CanopyService instance = CanopyService._();

  // ---- Prefs keys ----
  static const _keyServerUrl = 'canopy_server_url';
  static const _keyAppId = 'canopy_app_id';
  static const _keyChannel = 'canopy_channel';
  static const _keyAutoCheck = 'canopy_auto_check';
  static const _keyLastCheck = 'canopy_last_check';

  // ---- Defaults ----
  static const defaultServerUrl = 'http://localhost:8080';
  static const defaultAppId = 'demo-app-id';
  static const defaultChannel = 'stable';

  // ---- State ----
  bool _initialised = false;
  bool get isInitialised => _initialised;

  String _serverUrl = defaultServerUrl;
  String get serverUrl => _serverUrl;

  String _appId = defaultAppId;
  String get appId => _appId;

  String _channel = defaultChannel;
  String get channel => _channel;

  bool _autoCheck = true;
  bool get autoCheck => _autoCheck;

  String? _appVersion;
  String get appVersion => _appVersion ?? '—';

  String? _buildNumber;
  String get buildNumber => _buildNumber ?? '—';

  int? get currentPatch {
    if (!_initialised) return null;
    try {
      return CanopyUpdater.instance.currentPatch;
    } catch (_) {
      return null;
    }
  }

  String get currentChannel {
    if (!_initialised) return _channel;
    try {
      return CanopyUpdater.instance.currentChannel;
    } catch (_) {
      return _channel;
    }
  }

  DateTime? _lastCheckTime;
  DateTime? get lastCheckTime => _lastCheckTime;

  CanopyConnectionState _connectionState = CanopyConnectionState.none;
  CanopyConnectionState get connectionState => _connectionState;

  // Update flow state
  bool _isChecking = false;
  bool get isChecking => _isChecking;

  bool _isDownloading = false;
  bool get isDownloading => _isDownloading;

  double _downloadProgress = 0;
  double get downloadProgress => _downloadProgress;

  int? _availablePatch;
  int? get availablePatch => _availablePatch;

  int? _availablePatchSize;
  int? get availablePatchSize => _availablePatchSize;

  bool _updateApplied = false;
  bool get updateApplied => _updateApplied;

  int? _appliedPatchNumber;
  int? get appliedPatchNumber => _appliedPatchNumber;

  String? _lastError;
  String? get lastError => _lastError;

  // Event log
  final List<CanopyLogEntry> _log = [];
  List<CanopyLogEntry> get log => List.unmodifiable(_log);

  StreamSubscription<UpdateEvent>? _eventSub;

  // ---------------------------------------------------------------------------
  // Initialisation
  // ---------------------------------------------------------------------------

  /// Load persisted settings, resolve app info, and initialise the SDK.
  Future<void> init() async {
    final prefs = await SharedPreferences.getInstance();
    _serverUrl = prefs.getString(_keyServerUrl) ?? defaultServerUrl;
    _appId = prefs.getString(_keyAppId) ?? defaultAppId;
    _channel = prefs.getString(_keyChannel) ?? defaultChannel;
    _autoCheck = prefs.getBool(_keyAutoCheck) ?? true;

    final lastCheckMs = prefs.getInt(_keyLastCheck);
    if (lastCheckMs != null) {
      _lastCheckTime = DateTime.fromMillisecondsSinceEpoch(lastCheckMs);
    }

    // Resolve app version.
    try {
      final info = await PackageInfo.fromPlatform();
      _appVersion = info.version;
      _buildNumber = info.buildNumber;
    } catch (_) {
      _appVersion = '1.0.0';
      _buildNumber = '1';
    }

    _addLog('Initialising Canopy SDK...');

    try {
      _connectionState = CanopyConnectionState.waiting;
      notifyListeners();

      await CanopyUpdater.instance.init(
        serverUrl: _serverUrl,
        appId: _appId,
        channel: _channel,
        autoCheck: false, // We control check timing ourselves.
      );

      _initialised = true;
      _connectionState = CanopyConnectionState.active;
      _addLog('SDK initialised (server: $_serverUrl, app: $_appId)');

      _listenToEvents();

      // Report boot success on init.
      CanopyUpdater.instance.reportBootSuccess();
      _addLog('Boot success reported');

      if (_autoCheck) {
        unawaited(checkForUpdate());
      }
    } catch (e) {
      _connectionState = CanopyConnectionState.done;
      _addLog('Initialisation failed: $e', isError: true);
    }

    notifyListeners();
  }

  void _listenToEvents() {
    _eventSub?.cancel();
    _eventSub = CanopyUpdater.instance.events.listen((event) {
      switch (event) {
        case UpdateCheckingEvent():
          _isChecking = true;
          _lastError = null;
          _addLog('Checking for updates...');
        case UpdateAvailableEvent(:final patchNumber, :final sizeBytes):
          _isChecking = false;
          _availablePatch = patchNumber;
          _availablePatchSize = sizeBytes;
          _addLog(
            'Update available: patch $patchNumber '
            '(${_formatBytes(sizeBytes)})',
          );
        case UpdateDownloadingEvent(:final progress):
          _isDownloading = true;
          _downloadProgress = progress;
        case UpdateAppliedEvent(:final patchNumber):
          _isDownloading = false;
          _downloadProgress = 1;
          _updateApplied = true;
          _appliedPatchNumber = patchNumber;
          _availablePatch = null;
          _availablePatchSize = null;
          _addLog('Patch $patchNumber applied. Restart to activate.');
        case UpdateFailedEvent(:final error):
          _isChecking = false;
          _isDownloading = false;
          _lastError = error;
          _addLog('Error: $error', isError: true);
        case UpdateUpToDateEvent():
          _isChecking = false;
          _availablePatch = null;
          _availablePatchSize = null;
          _addLog('App is up to date');
      }
      notifyListeners();
    });
  }

  // ---------------------------------------------------------------------------
  // Actions
  // ---------------------------------------------------------------------------

  Future<UpdateStatus> checkForUpdate() async {
    if (!_initialised) return UpdateStatus.error;

    try {
      final status = await CanopyUpdater.instance.checkForUpdate();
      _lastCheckTime = DateTime.now();
      final prefs = await SharedPreferences.getInstance();
      await prefs.setInt(
        _keyLastCheck,
        _lastCheckTime!.millisecondsSinceEpoch,
      );
      notifyListeners();
      return status;
    } catch (e) {
      _lastError = e.toString();
      _addLog('Check failed: $e', isError: true);
      notifyListeners();
      return UpdateStatus.error;
    }
  }

  Future<void> downloadAndApply() async {
    if (!_initialised) return;
    _isDownloading = true;
    _downloadProgress = 0;
    _lastError = null;
    notifyListeners();

    _addLog('Starting download...');

    try {
      await CanopyUpdater.instance.update(
        onProgress: (progress) {
          _downloadProgress = progress;
          notifyListeners();
        },
      );
    } catch (e) {
      _addLog('Download failed: $e', isError: true);
      _isDownloading = false;
      _lastError = e.toString();
      notifyListeners();
    }
  }

  // ---------------------------------------------------------------------------
  // Settings
  // ---------------------------------------------------------------------------

  Future<void> updateServerUrl(String url) async {
    _serverUrl = url;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString(_keyServerUrl, url);
    _addLog('Server URL updated to: $url');
    notifyListeners();
  }

  Future<void> updateAppId(String id) async {
    _appId = id;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString(_keyAppId, id);
    _addLog('App ID updated to: $id');
    notifyListeners();
  }

  Future<void> updateChannel(String channel) async {
    _channel = channel;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString(_keyChannel, channel);
    _addLog('Channel changed to: $channel');
    notifyListeners();
  }

  Future<void> setAutoCheck(bool value) async {
    _autoCheck = value;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setBool(_keyAutoCheck, value);
    notifyListeners();
  }

  Future<void> clearCache() async {
    final prefs = await SharedPreferences.getInstance();
    await prefs.remove(_keyLastCheck);
    _lastCheckTime = null;
    _updateApplied = false;
    _appliedPatchNumber = null;
    _availablePatch = null;
    _availablePatchSize = null;
    _lastError = null;
    _log.clear();
    _addLog('Cache cleared');
    notifyListeners();
  }

  // ---------------------------------------------------------------------------
  // Helpers
  // ---------------------------------------------------------------------------

  void _addLog(String message, {bool isError = false}) {
    _log.insert(
      0,
      CanopyLogEntry(
        timestamp: DateTime.now(),
        message: message,
        isError: isError,
      ),
    );
    // Keep at most 50 entries.
    if (_log.length > 50) _log.removeLast();
  }

  static String _formatBytes(int bytes) {
    if (bytes < 1024) return '$bytes B';
    if (bytes < 1024 * 1024) return '${(bytes / 1024).toStringAsFixed(1)} KB';
    return '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB';
  }

  /// Public helper so widgets can format patch sizes.
  String formatBytes(int bytes) => _formatBytes(bytes);

  @override
  void dispose() {
    _eventSub?.cancel();
    super.dispose();
  }
}

/// Simple connection state, matching Flutter naming convention.
enum CanopyConnectionState { none, waiting, active, done }
