/// Base class for all update lifecycle events emitted by [CanopyUpdater].
sealed class UpdateEvent {
  const UpdateEvent();
}

/// Emitted when the updater starts checking for a new patch.
class UpdateCheckingEvent extends UpdateEvent {
  const UpdateCheckingEvent();
}

/// Emitted when a newer patch is available on the server.
class UpdateAvailableEvent extends UpdateEvent {
  const UpdateAvailableEvent({
    required this.patchNumber,
    required this.sizeBytes,
  });

  /// The patch number that is available.
  final int patchNumber;

  /// The size of the patch artifact in bytes.
  final int sizeBytes;
}

/// Emitted periodically while a patch is being downloaded.
class UpdateDownloadingEvent extends UpdateEvent {
  const UpdateDownloadingEvent({required this.progress});

  /// Download progress from 0.0 to 1.0.
  final double progress;
}

/// Emitted after a patch has been successfully downloaded and staged.
/// The patch will be applied on the next app restart.
class UpdateAppliedEvent extends UpdateEvent {
  const UpdateAppliedEvent({required this.patchNumber});

  /// The patch number that was applied.
  final int patchNumber;
}

/// Emitted when the update process fails at any stage.
class UpdateFailedEvent extends UpdateEvent {
  const UpdateFailedEvent({required this.error});

  /// A human-readable description of the failure.
  final String error;
}

/// Emitted when the app is already running the latest patch.
class UpdateUpToDateEvent extends UpdateEvent {
  const UpdateUpToDateEvent();
}
