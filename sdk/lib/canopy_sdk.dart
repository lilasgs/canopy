/// Open-source code push for Flutter.
///
/// Push updates to your apps instantly with Canopy.
///
/// ## Getting started
///
/// ```dart
/// import 'package:canopy/canopy_sdk.dart';
///
/// void main() async {
///   WidgetsFlutterBinding.ensureInitialized();
///
///   await CanopyUpdater.instance.init(
///     serverUrl: 'https://canopy.example.com',
///     appId: 'com.example.myapp',
///   );
///
///   CanopyUpdater.instance.reportBootSuccess();
///   runApp(const MyApp());
/// }
/// ```
library canopy_sdk;

export 'src/canopy_config.dart' show CanopyConfig, CanopyPlatform;
export 'src/canopy_updater.dart' show CanopyUpdater;
export 'src/update_event.dart';
export 'src/update_status.dart' show UpdateStatus;
