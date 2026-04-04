import 'dart:convert';
import 'dart:io';

import 'package:mason_logger/mason_logger.dart';
import 'package:path/path.dart' as p;

import 'api_client.dart';

/// Manages downloading, caching, and locating release artifacts.
class ArtifactManager {
  final CanopyApiClient apiClient;
  final Logger logger;

  const ArtifactManager({
    required this.apiClient,
    required this.logger,
  });

  /// Returns the cache directory for artifacts.
  static String get cacheDir {
    final home = Platform.environment['HOME'] ??
        Platform.environment['USERPROFILE'] ??
        '.';
    return p.join(home, '.canopy', 'cache', 'artifacts');
  }

  /// Returns the cached artifact path for the given release.
  String artifactPath({
    required String appId,
    required String version,
    required String platform,
  }) {
    final ext = platform.toLowerCase() == 'android' ? 'so' : 'bin';
    return p.join(cacheDir, appId, version, platform, 'artifact.$ext');
  }

  /// Downloads the reference release artifact, using cache if available.
  Future<File> getArtifact({
    required String appId,
    required String version,
    required String platform,
    bool forceDownload = false,
  }) async {
    final path = artifactPath(
      appId: appId,
      version: version,
      platform: platform,
    );
    final cached = File(path);

    if (cached.existsSync() && !forceDownload) {
      logger.detail('Using cached artifact at $path');
      return cached;
    }

    logger.detail('Downloading artifact for $version ($platform)...');
    final file = await apiClient.downloadReleaseArtifact(
      appId: appId,
      version: version,
      platform: platform,
      outputPath: path,
    );
    logger.detail('Artifact cached at $path');
    return file;
  }

  /// Generates a binary diff between [oldFile] and [newFile].
  ///
  /// Uses canopy-diff (bidiff + zstd) for optimal patch sizes.
  /// Falls back to full artifact if canopy-diff is not available.
  Future<DiffResult> generateDiff({
    required File oldFile,
    required File newFile,
    required String outputPath,
  }) async {
    final output = File(outputPath);
    await output.parent.create(recursive: true);

    // Try canopy-diff first (our Rust tool with bidiff + zstd)
    final canopyDiffPath = _findCanopyDiff();
    if (canopyDiffPath != null) {
      try {
        final result = await Process.run(
          canopyDiffPath,
          [oldFile.path, newFile.path, outputPath],
        );
        if (result.exitCode == 0 && output.existsSync()) {
          // Parse the JSON stats from stdout
          final stats = _parseDiffStats(result.stdout as String);
          logger.detail(
            'Binary diff generated: ${output.lengthSync()} bytes '
            '(${(stats?.compressionRatio ?? 0 * 100).toStringAsFixed(1)}% of original)',
          );
          return DiffResult(
            file: output,
            oldHash: stats?.oldHash,
            newHash: stats?.newHash,
            patchHash: stats?.patchHash,
            patchSize: output.lengthSync(),
            usedBidiff: true,
          );
        }
        // Log stderr if it failed
        if ((result.stderr as String).isNotEmpty) {
          logger.detail('canopy-diff error: ${result.stderr}');
        }
      } catch (e) {
        logger.detail('canopy-diff failed: $e');
      }
    }

    // Fallback: store the full new artifact as the patch
    logger.warn(
      'canopy-diff not found. Using full artifact as patch.\n'
      'Build the diff tool: cd tools/diff && cargo build --release',
    );
    await newFile.copy(outputPath);
    return DiffResult(
      file: output,
      patchSize: output.lengthSync(),
      usedBidiff: false,
    );
  }

  /// Locates the canopy-diff binary.
  String? _findCanopyDiff() {
    // Check relative to CLI location (monorepo layout)
    final candidates = [
      p.join(Directory.current.path, 'tools', 'diff', 'target', 'release', 'canopy-diff'),
      p.join(Directory.current.path, 'tools', 'diff', 'target', 'debug', 'canopy-diff'),
      // Check in PATH
      'canopy-diff',
    ];

    for (final candidate in candidates) {
      if (candidate == 'canopy-diff') {
        // Check if it's in PATH
        try {
          final result = Process.runSync('which', [candidate]);
          if (result.exitCode == 0) return candidate;
        } catch (_) {}
      } else if (File(candidate).existsSync()) {
        return candidate;
      }
    }
    return null;
  }

  /// Parses the JSON stats output from canopy-diff.
  _DiffStats? _parseDiffStats(String stdout) {
    try {
      final lines = stdout.trim().split('\n');
      // Find the last line that looks like JSON
      for (final line in lines.reversed) {
        if (line.trim().startsWith('{')) {
          final json =
              Map<String, dynamic>.from(_parseJson(line.trim()));
          return _DiffStats(
            oldHash: json['old_hash'] as String?,
            newHash: json['new_hash'] as String?,
            patchHash: json['patch_hash'] as String?,
            compressionRatio: (json['compression_ratio'] as num?)?.toDouble(),
          );
        }
      }
    } catch (_) {}
    return null;
  }

  /// Parses JSON string from canopy-diff stdout.
  static Map<String, dynamic> _parseJson(String input) {
    return Map<String, dynamic>.from(
      jsonDecode(input) as Map,
    );
  }

  /// Returns a temporary directory for patch operations.
  Directory getTempDir(String appId) {
    final path = p.join(cacheDir, appId, '.tmp');
    final dir = Directory(path);
    dir.createSync(recursive: true);
    return dir;
  }

  /// Cleans up temporary files for an app.
  void cleanTemp(String appId) {
    final dir = Directory(p.join(cacheDir, appId, '.tmp'));
    if (dir.existsSync()) {
      dir.deleteSync(recursive: true);
    }
  }

  /// Clears the entire artifact cache.
  static void clearCache() {
    final dir = Directory(cacheDir);
    if (dir.existsSync()) {
      dir.deleteSync(recursive: true);
    }
  }
}

/// Result of a diff generation operation.
class DiffResult {
  final File file;
  final String? oldHash;
  final String? newHash;
  final String? patchHash;
  final int patchSize;
  final bool usedBidiff;

  const DiffResult({
    required this.file,
    this.oldHash,
    this.newHash,
    this.patchHash,
    required this.patchSize,
    required this.usedBidiff,
  });
}

class _DiffStats {
  final String? oldHash;
  final String? newHash;
  final String? patchHash;
  final double? compressionRatio;

  const _DiffStats({
    this.oldHash,
    this.newHash,
    this.patchHash,
    this.compressionRatio,
  });
}
