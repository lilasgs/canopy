import { NavLink } from 'react-router-dom';
import {
  LayoutDashboard,
  Box,
  Smartphone,
  Flag,
  Gauge,
  Settings,
  TreePine,
} from 'lucide-react';

const navItems = [
  { to: '/dashboard', icon: LayoutDashboard, label: 'Overview' },
  { to: '/apps', icon: Box, label: 'Apps' },
  { to: '/devices', icon: Smartphone, label: 'Devices' },
  { to: '/rollouts', icon: Gauge, label: 'Rollouts' },
  { to: '/flags', icon: Flag, label: 'Feature Flags' },
  { to: '/settings', icon: Settings, label: 'Settings' },
];

export default function Sidebar() {
  return (
    <aside className="fixed inset-y-0 left-0 z-30 flex w-60 flex-col border-r border-slate-700/50 bg-slate-900">
      {/* Logo */}
      <div className="flex h-16 items-center gap-2.5 border-b border-slate-700/50 px-5">
        <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-canopy-600">
          <TreePine className="h-4.5 w-4.5 text-white" />
        </div>
        <span className="text-lg font-semibold tracking-tight text-white">Canopy</span>
      </div>

      {/* Navigation */}
      <nav className="flex-1 space-y-1 px-3 py-4">
        {navItems.map(({ to, icon: Icon, label }) => (
          <NavLink
            key={to}
            to={to}
            className={({ isActive }) =>
              `flex items-center gap-3 rounded-lg px-3 py-2.5 text-sm font-medium transition-colors ${
                isActive
                  ? 'bg-canopy-600/15 text-canopy-400'
                  : 'text-slate-400 hover:bg-slate-800 hover:text-slate-200'
              }`
            }
          >
            <Icon className="h-4.5 w-4.5" />
            {label}
          </NavLink>
        ))}
      </nav>

      {/* Footer */}
      <div className="border-t border-slate-700/50 px-5 py-4">
        <p className="text-xs text-slate-500">Canopy Server</p>
        <p className="font-mono text-xs text-slate-400">v0.1.0</p>
      </div>
    </aside>
  );
}
