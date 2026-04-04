import 'package:args/command_runner.dart';
import 'package:mason_logger/mason_logger.dart';

import '../core/api_client.dart';
import '../core/config.dart';

/// `canopy rollback --release <version> --platform <platform>` - Deactivates the latest patch.
class RollbackCommand extends Command<int> {
  final Logger logger;
  final CanopyApiClient apiClient;

  RollbackCommand({
    required this.logger,
    required this.apiClient,
  }) {
    argParser
      ..addOption(
        'release',
        abbr: 'r',
        help: 'Release version to rollback',
        mandatory: true,
      )
      ..addOption(
        'platform',
        abbr: 'p',
        help: 'Target platform',
        allowed: ['android', 'ios'],
        mandatory: true,
      );
  }

  @override
  String get name => 'rollback';

  @override
  String get description =>
      'Deactivate the latest patch for a release';

  @override
  Future<int> run() async {
    final releaseVersion = argResults!['release'] as String;
    final platform = argResults!['platform'] as String;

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

    // Confirm
    logger.warn(
      'This will deactivate the latest patch for '
      'v$releaseVersion ($platform).',
    );
    final confirmed = logger.confirm('Proceed with rollback?');
    if (!confirmed) {
      logger.info('Rollback cancelled.');
      return ExitCode.success.code;
    }

    final progress = logger.progress('Rolling back');
    try {
      await apiClient.rollback(
        appId: config.appId,
        version: releaseVersion,
        platform: platform,
      );
      progress.complete('Rollback complete');

      logger.info('');
      logger.success(
        'Latest patch for v$releaseVersion ($platform) has been deactivated.',
      );
      logger.info(
        'Devices will revert to the previous patch or the base release.',
      );

      return ExitCode.success.code;
    } on CanopyApiException catch (e) {
      progress.fail('Rollback failed');
      logger.err(e.message);
      return ExitCode.software.code;
    }
  }
}
