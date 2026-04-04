import 'dart:io';

import 'package:args/command_runner.dart';
import 'package:mason_logger/mason_logger.dart';

import '../core/api_client.dart';
import '../core/config.dart';
import '../core/signer.dart';

/// `canopy init` - Initializes a Canopy project in the current Flutter directory.
class InitCommand extends Command<int> {
  final Logger logger;
  final CanopyApiClient apiClient;

  InitCommand({
    required this.logger,
    required this.apiClient,
  }) {
    argParser
      ..addOption(
        'server',
        abbr: 's',
        help: 'Canopy server URL',
        defaultsTo: 'http://localhost:8080',
      )
      ..addOption(
        'name',
        abbr: 'n',
        help: 'App name (will prompt if not provided)',
      );
  }

  @override
  String get name => 'init';

  @override
  String get description => 'Initialize Canopy in a Flutter project';

  @override
  Future<int> run() async {
    // Check we're in a Flutter project
    if (!File('pubspec.yaml').existsSync()) {
      logger.err(
        'No pubspec.yaml found. Please run this command from a Flutter project root.',
      );
      return ExitCode.usage.code;
    }

    // Check if already initialized
    if (CanopyConfig.exists()) {
      logger.err('canopy.yaml already exists in this directory.');
      final overwrite = logger.confirm('Overwrite?');
      if (!overwrite) {
        logger.info('Aborted.');
        return ExitCode.success.code;
      }
    }

    // Get app name
    var appName = argResults?['name'] as String?;
    appName ??= logger.prompt('App name:');

    if (appName.isEmpty) {
      logger.err('App name cannot be empty.');
      return ExitCode.usage.code;
    }

    final serverUrl = argResults?['server'] as String;

    // Ensure user is logged in
    final creds = CanopyCredentials.load();
    if (creds == null) {
      logger.err(
        'Not logged in. Run "canopy login" first to authenticate.',
      );
      return ExitCode.software.code;
    }

    apiClient.configure(serverUrl: serverUrl, token: creds.token);

    final progress = logger.progress('Registering app on Canopy server');
    try {
      final app = await apiClient.createApp(name: appName);

      progress.complete('App registered');

      // Generate Ed25519 keypair
      final keyProgress = logger.progress('Generating signing keypair');
      final keypair = Signer.generateKeypair();
      final publicKeyHex = Signer.publicKeyToHex(keypair.publicKey);

      // Save private key
      final keyPath = privateKeyPath(app.id);
      Signer.savePrivateKey(keypair.privateKey, keyPath);
      keyProgress.complete('Keypair generated');

      // Create canopy.yaml
      final config = CanopyConfig(
        appId: app.id,
        appName: appName,
        serverUrl: serverUrl,
        publicKey: publicKeyHex,
      );
      config.save();

      logger.info('');
      logger.success('Canopy initialized successfully!');
      logger.info('');
      logger.info('  App ID:      ${app.id}');
      logger.info('  App Name:    $appName');
      logger.info('  Server:      $serverUrl');
      logger.info('  Public Key:  ${publicKeyHex.substring(0, 16)}...');
      logger.info('  Private Key: $keyPath');
      logger.info('');
      logger.info(
        'Next steps:\n'
        '  1. Add canopy.yaml to version control\n'
        '  2. Do NOT commit your private key (~/.canopy/keys/)\n'
        '  3. Run "canopy release --platform android" to create your first release',
      );

      return ExitCode.success.code;
    } on CanopyApiException catch (e) {
      progress.fail('Registration failed');
      logger.err(e.message);
      return ExitCode.software.code;
    } catch (e) {
      progress.fail('Unexpected error');
      logger.err('$e');
      return ExitCode.software.code;
    }
  }
}
