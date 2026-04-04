import 'package:flutter/material.dart';

import '../services/canopy_service.dart';

/// The visual state of the update card.
enum UpdateCardState {
  idle,
  checking,
  available,
  downloading,
  applied,
  error,
}

/// A card that reflects the current state of the Canopy update flow.
///
/// Each state has its own icon, colour and call-to-action.
class UpdateCard extends StatelessWidget {
  const UpdateCard({
    super.key,
    required this.state,
    this.patchNumber,
    this.patchSizeBytes,
    this.downloadProgress = 0,
    this.errorMessage,
    this.onCheck,
    this.onInstall,
    this.onRetry,
  });

  final UpdateCardState state;
  final int? patchNumber;
  final int? patchSizeBytes;
  final double downloadProgress;
  final String? errorMessage;
  final VoidCallback? onCheck;
  final VoidCallback? onInstall;
  final VoidCallback? onRetry;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return Card(
      elevation: 0,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(16),
        side: BorderSide(color: _borderColor(theme)),
      ),
      color: _backgroundColor(theme),
      child: Padding(
        padding: const EdgeInsets.all(20),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                _buildIcon(theme),
                const SizedBox(width: 14),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        _title,
                        style: theme.textTheme.titleMedium?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        _subtitle,
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: theme.colorScheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
            if (state == UpdateCardState.downloading) ...[
              const SizedBox(height: 16),
              ClipRRect(
                borderRadius: BorderRadius.circular(6),
                child: LinearProgressIndicator(
                  value: downloadProgress,
                  minHeight: 8,
                  backgroundColor:
                      theme.colorScheme.primary.withValues(alpha: 0.12),
                ),
              ),
              const SizedBox(height: 6),
              Text(
                '${(downloadProgress * 100).toStringAsFixed(0)}% downloaded',
                style: theme.textTheme.bodySmall?.copyWith(
                  color: theme.colorScheme.primary,
                  fontWeight: FontWeight.w500,
                ),
              ),
            ],
            if (_hasAction) ...[
              const SizedBox(height: 16),
              _buildAction(theme),
            ],
          ],
        ),
      ),
    );
  }

  // ---------- visual config by state ----------

  Widget _buildIcon(ThemeData theme) {
    final (IconData icon, Color color) = switch (state) {
      UpdateCardState.idle => (
          Icons.check_circle_outline_rounded,
          Colors.green,
        ),
      UpdateCardState.checking => (
          Icons.sync_rounded,
          theme.colorScheme.tertiary,
        ),
      UpdateCardState.available => (
          Icons.download_rounded,
          theme.colorScheme.primary,
        ),
      UpdateCardState.downloading => (
          Icons.downloading_rounded,
          theme.colorScheme.primary,
        ),
      UpdateCardState.applied => (
          Icons.restart_alt_rounded,
          Colors.orange,
        ),
      UpdateCardState.error => (
          Icons.error_outline_rounded,
          theme.colorScheme.error,
        ),
    };

    return Container(
      width: 44,
      height: 44,
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.12),
        borderRadius: BorderRadius.circular(12),
      ),
      child: state == UpdateCardState.checking
          ? Padding(
              padding: const EdgeInsets.all(10),
              child: CircularProgressIndicator(
                strokeWidth: 2.5,
                color: color,
              ),
            )
          : Icon(icon, color: color, size: 24),
    );
  }

  String get _title => switch (state) {
        UpdateCardState.idle => 'Up to Date',
        UpdateCardState.checking => 'Checking...',
        UpdateCardState.available => 'Update Available',
        UpdateCardState.downloading => 'Downloading',
        UpdateCardState.applied => 'Restart Required',
        UpdateCardState.error => 'Update Error',
      };

  String get _subtitle => switch (state) {
        UpdateCardState.idle => 'Your app is running the latest version.',
        UpdateCardState.checking => 'Looking for new patches on the server...',
        UpdateCardState.available => _availableSubtitle,
        UpdateCardState.downloading => 'Patch $patchNumber is being downloaded.',
        UpdateCardState.applied =>
          'Patch $patchNumber is staged. Restart the app to apply.',
        UpdateCardState.error => errorMessage ?? 'An unknown error occurred.',
      };

  String get _availableSubtitle {
    final buf = StringBuffer('Patch $patchNumber is ready');
    if (patchSizeBytes != null) {
      buf.write(' (${CanopyService.instance.formatBytes(patchSizeBytes!)})');
    }
    buf.write('.');
    return buf.toString();
  }

  Color _borderColor(ThemeData theme) => switch (state) {
        UpdateCardState.idle =>
          Colors.green.withValues(alpha: 0.3),
        UpdateCardState.checking =>
          theme.colorScheme.tertiary.withValues(alpha: 0.3),
        UpdateCardState.available =>
          theme.colorScheme.primary.withValues(alpha: 0.3),
        UpdateCardState.downloading =>
          theme.colorScheme.primary.withValues(alpha: 0.3),
        UpdateCardState.applied =>
          Colors.orange.withValues(alpha: 0.3),
        UpdateCardState.error =>
          theme.colorScheme.error.withValues(alpha: 0.3),
      };

  Color _backgroundColor(ThemeData theme) => switch (state) {
        UpdateCardState.idle =>
          Colors.green.withValues(alpha: 0.04),
        UpdateCardState.checking =>
          theme.colorScheme.tertiary.withValues(alpha: 0.04),
        UpdateCardState.available =>
          theme.colorScheme.primary.withValues(alpha: 0.04),
        UpdateCardState.downloading =>
          theme.colorScheme.primary.withValues(alpha: 0.04),
        UpdateCardState.applied =>
          Colors.orange.withValues(alpha: 0.04),
        UpdateCardState.error =>
          theme.colorScheme.error.withValues(alpha: 0.04),
      };

  bool get _hasAction => switch (state) {
        UpdateCardState.available ||
        UpdateCardState.error =>
          true,
        _ => false,
      };

  Widget _buildAction(ThemeData theme) {
    return switch (state) {
      UpdateCardState.available => SizedBox(
          width: double.infinity,
          child: FilledButton.icon(
            onPressed: onInstall,
            icon: const Icon(Icons.download_rounded, size: 18),
            label: const Text('Install Update'),
          ),
        ),
      UpdateCardState.error => SizedBox(
          width: double.infinity,
          child: FilledButton.tonalIcon(
            onPressed: onRetry,
            icon: const Icon(Icons.refresh_rounded, size: 18),
            label: const Text('Retry'),
          ),
        ),
      _ => const SizedBox.shrink(),
    };
  }
}
