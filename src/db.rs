//! Local SQLite persistence for HKM DISPLAY CONSOLE settings, video walls,
//! connected/historical viewer records, and session history.

use rusqlite::{params, Connection};
use std::path::Path;

pub const DB_FILE: &str = "display-console.db";

const DPAPI_SECRET_PREFIX: &str = "dpapi:v1:";

/// Protect an access code before it is persisted. Windows builds use current-user DPAPI;
/// non-Windows builds retain the value so development and protocol tests remain portable.
pub fn protect_secret(value: &str) -> Result<String, String> {
    #[cfg(windows)]
    {
        let encrypted = dpapi_protect(value.as_bytes())?;
        return Ok(format!("{DPAPI_SECRET_PREFIX}{}", encode_hex(&encrypted)));
    }
    #[cfg(not(windows))]
    {
        Ok(value.to_string())
    }
}

/// Unprotect a stored access code, accepting the legacy plaintext DB format for migration.
pub fn unprotect_secret(value: &str) -> Result<String, String> {
    let Some(encoded) = value.strip_prefix(DPAPI_SECRET_PREFIX) else {
        return Ok(value.to_string());
    };
    let encrypted = decode_hex(encoded)?;
    #[cfg(windows)]
    {
        let plain = dpapi_unprotect(&encrypted)?;
        String::from_utf8(plain).map_err(|e| format!("saved access code is not valid UTF-8: {e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = encrypted;
        Err("this access code was protected by Windows DPAPI and can only be opened by its Windows user account".to_string())
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn decode_hex(text: &str) -> Result<Vec<u8>, String> {
    if text.len() % 2 != 0 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("saved access code has an invalid protected representation".to_string());
    }
    text.as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let hex = std::str::from_utf8(pair).map_err(|e| e.to_string())?;
            u8::from_str_radix(hex, 16).map_err(|e| e.to_string())
        })
        .collect()
}

#[cfg(windows)]
fn dpapi_protect(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use std::ffi::c_void;
    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }
    #[link(name = "Crypt32")]
    unsafe extern "system" {
        fn CryptProtectData(
            input: *const DataBlob,
            description: *const u16,
            entropy: *const DataBlob,
            reserved: *mut c_void,
            prompt: *mut c_void,
            flags: u32,
            output: *mut DataBlob,
        ) -> i32;
    }
    #[link(name = "Kernel32")]
    unsafe extern "system" {
        fn LocalFree(memory: *mut c_void) -> *mut c_void;
    }
    if bytes.len() > u32::MAX as usize {
        return Err("access code is too large to protect".to_string());
    }
    let mut input_bytes = bytes.to_vec();
    let input = DataBlob {
        cb_data: input_bytes.len() as u32,
        pb_data: input_bytes.as_mut_ptr(),
    };
    let mut output = DataBlob {
        cb_data: 0,
        pb_data: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0x1, // CRYPTPROTECT_UI_FORBIDDEN
            &mut output,
        )
    };
    if ok == 0 || output.pb_data.is_null() {
        return Err("Windows DPAPI could not protect the saved access code".to_string());
    }
    let protected =
        unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec() };
    unsafe {
        std::ptr::write_bytes(output.pb_data, 0, output.cb_data as usize);
        LocalFree(output.pb_data.cast());
    }
    input_bytes.fill(0);
    Ok(protected)
}

