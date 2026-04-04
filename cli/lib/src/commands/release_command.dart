import 'dart:io';

import 'package:args/command_runner.dart';
import 'package:mason_logger/mason_logger.dart';

import '../core/api_client.dart';
import '../core/config.dart';
import '../core/flutter_tools.dart';
import '../core/signer.dart';

/// `canopy release --platform <android|ios>` - Builds and uploads a release.
class ReleaseCommand extends Command<int> {
  final Logger logger;
  final CanopyApiClient apiClient;

  ReleaseCommand({
    required this.logger,
    required this.apiClient,
  }) {
    argParser
      ..addOption(
        'platform',
        abbr: 'p',
        help: 'Target platform',
        allowed: ['android', 'ios'],
        mandatory: true,
      )
      ..addOption(
        'version',
        abbr: 'v',
        help: 'Release version (defaults to pubspec version)',
      )
      ..addFlag(
        'skip-build',
        help: 'Skip flutter build (use existing artifacts)',
        negatable: false,
      );
  }

  @override
  String get name => 'release';

  @override
  String get description =>
      'Build and upload a new release for code push';

  @override
  Future<int> run() async {
    final platform = argResults!['platform'] as String;
    final skipBuild = argResults!['skip-build'] as bool;
    var version = argResults?['version'] as String?;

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

    // Resolve version from pubspec if not provided
    version ??= _readPubspecVersion();
    if (version == null) {
      logger.err(
        'Could not determine version. '
        'Provide --version or ensure pubspec.yaml has a version field.',
      );
      return ExitCode.usage.code;
    }

    logger.info('Creating release v$version for $platform');
    logger.info('');

    // Build
    if (!skipBuild) {
      final buildProgress = logger.progress('Building Flutter app ($platform)');
      final flutter = FlutterTools(logger: logger);
      final exitCode = await flutter.build(platform: platform);
      if (exitCode != 0) {
        buildProgress.fail('Build failed with exit code $exitCode');
        return ExitCode.software.code;
      }
      buildProgress.complete('Build succeeded');
    } else {
      logger.info('Skipping build (--skip-build)');
    }

    // Locate artifact
    final locateProgress = logger.progress('Locating build artifact');
    final flutter = FlutterTools(logger: logger);
    final artifact = flutter.locateArtifact(platform: platform);
    if (artifact == null || !artifact.existsSync()) {
      locateProgress.fail('Build artifact not found');
      logger.err(
        'Could not find the build artifact for $platform.\n'
        'Make sure the build completed successfully.',
      );
      return ExitCode.software.code;
    }
    final artifactSize = artifact.lengthSync();
    locateProgress.complete(
      'Artifact found (${_formatSize(artifactSize)})',
    );

    // Detect Flutter version
    final flutterVersionProgress = logger.progress('Detecting Flutter version');
    final flutterVersion = await flutter.getVersion();
    if (flutterVersion != null) {
      flutterVersionProgress.complete('Flutter: $flutterVersion');
    } else {
      flutterVersionProgress.complete('Flutter version unknown');
    }

    // Hash
    final hashProgress = logger.progress('Computing SHA-256 hash');
    final hash = Signer.hashFile(artifact);
    hashProgress.complete('Hash: ${hash.substring(0, 16)}...');

    // Upload
    final uploadProgress = logger.progress('Uploading release');
    try {
      final release = await apiClient.createRelease(
        appId: config.appId,
        version: version,
        platform: platform,
        hash: hash,
        artifact: artifact,
        flutterVersion: flutterVersion,
      );
      uploadProgress.complete('Release uploaded');

      logger.info('');
      logger.success('Release created successfully!');
      logger.info('');
      logger.info('  Release ID: ${release.id}');
      logger.info('  Version:    ${release.version}');
      logger.info('  Platform:   ${release.platform}');
      logger.info('  Hash:       ${hash.substring(0, 16)}...');
      logger.info('  Size:       ${_formatSize(release.size)}');

      return ExitCode.success.code;
    } on CanopyApiException catch (e) {
      uploadProgress.fail('Upload failed');
      logger.err(e.message);
      return ExitCode.software.code;
    }
  }

  String? _readPubspecVersion() {
    final file = File('pubspec.yaml');
    if (!file.existsSync()) return null;
    final content = file.readAsStringSync();
    final match = RegExp(r'^version:\s*(.+)$', multiLine: true).firstMatch(content);
    if (match == null) return null;
    // Strip build metadata for the version string
    return match.group(1)!.trim().split('+').first;
  }

  String _formatSize(int bytes) {
    if (bytes < 1024) return '$bytes B';
    if (bytes < 1024 * 1024) return '${(bytes / 1024).toStringAsFixed(1)} KB';
    return '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB';
  }
}
