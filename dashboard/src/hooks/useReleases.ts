import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { listReleases, getRelease, createRelease } from '../api/client';

export function useReleases(appId: string) {
  return useQuery({
    queryKey: ['releases', appId],
    queryFn: () => listReleases(appId),
    enabled: !!appId,
  });
}

export function useRelease(id: string) {
  return useQuery({
    queryKey: ['release', id],
    queryFn: () => getRelease(id),
    enabled: !!id,
  });
}

export function useCreateRelease(appId: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (data: { version: string; platform: string; file: File; flutterVersion?: string }) =>
      createRelease(appId, data.version, data.platform, data.file, data.flutterVersion),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['releases', appId] });
      qc.invalidateQueries({ queryKey: ['apps'] });
    },
  });
}
