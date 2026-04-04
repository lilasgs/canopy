import 'dart:io';
import 'dart:typed_data';

import 'package:path_provider/path_provider.dart';

/// Manages downloaded patch artifacts on local storage.
///
/// Patches are stored under `<appDocDir>/canopy_patches/` with a directory per
/// patch number containing the artifact and metadata.
class PatchStorage {
  PatchStorage._();

  static PatchStorage? _instance;

  /// Returns the singleton instance.
  static PatchStorage get instance => _instance ??= PatchStorage._();

  Directory? _patchRoot;

  /// Resolves the root directory used for patch storage.
  Future<Directory> get _root async {
    if (_patchRoot != null) return _patchRoot!;
    final appDir = await getApplicationDocumentsDirectory();
    _patchRoot = Directory('${appDir.path}/canopy_patches');
    if (!_patchRoot!.existsSync()) {
      await _patchRoot!.create(recursive: true);
    }
    return _patchRoot!;
  }

  /// Directory for a specific patch number.
  Future<Directory> _patchDir(int patchNumber) async {
    final root = await _root;
    return Directory('${root.path}/patch_$patchNumber');
  }

  /// Saves [data] as the artifact for [patchNumber].
  ///
  /// Any existing artifact for this patch number is overwritten.
  Future<File> save(int patchNumber, Uint8List data) async {
    final dir = await _patchDir(patchNumber);
    if (!dir.existsSync()) {
      await dir.create(recursive: true);
    }
    final file = File('${dir.path}/patch.bin');
    return file.writeAsBytes(data, flush: true);
  }

  /// Loads the artifact for [patchNumber], or `null` if it doesn't exist.
  Future<Uint8List?> load(int patchNumber) async {
    final dir = await _patchDir(patchNumber);
    final file = File('${dir.path}/patch.bin');
    if (!file.existsSync()) return null;
    return file.readAsBytes();
  }

  /// Deletes the stored artifact for [patchNumber].
  Future<void> delete(int patchNumber) async {
    final dir = await _patchDir(patchNumber);
    if (dir.existsSync()) {
      await dir.delete(recursive: true);
    }
  }

  /// Returns a sorted list of all patch numbers currently stored on disk.
  Future<List<int>> listPatches() async {
    final root = await _root;
    if (!root.existsSync()) return [];

    final entries = root.listSync().whereType<Directory>();
    final patches = <int>[];
    for (final entry in entries) {
      final name = entry.path.split('/').last;
      if (name.startsWith('patch_')) {
        final number = int.tryParse(name.substring(6));
        if (number != null) patches.add(number);
      }
    }
    patches.sort();
    return patches;
  }

  /// Removes all stored patches except [keepPatch] (if provided).
  Future<void> cleanup({int? keepPatch}) async {
    final patches = await listPatches();
    for (final p in patches) {
      if (p != keepPatch) {
        await delete(p);
      }
    }
  }
}
