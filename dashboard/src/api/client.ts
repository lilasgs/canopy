import type {
  App,
  Release,
  Patch,
  FeatureFlag,
  Analytics,
  ReleaseAnalytics,
  Rollout,
  DevicesResponse,
  CreateAppRequest,
  CreateFlagRequest,
  UpdateRolloutRequest,
  AuthResponse,
} from './types';

const BASE_URL = '/api/v1';
const AUTH_URL = '/auth';

function getToken(): string | null {
  return localStorage.getItem('canopy_token');
}

function authHeaders(): Record<string, string> {
  const headers: Record<string, string> = {};
  const token = getToken();
  if (token) {
    headers['Authorization'] = `Bearer ${token}`;
  }
  return headers;
}

// Convert snake_case keys from server to camelCase for TypeScript
function snakeToCamel(obj: unknown): unknown {
  if (Array.isArray(obj)) return obj.map(snakeToCamel);
  if (obj !== null && typeof obj === 'object') {
    return Object.fromEntries(
      Object.entries(obj as Record<string, unknown>).map(([k, v]) => [
        k.replace(/_([a-z])/g, (_, c) => c.toUpperCase()),
        snakeToCamel(v),
      ])
    );
  }
  return obj;
}

// Callback invoked when the server rejects our token (401).
let onAuthError: (() => void) | null = null;

export function setOnAuthError(cb: () => void) {
  onAuthError = cb;
}

async function request<T>(path: string, options?: RequestInit): Promise<T> {
  const res = await fetch(`${BASE_URL}${path}`, {
    ...options,
    headers: {
      'Content-Type': 'application/json',
      ...authHeaders(),
      ...options?.headers,
    },
  });
  if (!res.ok) {
    if (res.status === 401) {
      localStorage.removeItem('canopy_token');
      localStorage.removeItem('canopy_user_email');
      onAuthError?.();
    }
    const body = await res.text();
    throw new Error(`API error ${res.status}: ${body}`);
  }
  if (res.status === 204 || res.headers.get('content-length') === '0') {
    return undefined as T;
  }
  const data = await res.json();
  return snakeToCamel(data) as T;
}

async function uploadFile<T>(path: string, formData: FormData): Promise<T> {
  const res = await fetch(`${BASE_URL}${path}`, {
    method: 'POST',
    headers: {
      ...authHeaders(),
    },
    body: formData,
  });
  if (!res.ok) {
    const body = await res.text();
    throw new Error(`API error ${res.status}: ${body}`);
  }
  const data = await res.json();
  return snakeToCamel(data) as T;
}

// Auth
export async function login(email: string, password: string): Promise<AuthResponse> {
  const res = await fetch(`${AUTH_URL}/login`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ email, password }),
  });
  if (!res.ok) {
    const body = await res.json().catch(() => ({ error: 'Login failed' }));
    throw new Error(body.error || 'Login failed');
  }
  const data = await res.json();
  const response = snakeToCamel(data) as AuthResponse;
  localStorage.setItem('canopy_token', response.token);
  localStorage.setItem('canopy_user_email', response.user.email);
  return response;
}

export async function register(email: string, password: string): Promise<AuthResponse> {
  const res = await fetch(`${AUTH_URL}/register`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ email, password }),
  });
  if (!res.ok) {
    const body = await res.json().catch(() => ({ error: 'Registration failed' }));
    throw new Error(body.error || 'Registration failed');
  }
  const data = await res.json();
  const response = snakeToCamel(data) as AuthResponse;
  localStorage.setItem('canopy_token', response.token);
  localStorage.setItem('canopy_user_email', response.user.email);
  return response;
}

export function logout() {
  localStorage.removeItem('canopy_token');
  localStorage.removeItem('canopy_user_email');
  // Also clean up legacy keys
  localStorage.removeItem('canopy_api_key');
  localStorage.removeItem('canopy_app_id');
  onAuthError?.();
}

// Apps
export async function listApps(): Promise<App[]> {
  return request<App[]>('/apps');
}

export async function getApp(id: string): Promise<App> {
  return request<App>(`/apps/${id}`);
}

export async function createApp(data: CreateAppRequest): Promise<App> {
  return request<App>('/apps', {
    method: 'POST',
    body: JSON.stringify(data),
  });
}

