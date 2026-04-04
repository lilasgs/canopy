import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { listFlags, createFlag, toggleFlag, deleteFlag } from '../api/client';
import type { CreateFlagRequest } from '../api/types';

export function useFlags(appId?: string) {
  return useQuery({
    queryKey: ['flags', appId],
    queryFn: () => listFlags(appId),
  });
}

export function useCreateFlag() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (data: CreateFlagRequest) => createFlag(data),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['flags'] }),
  });
}

export function useToggleFlag() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (data: { id: string; enabled: boolean }) =>
      toggleFlag(data.id, data.enabled),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['flags'] }),
  });
}

export function useDeleteFlag() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => deleteFlag(id),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['flags'] }),
  });
}
