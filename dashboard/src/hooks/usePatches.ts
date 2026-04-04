import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { listPatches, createPatch, togglePatch, updateRollout } from '../api/client';
import type { UpdateRolloutRequest } from '../api/types';

export function usePatches(releaseId: string) {
  return useQuery({
    queryKey: ['patches', releaseId],
    queryFn: () => listPatches(releaseId),
    enabled: !!releaseId,
  });
}

export function useCreatePatch(releaseId: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (data: { file: File; channel?: string }) =>
      createPatch(releaseId, data.file, data.channel),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['patches', releaseId] });
      qc.invalidateQueries({ queryKey: ['releases'] });
    },
  });
}

export function useTogglePatch(releaseId: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (data: { patchId: string; active: boolean }) =>
      togglePatch(data.patchId, data.active),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['patches', releaseId] }),
  });
}

export function useUpdateRollout(releaseId: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (data: { patchId: string } & UpdateRolloutRequest) =>
      updateRollout(data.patchId, { percentage: data.percentage, criteria: data.criteria }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['patches', releaseId] }),
  });
}
