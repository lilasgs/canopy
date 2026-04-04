import { useQuery } from '@tanstack/react-query';
import { getAnalytics, getAppAnalytics, getReleaseAnalytics } from '../api/client';

export function useAnalytics() {
  return useQuery({
    queryKey: ['analytics'],
    queryFn: getAnalytics,
    staleTime: 60_000,
  });
}

export function useAppAnalytics(appId: string) {
  return useQuery({
    queryKey: ['analytics', 'app', appId],
    queryFn: () => getAppAnalytics(appId),
    staleTime: 60_000,
    enabled: !!appId,
  });
}

export function useReleaseAnalytics(releaseId: string) {
  return useQuery({
    queryKey: ['analytics', 'release', releaseId],
    queryFn: () => getReleaseAnalytics(releaseId),
    staleTime: 60_000,
    enabled: !!releaseId,
  });
}
