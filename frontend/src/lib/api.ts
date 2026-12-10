import type {
  BulkDeleteResponse,
  BulkFacetsResponse,
  BulkPreviewResponse,
  ConnectRequest,
  DuplicatesResponse,
  HistoryResponse,
  StatusResponse,
  TriageActionResponse,
  TriageQueueResponse,
} from './types';

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`/api${path}`, {
    headers: { 'Content-Type': 'application/json', ...(init?.headers ?? {}) },
    ...init,
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) {
    throw new Error(data.error || `Request failed (${res.status})`);
  }
  return data as T;
}

export const api = {
  getStatus: () => request<StatusResponse>('/status'),

  connectVault: (payload: ConnectRequest) =>
    request<{ ok: boolean; itemCount: number }>('/connect', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  connectDemo: () =>
    request<{ ok: boolean; itemCount: number }>('/connect/demo', {
      method: 'POST',
    }),

  disconnect: () =>
    request<{ ok: boolean }>('/disconnect', {
      method: 'POST',
    }),

  sync: () =>
    request<{ ok: boolean; itemCount: number }>('/sync', {
      method: 'POST',
    }),

  updateSettings: (permanentDelete: boolean) =>
    request<{ ok: boolean; permanentDelete: boolean }>('/settings', {
      method: 'POST',
      body: JSON.stringify({ permanentDelete }),
    }),

  getTriageQueue: (params: {
    sort?: string;
    search?: string;
    includeSkipped?: boolean;
    onlyLogins?: boolean;
    limit?: number;
  }) => {
    const sp = new URLSearchParams();
    if (params.sort) sp.set('sort', params.sort);
    if (params.search) sp.set('search', params.search);
    if (params.includeSkipped) sp.set('includeSkipped', 'true');
    if (params.onlyLogins !== undefined) sp.set('onlyLogins', String(params.onlyLogins));
    if (params.limit) sp.set('limit', String(params.limit));
    return request<TriageQueueResponse>(`/triage/queue?${sp.toString()}`);
  },

  triageAction: (itemId: string, decision: 'keep' | 'skip' | 'delete') =>
    request<TriageActionResponse>('/triage/action', {
      method: 'POST',
      body: JSON.stringify({ itemId, decision }),
    }),

  resetTriage: (scope: 'skipped' | 'all') =>
    request<{ ok: boolean }>('/triage/reset', {
      method: 'POST',
      body: JSON.stringify({ scope }),
    }),

  getDuplicates: () => request<DuplicatesResponse>('/duplicates'),

  getBulkFacets: () => request<BulkFacetsResponse>('/bulk/facets'),

  previewBulk: (params: {
    email?: string;
    emailDomain?: string;
    siteDomain?: string;
    keyword?: string;
    olderThanYears?: number;
    noUrl?: boolean;
  }) => {
    const sp = new URLSearchParams();
    if (params.email) sp.set('email', params.email);
    if (params.emailDomain) sp.set('emailDomain', params.emailDomain);
    if (params.siteDomain) sp.set('siteDomain', params.siteDomain);
    if (params.keyword) sp.set('keyword', params.keyword);
    if (params.olderThanYears && params.olderThanYears > 0) {
      sp.set('olderThanYears', String(params.olderThanYears));
    }
    if (params.noUrl) sp.set('noUrl', 'true');
    return request<BulkPreviewResponse>(`/bulk/preview?${sp.toString()}`);
  },

  bulkDelete: (itemIds: string[], reason?: string) =>
    request<BulkDeleteResponse>('/bulk/delete', {
      method: 'POST',
      body: JSON.stringify({ itemIds, reason }),
    }),

  getHistory: () => request<HistoryResponse>('/history'),

  restoreItem: (itemId: string) =>
    request<{ ok: boolean }>('/restore', {
      method: 'POST',
      body: JSON.stringify({ itemId }),
    }),

  unkeepItem: (itemId: string) =>
    request<{ ok: boolean }>('/unkeep', {
      method: 'POST',
      body: JSON.stringify({ itemId }),
    }),
};

export function formatYearOrDate(iso: string | null): string {
  if (!iso) return 'Unknown date';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return 'Unknown date';
  return d.toLocaleDateString(undefined, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  });
}

export function ageYears(iso: string | null): number | null {
  if (!iso) return null;
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return null;
  const diffMs = Date.now() - d.getTime();
  return Math.max(0, Math.floor(diffMs / (1000 * 60 * 60 * 24 * 365.25)));
}