#[cfg(windows)]
fn dpapi_unprotect(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use std::ffi::c_void;
    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }
    #[link(name = "Crypt32")]
    unsafe extern "system" {
        fn CryptUnprotectData(
            input: *const DataBlob,
            description: *mut *mut u16,
            entropy: *const DataBlob,
            reserved: *mut c_void,
            prompt: *mut c_void,
            flags: u32,
            output: *mut DataBlob,
        ) -> i32;
    }
    #[link(name = "Kernel32")]
    unsafe extern "system" {
        fn LocalFree(memory: *mut c_void) -> *mut c_void;
    }
    if bytes.len() > u32::MAX as usize {
        return Err("saved access code is too large to open".to_string());
    }
    let mut input_bytes = bytes.to_vec();
    let input = DataBlob {
        cb_data: input_bytes.len() as u32,
        pb_data: input_bytes.as_mut_ptr(),
    };
    let mut output = DataBlob {
        cb_data: 0,
        pb_data: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0x1, // CRYPTPROTECT_UI_FORBIDDEN
            &mut output,
        )
    };
    if ok == 0 || output.pb_data.is_null() {
        return Err("Windows DPAPI could not open the saved access code for this user".to_string());
    }
    let plain =
        unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec() };
    unsafe {
        std::ptr::write_bytes(output.pb_data, 0, output.cb_data as usize);
        LocalFree(output.pb_data.cast());
    }
    input_bytes.fill(0);
    Ok(plain)
}

