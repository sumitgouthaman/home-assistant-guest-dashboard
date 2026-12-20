use crate::models::{
    ActivityEntry, Dashboard, DashboardSummary, DeviceConfig, DeviceKind, SaveDashboardRequest,
    SaveDeviceRequest, SaveSectionRequest, Section,
};
use crate::security::{generate_secret_hex, hash_pin, normalize_host};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("not found")]
    NotFound,
    #[error("validation error: {0}")]
    Validation(String),
    #[error("hostname conflict: '{0}' is already assigned to another dashboard")]
    HostnameConflict(String),
}

pub struct Database {
    conn: Mutex<Connection>,
    pub session_secret: Vec<u8>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, DbError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let conn = Connection::open(path)?;
        Self::init_conn(conn)
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory()?;
        Self::init_conn(conn)
    }

    fn init_conn(conn: Connection) -> Result<Self, DbError> {
        conn.execute_batch(
            "
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS dashboards (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                hostnames TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                pin_hash TEXT,
                pin_version INTEGER NOT NULL DEFAULT 1,
                proxy_secret TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS sections (
                id TEXT PRIMARY KEY,
                dashboard_id TEXT NOT NULL REFERENCES dashboards(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                sort_order INTEGER NOT NULL,
                show_quick_actions INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS devices (
                id TEXT PRIMARY KEY,
                section_id TEXT NOT NULL REFERENCES sections(id) ON DELETE CASCADE,
                entity_id TEXT NOT NULL,
                kind TEXT NOT NULL,
                display_name TEXT NOT NULL,
                icon TEXT,
                sort_order INTEGER NOT NULL,
                skip_condition INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS activity_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                dashboard_id TEXT NOT NULL,
                dashboard_name TEXT NOT NULL,
                device_id TEXT,
                device_name TEXT NOT NULL,
                entity_id TEXT NOT NULL,
                action TEXT NOT NULL,
                details TEXT NOT NULL,
                client_ip TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_sections_dashboard ON sections(dashboard_id, sort_order);
            CREATE INDEX IF NOT EXISTS idx_devices_section ON devices(section_id, sort_order);
            CREATE INDEX IF NOT EXISTS idx_activity_ts ON activity_log(id DESC);
            ",
        )?;

        let has_skip_condition = {
            let mut stmt = conn.prepare("PRAGMA table_info(devices)")?;
            let cols = stmt.query_map([], |row| row.get::<_, String>(1))?;
            let mut found = false;
            for col in cols {
                if col? == "skip_condition" {
                    found = true;
                    break;
                }
            }
            found
        };
        if !has_skip_condition {
            conn.execute(
                "ALTER TABLE devices ADD COLUMN skip_condition INTEGER NOT NULL DEFAULT 1",
                [],
            )?;
        }

        let secret_hex: String = match conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'session_secret'",
                [],
                |row| row.get(0),
            )
            .optional()?
        {
            Some(s) => s,
            None => {
                let s = generate_secret_hex();
                conn.execute(
                    "INSERT INTO settings (key, value) VALUES ('session_secret', ?1)",
                    params![s],
                )?;
                s
            }
        };

        let session_secret = hex::decode(secret_hex).unwrap_or_else(|_| b"fallback-key".to_vec());

        Ok(Self {
            conn: Mutex::new(conn),
            session_secret,
        })
    }

    pub fn list_dashboards(&self) -> Result<Vec<DashboardSummary>, DbError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT d.id, d.name, d.hostnames, d.enabled, d.pin_hash, d.proxy_secret,
                    d.created_at, d.updated_at,
                    (SELECT COUNT(*) FROM sections s WHERE s.dashboard_id = d.id) as section_count,
                    (SELECT COUNT(*) FROM devices dv JOIN sections s ON s.id = dv.section_id WHERE s.dashboard_id = d.id) as device_count
             FROM dashboards d
             ORDER BY LOWER(d.name) ASC",
        )?;

        let rows = stmt.query_map([], |row| {
            let hostnames_json: String = row.get(2)?;
            let hostnames: Vec<String> = serde_json::from_str(&hostnames_json).unwrap_or_default();
            let pin_hash: Option<String> = row.get(4)?;
            let proxy_secret: Option<String> = row.get(5)?;
            Ok(DashboardSummary {
                id: row.get(0)?,
                name: row.get(1)?,
                hostnames,
                enabled: row.get::<_, i64>(3)? != 0,
                has_pin: pin_hash.is_some(),
                has_proxy_secret: proxy_secret.as_deref().is_some_and(|s| !s.is_empty()),
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
                section_count: row.get::<_, i64>(8)? as usize,
                device_count: row.get::<_, i64>(9)? as usize,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_dashboard(&self, id: &str) -> Result<Dashboard, DbError> {
        let conn = self.conn.lock().unwrap();
        Self::load_dashboard_locked(&conn, id)
    }

    pub fn find_dashboard_by_host(&self, raw_host: &str) -> Result<Option<Dashboard>, DbError> {
        let host = normalize_host(raw_host);
        if host.is_empty() {
            return Ok(None);
        }
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, hostnames FROM dashboards")?;
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let json: String = row.get(1)?;
            Ok((id, json))
        })?;

        let mut matched_id = None;
        for row in rows {
            let (id, json) = row?;
            let hosts: Vec<String> = serde_json::from_str(&json).unwrap_or_default();
            if hosts.iter().any(|h| normalize_host(h) == host) {
                matched_id = Some(id);
                break;
            }
        }

        match matched_id {
            Some(id) => Ok(Some(Self::load_dashboard_locked(&conn, &id)?)),
            None => Ok(None),
        }
    }

    pub fn create_dashboard(&self, req: SaveDashboardRequest) -> Result<Dashboard, DbError> {
        let name = req.name.trim().to_string();
        if name.is_empty() {
            return Err(DbError::Validation("Dashboard name is required".into()));
        }
        let hostnames = normalize_and_validate_hostnames(&req.hostnames)?;

        let mut conn = self.conn.lock().unwrap();
        Self::check_hostname_conflicts(&conn, &hostnames, None)?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let pin_hash = match req.pin.as_deref().map(str::trim) {
            Some(p) if !p.is_empty() => Some(hash_pin(p)),
            _ => None,
        };
        let proxy_secret = match req.proxy_secret.as_deref().map(str::trim) {
            Some(s) if !s.is_empty() => Some(s.to_string()),
            _ => None,
        };

        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO dashboards (id, name, hostnames, enabled, pin_hash, pin_version, proxy_secret, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?7, ?8)",
            params![
                id,
                name,
                serde_json::to_string(&hostnames).unwrap(),
                if req.enabled { 1 } else { 0 },
                pin_hash,
                proxy_secret,
                now,
                now
            ],
        )?;

        Self::replace_sections_tx(&tx, &id, &req.sections)?;
        tx.commit()?;

        Self::load_dashboard_locked(&conn, &id)
    }

    pub fn update_dashboard(
        &self,
        id: &str,
        req: SaveDashboardRequest,
    ) -> Result<Dashboard, DbError> {
        let name = req.name.trim().to_string();
        if name.is_empty() {
            return Err(DbError::Validation("Dashboard name is required".into()));
        }
        let hostnames = normalize_and_validate_hostnames(&req.hostnames)?;

        let mut conn = self.conn.lock().unwrap();
        let existing: Option<(Option<String>, i64, Option<String>)> = conn
            .query_row(
                "SELECT pin_hash, pin_version, proxy_secret FROM dashboards WHERE id = ?1",
                params![id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let Some((old_pin_hash, old_pin_version, old_proxy_secret)) = existing else {
            return Err(DbError::NotFound);
        };

        Self::check_hostname_conflicts(&conn, &hostnames, Some(id))?;

        let (new_pin_hash, new_pin_version) = match req.pin.as_deref().map(str::trim) {
            None => (old_pin_hash, old_pin_version),
            Some("") => (None, old_pin_version + 1),
            Some(p) => (Some(hash_pin(p)), old_pin_version + 1),
        };

        let new_proxy_secret = match req.proxy_secret.as_deref().map(str::trim) {
            None => old_proxy_secret,
            Some("") => None,
            Some(s) => Some(s.to_string()),
        };

        let now = Utc::now().to_rfc3339();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE dashboards
             SET name = ?1, hostnames = ?2, enabled = ?3, pin_hash = ?4, pin_version = ?5,
                 proxy_secret = ?6, updated_at = ?7
             WHERE id = ?8",
            params![
                name,
                serde_json::to_string(&hostnames).unwrap(),
                if req.enabled { 1 } else { 0 },
                new_pin_hash,
                new_pin_version,
                new_proxy_secret,
                now,
                id
            ],
        )?;

        Self::replace_sections_tx(&tx, id, &req.sections)?;
        tx.commit()?;

        Self::load_dashboard_locked(&conn, id)
    }

    pub fn set_dashboard_enabled(&self, id: &str, enabled: bool) -> Result<Dashboard, DbError> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        let changed = conn.execute(
            "UPDATE dashboards SET enabled = ?1, updated_at = ?2 WHERE id = ?3",
            params![if enabled { 1 } else { 0 }, now, id],
        )?;
        if changed == 0 {
            return Err(DbError::NotFound);
        }
        Self::load_dashboard_locked(&conn, id)
    }

    pub fn delete_dashboard(&self, id: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        let changed = conn.execute("DELETE FROM dashboards WHERE id = ?1", params![id])?;
        if changed == 0 {
            return Err(DbError::NotFound);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn log_activity(
        &self,
        dashboard_id: &str,
        dashboard_name: &str,
        device_id: Option<&str>,
        device_name: &str,
        entity_id: &str,
        action: &str,
        details: &serde_json::Value,
        client_ip: Option<&str>,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO activity_log (timestamp, dashboard_id, dashboard_name, device_id, device_name, entity_id, action, details, client_ip)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                now,
                dashboard_id,
                dashboard_name,
                device_id,
                device_name,
                entity_id,
                action,
                details.to_string(),
                client_ip
            ],
        )?;
        // Prune to latest 2,000 rows
        conn.execute(
            "DELETE FROM activity_log WHERE id NOT IN (SELECT id FROM activity_log ORDER BY id DESC LIMIT 2000)",
            [],
        )?;
        Ok(())
    }

    pub fn list_activity(
        &self,
        dashboard_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<ActivityEntry>, DbError> {
        let conn = self.conn.lock().unwrap();
        let lim = limit.clamp(1, 500) as i64;
        let mut out = Vec::new();
        if let Some(did) = dashboard_id.filter(|s| !s.is_empty()) {
            let mut stmt = conn.prepare(
                "SELECT id, timestamp, dashboard_id, dashboard_name, device_id, device_name, entity_id, action, details, client_ip
                 FROM activity_log WHERE dashboard_id = ?1 ORDER BY id DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![did, lim], map_activity_row)?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, timestamp, dashboard_id, dashboard_name, device_id, device_name, entity_id, action, details, client_ip
                 FROM activity_log ORDER BY id DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![lim], map_activity_row)?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    pub fn seed_mock_dashboard_if_empty(&self) -> Result<(), DbError> {
        if !self.list_dashboards()?.is_empty() {
            return Ok(());
        }
        let req = SaveDashboardRequest {
            name: "Guest Suite".into(),
            hostnames: vec![
                "guest.home.sumitgt.com".into(),
                "localhost".into(),
                "127.0.0.1".into(),
            ],
            enabled: true,
            pin: None,
            proxy_secret: None,
            sections: vec![
                SaveSectionRequest {
                    id: None,
                    name: "Guest Bedroom".into(),
                    show_quick_actions: true,
                    devices: vec![
                        SaveDeviceRequest {
                            id: None,
                            entity_id: "cover.guest_window_combined".into(),
                            kind: DeviceKind::TdbuBlind,
                            display_name: "Bedroom Window".into(),
                            icon: Some("tdbu".into()),
                            skip_condition: true,
                        },
                        SaveDeviceRequest {
                            id: None,
                            entity_id: "light.guest_bedside_lamp".into(),
                            kind: DeviceKind::Lamp,
                            display_name: "Bedside Lamp".into(),
                            icon: Some("lamp".into()),
                            skip_condition: true,
                        },
                        SaveDeviceRequest {
                            id: None,
                            entity_id: "light.reading_lamp".into(),
                            kind: DeviceKind::Lamp,
                            display_name: "Reading Lamp".into(),
                            icon: Some("lamp".into()),
                            skip_condition: true,
                        },
                        SaveDeviceRequest {
                            id: None,
                            entity_id: "switch.guest_fan_plug".into(),
                            kind: DeviceKind::SmartPlug,
                            display_name: "Box Fan".into(),
                            icon: Some("fan".into()),
                            skip_condition: true,
                        },
                        SaveDeviceRequest {
                            id: None,
                            entity_id: "automation.guest_goodnight".into(),
                            kind: DeviceKind::Automation,
                            display_name: "Goodnight Routine".into(),
                            icon: Some("moon".into()),
                            skip_condition: true,
                        },
                    ],
                },
                SaveSectionRequest {
                    id: None,
                    name: "Living Area".into(),
                    show_quick_actions: true,
                    devices: vec![
                        SaveDeviceRequest {
                            id: None,
                            entity_id: "cover.living_bay_window_combined".into(),
                            kind: DeviceKind::TdbuBlind,
                            display_name: "Bay Window".into(),
                            icon: Some("tdbu".into()),
                            skip_condition: true,
                        },
                        SaveDeviceRequest {
                            id: None,
                            entity_id: "cover.patio_roller_blind".into(),
                            kind: DeviceKind::Blind,
                            display_name: "Patio Shade".into(),
                            icon: Some("blinds".into()),
                            skip_condition: true,
                        },
                        SaveDeviceRequest {
                            id: None,
                            entity_id: "light.living_floor_lamp".into(),
                            kind: DeviceKind::Lamp,
                            display_name: "Floor Lamp".into(),
                            icon: Some("lamp".into()),
                            skip_condition: true,
                        },
                        SaveDeviceRequest {
                            id: None,
                            entity_id: "switch.coffee_maker_plug".into(),
                            kind: DeviceKind::SmartPlug,
                            display_name: "Espresso Maker".into(),
                            icon: Some("coffee".into()),
                            skip_condition: true,
                        },
                    ],
                },
            ],
        };
        let dash = self.create_dashboard(req)?;
        let _ = self.log_activity(
            &dash.id,
            &dash.name,
            None,
            "Demo Seed",
            "system",
            "dashboard_created",
            &serde_json::json!({ "mode": "mock" }),
            Some("127.0.0.1"),
        );
        Ok(())
    }

    fn load_dashboard_locked(conn: &Connection, id: &str) -> Result<Dashboard, DbError> {
        let row: Option<(String, String, String, i64, Option<String>, i64, Option<String>, String, String)> = conn
            .query_row(
                "SELECT id, name, hostnames, enabled, pin_hash, pin_version, proxy_secret, created_at, updated_at
                 FROM dashboards WHERE id = ?1",
                params![id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                        row.get(7)?,
                        row.get(8)?,
                    ))
                },
            )
            .optional()?;

        let Some((id, name, hostnames_json, enabled, pin_hash, pin_version, proxy_secret, created_at, updated_at)) = row
        else {
            return Err(DbError::NotFound);
        };
        let hostnames: Vec<String> = serde_json::from_str(&hostnames_json).unwrap_or_default();

        let mut sec_stmt = conn.prepare(
            "SELECT id, dashboard_id, name, sort_order, show_quick_actions
             FROM sections WHERE dashboard_id = ?1 ORDER BY sort_order ASC",
        )?;
        let sec_rows = sec_stmt.query_map(params![id], |row| {
            Ok(Section {
                id: row.get(0)?,
                dashboard_id: row.get(1)?,
                name: row.get(2)?,
                sort_order: row.get(3)?,
                show_quick_actions: row.get::<_, i64>(4)? != 0,
                devices: Vec::new(),
            })
        })?;
        let mut sections = Vec::new();
        for s in sec_rows {
            let mut sec = s?;
            let mut dev_stmt = conn.prepare(
                "SELECT id, section_id, entity_id, kind, display_name, icon, sort_order, skip_condition
                 FROM devices WHERE section_id = ?1 ORDER BY sort_order ASC",
            )?;
            let dev_rows = dev_stmt.query_map(params![sec.id], |row| {
                let kind_str: String = row.get(3)?;
                let kind = DeviceKind::parse(&kind_str).unwrap_or(DeviceKind::SmartPlug);
                Ok(DeviceConfig {
                    id: row.get(0)?,
                    section_id: row.get(1)?,
                    entity_id: row.get(2)?,
                    kind,
                    display_name: row.get(4)?,
                    icon: row.get(5)?,
                    sort_order: row.get(6)?,
                    skip_condition: row.get::<_, i64>(7)? != 0,
                })
            })?;
            for d in dev_rows {
                sec.devices.push(d?);
            }
            sections.push(sec);
        }

        Ok(Dashboard {
            id,
            name,
            hostnames,
            enabled: enabled != 0,
            has_pin: pin_hash.is_some(),
            pin_hash,
            pin_version,
            proxy_secret,
            sections,
            created_at,
            updated_at,
        })
    }

    fn check_hostname_conflicts(
        conn: &Connection,
        hostnames: &[String],
        exclude_dashboard_id: Option<&str>,
    ) -> Result<(), DbError> {
        let mut stmt = conn.prepare("SELECT id, hostnames FROM dashboards")?;
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let json: String = row.get(1)?;
            Ok((id, json))
        })?;

        let target: HashSet<&str> = hostnames.iter().map(|s| s.as_str()).collect();
        for row in rows {
            let (id, json) = row?;
            if exclude_dashboard_id == Some(id.as_str()) {
                continue;
            }
            let existing: Vec<String> = serde_json::from_str(&json).unwrap_or_default();
            for h in existing {
                let nh = normalize_host(&h);
                if target.contains(nh.as_str()) {
                    return Err(DbError::HostnameConflict(nh));
                }
            }
        }
        Ok(())
    }

    fn replace_sections_tx(
        tx: &rusqlite::Transaction<'_>,
        dashboard_id: &str,
        sections: &[SaveSectionRequest],
    ) -> Result<(), DbError> {
        tx.execute(
            "DELETE FROM sections WHERE dashboard_id = ?1",
            params![dashboard_id],
        )?;

        for (s_idx, sec) in sections.iter().enumerate() {
            let sec_name = sec.name.trim();
            if sec_name.is_empty() {
                return Err(DbError::Validation("Section name cannot be empty".into()));
            }
            let sec_id = sec
                .id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| Uuid::new_v4().to_string());
            tx.execute(
                "INSERT INTO sections (id, dashboard_id, name, sort_order, show_quick_actions)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    sec_id,
                    dashboard_id,
                    sec_name,
                    s_idx as i64,
                    if sec.show_quick_actions { 1 } else { 0 }
                ],
            )?;

            for (d_idx, dev) in sec.devices.iter().enumerate() {
                let entity_id = dev.entity_id.trim();
                let display_name = dev.display_name.trim();
                if entity_id.is_empty() || display_name.is_empty() {
                    return Err(DbError::Validation(
                        "Device entity_id and display_name are required".into(),
                    ));
                }
                if dev.kind == DeviceKind::Automation && !entity_id.starts_with("automation.") {
                    return Err(DbError::Validation(
                        "Automation devices must use an automation.* entity_id".into(),
                    ));
                }
                if entity_id.starts_with("automation.") && dev.kind != DeviceKind::Automation {
                    return Err(DbError::Validation(
                        "automation.* entities must use kind 'automation'".into(),
                    ));
                }
                let dev_id = dev
                    .id
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| Uuid::new_v4().to_string());
                tx.execute(
                    "INSERT INTO devices (id, section_id, entity_id, kind, display_name, icon, sort_order, skip_condition)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        dev_id,
                        sec_id,
                        entity_id,
                        dev.kind.as_str(),
                        display_name,
                        dev.icon.as_deref().filter(|s| !s.trim().is_empty()),
                        d_idx as i64,
                        if dev.skip_condition { 1 } else { 0 }
                    ],
                )?;
            }
        }
        Ok(())
    }
}

