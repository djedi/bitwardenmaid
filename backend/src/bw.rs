use std::collections::HashMap;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use chrono::Utc;
use reqwest::Client;
use serde::Deserialize;
use thiserror::Error;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

use crate::analysis::extract_domain;
use crate::demo::generate_demo_items;
use crate::models::{ConnectRequest, VaultItem};

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("Bitwarden CLI (`bw`) is not installed or not in PATH")]
    CliMissing,
    #[error("Vault is not connected")]
    NotConnected,
    #[error("Authentication failed: {0}")]
    AuthFailed(String),
    #[error("Vault operation failed: {0}")]
    OperationFailed(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VaultMode {
    Disconnected,
    Vault,
    Demo,
}

impl VaultMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Disconnected => "disconnected",
            Self::Vault => "vault",
            Self::Demo => "demo",
        }
    }
}

struct VaultInner {
    mode: VaultMode,
    server_url: Option<String>,
    user_email: Option<String>,
    items: Vec<VaultItem>,
    /// Soft-deleted demo items kept so Undo / Restore works seamlessly in Demo mode
    demo_trash: HashMap<String, VaultItem>,
    serve_child: Option<Child>,
    serve_port: Option<u16>,
    last_synced_at: Option<String>,
}

pub struct VaultService {
    appdata_dir: PathBuf,
    http: Client,
    inner: Mutex<VaultInner>,
}

impl Drop for VaultService {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.inner.try_lock() {
            if let Some(mut child) = guard.serve_child.take() {
                let _ = child.start_kill();
            }
        }
    }
}

#[derive(Debug, Deserialize)]
struct BwServeEnvelope<T> {
    success: bool,
    data: Option<T>,
    message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BwListData<T> {
    data: Vec<T>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BwRawFolder {
    id: Option<String>,
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BwRawUri {
    uri: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BwRawLogin {
    username: Option<String>,
    password: Option<String>,
    totp: Option<String>,
    uris: Option<Vec<BwRawUri>>,
    password_revision_date: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BwRawItem {
    id: String,
    #[serde(rename = "type")]
    item_type: u8,
    name: String,
    folder_id: Option<String>,
    favorite: Option<bool>,
    notes: Option<String>,
    login: Option<BwRawLogin>,
    revision_date: Option<String>,
    creation_date: Option<String>,
    deleted_date: Option<String>,
    reprompt: Option<u8>,
    organization_id: Option<String>,
}

fn find_free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(18087)
}

impl VaultService {
    pub fn new(appdata_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&appdata_dir);
        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("reqwest client");
        Self {
            appdata_dir,
            http,
            inner: Mutex::new(VaultInner {
                mode: VaultMode::Disconnected,
                server_url: None,
                user_email: None,
                items: Vec::new(),
                demo_trash: HashMap::new(),
                serve_child: None,
                serve_port: None,
                last_synced_at: None,
            }),
        }
    }

    pub async fn is_bw_cli_available(&self) -> bool {
        Command::new("bw")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false)
    }

    pub async fn vault_key(&self) -> String {
        let inner = self.inner.lock().await;
        match inner.mode {
            VaultMode::Demo => "demo".to_string(),
            VaultMode::Vault => {
                let server = inner.server_url.as_deref().unwrap_or("default");
                let user = inner.user_email.as_deref().unwrap_or("user");
                format!("{}::{}", server, user)
            }
            VaultMode::Disconnected => "disconnected".to_string(),
        }
    }

    pub async fn snapshot(&self) -> (VaultMode, Option<String>, Option<String>, Option<String>, Vec<VaultItem>) {
        let inner = self.inner.lock().await;
        (
            inner.mode.clone(),
            inner.server_url.clone(),
            inner.user_email.clone(),
            inner.last_synced_at.clone(),
            inner.items.clone(),
        )
    }

    pub async fn connect_demo(&self) -> Result<usize, VaultError> {
        let mut inner = self.inner.lock().await;
        Self::stop_serve(&mut inner).await;
        let items = generate_demo_items();
        let count = items.len();
        inner.mode = VaultMode::Demo;
        inner.server_url = Some("https://demo.vaultwarden.local".to_string());
        inner.user_email = Some("dustin@demo.local".to_string());
        inner.items = items;
        inner.demo_trash.clear();
        inner.last_synced_at = Some(Utc::now().to_rfc3339());
        Ok(count)
    }

    pub async fn connect_vault(&self, req: ConnectRequest) -> Result<usize, VaultError> {
        if !self.is_bw_cli_available().await {
            return Err(VaultError::CliMissing);
        }

        let server_url = req.server_url.trim().trim_end_matches('/').to_string();
        if server_url.is_empty() {
            return Err(VaultError::AuthFailed("Server URL is required".to_string()));
        }
        if req.master_password.is_empty() {
            return Err(VaultError::AuthFailed("Master password is required".to_string()));
        }

        // Stop any existing bw serve process first
        {
            let mut inner = self.inner.lock().await;
            Self::stop_serve(&mut inner).await;
        }

        // 1. Clean logout (ignore failure if not logged in)
        let _ = self.run_bw(&["logout"], &[]).await;

        // 2. Configure server URL (Vaultwarden or Bitwarden cloud)
        self.run_bw(&["config", "server", &server_url], &[])
            .await
            .map_err(|e| VaultError::AuthFailed(format!("Failed to set server URL: {}", e)))?;

        // 3. Authenticate and obtain BW_SESSION
        let (session_key, display_user) = if req.auth_method == "apikey" {
            let client_id = req
                .client_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| VaultError::AuthFailed("Client ID is required for API key login".into()))?;
            let client_secret = req
                .client_secret
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| VaultError::AuthFailed("Client Secret is required for API key login".into()))?;

            self.run_bw(
                &["login", "--apikey"],
                &[("BW_CLIENTID", client_id), ("BW_CLIENTSECRET", client_secret)],
            )
            .await
            .map_err(|e| VaultError::AuthFailed(format!("API key login failed: {}", e)))?;

            let session = self
                .run_bw(
                    &["unlock", "--passwordenv", "BW_PASSWORD", "--raw"],
                    &[("BW_PASSWORD", &req.master_password)],
                )
                .await
                .map_err(|e| VaultError::AuthFailed(format!("Failed to unlock vault: {}", e)))?;

            let user_label = req
                .email
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(client_id)
                .to_string();

            (session.trim().to_string(), user_label)
        } else {
            let email = req
                .email
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| VaultError::AuthFailed("Email is required".into()))?;

            let mut args: Vec<String> = vec![
                "login".into(),
                email.into(),
                "--passwordenv".into(),
                "BW_PASSWORD".into(),
                "--raw".into(),
            ];

            if let Some(code) = req
                .two_factor_code
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let method = req
                    .two_factor_method
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("0");
                args.push("--method".into());
                args.push(method.into());
                args.push("--code".into());
                args.push(code.into());
            }