#[derive(Clone, Debug)]
pub struct SettingRow {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct PersistedClient {
    pub client_id: String,
    pub description: String,
    pub os: String,
    pub connection: String,
    pub display_mode: String,
    pub connected: bool,
    pub width: u32,
    pub height: u32,
    pub ip: String,
    pub hostname: String,
    pub license: String,
    pub encoding: String,
    pub target_id: String,
    pub adapter_luid: String,
    pub wall_index: Option<i64>,
    pub x: i32,
    pub y: i32,
    pub rotation: i32,
    pub disp_w: i32,
    pub disp_h: i32,
    pub contrast: i32,
    pub brightness: i32,
    pub quality: i32,
    pub flipped: bool,
    pub distribution: u32,
    pub disconnect_reason: String,
    pub monitor_id: u32,
    pub first_seen: String,
    pub last_seen: String,
    pub session_count: u64,
}

#[derive(Clone, Debug)]
pub struct ClientHistory {
    pub id: i64,
    pub client_id: String,
    pub description: String,
    pub connected_at: String,
    pub disconnected_at: Option<String>,
    pub reason: String,
}

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn open(dir: &Path) -> Result<Self, String> {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| format!("create data dir: {e}"))?;
        }
        let path = if dir.as_os_str().is_empty() {
            std::path::PathBuf::from(DB_FILE)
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
        // Note: column is named `wall_index` (not `index`, which is a reserved SQLite keyword).
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS walls (
                    wall_index INTEGER PRIMARY KEY,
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
                    ip TEXT NOT NULL DEFAULT '',
                    hostname TEXT NOT NULL DEFAULT '',
                    license TEXT NOT NULL DEFAULT '',
                    encoding TEXT NOT NULL DEFAULT '',
                    target_id TEXT NOT NULL DEFAULT '',
                    adapter_luid TEXT NOT NULL DEFAULT '',
                    wall_index INTEGER,
                    x INTEGER NOT NULL DEFAULT 0,
                    y INTEGER NOT NULL DEFAULT 0,
                    rotation INTEGER NOT NULL DEFAULT 0,
                    disp_w INTEGER NOT NULL DEFAULT 0,
                    disp_h INTEGER NOT NULL DEFAULT 0,
                    contrast INTEGER NOT NULL DEFAULT 0,
                    brightness INTEGER NOT NULL DEFAULT 0,
                    quality INTEGER NOT NULL DEFAULT 1,
                    flipped INTEGER NOT NULL DEFAULT 0,
                    distribution INTEGER NOT NULL DEFAULT 0,
                    disconnect_reason TEXT NOT NULL DEFAULT '',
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
                    reason TEXT NOT NULL DEFAULT ''
                );",
            )
            .map_err(|e| format!("init: {e}"))?;
        self.migrate_clients_columns()?;
        Ok(())
    }

    fn migrate_clients_columns(&self) -> Result<(), String> {
        let mut stmt = self
            .conn
            .prepare("PRAGMA table_info(clients)")
            .map_err(|e| format!("pragma table_info(clients): {e}"))?;
        let existing: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(|e| format!("query table_info(clients): {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        let additions = [
            ("ip", "TEXT NOT NULL DEFAULT ''"),
            ("hostname", "TEXT NOT NULL DEFAULT ''"),
            ("license", "TEXT NOT NULL DEFAULT ''"),
            ("encoding", "TEXT NOT NULL DEFAULT ''"),
            ("target_id", "TEXT NOT NULL DEFAULT ''"),
            ("adapter_luid", "TEXT NOT NULL DEFAULT ''"),
            ("x", "INTEGER NOT NULL DEFAULT 0"),
            ("y", "INTEGER NOT NULL DEFAULT 0"),
            ("rotation", "INTEGER NOT NULL DEFAULT 0"),
            ("disp_w", "INTEGER NOT NULL DEFAULT 0"),
            ("disp_h", "INTEGER NOT NULL DEFAULT 0"),
            ("contrast", "INTEGER NOT NULL DEFAULT 0"),
            ("brightness", "INTEGER NOT NULL DEFAULT 0"),
            ("quality", "INTEGER NOT NULL DEFAULT 1"),
            ("flipped", "INTEGER NOT NULL DEFAULT 0"),
            ("distribution", "INTEGER NOT NULL DEFAULT 0"),
            ("disconnect_reason", "TEXT NOT NULL DEFAULT ''"),
            ("monitor_id", "INTEGER NOT NULL DEFAULT 0"),
        ];
        for (col, def) in additions {
            if !existing.iter().any(|c| c == col) {
                self.conn
                    .execute(&format!("ALTER TABLE clients ADD COLUMN {col} {def}"), [])
                    .map_err(|e| format!("migrate clients.{col}: {e}"))?;
            }
        }
        Ok(())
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

    pub fn setting_set(&self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO settings(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|e| format!("setting_set {key}: {e}"))?;
        Ok(())
    }

    pub fn settings_all(&self) -> Result<Vec<SettingRow>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT key, value FROM settings ORDER BY key")
            .map_err(|e| format!("prepare settings: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(SettingRow {
                    key: r.get(0)?,
                    value: r.get(1)?,
                })
            })
            .map_err(|e| format!("query settings: {e}"))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn clear_settings(&mut self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM settings", [])
            .map_err(|e| format!("clear settings: {e}"))?;
        Ok(())
    }

    // ---- walls ----

    pub fn walls_load(&self) -> Result<Vec<(i64, i64, i64, i64)>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT wall_index, width, height, fps FROM walls ORDER BY wall_index")
            .map_err(|e| format!("prepare walls: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })
            .map_err(|e| format!("query walls: {e}"))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn wall_upsert(
        &mut self,
        wall_index: i64,
        width: i64,
        height: i64,
        fps: i64,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO walls(wall_index, width, height, fps) VALUES(?1, ?2, ?3, ?4)
                 ON CONFLICT(wall_index) DO UPDATE SET width = excluded.width, height = excluded.height, fps = excluded.fps",
                params![wall_index, width, height, fps],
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

    pub fn clients_load(&self) -> Result<Vec<PersistedClient>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT client_id, description, os, connection, display_mode, connected,
                        width, height, ip, hostname, license, encoding, target_id,
                        adapter_luid, wall_index, x, y, rotation, disp_w, disp_h,
                        contrast, brightness, quality, flipped, distribution,
                        disconnect_reason, monitor_id, first_seen, last_seen, session_count
                 FROM clients
                 ORDER BY rowid",
            )
            .map_err(|e| format!("prepare clients: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PersistedClient {
                    client_id: r.get(0)?,
                    description: r.get(1)?,
                    os: r.get(2)?,
                    connection: r.get(3)?,
                    display_mode: r.get(4)?,
                    connected: r.get(5)?,
                    width: r.get(6)?,
                    height: r.get(7)?,
                    ip: r.get(8)?,
                    hostname: r.get(9)?,
                    license: r.get(10)?,
                    encoding: r.get(11)?,
                    target_id: r.get(12)?,
                    adapter_luid: r.get(13)?,
                    wall_index: r.get(14)?,
                    x: r.get(15)?,
                    y: r.get(16)?,
                    rotation: r.get(17)?,
                    disp_w: r.get(18)?,
                    disp_h: r.get(19)?,
                    contrast: r.get(20)?,
                    brightness: r.get(21)?,
                    quality: r.get(22)?,
                    flipped: r.get(23)?,
                    distribution: r.get(24)?,
                    disconnect_reason: r.get(25)?,
                    monitor_id: r.get::<_, i64>(26).unwrap_or(0).max(0) as u32,
                    first_seen: r.get(27)?,
                    last_seen: r.get(28)?,
                    session_count: r.get(29)?,
                })
            })
            .map_err(|e| format!("query clients: {e}"))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn client_upsert(
        &mut self,
        c: &super::model::Client,
        now: &str,
        bump_session: bool,
    ) -> Result<(), String> {
        let wall = c.wall.map(|w| w as i64);
        let session_delta: i64 = if bump_session { 1 } else { 0 };
        self.conn
            .execute(
                "INSERT INTO clients(
                    client_id, description, os, connection, display_mode, connected,
                    width, height, ip, hostname, license, encoding, target_id, adapter_luid,
                    wall_index, x, y, rotation, disp_w, disp_h,
                    contrast, brightness, quality, flipped, distribution,
                    disconnect_reason, monitor_id, first_seen, last_seen, session_count
                 )
                 VALUES(
                    ?1, ?2, ?3, ?4, ?5, ?6,
                    ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                    ?15, ?16, ?17, ?18, ?19, ?20,
                    ?21, ?22, ?23, ?24, ?25,
                    ?26, ?27, ?28, ?29, 1
                 )
                 ON CONFLICT(client_id) DO UPDATE SET
                    description = excluded.description,
                    os = excluded.os,
                    connection = excluded.connection,
                    display_mode = excluded.display_mode,
                    connected = excluded.connected,
                    width = excluded.width,
                    height = excluded.height,
                    ip = excluded.ip,
                    hostname = excluded.hostname,
                    license = excluded.license,
                    encoding = excluded.encoding,
                    target_id = excluded.target_id,
                    adapter_luid = excluded.adapter_luid,
                    wall_index = excluded.wall_index,
                    x = excluded.x,
                    y = excluded.y,
                    rotation = excluded.rotation,
                    disp_w = excluded.disp_w,
                    disp_h = excluded.disp_h,
                    contrast = excluded.contrast,
                    brightness = excluded.brightness,
                    quality = excluded.quality,
                    flipped = excluded.flipped,
                    distribution = excluded.distribution,
                    disconnect_reason = excluded.disconnect_reason,
                    monitor_id = excluded.monitor_id,
                    last_seen = CASE WHEN ?30 > 0 THEN excluded.last_seen ELSE clients.last_seen END,
                    session_count = clients.session_count + ?30",
                params![
                    c.id,
                    c.description,
                    c.os.enum_name(),
                    c.conn.label(),
                    c.display_mode.label(),
                    c.connected,
                    c.width,
                    c.height,
                    c.ip,
                    c.hostname,
                    c.license.enum_name(),
                    c.encoding.label(),
                    c.target_id,
                    c.adapter_luid,
                    wall,
                    c.x,
                    c.y,
                    c.rotation,
                    c.disp_w,
                    c.disp_h,
                    c.contrast,
                    c.brightness,
                    c.quality,
                    c.flipped,
                    c.distribution,
                    c.disconnect_reason,
                    c.monitor_id as i64,
                    if c.connect_date.is_empty() { now } else { c.connect_date.as_str() },
                    if c.connect_stop.is_empty() || c.connect_stop == "--" { now } else { c.connect_stop.as_str() },
                    session_delta,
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

    pub fn history_all(&self) -> Result<Vec<ClientHistory>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, client_id, description, connected_at, disconnected_at, reason
                 FROM connection_history ORDER BY id DESC LIMIT 500",
            )
            .map_err(|e| format!("prepare history: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ClientHistory {
                    id: r.get(0)?,
                    client_id: r.get(1)?,
                    description: r.get(2)?,
                    connected_at: r.get(3)?,
                    disconnected_at: r.get(4)?,
                    reason: r.get(5)?,
                })
            })
            .map_err(|e| format!("query history: {e}"))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ConnType, DisplayMode, EncodingType, LicenseType, OsType};

    #[test]
    fn persisted_secret_roundtrip_and_legacy_value() {
        let secret = "A1B2C3D4E5F60718";
        let protected = protect_secret(secret).unwrap();
        assert_eq!(unprotect_secret(&protected).unwrap(), secret);
        assert_eq!(unprotect_secret("A1B2C3D4").unwrap(), "A1B2C3D4");
    }

    #[test]
    fn sqlite_schema_and_roundtrip_work() {
        let dir = std::env::temp_dir().join(format!("hkm_db_test_{}", uuid::Uuid::new_v4()));
        let mut db = Db::open(&dir).expect("open temp db");
        db.setting_set("encryption_enabled", "1").unwrap();
        db.setting_set("password", "A1B2C3D4").unwrap();
        assert_eq!(db.setting_get("encryption_enabled", "0"), "1");
        assert_eq!(db.setting_get("password", ""), "A1B2C3D4");

        db.wall_upsert(0, 3840, 2160, 60).unwrap();
        db.wall_upsert(1, 2560, 1440, 30).unwrap();
        let walls = db.walls_load().unwrap();
        assert_eq!(walls, vec![(0, 3840, 2160, 60), (1, 2560, 1440, 30)]);

        let client = crate::model::Client {
            id: "c-1".to_string(),
            description: "Pixel 9".to_string(),
            os: OsType::Android,
            conn: ConnType::Network,
            license: LicenseType::BusinessAndroid,
            display_mode: DisplayMode::DesktopExtension,
            width: 1920,
            height: 1080,
            refresh: 60,
            ip: "192.168.1.44".to_string(),
            hostname: "Pixel-9".to_string(),
            remote_addr: "192.168.1.44:50000".to_string(),
            local_addr: "192.168.1.10:29452".to_string(),
            target_id: "T1".to_string(),
            adapter_luid: "0x1".to_string(),
            encoding: EncodingType::Hardware,
            connected: false,
            connect_date: "2026-12-18".to_string(),
            connect_start: "2026-12-18 12:00:00".to_string(),
            connect_stop: "2026-12-18 12:05:00".to_string(),
            disconnect_reason: "Disconnected properly".to_string(),
            bits_per_sec: 0,
            frames_per_sec: 0.0,
            latency_ms: 4.2,
            wall: Some(1),
            x: 100,
            y: 20,
            rotation: 90,
            disp_w: 1280,
            disp_h: 720,
            contrast: 10,
            brightness: -5,
            quality: 85,
            flipped: true,
            distribution: 1,
            monitor_id: 2,
            active_monitor_id: 2,
            active_monitor_name: "Display 2".to_string(),
        };
        db.client_upsert(&client, "2026-12-18 12:05:00", false)
            .unwrap();
        db.client_upsert(&client, "2026-12-18 12:06:00", false)
            .unwrap();
        let loaded = db.clients_load().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].session_count, 1);
        assert_eq!(loaded[0].wall_index, Some(1));
        assert_eq!(loaded[0].quality, 85);
        assert!(loaded[0].flipped);
        assert_eq!(loaded[0].monitor_id, 2);

        db.history_push(
            "c-1",
            "Pixel 9",
            "2026-12-18 12:00:00",
            Some("2026-12-18 12:05:00"),
            "Disconnected properly",
        )
        .unwrap();
        assert_eq!(db.history_all().unwrap().len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
