import { useQuery } from '@tanstack/react-query';
import { getDevices } from '../api/client';

export function useDevices(page = 1, perPage = 50, filters?: { platform?: string; arch?: string; appId?: string }) {
  return useQuery({
    queryKey: ['devices', page, perPage, filters],
    queryFn: () => getDevices(page, perPage, filters),
    staleTime: 30_000,
  });
}
