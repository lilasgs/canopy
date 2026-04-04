import {
  Box,
  Layers,
  Package,
  Smartphone,
  Activity,
  CheckCircle,
  AlertTriangle,
  XCircle,
  Eye,
  ArrowDownCircle,
  Download,
  RotateCcw,
  Server,
  HardDrive,
} from 'lucide-react';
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
  Label,
} from 'recharts';
import StatsCard from '../components/StatsCard';
import Badge from '../components/Badge';
import { useAnalytics } from '../hooks/useAnalytics';
import { formatDistanceToNow, parseISO } from 'date-fns';

const emptyAnalytics = {
  totalApps: 0,
  totalReleases: 0,
  totalPatches: 0,
  totalDevices: 0,
  devicesByArch: [] as { arch: string; count: number }[],
  devicesByRelease: [] as { version: string; count: number }[],
  adoptionTimeline: [] as { date: string; patches: Record<string, number>; devices: number }[],
  recentActivity: [] as {
    id: string;
    type: string;
    description: string;
    deviceId?: string;
    platform?: string;
    releaseVersion?: string;
    patchNumber?: number;
    arch?: string;
    deviceModel?: string;
    timestamp: string;
  }[],
  patchSuccessRate: { applied: 0, failed: 0 },
  healthStatus: {
    server: 'healthy' as const,
    storage: 'healthy' as const,
    uptime: 0,
    version: '0.1.0',
  },
};

const activityIcons: Record<string, React.ReactNode> = {
  app_open: <Eye className="h-4 w-4 text-blue-400" />,
  boot_success: <CheckCircle className="h-4 w-4 text-canopy-400" />,
  update_applied: <ArrowDownCircle className="h-4 w-4 text-canopy-400" />,
  update_failed: <XCircle className="h-4 w-4 text-red-400" />,
  patch_downloaded: <Download className="h-4 w-4 text-amber-400" />,
  patch_rollback: <RotateCcw className="h-4 w-4 text-purple-400" />,
};

const defaultActivityIcon = <Activity className="h-4 w-4 text-slate-400" />;

const healthIcons: Record<string, React.ReactNode> = {
  healthy: <CheckCircle className="h-4 w-4 text-canopy-400" />,
  degraded: <AlertTriangle className="h-4 w-4 text-amber-400" />,
  down: <XCircle className="h-4 w-4 text-red-400" />,
};

const healthVariant = (status: string): 'success' | 'warning' | 'danger' => {
  if (status === 'healthy') return 'success';
  if (status === 'degraded') return 'warning';
  return 'danger';
};

const ARCH_COLORS = ['#3b82f6', '#a855f7', '#f59e0b', '#06b6d4', '#ec4899', '#10b981'];
const SUCCESS_COLOR = '#22c55e';
const FAIL_COLOR = '#ef4444';

const cardClass = 'rounded-xl border border-slate-700/50 bg-slate-800/30 p-5';

function formatUptime(seconds: number): string {
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  if (days > 0) return `${days}d ${hours}h`;
  const minutes = Math.floor((seconds % 3600) / 60);
  return `${hours}h ${minutes}m`;
}

interface PieCenterLabelProps {
  viewBox?: { cx: number; cy: number };
  value: string;
}

function PieCenterLabel({ viewBox, value }: PieCenterLabelProps) {
  const cx = viewBox?.cx ?? 0;
  const cy = viewBox?.cy ?? 0;
  return (
    <text x={cx} y={cy} textAnchor="middle" dominantBaseline="central">
      <tspan x={cx} dy="-0.4em" className="fill-white text-lg font-semibold">
        {value}
      </tspan>
      <tspan x={cx} dy="1.4em" className="fill-slate-400 text-xs">
        total
      </tspan>
    </text>
  );
}

