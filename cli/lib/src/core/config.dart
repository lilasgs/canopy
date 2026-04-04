import 'dart:convert';
import 'dart:io';

import 'package:path/path.dart' as p;
import 'package:yaml/yaml.dart';

/// Represents the canopy.yaml project configuration.
class CanopyConfig {
  final String appId;
  final String appName;
  final String serverUrl;
  final String publicKey;

  const CanopyConfig({
    required this.appId,
    required this.appName,
    required this.serverUrl,
    required this.publicKey,
  });

  /// Loads canopy.yaml from [projectDir] (defaults to cwd).
  static CanopyConfig load([String? projectDir]) {
    final dir = projectDir ?? Directory.current.path;
    final file = File(p.join(dir, 'canopy.yaml'));
    if (!file.existsSync()) {
      throw CanopyConfigException(
        'canopy.yaml not found in $dir.\n'
        'Run "canopy init" to create one.',
      );
    }
    final content = file.readAsStringSync();
    final yaml = loadYaml(content) as YamlMap;

    final appId = yaml['app_id'] as String?;
    final appName = yaml['app_name'] as String?;
    final serverUrl = yaml['server_url'] as String?;
    final publicKey = yaml['public_key'] as String?;

    if (appId == null || appName == null || serverUrl == null) {
      throw CanopyConfigException(
        'canopy.yaml is missing required fields (app_id, app_name, server_url).',
      );
    }

    return CanopyConfig(
      appId: appId,
      appName: appName,
      serverUrl: serverUrl,
      publicKey: publicKey ?? '',
    );
  }

  /// Writes this config to canopy.yaml in [projectDir].
  void save([String? projectDir]) {
    final dir = projectDir ?? Directory.current.path;
    final file = File(p.join(dir, 'canopy.yaml'));
    final content = '''
app_id: "$appId"
app_name: "$appName"
server_url: "$serverUrl"
public_key: "$publicKey"
''';
    file.writeAsStringSync(content);
  }

  /// Checks if canopy.yaml exists in [projectDir].
  static bool exists([String? projectDir]) {
    final dir = projectDir ?? Directory.current.path;
    return File(p.join(dir, 'canopy.yaml')).existsSync();
  }
}

/// Stored credentials from ~/.canopy/credentials.json.
class CanopyCredentials {
  final String token;
  final String? email;
  final String? serverUrl;

  const CanopyCredentials({
    required this.token,
    this.email,
    this.serverUrl,
  });

  static String get credentialsPath {
    final home = Platform.environment['HOME'] ??
        Platform.environment['USERPROFILE'] ??
        '.';
    return p.join(home, '.canopy', 'credentials.json');
  }

  static CanopyCredentials? load() {
    final file = File(credentialsPath);
    if (!file.existsSync()) return null;
    final json = jsonDecode(file.readAsStringSync()) as Map<String, dynamic>;
    // Support both new 'token' field and legacy 'api_key'
    final token = (json['token'] ?? json['api_key']) as String?;
    if (token == null || token.isEmpty) return null;
    return CanopyCredentials(
      token: token,
      email: json['email'] as String?,
      serverUrl: json['server_url'] as String?,
    );
  }

  void save() {
    final file = File(credentialsPath);
    file.parent.createSync(recursive: true);
    file.writeAsStringSync(
      const JsonEncoder.withIndent('  ').convert({
        'token': token,
        if (email != null) 'email': email,
        if (serverUrl != null) 'server_url': serverUrl,
      }),
    );
  }

  static bool exists() => File(credentialsPath).existsSync();
}

/// Returns the path to the private key file for [appId].
String privateKeyPath(String appId) {
  final home = Platform.environment['HOME'] ??
      Platform.environment['USERPROFILE'] ??
      '.';
  return p.join(home, '.canopy', 'keys', '$appId.pem');
}

class CanopyConfigException implements Exception {
  final String message;
  const CanopyConfigException(this.message);

  @override
  String toString() => message;
}
