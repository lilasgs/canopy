class Patch {
  final String id;
  final String releaseId;
  final int number;
  final String hash;
  final String signature;
  final int size;
  final bool active;
  final int downloads;
  final int installations;
  final DateTime createdAt;

  const Patch({
    required this.id,
    required this.releaseId,
    required this.number,
    required this.hash,
    required this.signature,
    required this.size,
    required this.active,
    this.downloads = 0,
    this.installations = 0,
    required this.createdAt,
  });

  factory Patch.fromJson(Map<String, dynamic> json) {
    return Patch(
      id: json['id'] as String,
      releaseId: json['release_id'] as String,
      number: json['number'] as int,
      hash: (json['artifact_hash'] ?? json['hash'] ?? '') as String,
      signature: (json['signature'] ?? '') as String,
      size: (json['size_bytes'] ?? json['size'] ?? 0) as int,
      active: json['active'] as bool,
      downloads: (json['downloads'] as int?) ?? 0,
      installations: (json['installations'] as int?) ?? 0,
      createdAt: DateTime.parse(json['created_at'] as String),
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'release_id': releaseId,
        'number': number,
        'hash': hash,
        'signature': signature,
        'size': size,
        'active': active,
        'downloads': downloads,
        'installations': installations,
        'created_at': createdAt.toIso8601String(),
      };

  double get adoptionRate =>
      downloads > 0 ? (installations / downloads) * 100 : 0;

  @override
  String toString() =>
      'Patch(id: $id, number: $number, active: $active)';
}
