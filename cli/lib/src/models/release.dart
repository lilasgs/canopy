import 'patch.dart';

class Release {
  final String id;
  final String appId;
  final String version;
  final String platform;
  final String hash;
  final int size;
  final DateTime createdAt;
  final List<Patch> patches;

  const Release({
    required this.id,
    required this.appId,
    required this.version,
    required this.platform,
    required this.hash,
    required this.size,
    required this.createdAt,
    this.patches = const [],
  });

  factory Release.fromJson(Map<String, dynamic> json) {
    return Release(
      id: json['id'] as String,
      appId: json['app_id'] as String,
      version: json['version'] as String,
      platform: json['platform'] as String,
      hash: (json['artifact_hash'] ?? json['hash'] ?? '') as String,
      size: (json['size_bytes'] ?? json['size'] ?? 0) as int,
      createdAt: DateTime.parse(json['created_at'] as String),
      patches: (json['patches'] as List<dynamic>?)
              ?.map((p) => Patch.fromJson(p as Map<String, dynamic>))
              .toList() ??
          [],
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'app_id': appId,
        'version': version,
        'platform': platform,
        'hash': hash,
        'size': size,
        'created_at': createdAt.toIso8601String(),
        'patches': patches.map((p) => p.toJson()).toList(),
      };

  @override
  String toString() =>
      'Release(id: $id, version: $version, platform: $platform)';
}