fn map_activity_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ActivityEntry> {
    let details_str: String = row.get(8)?;
    let details: serde_json::Value = serde_json::from_str(&details_str).unwrap_or(serde_json::json!({}));
    Ok(ActivityEntry {
        id: row.get(0)?,
        timestamp: row.get(1)?,
        dashboard_id: row.get(2)?,
        dashboard_name: row.get(3)?,
        device_id: row.get(4)?,
        device_name: row.get(5)?,
        entity_id: row.get(6)?,
        action: row.get(7)?,
        details,
        client_ip: row.get(9)?,
    })
}

fn normalize_and_validate_hostnames(raw: &[String]) -> Result<Vec<String>, DbError> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for h in raw {
        let stripped = h
            .trim()
            .trim_start_matches("https://")
            .trim_start_matches("http://");
        let host_part = stripped.split('/').next().unwrap_or("");
        let nh = normalize_host(host_part);
        if nh.is_empty() {
            continue;
        }
        if nh.contains(' ') {
            return Err(DbError::Validation(format!("Invalid hostname: '{h}'")));
        }
        if seen.insert(nh.clone()) {
            out.push(nh);
        }
    }
    if out.is_empty() {
        return Err(DbError::Validation(
            "At least one hostname is required (e.g. guest.home.sumitgt.com)".into(),
        ));
    }
    Ok(out)
}
