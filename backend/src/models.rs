use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultItem {
    pub id: String,
    pub item_type: u8, // 1 = Login, 2 = Secure Note, 3 = Card, 4 = Identity
    pub name: String,
    pub folder_id: Option<String>,
    pub folder_name: Option<String>,
    pub favorite: bool,
    pub notes: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub totp: Option<String>,
    pub uris: Vec<String>,
    pub primary_domain: Option<String>,
    pub revision_date: Option<String>,
    pub creation_date: Option<String>,
    pub deleted_date: Option<String>,
    pub password_revision_date: Option<String>,
    pub reprompt: u8,
    pub organization_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TriageDecision {
    Keep,
    Skip,
    Delete,
}

impl TriageDecision {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Skip => "skip",
            Self::Delete => "delete",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "keep" => Some(Self::Keep),
            "skip" => Some(Self::Skip),
            "delete" => Some(Self::Delete),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusResponse {
    pub connected: bool,
    pub mode: String, // "disconnected" | "vault" | "demo"
    pub server_url: Option<String>,
    pub user_email: Option<String>,
    pub permanent_delete: bool,
    pub total_items: usize,
    pub login_items: usize,
    pub kept_count: usize,
    pub skipped_count: usize,
    pub deleted_count: usize,
    pub remaining_count: usize,
    pub duplicate_extra_count: usize,
    pub bw_cli_available: bool,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
    pub server_url: String,
    pub auth_method: String, // "password" | "apikey"
    pub email: Option<String>,
    pub master_password: String,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub two_factor_method: Option<String>, // "0" TOTP, "1" Email, "3" YubiKey
    pub two_factor_code: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsUpdateRequest {
    pub permanent_delete: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TriageQueueQuery {
    pub sort: Option<String>, // "oldest" | "newest" | "name" | "random" | "domain"
    pub search: Option<String>,
    pub include_skipped: Option<bool>,
    pub only_logins: Option<bool>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TriageQueueResponse {
    pub items: Vec<VaultItem>,
    pub total_remaining: usize,
    pub total_vault: usize,
    pub kept_count: usize,
    pub deleted_count: usize,
    pub skipped_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TriageActionRequest {
    pub item_id: String,
    pub decision: TriageDecision,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TriageActionResponse {
    pub ok: bool,
    pub item_id: String,
    pub decision: TriageDecision,
    pub permanent: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub key: String,
    pub match_type: String, // "exact" | "same_account"
    pub label: String,
    pub domain: Option<String>,
    pub username: Option<String>,
    pub recommended_keep_id: String,
    pub items: Vec<VaultItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicatesResponse {
    pub groups: Vec<DuplicateGroup>,
    pub total_groups: usize,
    pub total_redundant_items: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkDeleteRequest {
    pub item_ids: Vec<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkDeleteResponse {
    pub deleted_count: usize,
    pub failed_ids: Vec<String>,
    pub permanent: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkSearchQuery {
    pub email: Option<String>,
    pub email_domain: Option<String>,
    pub site_domain: Option<String>,
    pub keyword: Option<String>,
    pub older_than_years: Option<i64>,
    pub no_url: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailSummary {
    pub email: String,
    pub count: usize,
    pub oldest_date: Option<String>,
    pub sample_sites: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainSummary {
    pub domain: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkFacetsResponse {
    pub emails: Vec<EmailSummary>,
    pub email_domains: Vec<DomainSummary>,
    pub total_items: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    pub item_id: String,
    pub item_name: String,
    pub username: Option<String>,
    pub domain: Option<String>,
    pub action: String, // "keep" | "delete" | "skip" | "restore"
    pub reason: Option<String>,
    pub permanent: bool,
    pub created_at: String,
    pub can_restore: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryResponse {
    pub entries: Vec<HistoryEntry>,
    pub kept_items: Vec<VaultItem>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreRequest {
    pub item_id: String,
}
