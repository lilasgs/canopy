import { useState } from 'react';
import { Plus, Flag, Trash2 } from 'lucide-react';
import { format, parseISO } from 'date-fns';
import DataTable, { type Column } from '../components/DataTable';
import Modal from '../components/Modal';
import Badge from '../components/Badge';
import { useFlags, useCreateFlag, useToggleFlag, useDeleteFlag } from '../hooks/useFlags';
import type { FeatureFlag } from '../api/types';

export default function FlagsPage() {
  const { data: flags } = useFlags();
  const createFlag = useCreateFlag();
  const toggleFlag = useToggleFlag();
  const deleteFlag = useDeleteFlag();

  const [showCreate, setShowCreate] = useState(false);
  const [key, setKey] = useState('');
  const [appId, setAppId] = useState('');
  const [criteriaJson, setCriteriaJson] = useState('{}');

  const data = flags ?? [];

  const columns: Column<FeatureFlag>[] = [
    {
      key: 'key',
      header: 'Key',
      sortable: true,
      sortValue: (r) => r.key,
      render: (r) => (
        <div className="flex items-center gap-3">
          <div className={`flex h-8 w-8 items-center justify-center rounded-lg ${r.enabled ? 'bg-canopy-600/15' : 'bg-slate-700/50'}`}>
            <Flag className={`h-4 w-4 ${r.enabled ? 'text-canopy-400' : 'text-slate-500'}`} />
          </div>
          <code className="font-mono text-sm font-medium text-white">{r.key}</code>
        </div>
      ),
    },
    {
      key: 'status',
      header: 'Status',
      render: (r) => (
        <Badge variant={r.enabled ? 'success' : 'neutral'}>
          {r.enabled ? 'Enabled' : 'Disabled'}
        </Badge>
      ),
    },
    {
      key: 'toggle',
      header: 'Toggle',
      render: (r) => (
        <button
          onClick={(e) => {
            e.stopPropagation();
            toggleFlag.mutate({ id: r.id, enabled: !r.enabled });
          }}
          className={`relative inline-flex h-5 w-9 items-center rounded-full transition-colors ${
            r.enabled ? 'bg-canopy-600' : 'bg-slate-600'
          }`}
        >
          <span
            className={`inline-block h-3.5 w-3.5 rounded-full bg-white transition-transform ${
              r.enabled ? 'translate-x-4.5' : 'translate-x-0.5'
            }`}
          />
        </button>
      ),
    },
    {
      key: 'criteria',
      header: 'Criteria',
      render: (r) =>
        r.criteria ? (
          <code className="font-mono text-xs text-slate-400 max-w-xs truncate block">
            {JSON.stringify(r.criteria)}
          </code>
        ) : (
          <span className="text-slate-500">None</span>
        ),
    },
    {
      key: 'appId',
      header: 'App',
      render: (r) => <code className="font-mono text-xs text-slate-400">{r.appId}</code>,
    },
    {
      key: 'created',
      header: 'Created',
      sortable: true,
      sortValue: (r) => r.createdAt,
      render: (r) => {
        try { return <span className="text-slate-400 text-xs">{format(parseISO(r.createdAt), 'MMM d, yyyy')}</span>; }
        catch { return <span className="text-slate-400">{r.createdAt}</span>; }
      },
    },
    {
      key: 'actions',
      header: '',
      className: 'w-12',
      render: (r) => (
        <button
          onClick={(e) => {
            e.stopPropagation();
            deleteFlag.mutate(r.id);
          }}
          className="rounded p-1.5 text-slate-500 transition-colors hover:bg-red-600/15 hover:text-red-400"
        >
          <Trash2 className="h-3.5 w-3.5" />
        </button>
      ),
    },
  ];

  async function handleCreate() {
    if (!key.trim() || !appId.trim()) return;
    let criteria: Record<string, unknown> | undefined;
    try {
      const parsed = JSON.parse(criteriaJson);
      if (Object.keys(parsed).length > 0) criteria = parsed;
    } catch {}
    try {
      await createFlag.mutateAsync({ appId: appId.trim(), key: key.trim(), criteria });
      setShowCreate(false);
      setKey('');
      setAppId('');
      setCriteriaJson('{}');
    } catch {}
  }

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-semibold text-white">Feature Flags</h1>
          <p className="mt-1 text-sm text-slate-400">Control feature rollouts with flags</p>
        </div>
        <button
          onClick={() => setShowCreate(true)}
          className="flex items-center gap-2 rounded-lg bg-canopy-600 px-4 py-2.5 text-sm font-medium text-white hover:bg-canopy-700"
        >
          <Plus className="h-4 w-4" />
          Create Flag
        </button>
      </div>

      <DataTable columns={columns} data={data} emptyMessage="No feature flags configured." />

      <Modal open={showCreate} onClose={() => setShowCreate(false)} title="Create Feature Flag" size="md">
        <div className="space-y-4">
          <div className="grid grid-cols-2 gap-4">
            <div>
              <label className="block text-sm font-medium text-slate-300 mb-1.5">Flag Key</label>
              <input
                type="text"
                value={key}
                onChange={(e) => setKey(e.target.value)}
                placeholder="my_feature"
                className="w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2.5 text-sm font-mono text-white placeholder-slate-500 outline-none focus:border-canopy-600 focus:ring-1 focus:ring-canopy-600/50"
              />
            </div>
            <div>
              <label className="block text-sm font-medium text-slate-300 mb-1.5">App ID</label>
              <input
                type="text"
                value={appId}
                onChange={(e) => setAppId(e.target.value)}
                placeholder="app_1"
                className="w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2.5 text-sm font-mono text-white placeholder-slate-500 outline-none focus:border-canopy-600 focus:ring-1 focus:ring-canopy-600/50"
              />
            </div>
          </div>
          <div>
            <label className="block text-sm font-medium text-slate-300 mb-1.5">Criteria (JSON)</label>
            <textarea
              value={criteriaJson}
              onChange={(e) => setCriteriaJson(e.target.value)}
              rows={4}
              className="w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-2.5 font-mono text-sm text-white placeholder-slate-500 outline-none focus:border-canopy-600 focus:ring-1 focus:ring-canopy-600/50"
            />
          </div>
          <div className="flex justify-end gap-3 pt-2">
            <button onClick={() => setShowCreate(false)} className="rounded-lg px-4 py-2 text-sm font-medium text-slate-400 hover:text-slate-200">
              Cancel
            </button>
            <button
              onClick={handleCreate}
              disabled={!key.trim() || !appId.trim() || createFlag.isPending}
              className="rounded-lg bg-canopy-600 px-4 py-2 text-sm font-medium text-white hover:bg-canopy-700 disabled:opacity-50"
            >
              {createFlag.isPending ? 'Creating...' : 'Create Flag'}
            </button>
          </div>
        </div>
      </Modal>
    </div>
  );
}
