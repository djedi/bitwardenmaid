use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{Connection, params};

use crate::models::{HistoryEntry, TriageDecision};

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, rusqlite::Error> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS triage_decisions (
                vault_key TEXT NOT NULL,
                item_id TEXT NOT NULL,
                decision TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                PRIMARY KEY (vault_key, item_id)
            );
            CREATE TABLE IF NOT EXISTS action_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                vault_key TEXT NOT NULL,
                item_id TEXT NOT NULL,
                item_name TEXT NOT NULL,
                username TEXT,
                domain TEXT,
                action TEXT NOT NULL,
                reason TEXT,
                permanent INTEGER NOT NULL DEFAULT 0,
                restored INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn set_decision(
        &self,
        vault_key: &str,
        item_id: &str,
        decision: &TriageDecision,
    ) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO triage_decisions (vault_key, item_id, decision, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(vault_key, item_id) DO UPDATE SET decision = excluded.decision, updated_at = excluded.updated_at",
            params![vault_key, item_id, decision.as_str(), now],
        )?;
        Ok(())
    }

    pub fn remove_decision(&self, vault_key: &str, item_id: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM triage_decisions WHERE vault_key = ?1 AND item_id = ?2",
            params![vault_key, item_id],
        )?;
        Ok(())
    }

    pub fn clear_decisions(&self, vault_key: &str, only_decision: Option<&str>) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        if let Some(dec) = only_decision {
            conn.execute(
                "DELETE FROM triage_decisions WHERE vault_key = ?1 AND decision = ?2",
                params![vault_key, dec],
            )?;
        } else {
            conn.execute(
                "DELETE FROM triage_decisions WHERE vault_key = ?1",
                params![vault_key],
            )?;
            conn.execute(
                "DELETE FROM action_history WHERE vault_key = ?1",
                params![vault_key],
            )?;
        }
        Ok(())
    }

    pub fn count_active_deletes(&self, vault_key: &str) -> Result<usize, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM action_history WHERE vault_key = ?1 AND action = 'delete' AND restored = 0",
            params![vault_key],
            |row| row.get(0),
        )?;
        Ok(count.max(0) as usize)
    }

    pub fn get_decisions(&self, vault_key: &str) -> Result<HashMap<String, TriageDecision>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT item_id, decision FROM triage_decisions WHERE vault_key = ?1",
        )?;
        let rows = stmt.query_map(params![vault_key], |row| {
            let item_id: String = row.get(0)?;
            let decision_str: String = row.get(1)?;
            Ok((item_id, decision_str))
        })?;

        let mut map = HashMap::new();
        for row in rows.flatten() {
            if let Some(dec) = TriageDecision::from_str(&row.1) {
                map.insert(row.0, dec);
            }
        }
        Ok(map)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_history(
        &self,
        vault_key: &str,
        item_id: &str,
        item_name: &str,
        username: Option<&str>,
        domain: Option<&str>,
        action: &str,
        reason: Option<&str>,
        permanent: bool,
    ) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO action_history (vault_key, item_id, item_name, username, domain, action, reason, permanent, restored, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9)",
            params![
                vault_key,
                item_id,
                item_name,
                username,
                domain,
                action,
                reason,
                if permanent { 1 } else { 0 },
                now
            ],
        )?;
        Ok(())
    }

    pub fn mark_restored(&self, vault_key: &str, item_id: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE action_history SET restored = 1 WHERE vault_key = ?1 AND item_id = ?2 AND action = 'delete'",
            params![vault_key, item_id],
        )?;
        Ok(())
    }

    pub fn get_history(&self, vault_key: &str, limit: usize) -> Result<Vec<HistoryEntry>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, item_id, item_name, username, domain, action, reason, permanent, restored, created_at
             FROM action_history
             WHERE vault_key = ?1
             ORDER BY id DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![vault_key, limit as i64], |row| {
            let action: String = row.get(5)?;
            let permanent: i64 = row.get(7)?;
            let restored: i64 = row.get(8)?;
            Ok(HistoryEntry {
                id: row.get(0)?,
                item_id: row.get(1)?,
                item_name: row.get(2)?,
                username: row.get(3)?,
                domain: row.get(4)?,
                can_restore: action == "delete" && permanent == 0 && restored == 0,
                action,
                reason: row.get(6)?,
                permanent: permanent != 0,
                created_at: row.get(9)?,
            })
        })?;
        Ok(rows.flatten().collect())
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_permanent_delete(&self) -> bool {
        self.get_setting("permanent_delete")
            .map(|v| v == "true")
            .unwrap_or(false)
    }

    pub fn set_permanent_delete(&self, permanent: bool) -> Result<(), rusqlite::Error> {
        self.set_setting("permanent_delete", if permanent { "true" } else { "false" })
    }
}
