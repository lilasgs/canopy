import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { listRollouts, updateRollout } from '../api/client';
import type { UpdateRolloutRequest } from '../api/types';

export function useRollouts() {
  return useQuery({
    queryKey: ['rollouts'],
    queryFn: () => listRollouts(),
  });
}

export function useUpdateRollout() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (data: { patchId: string } & UpdateRolloutRequest) =>
      updateRollout(data.patchId, { percentage: data.percentage, criteria: data.criteria }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['rollouts'] }),
  });
}
