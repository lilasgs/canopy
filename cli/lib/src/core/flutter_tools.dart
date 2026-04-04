import 'dart:io';

import 'package:mason_logger/mason_logger.dart';
import 'package:path/path.dart' as p;

/// Wraps Flutter build commands and locates build artifacts.
class FlutterTools {
  final Logger logger;

  const FlutterTools({required this.logger});

  /// Checks if Flutter is available on PATH.
  Future<bool> isInstalled() async {
    try {
      final result = await Process.run('flutter', ['--version']);
      return result.exitCode == 0;
    } catch (_) {
      return false;
    }
  }

  /// Returns the Flutter version string.
  Future<String?> getVersion() async {
    try {
      final result = await Process.run('flutter', ['--version', '--machine']);
      if (result.exitCode == 0) {
        return (result.stdout as String).trim();
      }
      // Fallback to plain version output
      final plain = await Process.run('flutter', ['--version']);
      if (plain.exitCode == 0) {
        final output = (plain.stdout as String).trim();
        final firstLine = output.split('\n').first;
        return firstLine;
      }
      return null;
    } catch (_) {
      return null;
    }
  }

  /// Returns the Dart SDK version.
  Future<String?> getDartVersion() async {
    try {
      final result = await Process.run('dart', ['--version']);
      if (result.exitCode == 0) {
        // dart --version outputs to stderr in older versions
        final output =
            (result.stdout as String).isNotEmpty ? result.stdout : result.stderr;
        return (output as String).trim();
      }
      return null;
    } catch (_) {
      return null;
    }
  }

  /// Runs `flutter build` for the given [platform].
  ///
  /// Returns the exit code. Build output is streamed to stdout/stderr.
  Future<int> build({
    required String platform,
    String? projectDir,
    List<String> extraArgs = const [],
  }) async {
    final args = <String>['build'];

    switch (platform.toLowerCase()) {
      case 'android':
        args.add('apk');
        args.add('--release');
      case 'ios':
        args.add('ios');
        args.add('--release');
        args.add('--no-codesign');
      default:
        throw FlutterToolsException('Unsupported platform: $platform');
    }

    args.addAll(extraArgs);

    logger.detail('Running: flutter ${args.join(' ')}');

    final process = await Process.start(
      'flutter',
      args,
      workingDirectory: projectDir ?? Directory.current.path,
    );

    // Stream output
    process.stdout.listen((data) {
      logger.detail(String.fromCharCodes(data).trimRight());
    });
    process.stderr.listen((data) {
      logger.detail(String.fromCharCodes(data).trimRight());
    });

    final exitCode = await process.exitCode;
    return exitCode;
  }

  /// Locates the native code artifact produced by `flutter build`.
  ///
  /// For Android: build/app/intermediates/stripped_native_libs/.../libapp.so
  /// For iOS: build/ios/Release-iphoneos/Runner.app/Frameworks/App.framework/App
  File? locateArtifact({
    required String platform,
    String? projectDir,
  }) {
    final dir = projectDir ?? Directory.current.path;

    switch (platform.toLowerCase()) {
      case 'android':
        return _findAndroidArtifact(dir);
      case 'ios':
        return _findIosArtifact(dir);
      default:
        return null;
    }
  }

  File? _findAndroidArtifact(String projectDir) {
    // Try multiple known paths for libapp.so
    final candidates = [
      p.join(
        projectDir,
        'build',
        'app',
        'intermediates',
        'stripped_native_libs',
        'release',
        'stripReleaseDebugSymbols',
        'out',
        'lib',
        'arm64-v8a',
        'libapp.so',
      ),
      p.join(
        projectDir,
        'build',
        'app',
        'intermediates',
        'stripped_native_libs',
        'release',
        'out',
        'lib',
        'arm64-v8a',
        'libapp.so',
      ),
    ];

    for (final candidate in candidates) {
      final file = File(candidate);
      if (file.existsSync()) return file;
    }

    // Fallback: search recursively for libapp.so
    final buildDir = Directory(p.join(projectDir, 'build'));
    if (!buildDir.existsSync()) return null;

    try {
      final found = buildDir
          .listSync(recursive: true)
          .whereType<File>()
          .where((f) => p.basename(f.path) == 'libapp.so')
          .toList();
      if (found.isNotEmpty) {
        // Prefer arm64 variant
        final arm64 = found.where((f) => f.path.contains('arm64')).firstOrNull;
        return arm64 ?? found.first;
      }
    } catch (_) {
      // Permission or symlink errors
    }
    return null;
  }

  File? _findIosArtifact(String projectDir) {
    final candidates = [
      p.join(
        projectDir,
        'build',
        'ios',
        'Release-iphoneos',
        'Runner.app',
        'Frameworks',
        'App.framework',
        'App',
      ),
      p.join(
        projectDir,
        'build',
        'ios',
        'iphoneos',
        'Runner.app',
        'Frameworks',
        'App.framework',
        'App',
      ),
    ];

    for (final candidate in candidates) {
      final file = File(candidate);
      if (file.existsSync()) return file;
    }
    return null;
  }
}

class FlutterToolsException implements Exception {
  final String message;
  const FlutterToolsException(this.message);

  @override
  String toString() => message;
}
