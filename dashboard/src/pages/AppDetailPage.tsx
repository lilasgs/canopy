import { useState } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { Key, Layers, Plus, Calendar, Hash, HardDrive, Trash2 } from 'lucide-react';
import { format, parseISO } from 'date-fns';
import DataTable, { type Column } from '../components/DataTable';
import Modal from '../components/Modal';
import Badge from '../components/Badge';
import CopyButton from '../components/CopyButton';
import FileUpload from '../components/FileUpload';
import { useApp, useDeleteApp } from '../hooks/useApps';
import { useReleases, useCreateRelease } from '../hooks/useReleases';
import type { Release } from '../api/types';


function formatSize(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export default function AppDetailPage() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const { data: app, isLoading, error } = useApp(id!);
  const { data: releases } = useReleases(id!);
  const createRelease = useCreateRelease(id!);

  const deleteAppMutation = useDeleteApp();
  const [showCreate, setShowCreate] = useState(false);
  const [showDelete, setShowDelete] = useState(false);
  const [version, setVersion] = useState('');
  const [platform, setPlatform] = useState('android');
  const [flutterVersion, setFlutterVersion] = useState('');
  const [file, setFile] = useState<File | null>(null);

  if (isLoading) {
    return <div className="flex items-center justify-center h-64 text-slate-400">Loading...</div>;
  }

  if (error || !app) {
    return (
      <div className="flex flex-col items-center justify-center h-64 gap-4">
        <p className="text-red-400">Failed to load app{error ? `: ${error.message}` : ''}</p>
        <button onClick={() => navigate('/')} className="text-blue-400 hover:underline">Back to apps</button>
      </div>
    );
  }

  const appData = app;
  const releasesData = releases ?? [];

  const columns: Column<Release>[] = [
    {
      key: 'version',
      header: 'Version',
      sortable: true,
      sortValue: (r) => r.version,
      render: (r) => <span className="font-mono font-medium text-white">{r.version}</span>,
    },
    {
      key: 'platform',
      header: 'Platform',
      render: (r) => (
        <Badge variant={r.platform === 'android' ? 'success' : 'info'}>
          {r.platform}
        </Badge>
      ),
    },
    {
      key: 'flutter',
      header: 'Flutter',
      render: (r) => <span className="font-mono text-xs text-slate-400">{r.flutterVersion ?? '--'}</span>,
    },
    {
      key: 'patches',
      header: 'Patches',
      sortable: true,
      sortValue: (r) => r.patchCount ?? 0,
      render: (r) => <span className="text-slate-300">{r.patchCount ?? 0}</span>,
    },
    {
      key: 'size',
      header: 'Size',
      render: (r) => <span className="text-slate-400">{formatSize(r.sizeBytes ?? r.size ?? 0)}</span>,
    },
    {
      key: 'created',
      header: 'Created',
      sortable: true,
      sortValue: (r) => r.createdAt,
      render: (r) => {
        try { return <span className="text-slate-400">{format(parseISO(r.createdAt), 'MMM d, yyyy')}</span>; }
        catch { return <span className="text-slate-400">{r.createdAt}</span>; }
      },
    },
  ];

  async function handleCreate() {
    if (!version.trim() || !file) return;
    try {
      await createRelease.mutateAsync({ version: version.trim(), platform, file, flutterVersion: flutterVersion || undefined });
      setShowCreate(false);
      setVersion('');
      setPlatform('android');
      setFlutterVersion('');
      setFile(null);
    } catch {
      // stay open
    }
  }

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="rounded-xl border border-slate-700/50 bg-slate-800/50 p-6">
        <div className="flex items-start justify-between">
          <div>
            <h1 className="text-2xl font-semibold text-white">{appData.name}</h1>
            <div className="mt-3 space-y-2">
              <div className="flex items-center gap-2">
                <Hash className="h-4 w-4 text-slate-500" />
                <code className="font-mono text-sm text-slate-400">{appData.id}</code>
                <CopyButton text={appData.id} />
              </div>
              <div className="flex items-center gap-2">
                <Key className="h-4 w-4 text-slate-500" />
                <code className="font-mono text-sm text-slate-400">
                  {appData.apiKey.slice(0, 12)}{'...'}
                </code>
                <CopyButton text={appData.apiKey} />
              </div>
              <div className="flex items-center gap-2">
                <Calendar className="h-4 w-4 text-slate-500" />
                <span className="text-sm text-slate-400">
                  Created {(() => { try { return format(parseISO(appData.createdAt), 'MMMM d, yyyy'); } catch { return appData.createdAt; } })()}
                </span>
              </div>
            </div>
          <button
            onClick={() => setShowDelete(true)}
            className="flex items-center gap-2 rounded-lg border border-red-500/30 px-4 py-2 text-sm font-medium text-red-400 transition-colors hover:bg-red-500/10"
          >
            <Trash2 className="h-4 w-4" />
            Delete App
          </button>
          </div>
        </div>
      </div>

      {/* Delete Confirmation Modal */}
      <Modal open={showDelete} onClose={() => setShowDelete(false)} title="Delete App" size="sm">
        <div className="space-y-4">
          <p className="text-slate-300">
            Are you sure you want to delete <strong className="text-white">{appData.name}</strong>?
          </p>
          <p className="text-sm text-red-400">
            This will permanently delete all releases, patches, rollouts, analytics data, and feature flags associated with this app. This action cannot be undone.
          </p>
          <div className="flex justify-end gap-3 pt-2">
            <button
              onClick={() => setShowDelete(false)}
              className="rounded-lg px-4 py-2 text-sm text-slate-400 hover:text-white transition-colors"
            >
              Cancel
            </button>
            <button
              onClick={async () => {
                await deleteAppMutation.mutateAsync(id!);
                navigate('/apps');
              }}
              className="rounded-lg bg-red-600 px-4 py-2 text-sm font-medium text-white hover:bg-red-500 transition-colors"
            >
              Delete permanently
            </button>
          </div>
        </div>
      </Modal>

      {/* Releases */}
      <div className="flex items-center justify-between">
        <h2 className="text-lg font-semibold text-white">Releases</h2>
        <button
          onClick={() => setShowCreate(true)}
          className="flex items-center gap-2 rounded-lg bg-canopy-600 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-canopy-700"
        >
          <Plus className="h-4 w-4" />
          Create Release
        </button>
      </div>

      <DataTable columns={columns} data={releasesData} onRowClick={(r) => navigate(`/releases/${r.id}`)} emptyMessage="No releases yet. Upload your first release to get started." />

      {/* Create Release Modal */}
      <Modal open={showCreate} onClose={() => setShowCreate(false)} title="Create Release" size="md">
        <div className="space-y-4">
          <div className="grid grid-cols-2 gap-4">
            <div>
              <label className="block text-sm font-medium text-slate-300 mb-1.5">Version</label>
              <input
                type="text"
                value={version}
                onChange={(e) => setVersion(e.target.value)}
                placeholder="1.0.0"
                className="w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2.5 text-sm text-white placeholder-slate-500 outline-none focus:border-canopy-600 focus:ring-1 focus:ring-canopy-600/50"
              />
            </div>
            <div>
              <label className="block text-sm font-medium text-slate-300 mb-1.5">Platform</label>
              <select
                value={platform}
                onChange={(e) => setPlatform(e.target.value)}
                className="w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2.5 text-sm text-white outline-none focus:border-canopy-600 focus:ring-1 focus:ring-canopy-600/50"
              >
                <option value="android">Android</option>
                <option value="ios">iOS</option>
                <option value="windows">Windows</option>
                <option value="macos">macOS</option>
                <option value="linux">Linux</option>
              </select>
            </div>
          </div>
          <div>
            <label className="block text-sm font-medium text-slate-300 mb-1.5">Flutter Version (optional)</label>
            <input
              type="text"
              value={flutterVersion}
              onChange={(e) => setFlutterVersion(e.target.value)}
              placeholder="3.27.0"
              className="w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2.5 text-sm text-white placeholder-slate-500 outline-none focus:border-canopy-600 focus:ring-1 focus:ring-canopy-600/50"
            />
          </div>
          <div>
            <label className="block text-sm font-medium text-slate-300 mb-1.5">Release Artifact</label>
            <FileUpload onFile={setFile} accept=".aab,.apk,.ipa,.zip" />
          </div>
          <div className="flex justify-end gap-3 pt-2">
            <button onClick={() => setShowCreate(false)} className="rounded-lg px-4 py-2 text-sm font-medium text-slate-400 hover:text-slate-200">
              Cancel
            </button>
            <button
              onClick={handleCreate}
              disabled={!version.trim() || !file || createRelease.isPending}
              className="rounded-lg bg-canopy-600 px-4 py-2 text-sm font-medium text-white hover:bg-canopy-700 disabled:opacity-50"
            >
              {createRelease.isPending ? 'Uploading...' : 'Create Release'}
            </button>
          </div>
        </div>
      </Modal>
    </div>
  );
}
