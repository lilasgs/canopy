import 'package:args/command_runner.dart';
import 'package:mason_logger/mason_logger.dart';

import '../core/api_client.dart';
import '../core/config.dart';
import '../models/release.dart';

/// `canopy status` - Shows releases and their patches with adoption stats.
class StatusCommand extends Command<int> {
  final Logger logger;
  final CanopyApiClient apiClient;

  StatusCommand({
    required this.logger,
    required this.apiClient,
  });

  @override
  String get name => 'status';

  @override
  String get description =>
      'Show releases and patch adoption status';

  @override
  Future<int> run() async {
    // Load config
    final CanopyConfig config;
    try {
      config = CanopyConfig.load();
    } on CanopyConfigException catch (e) {
      logger.err(e.message);
      return ExitCode.software.code;
    }

    // Load credentials
    final creds = CanopyCredentials.load();
    if (creds == null) {
      logger.err('Not logged in. Run "canopy login" first.');
      return ExitCode.software.code;
    }

    apiClient.configure(serverUrl: config.serverUrl, token: creds.token);

    final progress = logger.progress('Fetching releases');
    try {
      final releases = await apiClient.getReleases(appId: config.appId);
      progress.complete('Fetched ${releases.length} release(s)');

      if (releases.isEmpty) {
        logger.info('');
        logger.info('No releases found for ${config.appName}.');
        logger.info('Run "canopy release --platform android" to create one.');
        return ExitCode.success.code;
      }

      logger.info('');
      logger.info('App: ${config.appName} (${config.appId})');
      logger.info('${'=' * 60}');

      for (final release in releases) {
        _printRelease(release);
      }

      return ExitCode.success.code;
    } on CanopyApiException catch (e) {
      progress.fail('Failed to fetch releases');
      logger.err(e.message);
      return ExitCode.software.code;
    }
  }

  void _printRelease(Release release) {
    logger.info('');
    logger.info(
      'Release v${release.version} (${release.platform})',
    );
    logger.info(
      '  ID:      ${release.id}',
    );
    logger.info(
      '  Hash:    ${release.hash.substring(0, 16)}...',
    );
    logger.info(
      '  Size:    ${_formatSize(release.size)}',
    );
    logger.info(
      '  Created: ${_formatDate(release.createdAt)}',
    );

    if (release.patches.isEmpty) {
      logger.info('  Patches: none');
    } else {
      logger.info('  Patches:');
      for (final patch in release.patches) {
        final status = patch.active
            ? lightGreen.wrap('active')
            : darkGray.wrap('inactive');
        final adoption = patch.adoptionRate.toStringAsFixed(1);
        logger.info(
          '    #${patch.number} [$status] '
          '${_formatSize(patch.size)} | '
          '${patch.downloads} downloads | '
          '$adoption% adopted | '
          '${_formatDate(patch.createdAt)}',
        );
      }
    }
  }

  String _formatSize(int bytes) {
    if (bytes < 1024) return '$bytes B';
    if (bytes < 1024 * 1024) return '${(bytes / 1024).toStringAsFixed(1)} KB';
    return '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB';
  }

  String _formatDate(DateTime dt) {
    return '${dt.year}-${dt.month.toString().padLeft(2, '0')}-${dt.day.toString().padLeft(2, '0')} '
        '${dt.hour.toString().padLeft(2, '0')}:${dt.minute.toString().padLeft(2, '0')}';
  }
}
