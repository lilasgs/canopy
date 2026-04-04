import 'dart:io';

import 'package:args/command_runner.dart';
import 'package:mason_logger/mason_logger.dart';
import 'package:path/path.dart' as p;

import '../core/api_client.dart';
import '../core/artifact_manager.dart';
import '../core/config.dart';
import '../core/flutter_tools.dart';
import '../core/signer.dart';

/// `canopy patch --platform <platform> --release <version>` - Creates and uploads a patch.
class PatchCommand extends Command<int> {
  final Logger logger;
  final CanopyApiClient apiClient;

  PatchCommand({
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
        'release',
        abbr: 'r',
        help: 'Base release version to patch against',
        mandatory: true,
      )
      ..addOption(
        'channel',
        abbr: 'c',
        help: 'Patch channel (stable, beta, alpha)',
        defaultsTo: 'stable',
      )
      ..addFlag(
        'skip-build',
        help: 'Skip flutter build (use existing artifacts)',
        negatable: false,
      );
  }

  @override
  String get name => 'patch';

  @override
  String get description =>
      'Create and upload a patch against a release';

  @override
  Future<int> run() async {
    final platform = argResults!['platform'] as String;
    final releaseVersion = argResults!['release'] as String;
    final channel = argResults!['channel'] as String;
    final skipBuild = argResults!['skip-build'] as bool;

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

    // Load private key
    final keyPath = privateKeyPath(config.appId);
    if (!File(keyPath).existsSync()) {
      logger.err(
        'Signing key not found at $keyPath.\n'
        'Run "canopy init" to generate a new keypair.',
      );
      return ExitCode.software.code;
    }

    logger.info('Creating patch for release v$releaseVersion ($platform)');
    logger.info('');

    // Look up the release UUID from version + platform
    final String releaseId;
    try {
      final releases = await apiClient.getReleases(appId: config.appId);
      final match = releases.where(
        (r) => r.version == releaseVersion && r.platform == platform,
      );
      if (match.isEmpty) {
        logger.err(
          'Release v$releaseVersion for $platform not found. '
          'Run "canopy release --platform $platform" first.',
        );
        return ExitCode.software.code;
      }
      releaseId = match.first.id;
    } on CanopyApiException catch (e) {
      logger.err('Failed to look up release: ${e.message}');
      return ExitCode.software.code;
    }

    final artifactManager = ArtifactManager(
      apiClient: apiClient,
      logger: logger,
    );

    // Step 1: Download reference release artifact
    final downloadProgress = logger.progress(
      'Downloading reference artifact (v$releaseVersion)',
    );
    final File referenceArtifact;
    try {
      referenceArtifact = await artifactManager.getArtifact(
        appId: config.appId,
        version: releaseVersion,
        platform: platform,
      );
      downloadProgress.complete('Reference artifact ready');
    } on CanopyApiException catch (e) {
      downloadProgress.fail('Download failed');
      logger.err(e.message);
      return ExitCode.software.code;
    }

    // Step 2: Build current version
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

    // Step 3: Locate new artifact
    final locateProgress = logger.progress('Locating build artifact');
    final flutter = FlutterTools(logger: logger);
    final newArtifact = flutter.locateArtifact(platform: platform);
    if (newArtifact == null || !newArtifact.existsSync()) {
      locateProgress.fail('Build artifact not found');
      return ExitCode.software.code;
    }
    locateProgress.complete(
      'Artifact found (${_formatSize(newArtifact.lengthSync())})',
    );

    // Step 4: Generate binary diff
    final diffProgress = logger.progress('Generating binary diff');
    final tempDir = artifactManager.getTempDir(config.appId);
    final patchPath = p.join(tempDir.path, 'patch.bin');

    final DiffResult diffResult;
    try {
      diffResult = await artifactManager.generateDiff(
        oldFile: referenceArtifact,
        newFile: newArtifact,
        outputPath: patchPath,
      );
      final patchSize = diffResult.patchSize;
      final newSize = newArtifact.lengthSync();
      final savings = newSize > 0
          ? ((1 - patchSize / newSize) * 100).toStringAsFixed(1)
          : '0';
      final method = diffResult.usedBidiff ? 'bidiff+zstd' : 'full copy';
      diffProgress.complete(
        'Diff generated via $method (${_formatSize(patchSize)}, $savings% smaller)',
      );
    } catch (e) {
      diffProgress.fail('Diff generation failed');
      logger.err('$e');
      return ExitCode.software.code;
    }

    final patchFile = diffResult.file;

    // Step 5: Sign the patch
    final signProgress = logger.progress('Signing patch');
    final privateKey = Signer.loadPrivateKey(keyPath);
    final signature = Signer.signFile(patchFile, privateKey);
    final hash = diffResult.patchHash ?? Signer.hashFile(patchFile);
    signProgress.complete('Patch signed');

    // Step 6: Upload
    final uploadProgress = logger.progress('Uploading patch');
    try {
      final patch = await apiClient.createPatch(
        appId: config.appId,
        releaseId: releaseId,
        platform: platform,
        hash: hash,
        signature: signature,
        patchFile: patchFile,
        channel: channel,
      );
      uploadProgress.complete('Patch uploaded');

      // Cleanup temp
      artifactManager.cleanTemp(config.appId);

      logger.info('');
      logger.success('Patch created successfully!');
      logger.info('');
      logger.info('  Patch Number: ${patch.number}');
      logger.info('  Release:      v$releaseVersion');
      logger.info('  Platform:     $platform');
      logger.info('  Size:         ${_formatSize(patch.size)}');
      logger.info('  Hash:         ${hash.substring(0, 16)}...');
      logger.info('  Signature:    ${signature.substring(0, 16)}...');

      return ExitCode.success.code;
    } on CanopyApiException catch (e) {
      uploadProgress.fail('Upload failed');
      logger.err(e.message);
      artifactManager.cleanTemp(config.appId);
      return ExitCode.software.code;
    }
  }

  String _formatSize(int bytes) {
    if (bytes < 1024) return '$bytes B';
    if (bytes < 1024 * 1024) return '${(bytes / 1024).toStringAsFixed(1)} KB';
    return '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB';
  }
}
