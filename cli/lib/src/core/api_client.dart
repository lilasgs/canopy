import 'dart:convert';
import 'dart:io';

import 'package:http/http.dart' as http;
import 'package:http_parser/http_parser.dart';
import 'package:mason_logger/mason_logger.dart';
import 'package:path/path.dart' as p;

import '../models/app.dart';
import '../models/patch.dart';
import '../models/release.dart';
import 'config.dart';

/// HTTP client for the Canopy server API.
class CanopyApiClient {
  final Logger logger;
  final http.Client _client;
  String? _baseUrl;
  String? _token;

  CanopyApiClient({
    required this.logger,
    http.Client? client,
  }) : _client = client ?? http.Client();

  /// Configures the client with server URL and auth token.
  void configure({required String serverUrl, required String token}) {
    _baseUrl = serverUrl.endsWith('/') ? serverUrl.substring(0, serverUrl.length - 1) : serverUrl;
    _token = token;
  }

  /// Auto-configures from canopy.yaml and credentials.
  void configureFromProject() {
    final config = CanopyConfig.load();
    final creds = CanopyCredentials.load();
    _baseUrl = config.serverUrl;
    _token = creds?.token;
  }

  Map<String, String> get _headers => {
        'Content-Type': 'application/json',
        if (_token != null) 'Authorization': 'Bearer $_token',
      };

  Map<String, String> get _authOnly => {
        if (_token != null) 'Authorization': 'Bearer $_token',
      };

  Uri _uri(String path) => Uri.parse('$_baseUrl$path');

  // --- Auth ---

  /// POST /auth/login
  Future<Map<String, dynamic>> login({
    required String serverUrl,
    required String email,
    required String password,
  }) async {
    final url = serverUrl.endsWith('/') ? serverUrl.substring(0, serverUrl.length - 1) : serverUrl;
    final response = await _client.post(
      Uri.parse('$url/auth/login'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode({'email': email, 'password': password}),
    );
    _checkResponse(response, 'Login failed');
    return jsonDecode(response.body) as Map<String, dynamic>;
  }

  /// POST /auth/register
  Future<Map<String, dynamic>> register({
    required String serverUrl,
    required String email,
    required String password,
  }) async {
    final url = serverUrl.endsWith('/') ? serverUrl.substring(0, serverUrl.length - 1) : serverUrl;
    final response = await _client.post(
      Uri.parse('$url/auth/register'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode({'email': email, 'password': password}),
    );
    _checkResponse(response, 'Registration failed');
    return jsonDecode(response.body) as Map<String, dynamic>;
  }

  // --- Apps ---

  /// POST /api/v1/apps
  Future<App> createApp({required String name}) async {
    final response = await _client.post(
      _uri('/api/v1/apps'),
      headers: _headers,
      body: jsonEncode({'name': name}),
    );
    _checkResponse(response, 'Failed to create app');
    final json = jsonDecode(response.body) as Map<String, dynamic>;
    return App.fromJson(json);
  }

  // --- Releases ---

  /// POST /api/v1/releases (multipart)
  Future<Release> createRelease({
    required String appId,
    required String version,
    required String platform,
    required String hash,
    required File artifact,
    String? flutterVersion,
  }) async {
    final request = http.MultipartRequest('POST', _uri('/api/v1/releases'));
    request.headers.addAll(_authOnly);
    final metadata = jsonEncode({
      'app_id': appId,
      'version': version,
      'platform': platform,
      if (flutterVersion != null) 'flutter_version': flutterVersion,
    });
    request.fields['metadata'] = metadata;

    final stream = http.ByteStream(artifact.openRead());
    final length = await artifact.length();
    request.files.add(
      http.MultipartFile(
        'artifact',
        stream,
        length,
        filename: p.basename(artifact.path),
        contentType: MediaType('application', 'octet-stream'),
      ),
    );

    final streamedResponse = await _client.send(request);
    final response = await http.Response.fromStream(streamedResponse);
    _checkResponse(response, 'Failed to create release');
    final json = jsonDecode(response.body) as Map<String, dynamic>;
    return Release.fromJson(json);
  }

  /// POST /api/v1/patches (multipart)
  Future<Patch> createPatch({
    required String appId,
    required String releaseId,
    required String platform,
    required String hash,
    required String signature,
    required File patchFile,
    String channel = 'stable',
  }) async {
    final request = http.MultipartRequest('POST', _uri('/api/v1/patches'));
    request.headers.addAll(_authOnly);
    final metadata = jsonEncode({
      'release_id': releaseId,
      'channel': channel,
      'signature': signature,
    });
    request.fields['metadata'] = metadata;

    final stream = http.ByteStream(patchFile.openRead());
    final length = await patchFile.length();
    request.files.add(
      http.MultipartFile(
        'artifact',
        stream,
        length,
        filename: p.basename(patchFile.path),
        contentType: MediaType('application', 'octet-stream'),
      ),
    );

    final streamedResponse = await _client.send(request);
    final response = await http.Response.fromStream(streamedResponse);
    _checkResponse(response, 'Failed to create patch');
    final json = jsonDecode(response.body) as Map<String, dynamic>;
    return Patch.fromJson(json);
  }

  /// GET /api/v1/releases/{appId}
  Future<List<Release>> getReleases({required String appId}) async {
    final response = await _client.get(
      _uri('/api/v1/releases/$appId'),
      headers: _headers,
    );
    _checkResponse(response, 'Failed to fetch releases');
    final data = jsonDecode(response.body) as List<dynamic>;
    return data
        .map((r) => Release.fromJson(r as Map<String, dynamic>))
        .toList();
  }

  /// GET /api/v1/releases/{appId}/{version}/{platform}/artifact
  Future<File> downloadReleaseArtifact({
    required String appId,
    required String version,
    required String platform,
    required String outputPath,
  }) async {
    final response = await _client.get(
      _uri('/api/v1/releases/$appId/$version/$platform/artifact'),
      headers: _authOnly,
    );
    _checkResponse(response, 'Failed to download release artifact');
    final file = File(outputPath);
    await file.parent.create(recursive: true);
    await file.writeAsBytes(response.bodyBytes);
    return file;
  }

  /// POST /api/v1/releases/{appId}/{version}/{platform}/rollback
  Future<void> rollback({
    required String appId,
    required String version,
    required String platform,
  }) async {
    final response = await _client.post(
      _uri('/api/v1/releases/$appId/$version/$platform/rollback'),
      headers: _headers,
    );
    _checkResponse(response, 'Failed to rollback');
  }

  /// Pings the server to check connectivity.
  Future<bool> ping() async {
    try {
      final response = await _client
          .get(_uri('/api/v1/health'))
          .timeout(const Duration(seconds: 5));
      return response.statusCode == 200;
    } catch (_) {
      return false;
    }
  }

  void _checkResponse(http.Response response, String context) {
    if (response.statusCode >= 200 && response.statusCode < 300) return;

    String message = context;
    try {
      final body = jsonDecode(response.body) as Map<String, dynamic>;
      if (body.containsKey('error')) {
        message = '$context: ${body['error']}';
      }
    } catch (_) {
      // Body is not JSON
    }
    throw CanopyApiException(
      statusCode: response.statusCode,
      message: message,
    );
  }

  void close() => _client.close();
}

class CanopyApiException implements Exception {
  final int statusCode;
  final String message;

  const CanopyApiException({
    required this.statusCode,
    required this.message,
  });

  @override
  String toString() => 'CanopyApiException($statusCode): $message';
}
