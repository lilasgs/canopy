import { useState } from 'react';
import { useParams } from 'react-router-dom';
import { Plus, Hash, Cpu, Layers, HardDrive, RotateCcw, Smartphone, CheckCircle, Save } from 'lucide-react';
import { format, parseISO } from 'date-fns';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import {
  AreaChart,
  Area,
  BarChart,
  Bar,
  PieChart,
  Pie,
  Cell,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ResponsiveContainer,
  Legend,
} from 'recharts';
import DataTable, { type Column } from '../components/DataTable';
import Modal from '../components/Modal';
import Badge from '../components/Badge';
import CopyButton from '../components/CopyButton';
import FileUpload from '../components/FileUpload';
import { useRelease } from '../hooks/useReleases';
import { usePatches, useCreatePatch, useTogglePatch } from '../hooks/usePatches';
import { rollbackRelease, updateReleaseNotes } from '../api/client';
import { useReleaseAnalytics } from '../hooks/useAnalytics';
import type { Patch } from '../api/types';

function formatSize(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

type Tab = 'patches' | 'insights' | 'notes';

export default function ReleaseDetailPage() {
  const { id } = useParams<{ id: string }>();
  const { data: release } = useRelease(id!);
  const { data: patches, refetch: refetchPatches } = usePatches(id!);
  const createPatch = useCreatePatch(id!);
  const togglePatch = useTogglePatch(id!);

  const [activeTab, setActiveTab] = useState<Tab>('patches');
  const [showCreate, setShowCreate] = useState(false);
  const [showRollback, setShowRollback] = useState(false);
  const [channel, setChannel] = useState('stable');
  const [file, setFile] = useState<File | null>(null);
  const [rollbackLoading, setRollbackLoading] = useState(false);

  if (!release) {
    return <div className="flex items-center justify-center h-64 text-slate-400">Loading...</div>;
  }

  const rel = release;
  const patchData = patches ?? [];
  const hasActivePatches = patchData.some((p) => p.active);

  const columns: Column<Patch>[] = [
    {
      key: 'number',
      header: '#',
      sortable: true,
      sortValue: (r) => r.number,
      className: 'w-16',
      render: (r) => <span className="font-mono font-medium text-white">#{r.number}</span>,
    },
    {
      key: 'channel',
      header: 'Channel',
      render: (r) => (
        <Badge variant={r.channel === 'stable' ? 'success' : r.channel === 'beta' ? 'warning' : 'info'}>
          {r.channel}
        </Badge>
      ),
    },
    {
      key: 'size',
      header: 'Size',
      render: (r) => <span className="font-mono text-xs text-slate-400">{formatSize(r.sizeBytes ?? r.size ?? 0)}</span>,
    },
    {
      key: 'active',
      header: 'Active',
      render: (r) => (
        <button
          onClick={(e) => {
            e.stopPropagation();
            togglePatch.mutate({ patchId: r.id, active: !r.active });
          }}
          className={`relative inline-flex h-5 w-9 items-center rounded-full transition-colors ${
            r.active ? 'bg-canopy-600' : 'bg-slate-600'
          }`}
        >
          <span
            className={`inline-block h-3.5 w-3.5 rounded-full bg-white transition-transform ${
              r.active ? 'translate-x-4.5' : 'translate-x-0.5'
            }`}
          />
        </button>
      ),
    },
    {
      key: 'created',
      header: 'Created',
      sortable: true,
      sortValue: (r) => r.createdAt,
      render: (r) => {
        try { return <span className="text-slate-400 text-xs">{format(parseISO(r.createdAt), 'MMM d, HH:mm')}</span>; }
        catch { return <span className="text-slate-400">{r.createdAt}</span>; }
      },
    },
  ];

  async function handleCreate() {
    if (!file) return;
    try {
      await createPatch.mutateAsync({ file, channel });
      setShowCreate(false);
      setChannel('stable');
      setFile(null);
    } catch {}
  }

  async function handleRollback() {
    setRollbackLoading(true);
    try {
      await rollbackRelease(rel.appId, rel.version, rel.platform);
      await refetchPatches();
      setShowRollback(false);
    } catch {
      // stay open on error
    } finally {
      setRollbackLoading(false);
    }
  }

  const tabs: { key: Tab; label: string }[] = [
    { key: 'patches', label: 'Patches' },
    { key: 'insights', label: 'Insights' },
    { key: 'notes', label: 'Notes' },
  ];

  return (
    <div className="space-y-6">
      {/* Release Info */}
      <div className="rounded-xl border border-slate-700/50 bg-slate-800/50 p-6">
        <div className="flex items-start justify-between">
          <div>
            <div className="flex items-center gap-3">
              <h1 className="text-2xl font-semibold text-white">v{rel.version}</h1>
              <Badge variant={rel.platform === 'android' ? 'success' : 'info'}>{rel.platform}</Badge>
            </div>
            <div className="mt-3 grid grid-cols-2 gap-x-8 gap-y-2">
              <div className="flex items-center gap-2">
                <Hash className="h-4 w-4 text-slate-500" />
                <code className="font-mono text-xs text-slate-400">{rel.artifactHash ?? rel.hash ?? ''}</code>
                <CopyButton text={rel.artifactHash ?? rel.hash ?? ''} />
              </div>
              <div className="flex items-center gap-2">
                <Cpu className="h-4 w-4 text-slate-500" />
                <span className="text-sm text-slate-400">Flutter {rel.flutterVersion ?? 'N/A'}</span>
              </div>
              <div className="flex items-center gap-2">
                <HardDrive className="h-4 w-4 text-slate-500" />
                <span className="text-sm text-slate-400">{formatSize((rel as any).sizeBytes ?? rel.size ?? 0)}</span>
              </div>
              <div className="flex items-center gap-2">
                <Layers className="h-4 w-4 text-slate-500" />
                <span className="text-sm text-slate-400">{patchData.length} patches</span>
              </div>
            </div>
          </div>

          {/* Rollback button */}
          {hasActivePatches && (
            <button
              onClick={() => setShowRollback(true)}
              className="flex items-center gap-2 rounded-lg border border-red-900/50 px-4 py-2 text-sm font-medium text-red-400 transition-colors hover:bg-red-900/20"
            >
              <RotateCcw className="h-4 w-4" />
              Rollback
            </button>
          )}
        </div>
      </div>

      {/* Tab Navigation */}
      <div className="border-b border-slate-700">
        <nav className="-mb-px flex gap-6">
          {tabs.map((tab) => (
            <button
              key={tab.key}
              onClick={() => setActiveTab(tab.key)}
              className={`border-b-2 pb-3 pt-1 text-sm font-medium transition-colors ${
                activeTab === tab.key
                  ? 'border-canopy-500 text-white'
                  : 'border-transparent text-slate-400 hover:text-slate-300'
              }`}
            >
              {tab.label}
            </button>
          ))}
        </nav>
      </div>

      {/* Tab Content */}
      {activeTab === 'patches' && (
        <PatchesTab
          patchData={patchData}
          columns={columns}
          onCreateClick={() => setShowCreate(true)}
        />
      )}

      {activeTab === 'insights' && (
        <InsightsTab releaseId={rel.id} />
      )}

      {activeTab === 'notes' && (
        <NotesTab releaseId={rel.id} initialNotes={rel.releaseNotes ?? ''} />
      )}

      {/* Rollback Confirmation Modal */}
      <Modal open={showRollback} onClose={() => setShowRollback(false)} title="Rollback Release" size="sm">
        <div className="space-y-4">
          <p className="text-sm text-slate-400">
            This will deactivate the latest active patch for <strong className="text-white">v{rel.version}</strong> ({rel.platform}).
            Devices will stop receiving this patch on their next check.
          </p>
          <div className="flex justify-end gap-3">
            <button
              onClick={() => setShowRollback(false)}
              className="rounded-lg px-4 py-2 text-sm font-medium text-slate-400 hover:text-slate-200"
            >
              Cancel
            </button>
            <button
              onClick={handleRollback}
              disabled={rollbackLoading}
              className="rounded-lg bg-red-600 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-red-700 disabled:opacity-50"
            >
              {rollbackLoading ? 'Rolling back...' : 'Confirm Rollback'}
            </button>
          </div>
        </div>
      </Modal>

      {/* Create Patch Modal */}
      <Modal open={showCreate} onClose={() => setShowCreate(false)} title="Create Patch" size="md">
        <div className="space-y-4">
          <div>
            <label className="block text-sm font-medium text-slate-300 mb-1.5">Channel</label>
            <select
              value={channel}
              onChange={(e) => setChannel(e.target.value)}
              className="w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2.5 text-sm text-white outline-none focus:border-canopy-600 focus:ring-1 focus:ring-canopy-600/50"
            >
              <option value="stable">Stable</option>
              <option value="beta">Beta</option>
              <option value="staging">Staging</option>
            </select>
          </div>
          <div>
            <label className="block text-sm font-medium text-slate-300 mb-1.5">Patch Artifact</label>
            <FileUpload onFile={setFile} accept=".patch,.zip,.diff,.so" />
          </div>
          <div className="flex justify-end gap-3 pt-2">
            <button onClick={() => setShowCreate(false)} className="rounded-lg px-4 py-2 text-sm font-medium text-slate-400 hover:text-slate-200">
              Cancel
            </button>
            <button
              onClick={handleCreate}
              disabled={!file || createPatch.isPending}
              className="rounded-lg bg-canopy-600 px-4 py-2 text-sm font-medium text-white hover:bg-canopy-700 disabled:opacity-50"
            >
              {createPatch.isPending ? 'Uploading...' : 'Create Patch'}
            </button>
          </div>
        </div>
      </Modal>
    </div>
  );
}

/* ------------------------------------------------------------------ */
/*  Patches Tab                                                        */
/* ------------------------------------------------------------------ */

function PatchesTab({
  patchData,
  columns,
  onCreateClick,
}: {
  patchData: Patch[];
  columns: Column<Patch>[];
  onCreateClick: () => void;
}) {
  return (
    <>
      <div className="flex items-center justify-between">
        <h2 className="text-lg font-semibold text-white">Patches</h2>
        <button
          onClick={onCreateClick}
          className="flex items-center gap-2 rounded-lg bg-canopy-600 px-4 py-2 text-sm font-medium text-white hover:bg-canopy-700"
        >
          <Plus className="h-4 w-4" />
          Create Patch
        </button>
      </div>

      <DataTable
        columns={columns}
        data={patchData}
        emptyMessage="No patches yet."
      />
    </>
  );
}

/* ------------------------------------------------------------------ */
/*  Insights Tab                                                       */
/* ------------------------------------------------------------------ */

const ARCH_COLORS = ['#3b82f6', '#8b5cf6', '#f59e0b', '#06b6d4', '#ec4899', '#10b981'];

function InsightsTab({ releaseId }: { releaseId: string }) {
  const { data: analytics, isLoading } = useReleaseAnalytics(releaseId);

  if (isLoading) {
    return <div className="flex items-center justify-center h-48 text-slate-400">Loading analytics...</div>;
  }

  if (!analytics) {
    return (
      <div className="flex flex-col items-center justify-center h-48 text-slate-400 gap-2">
        <Layers className="h-8 w-8 text-slate-600" />
        <p>No analytics data yet</p>
      </div>
    );
  }

  const successRate = analytics.patchSuccessRate;
  const totalAttempts = successRate.applied + successRate.failed;
  const successPct = totalAttempts > 0 ? Math.round((successRate.applied / totalAttempts) * 100) : 0;

  const timelineData = (analytics.adoptionTimeline ?? []).map((entry) => ({
    date: (() => {
      try { return format(parseISO(entry.date), 'MMM d'); }
      catch { return entry.date; }
    })(),
    devices: entry.devices,
  }));

  const patchData = (analytics.devicesPerPatch ?? []).map((p) => ({
    name: p.patch === 0 ? 'Base' : `Patch #${p.patch}`,
    devices: p.devices,
  }));

  return (
    <div className="space-y-6">
      {/* Stat Cards */}
      <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
        {/* Active Devices */}
        <div className="rounded-xl border border-slate-700/50 bg-slate-800/50 p-5">
          <div className="flex items-center gap-3 mb-2">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-canopy-600/20">
              <Smartphone className="h-5 w-5 text-canopy-400" />
            </div>
            <span className="text-sm font-medium text-slate-400">Active Devices</span>
          </div>
          <p className="text-3xl font-semibold text-white">{analytics.totalDevices.toLocaleString()}</p>
        </div>

        {/* Patch Success Rate */}
        <div className="rounded-xl border border-slate-700/50 bg-slate-800/50 p-5">
          <div className="flex items-center gap-3 mb-2">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-emerald-600/20">
              <CheckCircle className="h-5 w-5 text-emerald-400" />
            </div>
            <span className="text-sm font-medium text-slate-400">Patch Success Rate</span>
          </div>
          <p className="text-3xl font-semibold text-white">{successPct}%</p>
          <div className="mt-3">
            <div className="h-2 w-full rounded-full bg-slate-700">
              <div
                className="h-2 rounded-full bg-emerald-500 transition-all"
                style={{ width: `${successPct}%` }}
              />
            </div>
            <div className="mt-1.5 flex justify-between text-xs text-slate-500">
              <span>{successRate.applied.toLocaleString()} applied</span>
              <span>{successRate.failed.toLocaleString()} failed</span>
            </div>
          </div>
        </div>

        {/* Total Updates */}
        <div className="rounded-xl border border-slate-700/50 bg-slate-800/50 p-5">
          <div className="flex items-center gap-3 mb-2">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-blue-600/20">
              <Layers className="h-5 w-5 text-blue-400" />
            </div>
            <span className="text-sm font-medium text-slate-400">Total Updates</span>
          </div>
          <p className="text-3xl font-semibold text-white">{totalAttempts.toLocaleString()}</p>
        </div>
      </div>

      {/* Devices per Patch + Devices by Arch */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        {/* Devices per Patch */}
        <div className="rounded-xl border border-slate-700/50 bg-slate-800/30 p-5">
          <h3 className="text-sm font-medium text-slate-400 mb-4">Devices per Patch (last 7 days)</h3>
          {patchData.length > 0 ? (
            <ResponsiveContainer width="100%" height={220}>
              <BarChart data={patchData} margin={{ top: 4, right: 4, bottom: 0, left: -12 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#334155" />
                <XAxis dataKey="name" tick={{ fill: '#94a3b8', fontSize: 12 }} tickLine={false} axisLine={false} />
                <YAxis tick={{ fill: '#94a3b8', fontSize: 12 }} tickLine={false} axisLine={false} />
                <Tooltip
                  contentStyle={{ backgroundColor: '#1e293b', border: '1px solid #334155', borderRadius: '0.5rem', color: '#f1f5f9', fontSize: '0.75rem' }}
                />
                <Bar dataKey="devices" fill="#22c55e" radius={[4, 4, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          ) : (
            <div className="flex items-center justify-center h-48 text-slate-500 text-sm">No patch data</div>
          )}
        </div>

        {/* Devices by Architecture */}
        <div className="rounded-xl border border-slate-700/50 bg-slate-800/30 p-5">
          <h3 className="text-sm font-medium text-slate-400 mb-4">Devices by Architecture</h3>
          {(analytics.devicesByArch ?? []).length > 0 ? (
            <ResponsiveContainer width="100%" height={220}>
              <PieChart>
                <Pie
                  data={analytics.devicesByArch}
                  dataKey="count"
                  nameKey="arch"
                  cx="50%"
                  cy="50%"
                  outerRadius={80}
                  label={({ name, percent }) => `${name} ${(percent * 100).toFixed(0)}%`}
                >
                  {analytics.devicesByArch.map((_: unknown, i: number) => (
                    <Cell key={i} fill={ARCH_COLORS[i % ARCH_COLORS.length]} />
                  ))}
                </Pie>
                <Tooltip
                  contentStyle={{ backgroundColor: '#1e293b', border: '1px solid #334155', borderRadius: '0.5rem', color: '#f1f5f9', fontSize: '0.75rem' }}
                />
              </PieChart>
            </ResponsiveContainer>
          ) : (
            <div className="flex items-center justify-center h-48 text-slate-500 text-sm">No arch data</div>
          )}
        </div>
      </div>

      {/* Adoption Timeline */}
      <div className="rounded-xl border border-slate-700/50 bg-slate-800/30 p-5">
        <h3 className="text-sm font-medium text-slate-400 mb-4">Adoption Timeline (30 days)</h3>
        {timelineData.length > 0 ? (
          <ResponsiveContainer width="100%" height={260}>
            <AreaChart data={timelineData} margin={{ top: 4, right: 4, bottom: 0, left: -12 }}>
              <defs>
                <linearGradient id="relDevicesFill" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="#22c55e" stopOpacity={0.3} />
                  <stop offset="100%" stopColor="#22c55e" stopOpacity={0} />
                </linearGradient>
              </defs>
              <CartesianGrid strokeDasharray="3 3" stroke="#334155" />
              <XAxis dataKey="date" tick={{ fill: '#94a3b8', fontSize: 12 }} tickLine={false} axisLine={false} />
              <YAxis tick={{ fill: '#94a3b8', fontSize: 12 }} tickLine={false} axisLine={false} />
              <Tooltip
                contentStyle={{ backgroundColor: '#1e293b', border: '1px solid #334155', borderRadius: '0.5rem', color: '#f1f5f9', fontSize: '0.75rem' }}
              />
              <Area type="monotone" dataKey="devices" stroke="#22c55e" strokeWidth={2} fill="url(#relDevicesFill)" />
            </AreaChart>
          </ResponsiveContainer>
        ) : (
          <div className="flex items-center justify-center h-48 text-slate-500 text-sm">No timeline data</div>
        )}
      </div>

      {/* Recent Activity */}
      {(analytics.recentActivity ?? []).length > 0 && (
        <div className="rounded-xl border border-slate-700/50 bg-slate-800/30 p-5">
          <h3 className="text-sm font-medium text-slate-400 mb-4">Recent Activity</h3>
          <div className="space-y-2">
            {analytics.recentActivity.slice(0, 15).map((evt, i) => (
              <div key={i} className="flex items-center justify-between py-1.5 border-b border-slate-700/30 last:border-0">
                <div className="flex items-center gap-3">
                  <Badge variant={
                    evt.eventType === 'update_applied' || evt.eventType === 'boot_success' ? 'success' :
                    evt.eventType === 'update_failed' || evt.eventType === 'patch_rollback' ? 'danger' : 'info'
                  }>
                    {evt.eventType.replace(/_/g, ' ')}
                  </Badge>
                  <span className="text-xs text-slate-400 font-mono">{evt.deviceId.slice(0, 12)}...</span>
                  {evt.patchNumber != null && (
                    <span className="text-xs text-slate-500">patch #{evt.patchNumber}</span>
                  )}
                </div>
                <time className="text-xs text-slate-500">
                  {(() => {
                    try { return format(parseISO(evt.timestamp), 'MMM d, HH:mm'); }
                    catch { return evt.timestamp; }
                  })()}
                </time>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

/* ------------------------------------------------------------------ */
/*  Notes Tab                                                          */
/* ------------------------------------------------------------------ */

function NotesTab({ releaseId, initialNotes }: { releaseId: string; initialNotes: string }) {
  const queryClient = useQueryClient();
  const [notes, setNotes] = useState(initialNotes);
  const [feedback, setFeedback] = useState<{ type: 'success' | 'error'; message: string } | null>(null);

  const mutation = useMutation({
    mutationFn: (text: string) => updateReleaseNotes(releaseId, text),
    onSuccess: () => {
      setFeedback({ type: 'success', message: 'Release notes saved.' });
      queryClient.invalidateQueries({ queryKey: ['release', releaseId] });
      setTimeout(() => setFeedback(null), 3000);
    },
    onError: (err: Error) => {
      setFeedback({ type: 'error', message: err.message || 'Failed to save notes.' });
    },
  });

  function handleSave() {
    setFeedback(null);
    mutation.mutate(notes);
  }

  return (
    <div className="space-y-4">
      <h2 className="text-lg font-semibold text-white">Release Notes</h2>
      <textarea
        value={notes}
        onChange={(e) => setNotes(e.target.value)}
        rows={10}
        placeholder="Write release notes for this version..."
        className="w-full rounded-lg border border-slate-700 bg-slate-900 px-4 py-3 text-sm text-white placeholder-slate-500 outline-none focus:border-canopy-600 focus:ring-1 focus:ring-canopy-600/50 resize-y"
      />
      <div className="flex items-center gap-4">
        <button
          onClick={handleSave}
          disabled={mutation.isPending}
          className="flex items-center gap-2 rounded-lg bg-canopy-600 px-4 py-2 text-sm font-medium text-white hover:bg-canopy-700 disabled:opacity-50"
        >
          <Save className="h-4 w-4" />
          {mutation.isPending ? 'Saving...' : 'Save'}
        </button>
        {feedback && (
          <span
            className={`text-sm ${
              feedback.type === 'success' ? 'text-emerald-400' : 'text-red-400'
            }`}
          >
            {feedback.message}
          </span>
        )}
      </div>
    </div>
  );
}
