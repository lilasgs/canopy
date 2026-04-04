import '../canopy_config.dart';
import 'http_updater.dart';
import 'updater_platform.dart';

/// Stub factory used on non-web platforms.
/// On web, this file is replaced by web_updater.dart via conditional import.
UpdaterPlatform createWebUpdater(CanopyConfig config) => HttpUpdater(config);
