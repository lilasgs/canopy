import 'package:shared_preferences/shared_preferences.dart';

/// Tracks consecutive boot attempts to detect bad patches.
///
/// On every [init] call the boot counter is incremented. When
/// [reportBootSuccess] is called the counter resets to zero. If the counter
/// reaches [maxFailedBoots] the current patch is considered bad and should
/// be rolled back.
class BootTracker {
  BootTracker._();

  static BootTracker? _instance;

  /// Returns the singleton instance.
  static BootTracker get instance => _instance ??= BootTracker._();

  /// Resets the singleton instance. Used in tests to ensure a clean state.
  static void resetInstance() {
    _instance = null;
  }

  static const _bootCountKey = 'canopy_boot_count';
  static const _activePatchKey = 'canopy_active_patch';

  /// Number of consecutive failed boots before a patch is considered bad.
  static const int maxFailedBoots = 3;

  SharedPreferences? _prefs;

  Future<SharedPreferences> get _preferences async {
    return _prefs ??= await SharedPreferences.getInstance();
  }

  /// Increments the boot counter and returns `true` if the current patch
  /// should be considered bad (counter exceeded [maxFailedBoots]).
  Future<bool> recordBoot() async {
    final prefs = await _preferences;
    final count = (prefs.getInt(_bootCountKey) ?? 0) + 1;
    await prefs.setInt(_bootCountKey, count);
    return count > maxFailedBoots;
  }

  /// Resets the boot counter to zero. Call this once the app has started
  /// successfully and is in a known-good state.
  Future<void> reportBootSuccess() async {
    final prefs = await _preferences;
    await prefs.setInt(_bootCountKey, 0);
  }

  /// Returns the current boot count.
  Future<int> get bootCount async {
    final prefs = await _preferences;
    return prefs.getInt(_bootCountKey) ?? 0;
  }

  /// Stores the patch number that is currently active.
  Future<void> setActivePatch(int? patchNumber) async {
    final prefs = await _preferences;
    if (patchNumber == null) {
      await prefs.remove(_activePatchKey);
    } else {
      await prefs.setInt(_activePatchKey, patchNumber);
    }
  }

  /// Returns the currently active patch number, or `null` for the original
  /// release (no patches applied).
  Future<int?> getActivePatch() async {
    final prefs = await _preferences;
    return prefs.getInt(_activePatchKey);
  }

  /// Marks the current patch as bad and clears it, effectively rolling back
  /// to the original release bundle.
  Future<void> markPatchBad() async {
    final prefs = await _preferences;
    await prefs.remove(_activePatchKey);
    await prefs.setInt(_bootCountKey, 0);
  }
}
