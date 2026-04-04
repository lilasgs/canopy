import 'dart:io';

import 'package:args/command_runner.dart';
import 'package:mason_logger/mason_logger.dart';

import '../core/api_client.dart';
import '../core/config.dart';
import '../core/flutter_tools.dart';

/// `canopy doctor` - Checks environment setup and connectivity.
class DoctorCommand extends Command<int> {
  final Logger logger;
  final CanopyApiClient apiClient;

  DoctorCommand({
    required this.logger,
    required this.apiClient,
  });

  @override
  String get name => 'doctor';

  @override
  String get description =>
      'Check environment setup for Canopy';

  @override
  Future<int> run() async {
    logger.info('Canopy Doctor');
    logger.info('${'=' * 40}');
    logger.info('');

    var allGood = true;

    // Check 1: Flutter installed
    final flutter = FlutterTools(logger: logger);
    final flutterInstalled = await flutter.isInstalled();
    if (flutterInstalled) {
      final version = await flutter.getVersion();
      logger.info('${lightGreen.wrap('[OK]')} Flutter installed ($version)');
    } else {
      logger.info('${red.wrap('[FAIL]')} Flutter not found on PATH');
      allGood = false;
    }

    // Check 2: Dart version
    final dartVersion = await flutter.getDartVersion();
    if (dartVersion != null) {
      logger.info('${lightGreen.wrap('[OK]')} Dart SDK ($dartVersion)');
    } else {
      logger.info('${red.wrap('[FAIL]')} Dart SDK not found');
      allGood = false;
    }

    // Check 3: canopy.yaml exists
    final configExists = CanopyConfig.exists();
    if (configExists) {
      try {
        final config = CanopyConfig.load();
        logger.info(
          '${lightGreen.wrap('[OK]')} canopy.yaml found '
          '(app: ${config.appName})',
        );

        // Check 4: Private key exists
        final keyPath = privateKeyPath(config.appId);
        if (File(keyPath).existsSync()) {
          logger.info('${lightGreen.wrap('[OK]')} Signing key found');
        } else {
          logger.info(
            '${red.wrap('[FAIL]')} Signing key not found at $keyPath',
          );
          allGood = false;
        }

        // Check 5: Server reachable
        apiClient.configure(
          serverUrl: config.serverUrl,
          token: CanopyCredentials.load()?.token ?? '',
        );
        final serverReachable = await apiClient.ping();
        if (serverReachable) {
          logger.info(
            '${lightGreen.wrap('[OK]')} Server reachable (${config.serverUrl})',
          );
        } else {
          logger.info(
            '${yellow.wrap('[WARN]')} Server not reachable (${config.serverUrl})',
          );
          allGood = false;
        }
      } on CanopyConfigException catch (e) {
        logger.info('${red.wrap('[FAIL]')} canopy.yaml is invalid: $e');
        allGood = false;
      }
    } else {
      logger.info(
        '${yellow.wrap('[WARN]')} canopy.yaml not found '
        '(run "canopy init" to create one)',
      );
    }

    // Check 6: Credentials
    final credsExist = CanopyCredentials.exists();
    if (credsExist) {
      final creds = CanopyCredentials.load();
      final emailInfo = creds?.email != null ? ' (${creds!.email})' : '';
      logger.info(
        '${lightGreen.wrap('[OK]')} Credentials configured$emailInfo',
      );
    } else {
      logger.info(
        '${yellow.wrap('[WARN]')} No credentials found '
        '(run "canopy login")',
      );
      allGood = false;
    }

    // Check 7: bsdiff available
    try {
      await Process.run('bsdiff', []);
      // bsdiff with no args usually exits non-zero but that's fine
      logger.info(
        '${lightGreen.wrap('[OK]')} bsdiff available (optimal patching)',
      );
    } catch (_) {
      logger.info(
        '${yellow.wrap('[WARN]')} bsdiff not found '
        '(patches will use full artifacts)',
      );
    }

    logger.info('');
    if (allGood) {
      logger.success('All checks passed!');
    } else {
      logger.warn('Some checks failed. See above for details.');
    }

    return ExitCode.success.code;
  }
}
