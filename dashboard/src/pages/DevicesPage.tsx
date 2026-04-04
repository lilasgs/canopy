import { useState } from 'react';
import { Smartphone, Download } from 'lucide-react';
import { formatDistanceToNow, parseISO } from 'date-fns';
import DataTable from '../components/DataTable';
import type { Column } from '../components/DataTable';
import Badge from '../components/Badge';
import { useDevices } from '../hooks/useDevices';
import { getExportUrl } from '../api/client';

interface DeviceInfo {
  deviceId: string;
  platform: string;
  arch: string;
  osVersion: string;
  deviceModel: string;
  releaseVersion: string;
  patchNumber: number | null;
  lastSeen: string;
  appId: string;
}

const platformVariant: Record<string, 'success' | 'info' | 'warning' | 'danger' | 'neutral'> = {
  android: 'success',
  ios: 'info',
  macos: 'neutral',
  linux: 'warning',
  windows: 'danger',
};

const platforms = ['all', 'android', 'ios', 'macos', 'linux', 'windows'] as const;
const arches = ['all', 'arm64-v8a', 'armeabi-v7a', 'x86_64'] as const;

export default function DevicesPage() {
  const [page, setPage] = useState(1);
  const [perPage] = useState(25);
  const [platform, setPlatform] = useState<string>('all');
  const [arch, setArch] = useState<string>('all');

  const filters: Record<string, string> = {};
  if (platform !== 'all') filters.platform = platform;
  if (arch !== 'all') filters.arch = arch;

  const { data, isLoading } = useDevices(page, perPage, filters);

  const devices = data?.devices ?? [];
  const total = data?.total ?? 0;

  const start = (page - 1) * perPage + 1;
  const end = Math.min(page * perPage, total);
  const totalPages = Math.ceil(total / perPage);

  const columns: Column<DeviceInfo>[] = [
    {
      key: 'deviceId',
      header: 'Device ID',
      sortable: true,
      sortValue: (row) => row.deviceId,
      render: (row) => (
        <span className="font-mono text-xs text-slate-300" title={row.deviceId}>
          {row.deviceId.length > 12 ? `${row.deviceId.slice(0, 12)}...` : row.deviceId}
        </span>
      ),
    },
    {
      key: 'platform',
      header: 'Platform',
      sortable: true,
      sortValue: (row) => row.platform,
      render: (row) => (
        <Badge variant={platformVariant[row.platform] ?? 'neutral'}>
          {row.platform}
        </Badge>
      ),
    },
    {
      key: 'arch',
      header: 'Arch',
      sortable: true,
      sortValue: (row) => row.arch,
      render: (row) => <span className="text-slate-300">{row.arch}</span>,
    },
    {
      key: 'osVersion',
      header: 'OS Version',
      render: (row) => <span className="text-slate-300">{row.osVersion}</span>,
    },
    {
      key: 'model',
      header: 'Model',
      sortable: true,
      sortValue: (row) => row.deviceModel,
      render: (row) => <span className="text-slate-300">{row.deviceModel}</span>,
    },
    {
      key: 'release',
      header: 'Release',
      sortable: true,
      sortValue: (row) => row.releaseVersion,
      render: (row) => (
        <span className="font-mono text-xs text-slate-300">v{row.releaseVersion}</span>
      ),
    },
    {
      key: 'patch',
      header: 'Patch',
      sortable: true,
      sortValue: (row) => row.patchNumber ?? -1,
      render: (row) => (
        <span className="font-mono text-xs text-slate-400">
          {row.patchNumber != null ? `#${row.patchNumber}` : 'base'}
        </span>
      ),
    },
    {
      key: 'lastSeen',
      header: 'Last Seen',
      sortable: true,
      sortValue: (row) => row.lastSeen,
      render: (row) => (
        <span className="text-slate-400" title={row.lastSeen}>
          {formatDistanceToNow(parseISO(row.lastSeen), { addSuffix: true })}
        </span>
      ),
    },
  ];

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-canopy-600/15">
            <Smartphone className="h-5 w-5 text-canopy-400" />
          </div>
          <div>
            <h1 className="text-2xl font-semibold text-white">Devices</h1>
            <p className="text-sm text-slate-400">
              {total} device{total !== 1 ? 's' : ''} reporting
            </p>
          </div>
        </div>
        <a
          href={getExportUrl('devices')}
          className="inline-flex items-center gap-2 rounded-lg border border-slate-700 bg-slate-800 px-4 py-2 text-sm font-medium text-slate-300 transition-colors hover:bg-slate-700 hover:text-white"
        >
          <Download className="h-4 w-4" />
          Export CSV
        </a>
      </div>

      {/* Filter Bar */}
      <div className="flex items-center gap-4 rounded-xl border border-slate-700/50 bg-slate-800/50 px-4 py-3">
        <div className="flex items-center gap-2">
          <label className="text-sm font-medium text-slate-400">Platform</label>
          <select
            value={platform}
            onChange={(e) => {
              setPlatform(e.target.value);
              setPage(1);
            }}
            className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-sm text-slate-300 outline-none focus:border-canopy-500"
          >
            {platforms.map((p) => (
              <option key={p} value={p}>
                {p === 'all' ? 'All Platforms' : p}
              </option>
            ))}
          </select>
        </div>
        <div className="flex items-center gap-2">
          <label className="text-sm font-medium text-slate-400">Arch</label>
          <select
            value={arch}
            onChange={(e) => {
              setArch(e.target.value);
              setPage(1);
            }}
            className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-sm text-slate-300 outline-none focus:border-canopy-500"
          >
            {arches.map((a) => (
              <option key={a} value={a}>
                {a === 'all' ? 'All Architectures' : a}
              </option>
            ))}
          </select>
        </div>
      </div>

      {/* Table */}
      {isLoading ? (
        <div className="flex items-center justify-center py-12 text-slate-500">Loading devices...</div>
      ) : (
        <DataTable columns={columns} data={devices} emptyMessage="No devices found." />
      )}

      {/* Pagination */}
      {total > 0 && (
        <div className="flex items-center justify-between rounded-xl border border-slate-700/50 bg-slate-800/50 px-4 py-3">
          <span className="text-sm text-slate-400">
            Showing {start}-{end} of {total}
          </span>
          <div className="flex items-center gap-2">
            <button
              onClick={() => setPage((p) => Math.max(1, p - 1))}
              disabled={page <= 1}
              className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-sm font-medium text-slate-300 transition-colors hover:bg-slate-800 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
            >
              Previous
            </button>
            <span className="text-sm text-slate-500">
              Page {page} of {totalPages}
            </span>
            <button
              onClick={() => setPage((p) => Math.min(totalPages, p + 1))}
              disabled={page >= totalPages}
              className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-sm font-medium text-slate-300 transition-colors hover:bg-slate-800 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
            >
              Next
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
