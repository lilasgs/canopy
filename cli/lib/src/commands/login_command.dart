import 'dart:io';

import 'package:args/command_runner.dart';
import 'package:mason_logger/mason_logger.dart';

import '../core/api_client.dart';
import '../core/config.dart';

/// `canopy login` - Authenticate with email and password.
class LoginCommand extends Command<int> {
  final Logger logger;
  final CanopyApiClient apiClient;

  LoginCommand({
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
      ..addFlag(
        'register',
        help: 'Create a new account instead of logging in',
        negatable: false,
      );
  }

  @override
  String get name => 'login';

  @override
  String get description => 'Log in to your Canopy account';

  @override
  Future<int> run() async {
    final serverUrl = argResults!['server'] as String;
    final isRegister = argResults!['register'] as bool;

    if (isRegister) {
      logger.info('Create a new Canopy account');
    } else {
      logger.info('Log in to Canopy');
    }
    logger.info('');

    final email = logger.prompt('Email:');
    if (email.isEmpty || !email.contains('@')) {
      logger.err('Please enter a valid email address.');
      return ExitCode.usage.code;
    }

    // Read password with echo disabled
    stdout.write('Password: ');
    stdin.echoMode = false;
    final password = stdin.readLineSync() ?? '';
    stdin.echoMode = true;
    stdout.writeln(); // newline after hidden input

    if (password.isEmpty) {
      logger.err('Password cannot be empty.');
      return ExitCode.usage.code;
    }

    if (isRegister && password.length < 8) {
      logger.err('Password must be at least 8 characters.');
      return ExitCode.usage.code;
    }

    final progress = logger.progress(
      isRegister ? 'Creating account' : 'Logging in',
    );

    try {
      final Map<String, dynamic> result;
      if (isRegister) {
        result = await apiClient.register(
          serverUrl: serverUrl,
          email: email,
          password: password,
        );
      } else {
        result = await apiClient.login(
          serverUrl: serverUrl,
          email: email,
          password: password,
        );
      }

      final token = result['token'] as String;
      final user = result['user'] as Map<String, dynamic>;
      final userEmail = user['email'] as String;

      progress.complete(isRegister ? 'Account created' : 'Logged in');

      // Save credentials
      final creds = CanopyCredentials(
        token: token,
        email: userEmail,
        serverUrl: serverUrl,
      );
      creds.save();

      logger.info('');
      logger.success('Welcome, $userEmail!');
      logger.info('Credentials saved to ${CanopyCredentials.credentialsPath}');
      logger.info('');
      logger.info(
        'Next steps:\n'
        '  1. cd into your Flutter project\n'
        '  2. Run "canopy init" to register your app',
      );

      return ExitCode.success.code;
    } on CanopyApiException catch (e) {
      progress.fail(isRegister ? 'Registration failed' : 'Login failed');
      logger.err(e.message);
      return ExitCode.software.code;
    } catch (e) {
      progress.fail('Connection failed');
      logger.err('Could not connect to $serverUrl: $e');
      return ExitCode.software.code;
    }
  }
}
