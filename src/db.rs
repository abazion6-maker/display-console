//! Local persistence (SQLite) for console settings, video walls and the
//! client registry + connection history. The original kept these in the
//! Windows registry and an XML file (`DisplayClientList.xml`); we use a
//! single database file next to the app data so the console and any future
//! tools stay in sync without touching the system registry.

use rusqlite::{Connection, params};
use std::path::PathBuf;

pub const DB_FILE: &str = "display-console.db";

#[derive(Clone, Debug)]
pub struct SettingRow {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct ClientHistory {
    pub client_id: String,
    pub description: String,
    pub os: String,
    pub connection: String,
    pub first_seen: String,
    pub last_seen: String,
    pub session_count: u64,
}

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn open(dir: &PathBuf) -> Result<Self, String> {
        let path = if dir.as_os_str().is_empty() {
            PathBuf::from(DB_FILE)
        } else {
            dir.join(DB_FILE)
        };
        let conn = Connection::open(&path).map_err(|e| format!("open db: {e}"))?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|e| format!("journal mode: {e}"))?;
        let db = Db { conn };
        db.init()?;
        Ok(db)
    }

    fn init(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS walls (
                    index INTEGER PRIMARY KEY,
                    width INTEGER NOT NULL,
                    height INTEGER NOT NULL,
                    fps INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS clients (
                    client_id TEXT PRIMARY KEY,
                    description TEXT NOT NULL,
                    os TEXT NOT NULL,
                    connection TEXT NOT NULL,
                    display_mode TEXT NOT NULL,
                    connected INTEGER NOT NULL DEFAULT 0,
                    width INTEGER NOT NULL DEFAULT 0,
                    height INTEGER NOT NULL DEFAULT 0,
                    wall_index INTEGER,
                    first_seen TEXT NOT NULL,
                    last_seen TEXT NOT NULL,
                    session_count INTEGER NOT NULL DEFAULT 0
                );
                CREATE TABLE IF NOT EXISTS connection_history (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    client_id TEXT NOT NULL,
                    description TEXT NOT NULL,
                    connected_at TEXT NOT NULL,
                    disconnected_at TEXT,
                    reason TEXT
                );",
            )
            .map_err(|e| format!("init: {e}"))
    }

    // ---- settings ----

    pub fn setting_get(&self, key: &str, default: &str) -> String {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |r| r.get::<_, String>(0),
            )
            .unwrap_or_else(|_| default.to_string())
    }

    pub fn setting_set(&mut self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO settings(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|e| format!("setting_set {key}: {e}"))?;
        Ok(())
    }

    pub fn settings_all(&self) -> Vec<SettingRow> {
        let mut stmt = self
            .conn
            .prepare("SELECT key, value FROM settings")
            .ok()
            .expect("prepare settings");
        let rows = stmt
            .query_map([], |r| Ok(SettingRow { key: r.get(0)?, value: r.get(1)? }))
            .ok()
            .expect("query settings");
        rows.filter_map(|r| r.ok()).collect()
    }

    pub fn clear_settings(&mut self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM settings", [])
            .map_err(|e| format!("clear settings: {e}"))?;
        Ok(())
    }

    // ---- walls ----

    pub fn walls_load(&self) -> Vec<(i64, i64, i64, i64)> {
        let mut stmt = self
            .conn
            .prepare("SELECT index, width, height, fps FROM walls ORDER BY index")
            .ok()
            .expect("prepare walls");
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))
            .ok()
            .expect("query walls");
        rows.filter_map(|r| r.ok()).collect()
    }

    pub fn wall_upsert(&mut self, index: i64, width: i64, height: i64, fps: i64) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO walls(index, width, height, fps) VALUES(?1, ?2, ?3, ?4)
                 ON CONFLICT(index) DO UPDATE SET width = excluded.width, height = excluded.height, fps = excluded.fps",
                params![index, width, height, fps],
            )
            .map_err(|e| format!("wall_upsert: {e}"))?;
        Ok(())
    }

    pub fn walls_clear(&mut self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM walls", [])
            .map_err(|e| format!("walls_clear: {e}"))?;
        Ok(())
    }

    // ---- clients ----

    pub fn clients_load(&self) -> Vec<(String, String, String, String, String, bool, u32, u32, Option<i64>, String, String, u64)> {
        let mut stmt = self
            .conn
            .prepare("SELECT client_id, description, os, connection, display_mode, connected, width, height, wall_index, first_seen, last_seen, session_count FROM clients")
            .ok()
            .expect("prepare clients");
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, bool>(5)?,
                    r.get::<_, u32>(6)?,
                    r.get::<_, u32>(7)?,
                    r.get::<_, Option<i64>>(8)?,
                    r.get::<_, String>(9)?,
                    r.get::<_, String>(10)?,
                    r.get::<_, u64>(11)?,
                ))
            })
            .ok()
            .expect("query clients");
        rows.filter_map(|r| r.ok()).collect()
    }

    pub fn client_upsert(&mut self, c: &super::model::Client, now: &str) -> Result<(), String> {
        let wall = c.wall.map(|w| w as i64);
        let conn = &self.conn;
        conn.execute(
            "INSERT INTO clients(client_id, description, os, connection, display_mode, connected, width, height, wall_index, first_seen, last_seen, session_count)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10, 1)
             ON CONFLICT(client_id) DO UPDATE SET
                description = excluded.description,
                os = excluded.os,
                connection = excluded.connection,
                display_mode = excluded.display_mode,
                connected = excluded.connected,
                width = excluded.width,
                height = excluded.height,
                wall_index = excluded.wall_index,
                last_seen = excluded.last_seen,
                session_count = clients.session_count + 1",
            params![
                c.id,
                c.description,
                c.os.label(),
                c.conn.label(),
                c.display_mode.label(),
                c.connected,
                c.width,
                c.height,
                wall,
                now,
            ],
        )
        .map_err(|e| format!("client_upsert: {e}"))?;
        Ok(())
    }

    pub fn clients_delete(&mut self, ids: &[String]) -> Result<(), String> {
        for id in ids {
            self.conn
                .execute("DELETE FROM clients WHERE client_id = ?1", params![id])
                .map_err(|e| format!("client_delete: {e}"))?;
        }
        Ok(())
    }

    pub fn clients_clear(&mut self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM clients", [])
            .map_err(|e| format!("clients_clear: {e}"))?;
        Ok(())
    }

    // ---- history ----

    pub fn history_push(
        &mut self,
        client_id: &str,
        description: &str,
        connected_at: &str,
        disconnected_at: Option<&str>,
        reason: &str,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO connection_history(client_id, description, connected_at, disconnected_at, reason)
                 VALUES(?1, ?2, ?3, ?4, ?5)",
                params![client_id, description, connected_at, disconnected_at, reason],
            )
            .map_err(|e| format!("history_push: {e}"))?;
        Ok(())
    }

    pub fn history_all(&self) -> Vec<(i64, String, String, String, Option<String>, String)> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, client_id, description, connected_at, disconnected_at, reason FROM connection_history ORDER BY id DESC LIMIT 500")
            .ok()
            .expect("prepare history");
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, String>(5)?,
                ))
            })
            .ok()
            .expect("query history");
        rows.filter_map(|r| r.ok()).collect()
    }
}
