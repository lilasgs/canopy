import 'package:flutter/material.dart';
import 'package:intl/intl.dart';

import '../services/canopy_service.dart';
import '../widgets/status_badge.dart';
import '../widgets/update_card.dart';
import 'settings_screen.dart';

class HomeScreen extends StatefulWidget {
  const HomeScreen({super.key});

  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> {
  final _service = CanopyService.instance;

  @override
  void initState() {
    super.initState();
    _service.addListener(_onServiceChanged);
  }

  @override
  void dispose() {
    _service.removeListener(_onServiceChanged);
    super.dispose();
  }

  void _onServiceChanged() {
    if (mounted) setState(() {});
  }

  Future<void> _checkForUpdate() async {
    await _service.checkForUpdate();
  }

  Future<void> _installUpdate() async {
    await _service.downloadAndApply();
  }

  // ---------- build ----------

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return Scaffold(
      appBar: AppBar(
        title: Row(
          children: [
            Icon(
              Icons.eco_rounded,
              color: theme.colorScheme.primary,
              size: 26,
            ),
            const SizedBox(width: 10),
            const Text('Canopy'),
          ],
        ),
        actions: [
          StatusBadge(state: _service.connectionState),
          const SizedBox(width: 8),
          IconButton(
            icon: const Icon(Icons.settings_outlined),
            tooltip: 'Settings',
            onPressed: () => Navigator.of(context).push(
              MaterialPageRoute<void>(
                builder: (_) => const SettingsScreen(),
              ),
            ),
          ),
          const SizedBox(width: 4),
        ],
      ),
      body: RefreshIndicator(
        onRefresh: _checkForUpdate,
        child: ListView(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
          children: [
            // ---- Status card ----
            _SectionTitle(title: 'App Status'),
            const SizedBox(height: 8),
            _InfoCard(
              children: [
                _InfoRow(
                  icon: Icons.tag_rounded,
                  label: 'Version',
                  value: _service.appVersion,
                ),
                _InfoRow(
                  icon: Icons.layers_rounded,
                  label: 'Patch',
                  value: _service.currentPatch?.toString() ?? 'None (original)',
                ),
                _InfoRow(
                  icon: Icons.alt_route_rounded,
                  label: 'Channel',
                  value: _service.currentChannel,
                ),
                _InfoRow(
                  icon: Icons.schedule_rounded,
                  label: 'Last check',
                  value: _formatLastCheck(),
                ),
              ],
            ),

            const SizedBox(height: 20),

            // ---- Server card ----
            _SectionTitle(title: 'Server'),
            const SizedBox(height: 8),
            _InfoCard(
              children: [
                _InfoRow(
                  icon: Icons.dns_outlined,
                  label: 'URL',
                  value: _service.serverUrl,
                ),
                _InfoRow(
                  icon: Icons.fingerprint_rounded,
                  label: 'App ID',
                  value: _service.appId,
                ),
              ],
            ),

            const SizedBox(height: 20),

            // ---- Update card ----
            _SectionTitle(title: 'Updates'),
            const SizedBox(height: 8),
            UpdateCard(
              state: _resolveCardState(),
              patchNumber: _service.availablePatch ??
                  _service.appliedPatchNumber,
              patchSizeBytes: _service.availablePatchSize,
              downloadProgress: _service.downloadProgress,
              errorMessage: _service.lastError,
              onInstall: _installUpdate,
              onRetry: _checkForUpdate,
            ),
            const SizedBox(height: 12),
            SizedBox(
              width: double.infinity,
              child: FilledButton.tonalIcon(
                onPressed:
                    _service.isChecking || _service.isDownloading
                        ? null
                        : _checkForUpdate,
                icon: const Icon(Icons.refresh_rounded),
                label: const Text('Check for Updates'),
              ),
            ),

            const SizedBox(height: 24),

            // ---- Event log ----
            _SectionTitle(title: 'Event Log'),
            const SizedBox(height: 8),
            if (_service.log.isEmpty)
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 24),
                child: Center(
                  child: Text(
                    'No events yet',
                    style: theme.textTheme.bodyMedium?.copyWith(
                      color: theme.colorScheme.onSurfaceVariant,
                    ),
                  ),
                ),
              )
            else
              ..._service.log.map((entry) => _LogTile(entry: entry)),

            const SizedBox(height: 32),
          ],
        ),
      ),
    );
  }

  UpdateCardState _resolveCardState() {
    if (_service.isChecking) return UpdateCardState.checking;
    if (_service.isDownloading) return UpdateCardState.downloading;
    if (_service.updateApplied) return UpdateCardState.applied;
    if (_service.lastError != null) return UpdateCardState.error;
    if (_service.availablePatch != null) return UpdateCardState.available;
    return UpdateCardState.idle;
  }

  String _formatLastCheck() {
    final t = _service.lastCheckTime;
    if (t == null) return 'Never';
    return DateFormat.yMMMd().add_Hm().format(t);
  }
}

// ---------------------------------------------------------------------------
// Private helper widgets
// ---------------------------------------------------------------------------

class _SectionTitle extends StatelessWidget {
  const _SectionTitle({required this.title});
  final String title;

  @override
  Widget build(BuildContext context) {
    return Text(
      title,
      style: Theme.of(context).textTheme.titleSmall?.copyWith(
            fontWeight: FontWeight.w700,
            letterSpacing: 0.5,
          ),
    );
  }
}

class _InfoCard extends StatelessWidget {
  const _InfoCard({required this.children});
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    return Card(
      elevation: 0,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(16),
        side: BorderSide(
          color: Theme.of(context).colorScheme.outlineVariant,
        ),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
        child: Column(children: children),
      ),
    );
  }
}

class _InfoRow extends StatelessWidget {
  const _InfoRow({
    required this.icon,
    required this.label,
    required this.value,
  });
  final IconData icon;
  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: Row(
        children: [
          Icon(icon, size: 18, color: theme.colorScheme.onSurfaceVariant),
          const SizedBox(width: 10),
          Text(
            label,
            style: theme.textTheme.bodyMedium?.copyWith(
              color: theme.colorScheme.onSurfaceVariant,
            ),
          ),
          const Spacer(),
          Flexible(
            child: Text(
              value,
              style: theme.textTheme.bodyMedium?.copyWith(
                fontWeight: FontWeight.w600,
              ),
              overflow: TextOverflow.ellipsis,
              textAlign: TextAlign.end,
            ),
          ),
        ],
      ),
    );
  }
}

class _LogTile extends StatelessWidget {
  const _LogTile({required this.entry});
  final CanopyLogEntry entry;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final time = DateFormat.Hms().format(entry.timestamp);

    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 3),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            width: 64,
            child: Text(
              time,
              style: theme.textTheme.labelSmall?.copyWith(
                color: theme.colorScheme.outline,
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
          ),
          const SizedBox(width: 8),
          if (entry.isError)
            Icon(Icons.error_outline, size: 14, color: theme.colorScheme.error),
          if (entry.isError) const SizedBox(width: 4),
          Expanded(
            child: Text(
              entry.message,
              style: theme.textTheme.bodySmall?.copyWith(
                color: entry.isError
                    ? theme.colorScheme.error
                    : theme.colorScheme.onSurface,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
