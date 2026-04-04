export interface App {
  id: string;
  name: string;
  apiKey: string;
  createdAt: string;
  updatedAt?: string;
  releaseCount?: number;
  latestRelease?: string;
}

export interface Release {
  id: string;
  appId: string;
  version: string;
  platform: string;
  flutterVersion?: string;
  hash?: string;
  artifactHash?: string;
  size?: number;
  sizeBytes?: number;
  releaseNotes?: string;
  createdAt: string;
  patchCount?: number;
}

export interface Patch {
  id: string;
  releaseId: string;
  number: number;
  sizeBytes?: number;
  size?: number;
  artifactHash?: string;
  hash?: string;
  signature?: string;
  channel: string;
  active: boolean;
  adoption?: number;
  rollout?: Rollout;
  createdAt: string;
}

export interface Rollout {
  id: string;
  patchId: string;
  percentage: number;
  criteria?: RolloutCriteria;
  status: 'active' | 'paused' | 'complete';
  createdAt: string;
  updatedAt: string;
  patchNumber?: number;
  releaseVersion?: string;
  platform?: string;
  appName?: string;
}

export interface RolloutCriteria {
  platforms?: string[];
  minVersion?: string;
  maxVersion?: string;
  countries?: string[];
  custom?: Record<string, unknown>;
}

export interface FeatureFlag {
  id: string;
  appId: string;
  key: string;
  enabled: boolean;
  criteria?: Record<string, unknown>;
  createdAt: string;
  updatedAt: string;
}

export interface DeviceReport {
  id: string;
  appId: string;
  releaseVersion: string;
  patchNumber?: number;
  platform: string;
  arch: string;
  success: boolean;
  createdAt: string;
}

// --- Analytics types ---

export interface ArchCount {
  arch: string;
  count: number;
}

export interface ReleaseCount {
  version: string;
  count: number;
}

export interface AdoptionTimelineEntry {
  date: string;
  patches: Record<string, number>;
  devices: number;
}

export interface PatchSuccessRate {
  applied: number;
  failed: number;
}

export interface ActivityItem {
  id: string;
  type: string;
  description: string;
  deviceId?: string;
  platform?: string;
  releaseVersion?: string;
  patchNumber?: number;
  arch?: string;
  deviceModel?: string;
  timestamp: string;
}

export interface HealthStatus {
  server: 'healthy' | 'degraded' | 'down';
  storage: 'healthy' | 'degraded' | 'down';
  uptime: number;
  version: string;
}

export interface Analytics {
  totalApps: number;
  totalReleases: number;
  totalPatches: number;
  totalDevices: number;
  devicesByArch: ArchCount[];
  devicesByRelease: ReleaseCount[];
  adoptionTimeline: AdoptionTimelineEntry[];
  recentActivity: ActivityItem[];
  patchSuccessRate: PatchSuccessRate;
  healthStatus: HealthStatus;
}

// --- Release-specific analytics ---

export interface PatchDeviceCount {
  patch: number;
  devices: number;
}

export interface ReleaseActivityItem {
  eventType: string;
  deviceId: string;
  platform: string;
  patchNumber: number | null;
  deviceModel: string | null;
  timestamp: string;
}

export interface ReleaseAnalytics {
  releaseId: string;
  appId: string;
  version: string;
  platform: string;
  totalDevices: number;
  devicesPerPatch: PatchDeviceCount[];
  devicesByArch: ArchCount[];
  patchSuccessRate: PatchSuccessRate;
  adoptionTimeline: AdoptionTimelineEntry[];
  recentActivity: ReleaseActivityItem[];
}

// Legacy compat — old shape used by AdoptionChart
export interface AdoptionPoint {
  date: string;
  adoption: number;
  devices: number;
}

// --- Device types ---

export interface DeviceInfo {
  deviceId: string;
  platform: string;
  arch: string;
  osVersion: string;
  deviceModel: string;
  releaseVersion: string;
  patchNumber: number | null;
  lastSeen: string;
  appId: string;
}

export interface DevicesResponse {
  devices: DeviceInfo[];
  total: number;
  page: number;
  perPage: number;
}

// Auth types
export interface AuthResponse {
  token: string;
  user: { id: string; email: string };
}

// Request types
export interface CreateAppRequest {
  name: string;
}

export interface CreateReleaseRequest {
  appId: string;
  version: string;
  platform: string;
  flutterVersion?: string;
  file: File;
}

export interface CreatePatchRequest {
  releaseId: string;
  channel?: string;
  file: File;
}

export interface CreateFlagRequest {
  appId: string;
  key: string;
  enabled?: boolean;
  criteria?: Record<string, unknown>;
}

export interface UpdateRolloutRequest {
  percentage: number;
  criteria?: RolloutCriteria;
}
