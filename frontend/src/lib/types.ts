export interface VaultItem {
  id: string;
  itemType: number;
  name: string;
  folderId: string | null;
  folderName: string | null;
  favorite: boolean;
  notes: string | null;
  username: string | null;
  password: string | null;
  totp: string | null;
  uris: string[];
  primaryDomain: string | null;
  revisionDate: string | null;
  creationDate: string | null;
  deletedDate: string | null;
  passwordRevisionDate: string | null;
  reprompt: number;
  organizationId: string | null;
}

export interface StatusResponse {
  connected: boolean;
  mode: 'disconnected' | 'vault' | 'demo';
  serverUrl: string | null;
  userEmail: string | null;
  permanentDelete: boolean;
  totalItems: number;
  loginItems: number;
  keptCount: number;
  skippedCount: number;
  deletedCount: number;
  remainingCount: number;
  duplicateExtraCount: number;
  bwCliAvailable: boolean;
  lastSyncedAt: string | null;
}

export interface ConnectRequest {
  serverUrl: string;
  authMethod: 'password' | 'apikey';
  email?: string;
  masterPassword: string;
  clientId?: string;
  clientSecret?: string;
  twoFactorMethod?: string;
  twoFactorCode?: string;
}

export interface TriageQueueResponse {
  items: VaultItem[];
  totalRemaining: number;
  totalVault: number;
  keptCount: number;
  deletedCount: number;
  skippedCount: number;
}

export interface TriageActionResponse {
  ok: boolean;
  itemId: string;
  decision: 'keep' | 'skip' | 'delete';
  permanent: boolean;
  message: string;
}

export interface DuplicateGroup {
  key: string;
  matchType: 'exact' | 'same_account';
  label: string;
  domain: string | null;
  username: string | null;
  recommendedKeepId: string;
  items: VaultItem[];
}

export interface DuplicatesResponse {
  groups: DuplicateGroup[];
  totalGroups: number;
  totalRedundantItems: number;
}

export interface EmailSummary {
  email: string;
  count: number;
  oldestDate: string | null;
  sampleSites: string[];
}

export interface DomainSummary {
  domain: string;
  count: number;
}

export interface BulkFacetsResponse {
  emails: EmailSummary[];
  emailDomains: DomainSummary[];
  totalItems: number;
}

export interface BulkPreviewResponse {
  count: number;
  items: VaultItem[];
}

export interface BulkDeleteResponse {
  deletedCount: number;
  failedIds: string[];
  permanent: boolean;
}

export interface HistoryEntry {
  id: number;
  itemId: string;
  itemName: string;
  username: string | null;
  domain: string | null;
  action: 'keep' | 'delete' | 'skip' | 'restore';
  reason: string | null;
  permanent: boolean;
  createdAt: string;
  canRestore: boolean;
}

export interface HistoryResponse {
  entries: HistoryEntry[];
  keptItems: VaultItem[];
}

export type ActiveTab = 'triage' | 'duplicates' | 'bulk' | 'history';