export async function deleteApp(id: string): Promise<void> {
  await request<void>(`/apps/${id}`, { method: 'DELETE' });
}

// Releases
export async function listReleases(appId: string): Promise<Release[]> {
  return request<Release[]>(`/releases/${appId}`);
}

export async function getRelease(id: string): Promise<Release> {
  return request<Release>(`/release/${id}`);
}

export async function createRelease(
  appId: string,
  version: string,
  platform: string,
  file: File,
  flutterVersion?: string,
): Promise<Release> {
  const form = new FormData();
  const metadata = JSON.stringify({
    app_id: appId,
    version,
    platform,
    flutter_version: flutterVersion || '3.27.0',
  });
  form.append('metadata', metadata);
  form.append('artifact', file);
  return uploadFile<Release>('/releases', form);
}

export async function deleteRelease(id: string): Promise<void> {
  await request<void>(`/releases/${id}`, { method: 'DELETE' });
}

export async function rollbackRelease(appId: string, version: string, platform: string): Promise<void> {
  await request<void>(`/releases/${appId}/${version}/${platform}/rollback`, { method: 'POST' });
}

// Patches
export async function listPatches(releaseId: string): Promise<Patch[]> {
  return request<Patch[]>(`/patches/${releaseId}`);
}

export async function createPatch(
  releaseId: string,
  file: File,
  channel?: string,
): Promise<Patch> {
  const form = new FormData();
  const metadata = JSON.stringify({
    release_id: releaseId,
    channel: channel || 'stable',
  });
  form.append('metadata', metadata);
  form.append('artifact', file);
  return uploadFile<Patch>('/patches', form);
}

export async function togglePatch(patchId: string, active: boolean): Promise<Patch> {
  return request<Patch>(`/patches/${patchId}`, {
    method: 'PATCH',
    body: JSON.stringify({ active }),
  });
}

// Rollouts
export async function listRollouts(): Promise<Rollout[]> {
  return request<Rollout[]>('/rollouts');
}

export async function updateRollout(
  patchId: string,
  data: UpdateRolloutRequest,
): Promise<Rollout> {
  return request<Rollout>(`/patches/${patchId}/rollout`, {
    method: 'PUT',
    body: JSON.stringify(data),
  });
}

// Feature Flags
export async function listFlags(appId?: string): Promise<FeatureFlag[]> {
  const query = appId ? `?app_id=${appId}` : '';
  return request<FeatureFlag[]>(`/flags${query}`);
}

export async function createFlag(data: CreateFlagRequest): Promise<FeatureFlag> {
  return request<FeatureFlag>('/flags', {
    method: 'POST',
    body: JSON.stringify(data),
  });
}

export async function toggleFlag(id: string, enabled: boolean): Promise<FeatureFlag> {
  return request<FeatureFlag>(`/flags/${id}`, {
    method: 'PATCH',
    body: JSON.stringify({ enabled }),
  });
}

export async function deleteFlag(id: string): Promise<void> {
  await request<void>(`/flags/${id}`, { method: 'DELETE' });
}

// Analytics
export async function getAnalytics(): Promise<Analytics> {
  return request<Analytics>('/analytics');
}

export async function getAppAnalytics(appId: string): Promise<Analytics> {
  return request<Analytics>(`/analytics/app/${appId}`);
}

export async function getReleaseAnalytics(releaseId: string): Promise<ReleaseAnalytics> {
  return request<ReleaseAnalytics>(`/analytics/release/${releaseId}`);
}

// Devices
export async function getDevices(page = 1, perPage = 50, filters?: { platform?: string; arch?: string; appId?: string }): Promise<DevicesResponse> {
  const params = new URLSearchParams({ page: String(page), per_page: String(perPage) });
  if (filters?.platform) params.set('platform', filters.platform);
  if (filters?.arch) params.set('arch', filters.arch);
  if (filters?.appId) params.set('app_id', filters.appId);
  return request<DevicesResponse>(`/devices?${params}`);
}

// Release notes
export async function updateReleaseNotes(releaseId: string, notes: string): Promise<void> {
  await request<void>(`/release/${releaseId}/notes`, {
    method: 'PUT',
    body: JSON.stringify({ release_notes: notes }),
  });
}

// CSV export
export function getExportUrl(appId: string): string {
  const token = getToken();
  return `${BASE_URL}/analytics/app/${appId}/export?token=${token}`;
}
