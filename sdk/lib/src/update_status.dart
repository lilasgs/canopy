/// Status returned after checking for updates.
enum UpdateStatus {
  /// The app is running the latest available patch.
  upToDate,

  /// A newer patch is available for download.
  updateAvailable,

  /// An error occurred while checking for updates.
  error,
}
