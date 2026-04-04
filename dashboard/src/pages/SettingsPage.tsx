import { Server, HardDrive, FileText, AlertTriangle, ExternalLink, LogOut, User } from 'lucide-react';
import { useState } from 'react';
import { logout } from '../api/client';

export default function SettingsPage() {
  const [showDanger, setShowDanger] = useState(false);
  const userEmail = localStorage.getItem('canopy_user_email');

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-white">Settings</h1>
        <p className="mt-1 text-sm text-slate-400">Server configuration and information</p>
      </div>

      {/* Account */}
      <div className="rounded-xl border border-slate-700/50 bg-slate-800/50 p-6 space-y-4">
        <h2 className="text-lg font-semibold text-white">Account</h2>
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-full bg-canopy-600/20">
              <User className="h-5 w-5 text-canopy-400" />
            </div>
            <div>
              <p className="text-sm font-medium text-white">{userEmail ?? 'Unknown'}</p>
              <p className="text-xs text-slate-500">Logged in</p>
            </div>
          </div>
          <button
            onClick={() => logout()}
            className="flex items-center gap-2 rounded-lg border border-slate-700 px-4 py-2 text-sm font-medium text-slate-400 transition-colors hover:border-red-600 hover:text-red-400"
          >
            <LogOut className="h-4 w-4" />
            Log out
          </button>
        </div>
      </div>

      {/* Server Info */}
      <div className="rounded-xl border border-slate-700/50 bg-slate-800/50 p-6 space-y-5">
        <h2 className="text-lg font-semibold text-white">Server Information</h2>

        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          <div className="flex items-start gap-3 rounded-lg border border-slate-700/30 bg-slate-900/50 p-4">
            <Server className="mt-0.5 h-5 w-5 text-canopy-400" />
            <div>
              <p className="text-sm font-medium text-slate-300">Server URL</p>
              <p className="mt-1 font-mono text-sm text-slate-400">http://localhost:8080</p>
            </div>
          </div>

          <div className="flex items-start gap-3 rounded-lg border border-slate-700/30 bg-slate-900/50 p-4">
            <HardDrive className="mt-0.5 h-5 w-5 text-canopy-400" />
            <div>
              <p className="text-sm font-medium text-slate-300">Storage Path</p>
              <p className="mt-1 font-mono text-sm text-slate-400">./canopy-storage</p>
            </div>
          </div>
        </div>
      </div>

      {/* API Documentation */}
      <div className="rounded-xl border border-slate-700/50 bg-slate-800/50 p-6 space-y-4">
        <h2 className="text-lg font-semibold text-white">API Documentation</h2>
        <p className="text-sm text-slate-400">
          Full API reference for integrating with the Canopy server.
        </p>
        <div className="flex gap-3">
          <a
            href="/api/docs"
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center gap-2 rounded-lg border border-slate-700 bg-slate-900 px-4 py-2.5 text-sm font-medium text-slate-300 transition-colors hover:border-canopy-600 hover:text-white"
          >
            <FileText className="h-4 w-4" />
            API Reference
            <ExternalLink className="h-3.5 w-3.5" />
          </a>
          <a
            href="https://github.com/canopy"
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center gap-2 rounded-lg border border-slate-700 bg-slate-900 px-4 py-2.5 text-sm font-medium text-slate-300 transition-colors hover:border-canopy-600 hover:text-white"
          >
            GitHub
            <ExternalLink className="h-3.5 w-3.5" />
          </a>
        </div>
      </div>

      {/* Configuration */}
      <div className="rounded-xl border border-slate-700/50 bg-slate-800/50 p-6 space-y-4">
        <h2 className="text-lg font-semibold text-white">Configuration</h2>
        <div className="space-y-3">
          {[
            { label: 'Max patch size', value: '50 MB' },
            { label: 'Max release size', value: '500 MB' },
            { label: 'Auto-cleanup', value: 'Enabled (30 days)' },
            { label: 'Compression', value: 'bsdiff + brotli' },
          ].map(({ label, value }) => (
            <div key={label} className="flex items-center justify-between rounded-lg border border-slate-700/30 bg-slate-900/50 px-4 py-3">
              <span className="text-sm text-slate-400">{label}</span>
              <span className="font-mono text-sm text-slate-200">{value}</span>
            </div>
          ))}
        </div>
      </div>

      {/* Danger Zone */}
      <div className="rounded-xl border border-red-900/50 bg-red-950/20 p-6 space-y-4">
        <div className="flex items-center gap-2">
          <AlertTriangle className="h-5 w-5 text-red-400" />
          <h2 className="text-lg font-semibold text-red-400">Danger Zone</h2>
        </div>
        <p className="text-sm text-slate-400">
          These actions are destructive and cannot be undone.
        </p>
        <div className="flex items-center justify-between rounded-lg border border-red-900/30 bg-slate-900/50 px-4 py-3">
          <div>
            <p className="text-sm font-medium text-slate-300">Reset Database</p>
            <p className="text-xs text-slate-500">Delete all apps, releases, patches, and flags</p>
          </div>
          {!showDanger ? (
            <button
              onClick={() => setShowDanger(true)}
              className="rounded-lg border border-red-900/50 px-4 py-2 text-sm font-medium text-red-400 transition-colors hover:bg-red-900/20"
            >
              Reset
            </button>
          ) : (
            <div className="flex items-center gap-2">
              <button
                onClick={() => setShowDanger(false)}
                className="rounded-lg px-3 py-2 text-sm text-slate-400 hover:text-slate-200"
              >
                Cancel
              </button>
              <button
                onClick={() => {
                  // Would call API to reset
                  setShowDanger(false);
                }}
                className="rounded-lg bg-red-600 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-red-700"
              >
                Confirm Reset
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
