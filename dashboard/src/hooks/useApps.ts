import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { listApps, getApp, createApp, deleteApp } from '../api/client';
import type { CreateAppRequest } from '../api/types';

export function useApps() {
  return useQuery({
    queryKey: ['apps'],
    queryFn: listApps,
  });
}

export function useApp(id: string) {
  return useQuery({
    queryKey: ['apps', id],
    queryFn: () => getApp(id),
    enabled: !!id,
  });
}

export function useCreateApp() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (data: CreateAppRequest) => createApp(data),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['apps'] }),
  });
}

export function useDeleteApp() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => deleteApp(id),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['apps'] }),
  });
}
