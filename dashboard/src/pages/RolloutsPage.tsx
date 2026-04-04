import { Gauge, Play, Pause, CheckCircle, Loader2 } from 'lucide-react';
import Badge from '../components/Badge';
import RolloutSlider from '../components/RolloutSlider';
import { useRollouts, useUpdateRollout } from '../hooks/useRollouts';

const statusConfig = {
  active: { variant: 'success' as const, icon: Play },
  paused: { variant: 'warning' as const, icon: Pause },
  complete: { variant: 'info' as const, icon: CheckCircle },
};

export default function RolloutsPage() {
  const { data: rollouts, isLoading, error } = useRollouts();
  const updateMutation = useUpdateRollout();

  function handlePercentageChange(patchId: string, percentage: number) {
    updateMutation.mutate({ patchId, percentage });
  }

  if (isLoading) {
    return (
      <div className="flex items-center justify-center py-20">
        <Loader2 className="h-6 w-6 animate-spin text-slate-400" />
      </div>
    );
  }

  if (error) {
    return (
      <div className="rounded-xl border border-red-700/50 bg-red-900/20 p-6 text-center">
        <p className="text-sm text-red-400">Failed to load rollouts</p>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold text-white">Rollouts</h1>
        <p className="mt-1 text-sm text-slate-400">Manage progressive rollouts for patches</p>
      </div>

      {(!rollouts || rollouts.length === 0) ? (
        <div className="rounded-xl border border-slate-700/50 bg-slate-800/50 p-12 text-center">
          <Gauge className="mx-auto h-10 w-10 text-slate-600" />
          <p className="mt-3 text-sm text-slate-400">No rollouts yet</p>
          <p className="mt-1 text-xs text-slate-500">Rollouts are created automatically when you push a patch</p>
        </div>
      ) : (
        <div className="space-y-4">
          {rollouts.map((rollout) => {
            const config = statusConfig[rollout.status as keyof typeof statusConfig] ?? statusConfig.active;
            const StatusIcon = config.icon;

            return (
              <div key={rollout.id} className="rounded-xl border border-slate-700/50 bg-slate-800/50 p-5">
                <div className="flex items-start justify-between mb-4">
                  <div className="flex items-center gap-3">
                    <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-canopy-600/15">
                      <Gauge className="h-5 w-5 text-canopy-400" />
                    </div>
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="font-medium text-white">{rollout.appName}</span>
                        <span className="text-slate-500">/</span>
                        <span className="font-mono text-sm text-slate-300">v{rollout.releaseVersion}</span>
                        <span className="text-slate-500">/</span>
                        <span className="font-mono text-sm text-slate-300">Patch #{rollout.patchNumber}</span>
                      </div>
                      <span className="text-xs text-slate-500">{rollout.platform}</span>
                    </div>
                  </div>
                  <Badge variant={config.variant}>
                    <StatusIcon className="mr-1 h-3 w-3" />
                    {rollout.status}
                  </Badge>
                </div>

                <RolloutSlider
                  value={rollout.percentage}
                  onChange={(pct) => handlePercentageChange(rollout.patchId, pct)}
                  disabled={rollout.status === 'complete'}
                />
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
