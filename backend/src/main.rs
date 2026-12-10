mod analysis;
mod bw;
mod db;
mod demo;
mod models;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tracing_subscriber::EnvFilter;

use crate::analysis::{compute_bulk_facets, filter_bulk_items, find_duplicates};
use crate::bw::{VaultError, VaultMode, VaultService};
use crate::db::Database;
use crate::models::{
    BulkDeleteRequest, BulkDeleteResponse, BulkFacetsResponse, BulkSearchQuery, ConnectRequest,
    DuplicatesResponse, HistoryResponse, RestoreRequest, SettingsUpdateRequest, StatusResponse,
    TriageActionRequest, TriageActionResponse, TriageDecision, TriageQueueQuery,
    TriageQueueResponse, VaultItem,
};

struct AppState {
    vault: VaultService,
    db: Database,
}

type SharedState = Arc<AppState>;

struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn bad_request(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: msg.into(),
        }
    }

    fn internal(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: msg.into(),
        }
    }
}

impl From<VaultError> for ApiError {
    fn from(err: VaultError) -> Self {
        let status = match err {
            VaultError::NotConnected => StatusCode::UNAUTHORIZED,
            VaultError::AuthFailed(_) => StatusCode::UNAUTHORIZED,
            VaultError::CliMissing => StatusCode::SERVICE_UNAVAILABLE,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        Self {
            status,
            message: err.to_string(),
        }
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(err: rusqlite::Error) -> Self {
        Self::internal(format!("Database error: {}", err))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("bitwardenmaid=info,tower_http=info")),
        )
        .init();

    let data_dir = std::env::var("MAID_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("./data"));
    let static_dir = std::env::var("MAID_STATIC_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("../frontend/dist"));
    let bind_addr = std::env::var("MAID_BIND").unwrap_or_else(|_| "0.0.0.0:3030".to_string());

    let db = Database::open(&data_dir.join("maid.db")).expect("Failed to initialize SQLite DB");
    let vault = VaultService::new(data_dir.join("bw-appdata"));

    let state = Arc::new(AppState { vault, db });

    let api_router = Router::new()
        .route("/status", get(get_status))
        .route("/connect", post(connect_vault))
        .route("/connect/demo", post(connect_demo))
        .route("/disconnect", post(disconnect_vault))
        .route("/sync", post(sync_vault))
        .route("/settings", post(update_settings))
        .route("/triage/queue", get(get_triage_queue))
        .route("/triage/action", post(post_triage_action))
        .route("/triage/reset", post(reset_triage))
        .route("/duplicates", get(get_duplicates))
        .route("/bulk/facets", get(get_bulk_facets))
        .route("/bulk/preview", get(preview_bulk))
        .route("/bulk/delete", post(bulk_delete))
        .route("/history", get(get_history))
        .route("/restore", post(restore_item))
        .route("/unkeep", post(unkeep_item))
        .with_state(state);

    let index_file = static_dir.join("index.html");
    let spa_service = ServeDir::new(&static_dir).not_found_service(ServeFile::new(index_file));

    let app = Router::new()
        .nest("/api", api_router)
        .fallback_service(spa_service)
        .layer(CorsLayer::permissive());

    let addr: SocketAddr = bind_addr.parse().expect("Invalid MAID_BIND address");
    tracing::info!("Bitwarden Maid listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind port");
    axum::serve(listener, app).await.expect("Server error");
}

async fn get_status(State(state): State<SharedState>) -> Result<Json<StatusResponse>, ApiError> {
    let (mode, server_url, user_email, last_synced_at, items) = state.vault.snapshot().await;
    let vault_key = state.vault.vault_key().await;
    let bw_cli_available = state.vault.is_bw_cli_available().await;
    let permanent_delete = state.db.get_permanent_delete();

    let decisions = if mode != VaultMode::Disconnected {
        state.db.get_decisions(&vault_key)?
    } else {
        Default::default()
    };

    let total_items = items.len();
    let login_items = items.iter().filter(|i| i.item_type == 1).count();
    let mut kept_count = 0usize;
    let mut skipped_count = 0usize;
    for item in &items {
        if let Some(dec) = decisions.get(&item.id) {
            match dec {
                TriageDecision::Keep => kept_count += 1,
                TriageDecision::Skip => skipped_count += 1,
                TriageDecision::Delete => {}
            }
        }
    }

    let deleted_count = if mode != VaultMode::Disconnected {
        state.db.count_active_deletes(&vault_key)?
    } else {
        0
    };

    let remaining_count = items
        .iter()
        .filter(|i| i.item_type == 1)
        .filter(|i| !matches!(decisions.get(&i.id), Some(TriageDecision::Keep) | Some(TriageDecision::Skip)))
        .count();

    let duplicate_extra_count = if mode != VaultMode::Disconnected {
        find_duplicates(&items).total_redundant_items
    } else {
        0
    };

    Ok(Json(StatusResponse {
        connected: mode != VaultMode::Disconnected,
        mode: mode.as_str().to_string(),
        server_url,
        user_email,
        permanent_delete,
        total_items,
        login_items,
        kept_count,
        skipped_count,
        deleted_count,
        remaining_count,
        duplicate_extra_count,
        bw_cli_available,
        last_synced_at,
    }))
}

async fn connect_vault(
    State(state): State<SharedState>,
    Json(req): Json<ConnectRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let count = state.vault.connect_vault(req).await?;
    Ok(Json(json!({ "ok": true, "itemCount": count })))
}

async fn connect_demo(State(state): State<SharedState>) -> Result<Json<serde_json::Value>, ApiError> {
    let count = state.vault.connect_demo().await?;
    // Reset demo triage state so each fresh demo starts clean
    let _ = state.db.clear_decisions("demo", None);
    Ok(Json(json!({ "ok": true, "itemCount": count })))
}

async fn disconnect_vault(State(state): State<SharedState>) -> Json<serde_json::Value> {
    state.vault.disconnect().await;
    Json(json!({ "ok": true }))
}

async fn sync_vault(State(state): State<SharedState>) -> Result<Json<serde_json::Value>, ApiError> {
    let count = state.vault.sync().await?;
    Ok(Json(json!({ "ok": true, "itemCount": count })))
}

async fn update_settings(
    State(state): State<SharedState>,
    Json(req): Json<SettingsUpdateRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if let Some(perm) = req.permanent_delete {
        state.db.set_permanent_delete(perm)?;
    }
    Ok(Json(json!({
        "ok": true,
        "permanentDelete": state.db.get_permanent_delete()
    })))
}

async fn get_triage_queue(
    State(state): State<SharedState>,
    Query(q): Query<TriageQueueQuery>,
) -> Result<Json<TriageQueueResponse>, ApiError> {
    let (mode, _, _, _, items) = state.vault.snapshot().await;
    if mode == VaultMode::Disconnected {
        return Err(VaultError::NotConnected.into());
    }

    let vault_key = state.vault.vault_key().await;
    let decisions = state.db.get_decisions(&vault_key)?;
    let only_logins = q.only_logins.unwrap_or(true);
    let include_skipped = q.include_skipped.unwrap_or(false);
    let search = q
        .search
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());

    let mut kept_count = 0usize;
    let mut skipped_count = 0usize;
    for item in &items {
        if only_logins && item.item_type != 1 {
            continue;
        }
        match decisions.get(&item.id) {
            Some(TriageDecision::Keep) => kept_count += 1,
            Some(TriageDecision::Skip) => skipped_count += 1,
            _ => {}
        }
    }

    let mut queue: Vec<VaultItem> = items
        .iter()
        .filter(|i| !only_logins || i.item_type == 1)
        .filter(|i| match decisions.get(&i.id) {
            Some(TriageDecision::Keep) => false,
            Some(TriageDecision::Skip) => include_skipped,
            _ => true,
        })
        .filter(|i| {
            if let Some(ref s) = search {
                i.name.to_lowercase().contains(s)
                    || i.username
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(s)
                    || i.primary_domain
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(s)
                    || i.folder_name
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(s)
            } else {
                true
            }
        })
        .cloned()
        .collect();

    let sort_mode = q.sort.as_deref().unwrap_or("oldest");
    match sort_mode {
        "newest" => queue.sort_by(|a, b| {
            let da = a.revision_date.as_deref().unwrap_or("");
            let db = b.revision_date.as_deref().unwrap_or("");
            db.cmp(da).then_with(|| a.name.cmp(&b.name))
        }),
        "name" => queue.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        "domain" => queue.sort_by(|a, b| {
            let da = a.primary_domain.as_deref().unwrap_or("zzz");
            let db = b.primary_domain.as_deref().unwrap_or("zzz");
            da.cmp(db).then_with(|| a.name.cmp(&b.name))
        }),
        "oldest" | _ => queue.sort_by(|a, b| {
            let da = a
                .revision_date
                .as_deref()
                .or(a.creation_date.as_deref())
                .unwrap_or("9999");
            let db = b
                .revision_date
                .as_deref()
                .or(b.creation_date.as_deref())
                .unwrap_or("9999");
            da.cmp(db).then_with(|| a.name.cmp(&b.name))
        }),
    }

    let total_remaining = queue.len();
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    queue.truncate(limit);

    let deleted_count = state.db.count_active_deletes(&vault_key)?;

    let total_vault = items
        .iter()
        .filter(|i| !only_logins || i.item_type == 1)
        .count();

    Ok(Json(TriageQueueResponse {
        items: queue,
        total_remaining,
        total_vault,
        kept_count,
        deleted_count,
        skipped_count,
    }))
}

async fn post_triage_action(
    State(state): State<SharedState>,
    Json(req): Json<TriageActionRequest>,
) -> Result<Json<TriageActionResponse>, ApiError> {
    let (mode, _, _, _, items) = state.vault.snapshot().await;
    if mode == VaultMode::Disconnected {
        return Err(VaultError::NotConnected.into());
    }

    let vault_key = state.vault.vault_key().await;
    let item = items
        .iter()
        .find(|i| i.id == req.item_id)
        .cloned()
        .ok_or_else(|| ApiError::bad_request("Item not found in vault"))?;

    match req.decision {
        TriageDecision::Keep => {
            state
                .db
                .set_decision(&vault_key, &req.item_id, &TriageDecision::Keep)?;
            state.db.record_history(
                &vault_key,
                &item.id,
                &item.name,
                item.username.as_deref(),
                item.primary_domain.as_deref(),
                "keep",
                Some("Triage keep"),
                false,
            )?;
            Ok(Json(TriageActionResponse {
                ok: true,
                item_id: req.item_id,
                decision: TriageDecision::Keep,
                permanent: false,
                message: format!("Kept {}", item.name),
            }))
        }
        TriageDecision::Skip => {
            state
                .db
                .set_decision(&vault_key, &req.item_id, &TriageDecision::Skip)?;
            Ok(Json(TriageActionResponse {
                ok: true,
                item_id: req.item_id,
                decision: TriageDecision::Skip,
                permanent: false,
                message: format!("Skipped {} for later", item.name),
            }))
        }
        TriageDecision::Delete => {
            let permanent = state.db.get_permanent_delete();
            let removed = state.vault.delete_item(&req.item_id, permanent).await?;
            state.db.remove_decision(&vault_key, &req.item_id)?;
            state.db.record_history(
                &vault_key,
                &removed.id,
                &removed.name,
                removed.username.as_deref(),
                removed.primary_domain.as_deref(),
                "delete",
                Some("Triage sweep"),
                permanent,
            )?;
            Ok(Json(TriageActionResponse {
                ok: true,
                item_id: req.item_id,
                decision: TriageDecision::Delete,
                permanent,
                message: if permanent {
                    format!("Permanently deleted {}", removed.name)
                } else {
                    format!("Moved {} to Trash", removed.name)
                },
            }))
        }
    }
}

#[derive(serde::Deserialize)]
struct ResetRequest {
    scope: Option<String>, // "skipped" | "all"
}

async fn reset_triage(
    State(state): State<SharedState>,
    Json(req): Json<ResetRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let vault_key = state.vault.vault_key().await;
    let scope = req.scope.as_deref().unwrap_or("skipped");
    if scope == "all" {
        state.db.clear_decisions(&vault_key, None)?;
    } else {
        state.db.clear_decisions(&vault_key, Some("skip"))?;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn get_duplicates(
    State(state): State<SharedState>,
) -> Result<Json<DuplicatesResponse>, ApiError> {
    let (mode, _, _, _, items) = state.vault.snapshot().await;
    if mode == VaultMode::Disconnected {
        return Err(VaultError::NotConnected.into());
    }
    Ok(Json(find_duplicates(&items)))
}

async fn get_bulk_facets(
    State(state): State<SharedState>,
) -> Result<Json<BulkFacetsResponse>, ApiError> {
    let (mode, _, _, _, items) = state.vault.snapshot().await;
    if mode == VaultMode::Disconnected {
        return Err(VaultError::NotConnected.into());
    }
    Ok(Json(compute_bulk_facets(&items)))
}

async fn preview_bulk(
    State(state): State<SharedState>,
    Query(q): Query<BulkSearchQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (mode, _, _, _, items) = state.vault.snapshot().await;
    if mode == VaultMode::Disconnected {
        return Err(VaultError::NotConnected.into());
    }
    let matched = filter_bulk_items(&items, &q);
    let count = matched.len();
    Ok(Json(json!({
        "count": count,
        "items": matched
    })))
}

async fn bulk_delete(
    State(state): State<SharedState>,
    Json(req): Json<BulkDeleteRequest>,
) -> Result<Json<BulkDeleteResponse>, ApiError> {
    let (mode, _, _, _, _) = state.vault.snapshot().await;
    if mode == VaultMode::Disconnected {
        return Err(VaultError::NotConnected.into());
    }

    let vault_key = state.vault.vault_key().await;
    let permanent = state.db.get_permanent_delete();
    let reason = req
        .reason
        .as_deref()
        .unwrap_or("Bulk cleanup");

    let mut deleted_count = 0usize;
    let mut failed_ids = Vec::new();

    for id in req.item_ids {
        match state.vault.delete_item(&id, permanent).await {
            Ok(removed) => {
                let _ = state.db.remove_decision(&vault_key, &id);
                let _ = state.db.record_history(
                    &vault_key,
                    &removed.id,
                    &removed.name,
                    removed.username.as_deref(),
                    removed.primary_domain.as_deref(),
                    "delete",
                    Some(reason),
                    permanent,
                );
                deleted_count += 1;
            }
            Err(_) => {
                failed_ids.push(id);
            }
        }
    }

    Ok(Json(BulkDeleteResponse {
        deleted_count,
        failed_ids,
        permanent,
    }))
}

async fn get_history(State(state): State<SharedState>) -> Result<Json<HistoryResponse>, ApiError> {
    let (mode, _, _, _, items) = state.vault.snapshot().await;
    if mode == VaultMode::Disconnected {
        return Err(VaultError::NotConnected.into());
    }
    let vault_key = state.vault.vault_key().await;
    let entries = state.db.get_history(&vault_key, 200)?;
    let decisions = state.db.get_decisions(&vault_key)?;
    let kept_items: Vec<VaultItem> = items
        .into_iter()
        .filter(|i| matches!(decisions.get(&i.id), Some(TriageDecision::Keep)))
        .collect();
    Ok(Json(HistoryResponse {
        entries,
        kept_items,
    }))
}

async fn restore_item(
    State(state): State<SharedState>,
    Json(req): Json<RestoreRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let vault_key = state.vault.vault_key().await;
    let restored = state.vault.restore_item(&req.item_id).await?;
    state.db.mark_restored(&vault_key, &req.item_id)?;
    let name = restored
        .as_ref()
        .map(|i| i.name.as_str())
        .unwrap_or("Item");
    state.db.record_history(
        &vault_key,
        &req.item_id,
        name,
        restored.as_ref().and_then(|i| i.username.as_deref()),
        restored.as_ref().and_then(|i| i.primary_domain.as_deref()),
        "restore",
        Some("Restored from Trash"),
        false,
    )?;
    Ok(Json(json!({ "ok": true, "item": restored })))
}

async fn unkeep_item(
    State(state): State<SharedState>,
    Json(req): Json<RestoreRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let vault_key = state.vault.vault_key().await;
    state.db.remove_decision(&vault_key, &req.item_id)?;
    Ok(Json(json!({ "ok": true })))
}
