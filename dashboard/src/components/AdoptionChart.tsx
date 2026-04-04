import {
  LineChart,
  Line,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ResponsiveContainer,
  Area,
  AreaChart,
} from 'recharts';
import { format, parseISO } from 'date-fns';

interface AdoptionChartProps {
  data: { date: string; adoption: number; devices?: number }[];
  height?: number;
  showDevices?: boolean;
}

export default function AdoptionChart({ data, height = 300, showDevices = false }: AdoptionChartProps) {
  if (!data.length) {
    return (
      <div className="flex items-center justify-center rounded-xl border border-slate-700/50 bg-slate-800/30" style={{ height }}>
        <p className="text-sm text-slate-500">No adoption data yet</p>
      </div>
    );
  }

  const formatted = data.map((d) => ({
    ...d,
    dateLabel: (() => {
      try { return format(parseISO(d.date), 'MMM d'); }
      catch { return d.date; }
    })(),
  }));

  return (
    <div className="rounded-xl border border-slate-700/50 bg-slate-800/30 p-4">
      <ResponsiveContainer width="100%" height={height}>
        <AreaChart data={formatted}>
          <defs>
            <linearGradient id="adoptionGradient" x1="0" y1="0" x2="0" y2="1">
              <stop offset="5%" stopColor="#059669" stopOpacity={0.3} />
              <stop offset="95%" stopColor="#059669" stopOpacity={0} />
            </linearGradient>
            <linearGradient id="devicesGradient" x1="0" y1="0" x2="0" y2="1">
              <stop offset="5%" stopColor="#3b82f6" stopOpacity={0.3} />
              <stop offset="95%" stopColor="#3b82f6" stopOpacity={0} />
            </linearGradient>
          </defs>
          <CartesianGrid strokeDasharray="3 3" stroke="#334155" />
          <XAxis
            dataKey="dateLabel"
            tick={{ fill: '#94a3b8', fontSize: 12 }}
            axisLine={{ stroke: '#334155' }}
            tickLine={{ stroke: '#334155' }}
          />
          <YAxis
            tick={{ fill: '#94a3b8', fontSize: 12 }}
            axisLine={{ stroke: '#334155' }}
            tickLine={{ stroke: '#334155' }}
            domain={[0, 100]}
            tickFormatter={(v) => `${v}%`}
          />
          <Tooltip
            contentStyle={{
              backgroundColor: '#1e293b',
              border: '1px solid rgba(71, 85, 105, 0.5)',
              borderRadius: '0.5rem',
              color: '#e2e8f0',
              fontSize: '0.875rem',
            }}
            formatter={(value: number, name: string) => [
              name === 'adoption' ? `${value}%` : value,
              name === 'adoption' ? 'Adoption' : 'Devices',
            ]}
          />
          <Area
            type="monotone"
            dataKey="adoption"
            stroke="#059669"
            strokeWidth={2}
            fill="url(#adoptionGradient)"
          />
          {showDevices && (
            <Area
              type="monotone"
              dataKey="devices"
              stroke="#3b82f6"
              strokeWidth={2}
              fill="url(#devicesGradient)"
            />
          )}
        </AreaChart>
      </ResponsiveContainer>
    </div>
  );
}
