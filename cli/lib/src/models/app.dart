class App {
  final String id;
  final String name;
  final String apiKey;
  final DateTime createdAt;

  const App({
    required this.id,
    required this.name,
    required this.apiKey,
    required this.createdAt,
  });

  factory App.fromJson(Map<String, dynamic> json) {
    return App(
      id: json['id'] as String,
      name: json['name'] as String,
      apiKey: json['api_key'] as String,
      createdAt: DateTime.parse(json['created_at'] as String),
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'name': name,
        'api_key': apiKey,
        'created_at': createdAt.toIso8601String(),
      };

  @override
  String toString() => 'App(id: $id, name: $name)';
}
