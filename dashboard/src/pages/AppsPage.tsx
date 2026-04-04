import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { Plus, Box } from 'lucide-react';
import { format, parseISO } from 'date-fns';
import DataTable, { type Column } from '../components/DataTable';
import Modal from '../components/Modal';
import Badge from '../components/Badge';
import { useApps, useCreateApp } from '../hooks/useApps';
import type { App } from '../api/types';

export default function AppsPage() {
  const navigate = useNavigate();
  const { data: apps, isLoading } = useApps();
  const createApp = useCreateApp();
  const [showCreate, setShowCreate] = useState(false);
  const [name, setName] = useState('');

  const data = apps ?? [];

  const columns: Column<App>[] = [
    {
      key: 'name',
      header: 'Name',
      sortable: true,
      sortValue: (r) => r.name,
      render: (r) => (
        <div className="flex items-center gap-3">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-canopy-600/15">
            <Box className="h-4 w-4 text-canopy-400" />
          </div>
          <span className="font-medium text-white">{r.name}</span>
        </div>
      ),
    },
    {
      key: 'id',
      header: 'ID',
      render: (r) => <code className="font-mono text-xs text-slate-400">{r.id}</code>,
    },
    {
      key: 'latest',
      header: 'Latest Release',
      render: (r) =>
        r.latestRelease ? (
          <Badge variant="info">{r.latestRelease}</Badge>
        ) : (
          <span className="text-slate-500">--</span>
        ),
    },
    {
      key: 'releases',
      header: 'Releases',
      sortable: true,
      sortValue: (r) => r.releaseCount ?? 0,
      render: (r) => <span className="text-slate-300">{r.releaseCount ?? 0}</span>,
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
    if (!name.trim()) return;
    try {
      const app = await createApp.mutateAsync({ name: name.trim() });
      setShowCreate(false);
      setName('');
      navigate(`/apps/${app.id}`);
    } catch {
      // Modal stays open on error
    }
  }

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-semibold text-white">Apps</h1>
          <p className="mt-1 text-sm text-slate-400">Manage your Canopy applications</p>
        </div>
        <button
          onClick={() => setShowCreate(true)}
          className="flex items-center gap-2 rounded-lg bg-canopy-600 px-4 py-2.5 text-sm font-medium text-white transition-colors hover:bg-canopy-700"
        >
          <Plus className="h-4 w-4" />
          Create App
        </button>
      </div>

      <DataTable columns={columns} data={data} onRowClick={(app) => navigate(`/apps/${app.id}`)} emptyMessage="No apps yet. Create your first app to get started." />

      <Modal open={showCreate} onClose={() => setShowCreate(false)} title="Create App" size="sm">
        <div className="space-y-4">
          <div>
            <label className="block text-sm font-medium text-slate-300 mb-1.5">App Name</label>
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="My Flutter App"
              autoFocus
              onKeyDown={(e) => e.key === 'Enter' && handleCreate()}
              className="w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2.5 text-sm text-white placeholder-slate-500 outline-none transition-colors focus:border-canopy-600 focus:ring-1 focus:ring-canopy-600/50"
            />
          </div>
          <div className="flex justify-end gap-3">
            <button
              onClick={() => setShowCreate(false)}
              className="rounded-lg px-4 py-2 text-sm font-medium text-slate-400 transition-colors hover:text-slate-200"
            >
              Cancel
            </button>
            <button
              onClick={handleCreate}
              disabled={!name.trim() || createApp.isPending}
              className="rounded-lg bg-canopy-600 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-canopy-700 disabled:opacity-50"
            >
              {createApp.isPending ? 'Creating...' : 'Create'}
            </button>
          </div>
        </div>
      </Modal>
    </div>
  );
}
