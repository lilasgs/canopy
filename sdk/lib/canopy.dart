/// Open-source code push for Flutter.
///
/// Push updates to your apps instantly with Canopy.
///
/// ```dart
/// import 'package:canopy/canopy.dart';
///
/// void main() async {
///   WidgetsFlutterBinding.ensureInitialized();
///   await CanopyUpdater.instance.initFromAsset();
///   CanopyUpdater.instance.reportBootSuccess();
///   runApp(const MyApp());
/// }
/// ```
library canopy;

export 'src/canopy_config.dart' show CanopyConfig, CanopyPlatform;
export 'src/canopy_updater.dart' show CanopyUpdater;
export 'src/update_event.dart';
export 'src/update_status.dart' show UpdateStatus;