export default function DashboardPage() {
  const { data: analytics } = useAnalytics();
  const data = analytics ?? emptyAnalytics;

  const timelineData = data.adoptionTimeline.map((t) => ({
    date: t.date,
    devices: t.devices,
  }));

  const successRateData = [
    { name: 'Applied', value: data.patchSuccessRate.applied },
    { name: 'Failed', value: data.patchSuccessRate.failed },
  ];
  const successTotal = data.patchSuccessRate.applied + data.patchSuccessRate.failed;

  const displayedActivity = data.recentActivity.slice(0, 20);

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-white">Overview</h1>
        <p className="mt-1 text-sm text-slate-400">
          Monitor your Canopy deployment at a glance
        </p>
      </div>

      {/* Stats Row */}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <StatsCard icon={Box} label="Total Apps" value={data.totalApps} />
        <StatsCard icon={Layers} label="Releases" value={data.totalReleases} />
        <StatsCard icon={Package} label="Patches" value={data.totalPatches} />
        <StatsCard
          icon={Smartphone}
          label="Devices"
          value={data.totalDevices.toLocaleString()}
        />
      </div>

      {/* Adoption Timeline + Patch Success Rate */}
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
        <div className="lg:col-span-2">
          <h2 className="mb-3 text-sm font-medium text-slate-300">
            Adoption Timeline
          </h2>
          <div className={cardClass}>
            <ResponsiveContainer width="100%" height={280}>
              <AreaChart data={timelineData}>
                <defs>
                  <linearGradient id="devicesGradient" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stopColor="#22c55e" stopOpacity={0.3} />
                    <stop offset="100%" stopColor="#22c55e" stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke="#334155" />
                <XAxis
                  dataKey="date"
                  tick={{ fill: '#94a3b8', fontSize: 12 }}
                  axisLine={{ stroke: '#334155' }}
                  tickLine={false}
                />
                <YAxis
                  tick={{ fill: '#94a3b8', fontSize: 12 }}
                  axisLine={{ stroke: '#334155' }}
                  tickLine={false}
                />
                <Tooltip
                  contentStyle={{
                    backgroundColor: '#1e293b',
                    border: '1px solid #334155',
                    borderRadius: '0.5rem',
                    color: '#e2e8f0',
                  }}
                />
                <Area
                  type="monotone"
                  dataKey="devices"
                  stroke="#22c55e"
                  strokeWidth={2}
                  fill="url(#devicesGradient)"
                />
              </AreaChart>
            </ResponsiveContainer>
          </div>
        </div>

        <div>
          <h2 className="mb-3 text-sm font-medium text-slate-300">
            Patch Success Rate
          </h2>
          <div className={cardClass}>
            <ResponsiveContainer width="100%" height={280}>
              <PieChart>
                <Pie
                  data={successRateData}
                  cx="50%"
                  cy="50%"
                  innerRadius={70}
                  outerRadius={100}
                  paddingAngle={3}
                  dataKey="value"
                  strokeWidth={0}
                >
                  <Cell fill={SUCCESS_COLOR} />
                  <Cell fill={FAIL_COLOR} />
                  <Label
                    content={<PieCenterLabel value={String(successTotal)} />}
                    position="center"
                  />
                </Pie>
                <Legend
                  verticalAlign="bottom"
                  formatter={(value: string) => (
                    <span className="text-sm text-slate-300">{value}</span>
                  )}
                />
                <Tooltip
                  contentStyle={{
                    backgroundColor: '#1e293b',
                    border: '1px solid #334155',
                    borderRadius: '0.5rem',
                    color: '#e2e8f0',
                  }}
                />
              </PieChart>
            </ResponsiveContainer>
          </div>
        </div>
      </div>

      {/* Devices by Architecture + Devices by Release */}
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
        <div>
          <h2 className="mb-3 text-sm font-medium text-slate-300">
            Devices by Architecture
          </h2>
          <div className={cardClass}>
            <ResponsiveContainer width="100%" height={280}>
              <PieChart>
                <Pie
                  data={data.devicesByArch}
                  cx="50%"
                  cy="50%"
                  outerRadius={90}
                  dataKey="count"
                  nameKey="arch"
                  paddingAngle={2}
                  strokeWidth={0}
                >
                  {data.devicesByArch.map((_, i) => (
                    <Cell
                      key={i}
                      fill={ARCH_COLORS[i % ARCH_COLORS.length]}
                    />
                  ))}
                </Pie>
                <Legend
                  verticalAlign="bottom"
                  formatter={(value: string) => (
                    <span className="text-sm text-slate-300">{value}</span>
                  )}
                />
                <Tooltip
                  contentStyle={{
                    backgroundColor: '#1e293b',
                    border: '1px solid #334155',
                    borderRadius: '0.5rem',
                    color: '#e2e8f0',
                  }}
                />
              </PieChart>
            </ResponsiveContainer>
          </div>
        </div>

        <div>
          <h2 className="mb-3 text-sm font-medium text-slate-300">
            Devices by Release
          </h2>
          <div className={cardClass}>
            <ResponsiveContainer width="100%" height={280}>
              <BarChart
                data={data.devicesByRelease}
                layout="vertical"
                margin={{ left: 20 }}
              >
                <CartesianGrid
                  strokeDasharray="3 3"
                  stroke="#334155"
                  horizontal={false}
                />
                <XAxis
                  type="number"
                  tick={{ fill: '#94a3b8', fontSize: 12 }}
                  axisLine={{ stroke: '#334155' }}
                  tickLine={false}
                />
                <YAxis
                  type="category"
                  dataKey="version"
                  tick={{ fill: '#94a3b8', fontSize: 12 }}
                  axisLine={{ stroke: '#334155' }}
                  tickLine={false}
                  width={80}
                />
                <Tooltip
                  contentStyle={{
                    backgroundColor: '#1e293b',
                    border: '1px solid #334155',
                    borderRadius: '0.5rem',
                    color: '#e2e8f0',
                  }}
                />
                <Bar dataKey="count" fill="#22c55e" radius={[0, 4, 4, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </div>
        </div>
      </div>

      {/* Recent Activity */}
      <div>
        <h2 className="mb-3 text-sm font-medium text-slate-300">
          Recent Activity
        </h2>
        <div className={`${cardClass} !p-0`}>
          {displayedActivity.length === 0 ? (
            <p className="px-5 py-8 text-center text-sm text-slate-500">
              No recent activity
            </p>
          ) : (
            displayedActivity.map((item, i) => (
              <div
                key={item.id}
                className={`flex items-center gap-4 px-5 py-3.5 ${
                  i < displayedActivity.length - 1
                    ? 'border-b border-slate-700/30'
                    : ''
                }`}
              >
                <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-slate-800">
                  {activityIcons[item.type] ?? defaultActivityIcon}
                </div>
                <div className="flex-1 min-w-0">
                  <p className="truncate text-sm text-slate-300">
                    {item.description}
                  </p>
                  {(item.platform || item.releaseVersion || item.arch) && (
                    <p className="mt-0.5 text-xs text-slate-500">
                      {[item.platform, item.releaseVersion, item.arch]
                        .filter(Boolean)
                        .join(' / ')}
                    </p>
                  )}
                </div>
                <time className="shrink-0 text-xs text-slate-500 whitespace-nowrap">
                  {(() => {
                    try {
                      return formatDistanceToNow(parseISO(item.timestamp), {
                        addSuffix: true,
                      });
                    } catch {
                      return item.timestamp;
                    }
                  })()}
                </time>
              </div>
            ))
          )}
        </div>
      </div>

      {/* Health Status */}
      <div>
        <h2 className="mb-3 text-sm font-medium text-slate-300">
          System Health
        </h2>
        <div className={cardClass}>
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-slate-800">
                <Server className="h-5 w-5 text-slate-400" />
              </div>
              <div>
                <p className="text-xs text-slate-500">Server</p>
                <div className="mt-0.5 flex items-center gap-2">
                  {healthIcons[data.healthStatus.server]}
                  <Badge variant={healthVariant(data.healthStatus.server)}>
                    {data.healthStatus.server}
                  </Badge>
                </div>
              </div>
            </div>
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-slate-800">
                <HardDrive className="h-5 w-5 text-slate-400" />
              </div>
              <div>
                <p className="text-xs text-slate-500">Storage</p>
                <div className="mt-0.5 flex items-center gap-2">
                  {healthIcons[data.healthStatus.storage]}
                  <Badge variant={healthVariant(data.healthStatus.storage)}>
                    {data.healthStatus.storage}
                  </Badge>
                </div>
              </div>
            </div>
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-slate-800">
                <Activity className="h-5 w-5 text-slate-400" />
              </div>
              <div>
                <p className="text-xs text-slate-500">Uptime</p>
                <p className="mt-0.5 font-mono text-sm text-white">
                  {formatUptime(data.healthStatus.uptime)}
                </p>
              </div>
            </div>
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-slate-800">
                <Box className="h-5 w-5 text-slate-400" />
              </div>
              <div>
                <p className="text-xs text-slate-500">Version</p>
                <p className="mt-0.5 font-mono text-sm text-slate-300">
                  {data.healthStatus.version}
                </p>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}