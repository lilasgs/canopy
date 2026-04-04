import 'package:flutter/material.dart';

import '../services/canopy_service.dart' as svc;

/// A compact badge that shows the current server connection state.
class StatusBadge extends StatelessWidget {
  const StatusBadge({super.key, required this.state});

  final svc.CanopyConnectionState state;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final (Color color, String label, IconData icon) = switch (state) {
      svc.CanopyConnectionState.none => (
          theme.colorScheme.outline,
          'Disconnected',
          Icons.cloud_off_outlined,
        ),
      svc.CanopyConnectionState.waiting => (
          theme.colorScheme.tertiary,
          'Connecting',
          Icons.cloud_sync_outlined,
        ),
      svc.CanopyConnectionState.active => (
          theme.colorScheme.primary,
          'Connected',
          Icons.cloud_done_outlined,
        ),
      svc.CanopyConnectionState.done => (
          theme.colorScheme.error,
          'Error',
          Icons.cloud_off_outlined,
        ),
    };

    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
      decoration: BoxDecoration(
        color: color.withAlpha((0.12 * 255).round()),
        borderRadius: BorderRadius.circular(20),
        border: Border.all(color: color.withAlpha((0.3 * 255).round())),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(icon, size: 14, color: color),
          const SizedBox(width: 5),
          Text(
            label,
            style: theme.textTheme.labelSmall?.copyWith(
              color: color,
              fontWeight: FontWeight.w600,
            ),
          ),
        ],
      ),
    );
  }
}