            let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let session = self
                .run_bw(&arg_refs, &[("BW_PASSWORD", &req.master_password)])
                .await
                .map_err(|e| VaultError::AuthFailed(e))?;

            (session.trim().to_string(), email.to_string())
        };

        if session_key.is_empty() {
            return Err(VaultError::AuthFailed(
                "Did not receive a vault session key from Bitwarden CLI".into(),
            ));
        }

        // 4. Spawn `bw serve` on a free local port
        let port = find_free_port();
        let mut child = Command::new("bw")
            .args(["serve", "--hostname", "127.0.0.1", "--port", &port.to_string()])
            .env("BITWARDENCLI_APPDATA_DIR", &self.appdata_dir)
            .env("BW_SESSION", &session_key)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;

        // Wait until `bw serve` is ready
        let status_url = format!("http://127.0.0.1:{}/status", port);
        let mut ready = false;
        for _ in 0..40 {
            if let Ok(Some(exit)) = child.try_wait() {
                return Err(VaultError::OperationFailed(format!(
                    "bw serve exited early with status {}",
                    exit
                )));
            }
            if let Ok(resp) = self.http.get(&status_url).send().await {
                if resp.status().is_success() {
                    ready = true;
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }

        if !ready {
            let _ = child.kill().await;
            return Err(VaultError::OperationFailed(
                "Timed out waiting for local Bitwarden API server (`bw serve`)".into(),
            ));
        }

        // Sync & load items
        let _ = self
            .http
            .post(format!("http://127.0.0.1:{}/sync", port))
            .send()
            .await;

        let items = self.fetch_items_from_serve(port).await?;
        let count = items.len();

        let mut inner = self.inner.lock().await;
        inner.mode = VaultMode::Vault;
        inner.server_url = Some(server_url);
        inner.user_email = Some(display_user);
        inner.items = items;
        inner.serve_child = Some(child);
        inner.serve_port = Some(port);
        inner.last_synced_at = Some(Utc::now().to_rfc3339());

        Ok(count)
    }

    pub async fn sync(&self) -> Result<usize, VaultError> {
        let (mode, port) = {
            let inner = self.inner.lock().await;
            (inner.mode.clone(), inner.serve_port)
        };

        match mode {
            VaultMode::Disconnected => Err(VaultError::NotConnected),
            VaultMode::Demo => {
                let mut inner = self.inner.lock().await;
                inner.last_synced_at = Some(Utc::now().to_rfc3339());
                Ok(inner.items.len())
            }
            VaultMode::Vault => {
                let port = port.ok_or(VaultError::NotConnected)?;
                let resp = self
                    .http
                    .post(format!("http://127.0.0.1:{}/sync", port))
                    .send()
                    .await?;
                if !resp.status().is_success() {
                    return Err(VaultError::OperationFailed("Vault sync failed".into()));
                }
                let items = self.fetch_items_from_serve(port).await?;
                let count = items.len();
                let mut inner = self.inner.lock().await;
                inner.items = items;
                inner.last_synced_at = Some(Utc::now().to_rfc3339());
                Ok(count)
            }
        }
    }

    pub async fn delete_item(&self, item_id: &str, permanent: bool) -> Result<VaultItem, VaultError> {
        let (mode, port) = {
            let inner = self.inner.lock().await;
            (inner.mode.clone(), inner.serve_port)
        };

        match mode {
            VaultMode::Disconnected => Err(VaultError::NotConnected),
            VaultMode::Demo => {
                let mut inner = self.inner.lock().await;
                let pos = inner
                    .items
                    .iter()
                    .position(|i| i.id == item_id)
                    .ok_or_else(|| VaultError::OperationFailed("Item not found".into()))?;
                let removed = inner.items.remove(pos);
                if !permanent {
                    inner.demo_trash.insert(item_id.to_string(), removed.clone());
                }
                Ok(removed)
            }
            VaultMode::Vault => {
                let port = port.ok_or(VaultError::NotConnected)?;
                let url = if permanent {
                    format!("http://127.0.0.1:{}/object/item/{}?permanent=true", port, item_id)
                } else {
                    format!("http://127.0.0.1:{}/object/item/{}", port, item_id)
                };
                let resp = self.http.delete(&url).send().await?;
                if !resp.status().is_success() {
                    let body = resp.text().await.unwrap_or_default();
                    return Err(VaultError::OperationFailed(format!(
                        "Bitwarden delete failed: {}",
                        body
                    )));
                }
                let mut inner = self.inner.lock().await;
                let removed = if let Some(pos) = inner.items.iter().position(|i| i.id == item_id) {
                    inner.items.remove(pos)
                } else {
                    return Err(VaultError::OperationFailed("Item not found in cache".into()));
                };
                Ok(removed)
            }
        }
    }

    pub async fn restore_item(&self, item_id: &str) -> Result<Option<VaultItem>, VaultError> {
        let (mode, port) = {
            let inner = self.inner.lock().await;
            (inner.mode.clone(), inner.serve_port)
        };

        match mode {
            VaultMode::Disconnected => Err(VaultError::NotConnected),
            VaultMode::Demo => {
                let mut inner = self.inner.lock().await;
                if let Some(restored) = inner.demo_trash.remove(item_id) {
                    inner.items.push(restored.clone());
                    Ok(Some(restored))
                } else {
                    Err(VaultError::OperationFailed(
                        "Item is not in trash (may have been permanently deleted)".into(),
                    ))
                }
            }
            VaultMode::Vault => {
                let port = port.ok_or(VaultError::NotConnected)?;
                let resp = self
                    .http
                    .post(format!("http://127.0.0.1:{}/restore/item/{}", port, item_id))
                    .send()
                    .await?;
                if !resp.status().is_success() {
                    let body = resp.text().await.unwrap_or_default();
                    return Err(VaultError::OperationFailed(format!(
                        "Bitwarden restore failed: {}",
                        body
                    )));
                }
                let items = self.fetch_items_from_serve(port).await?;
                let restored = items.iter().find(|i| i.id == item_id).cloned();
                let mut inner = self.inner.lock().await;
                inner.items = items;
                Ok(restored)
            }
        }
    }

    pub async fn disconnect(&self) {
        let was_vault = {
            let mut inner = self.inner.lock().await;
            let was = inner.mode == VaultMode::Vault;
            Self::stop_serve(&mut inner).await;
            inner.mode = VaultMode::Disconnected;
            inner.server_url = None;
            inner.user_email = None;
            inner.items.clear();
            inner.demo_trash.clear();
            inner.last_synced_at = None;
            was
        };
        if was_vault {
            let _ = self.run_bw(&["lock"], &[]).await;
            let _ = self.run_bw(&["logout"], &[]).await;
        }
    }

    async fn stop_serve(inner: &mut VaultInner) {
        if let Some(mut child) = inner.serve_child.take() {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
        inner.serve_port = None;
    }

    async fn run_bw(&self, args: &[&str], envs: &[(&str, &str)]) -> Result<String, String> {
        let mut cmd = Command::new("bw");
        cmd.args(args)
            .env("BITWARDENCLI_APPDATA_DIR", &self.appdata_dir)
            .env("BW_NOINTERACTION", "true")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        for (k, v) in envs {
            cmd.env(k, v);
        }

        let output = cmd
            .output()
            .await
            .map_err(|e| format!("Failed to invoke bw CLI: {}", e))?;

        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let msg = if !stderr.is_empty() { stderr } else { stdout };
            Err(if msg.is_empty() {
                format!("bw exited with code {:?}", output.status.code())
            } else {
                msg
            })
        }
    }

    async fn fetch_items_from_serve(&self, port: u16) -> Result<Vec<VaultItem>, VaultError> {
        // Fetch folders map first (best effort)
        let mut folder_map: HashMap<String, String> = HashMap::new();
        if let Ok(resp) = self
            .http
            .get(format!("http://127.0.0.1:{}/list/object/folders", port))
            .send()
            .await
        {
            if let Ok(env) = resp.json::<BwServeEnvelope<BwListData<BwRawFolder>>>().await {
                if let Some(list) = env.data {
                    for f in list.data {
                        if let Some(id) = f.id {
                            folder_map.insert(id, f.name);
                        }
                    }
                }
            }
        }

        // Fetch items
        let resp = self
            .http
            .get(format!("http://127.0.0.1:{}/list/object/items", port))
            .send()
            .await?;

        let env: BwServeEnvelope<BwListData<BwRawItem>> = resp.json().await?;
        if !env.success {
            return Err(VaultError::OperationFailed(
                env.message.unwrap_or_else(|| "Failed to list items".into()),
            ));
        }

        let raw_items = env.data.map(|d| d.data).unwrap_or_default();
        let items: Vec<VaultItem> = raw_items
            .into_iter()
            .filter(|r| r.deleted_date.is_none())
            .map(|r| {
                let folder_name = r
                    .folder_id
                    .as_ref()
                    .and_then(|fid| folder_map.get(fid).cloned());
                let (username, password, totp, uris, password_revision_date) = match r.login {
                    Some(login) => {
                        let uris: Vec<String> = login
                            .uris
                            .unwrap_or_default()
                            .into_iter()
                            .filter_map(|u| u.uri)
                            .filter(|s| !s.trim().is_empty())
                            .collect();
                        (
                            login.username,
                            login.password,
                            login.totp,
                            uris,
                            login.password_revision_date,
                        )
                    }
                    None => (None, None, None, Vec::new(), None),
                };
                let primary_domain = uris.first().and_then(|u| extract_domain(u));
                VaultItem {
                    id: r.id,
                    item_type: r.item_type,
                    name: r.name,
                    folder_id: r.folder_id,
                    folder_name,
                    favorite: r.favorite.unwrap_or(false),
                    notes: r.notes,
                    username,
                    password,
                    totp,
                    uris,
                    primary_domain,
                    revision_date: r.revision_date,
                    creation_date: r.creation_date,
                    deleted_date: r.deleted_date,
                    password_revision_date,
                    reprompt: r.reprompt.unwrap_or(0),
                    organization_id: r.organization_id,
                }
            })
            .collect();

        Ok(items)
    }
}
