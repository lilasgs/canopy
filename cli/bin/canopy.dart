import 'dart:io';

import 'package:args/command_runner.dart';
import 'package:canopy_cli/src/commands/doctor_command.dart';
import 'package:canopy_cli/src/commands/init_command.dart';
import 'package:canopy_cli/src/commands/login_command.dart';
import 'package:canopy_cli/src/commands/patch_command.dart';
import 'package:canopy_cli/src/commands/release_command.dart';
import 'package:canopy_cli/src/commands/rollback_command.dart';
import 'package:canopy_cli/src/commands/status_command.dart';
import 'package:canopy_cli/src/core/api_client.dart';
import 'package:mason_logger/mason_logger.dart';

Future<void> main(List<String> args) async {
  final logger = Logger();
  final apiClient = CanopyApiClient(logger: logger);

  final runner = CommandRunner<int>(
    'canopy',
    'Canopy CLI - Flutter code push for OTA updates',
  )
    ..addCommand(InitCommand(logger: logger, apiClient: apiClient))
    ..addCommand(ReleaseCommand(logger: logger, apiClient: apiClient))
    ..addCommand(PatchCommand(logger: logger, apiClient: apiClient))
    ..addCommand(RollbackCommand(logger: logger, apiClient: apiClient))
    ..addCommand(StatusCommand(logger: logger, apiClient: apiClient))
    ..addCommand(DoctorCommand(logger: logger, apiClient: apiClient))
    ..addCommand(LoginCommand(logger: logger, apiClient: apiClient));

  try {
    final exitCode = await runner.run(args) ?? ExitCode.success.code;
    exit(exitCode);
  } on UsageException catch (e) {
    logger.err(e.message);
    logger.info('');
    logger.info(e.usage);
    exit(ExitCode.usage.code);
  } catch (e) {
    logger.err('$e');
    exit(ExitCode.software.code);
  }
}
