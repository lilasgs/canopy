import 'dart:io' show Platform;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/widgets.dart';

import '../platform/ios_updater.dart';

/// A widget that marks a section of the app as updateable via code push.
///
/// On **Android/Web/Desktop**, this widget is transparent — it always renders
/// the [fallback] widget. Code push on these platforms replaces the entire
/// app binary, so every widget is automatically updated.
///
/// On **iOS**, this widget checks if a dart_eval patch has been downloaded
/// that contains an override for this [id]. If so, it renders the
/// interpreted widget from the patch. Otherwise, it renders the [fallback].
///
/// ```dart
/// CanopyPatch(
///   id: 'home_screen',
///   fallback: HomeScreen(),
/// )
/// ```
///
/// The patch .evc file should export a function matching the [id]:
///
/// ```dart
/// // In the patch Dart source compiled to .evc
/// @RuntimeOverride('#home_screen')
/// Widget homeScreenOverride() {
///   return Scaffold(
///     body: Center(child: Text('Updated Home Screen!')),
///   );
/// }
/// ```
class CanopyPatch extends StatelessWidget {
  const CanopyPatch({
    super.key,
    required this.id,
    required this.fallback,
    this.loading,
  });

  /// Unique identifier for this patchable zone.
  /// Must match the `@RuntimeOverride('#id')` annotation in the patch code.
  final String id;

  /// The default widget to render when no patch is available.
  /// This is the AOT-compiled widget that ships with the app.
  final Widget fallback;

  /// Optional widget to show while the patch is loading.
  /// Defaults to showing the [fallback] immediately.
  final Widget? loading;

  @override
  Widget build(BuildContext context) {
    // On non-iOS platforms, always return the fallback.
    // Code push on Android/Web/Desktop replaces the entire binary,
    // so all widgets are already updated.
    if (kIsWeb || !Platform.isIOS) {
      return fallback;
    }

    // On iOS, check if the dart_eval runtime has an override for this id.
    final iosUpdater = getIosUpdaterInstance();
    if (iosUpdater == null || !iosUpdater.hasPatchRuntime) {
      return fallback;
    }

    // Try to load the override widget from the patch bytecode.
    final overrideWidget = iosUpdater.loadPatchWidget(
      'package:canopy_patch/overrides.dart',
      'override_$id.',
    );

    return overrideWidget ?? fallback;
  }
}
