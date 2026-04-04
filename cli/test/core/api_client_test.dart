import 'dart:convert';

import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:mason_logger/mason_logger.dart';
import 'package:test/test.dart';

import 'package:canopy_cli/src/core/api_client.dart';

void main() {
  late Logger logger;

  setUp(() {
    logger = Logger(level: Level.quiet);
  });

  group('ping', () {
    test('returns true when server responds 200', () async {
      final mockClient = MockClient((request) async {
        expect(request.url.path, '/api/v1/health');
        return http.Response('ok', 200);
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);
      client.configure(serverUrl: 'http://localhost:8080', token: 'tok');

      expect(await client.ping(), isTrue);
    });

    test('returns false when server responds 500', () async {
      final mockClient = MockClient((request) async {
        return http.Response('error', 500);
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);
      client.configure(serverUrl: 'http://localhost:8080', token: 'tok');

      expect(await client.ping(), isFalse);
    });

    test('returns false on network error', () async {
      final mockClient = MockClient((request) async {
        throw Exception('Connection refused');
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);
      client.configure(serverUrl: 'http://localhost:8080', token: 'tok');

      expect(await client.ping(), isFalse);
    });
  });

  group('login', () {
    test('sends correct body and parses response', () async {
      final mockClient = MockClient((request) async {
        expect(request.url.path, '/auth/login');
        expect(request.method, 'POST');
        final body = jsonDecode(request.body) as Map<String, dynamic>;
        expect(body['email'], 'test@example.com');
        expect(body['password'], 'secret123');
        return http.Response(
          jsonEncode({'token': 'abc123', 'email': 'test@example.com'}),
          200,
        );
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);

      final result = await client.login(
        serverUrl: 'http://localhost:8080',
        email: 'test@example.com',
        password: 'secret123',
      );

      expect(result['token'], 'abc123');
      expect(result['email'], 'test@example.com');
    });

    test('throws CanopyApiException on 401', () async {
      final mockClient = MockClient((request) async {
        return http.Response(
          jsonEncode({'error': 'Invalid credentials'}),
          401,
        );
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);

      expect(
        () => client.login(
          serverUrl: 'http://localhost:8080',
          email: 'test@example.com',
          password: 'wrong',
        ),
        throwsA(isA<CanopyApiException>()),
      );
    });
  });

  group('register', () {
    test('sends correct body and parses response', () async {
      final mockClient = MockClient((request) async {
        expect(request.url.path, '/auth/register');
        expect(request.method, 'POST');
        return http.Response(
          jsonEncode({'token': 'new-token', 'email': 'new@test.com'}),
          200,
        );
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);

      final result = await client.register(
        serverUrl: 'http://localhost:8080',
        email: 'new@test.com',
        password: 'password1',
      );

      expect(result['token'], 'new-token');
    });
  });

  group('createApp', () {
    test('sends POST with name and parses app response', () async {
      final mockClient = MockClient((request) async {
        expect(request.url.path, '/api/v1/apps');
        expect(request.method, 'POST');
        expect(request.headers['Authorization'], 'Bearer my-token');
        final body = jsonDecode(request.body) as Map<String, dynamic>;
        expect(body['name'], 'My App');
        return http.Response(
          jsonEncode({
            'id': 'app-123',
            'name': 'My App',
            'api_key': 'cnpy_abc',
            'created_at': '2025-01-01T00:00:00Z',
          }),
          200,
        );
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);
      client.configure(serverUrl: 'http://localhost:8080', token: 'my-token');

      final app = await client.createApp(name: 'My App');

      expect(app.id, 'app-123');
      expect(app.name, 'My App');
      expect(app.apiKey, 'cnpy_abc');
    });

    test('throws on server error', () async {
      final mockClient = MockClient((request) async {
        return http.Response(
          jsonEncode({'error': 'Internal server error'}),
          500,
        );
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);
      client.configure(serverUrl: 'http://localhost:8080', token: 'my-token');

      expect(
        () => client.createApp(name: 'fail'),
        throwsA(
          isA<CanopyApiException>().having(
            (e) => e.statusCode,
            'statusCode',
            500,
          ),
        ),
      );
    });
  });

  group('getReleases', () {
    test('fetches and parses release list', () async {
      final mockClient = MockClient((request) async {
        expect(request.url.path, '/api/v1/releases/app-1');
        expect(request.method, 'GET');
        return http.Response(
          jsonEncode([
            {
              'id': 'rel-1',
              'app_id': 'app-1',
              'version': '1.0.0',
              'platform': 'android',
              'size': 1024,
              'created_at': '2025-01-01T00:00:00Z',
            },
          ]),
          200,
        );
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);
      client.configure(serverUrl: 'http://localhost:8080', token: 'tok');

      final releases = await client.getReleases(appId: 'app-1');

      expect(releases, hasLength(1));
      expect(releases.first.version, '1.0.0');
      expect(releases.first.platform, 'android');
    });
  });

  group('rollback', () {
    test('sends POST to correct endpoint', () async {
      final mockClient = MockClient((request) async {
        expect(
          request.url.path,
          '/api/v1/releases/app-1/1.0.0/android/rollback',
        );
        expect(request.method, 'POST');
        return http.Response('{}', 200);
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);
      client.configure(serverUrl: 'http://localhost:8080', token: 'tok');

      await client.rollback(
        appId: 'app-1',
        version: '1.0.0',
        platform: 'android',
      );
    });
  });

  group('configure', () {
    test('strips trailing slash from server URL', () async {
      final mockClient = MockClient((request) async {
        expect(request.url.toString(), startsWith('http://example.com/'));
        return http.Response('ok', 200);
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);
      client.configure(
        serverUrl: 'http://example.com/',
        token: 'tok',
      );

      await client.ping();
    });
  });

  group('error handling', () {
    test('CanopyApiException includes error from JSON body', () async {
      final mockClient = MockClient((request) async {
        return http.Response(
          jsonEncode({'error': 'App not found'}),
          404,
        );
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);
      client.configure(serverUrl: 'http://localhost:8080', token: 'tok');

      try {
        await client.createApp(name: 'test');
        fail('Should have thrown');
      } on CanopyApiException catch (e) {
        expect(e.statusCode, 404);
        expect(e.message, contains('App not found'));
      }
    });

    test('CanopyApiException handles non-JSON response', () async {
      final mockClient = MockClient((request) async {
        return http.Response('Bad Gateway', 502);
      });
      final client = CanopyApiClient(logger: logger, client: mockClient);
      client.configure(serverUrl: 'http://localhost:8080', token: 'tok');

      try {
        await client.createApp(name: 'test');
        fail('Should have thrown');
      } on CanopyApiException catch (e) {
        expect(e.statusCode, 502);
      }
    });

    test('CanopyApiException toString includes status code', () {
      const e = CanopyApiException(statusCode: 403, message: 'Forbidden');
      expect(e.toString(), contains('403'));
      expect(e.toString(), contains('Forbidden'));
    });
  });
}
