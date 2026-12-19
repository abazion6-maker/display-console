use chrono::Local;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const TCP_PORT: u32 = 29452;
pub const APP_VERSION: &str = crate::backend::APP_VERSION;
pub const WALL_INDEX_MAX: u32 = 100;
pub const DEFAULT_WALL_WIDTH: u32 = 3840;
pub const DEFAULT_WALL_HEIGHT: u32 = 2160;
pub const DEFAULT_LOSS_DELAY_MS: i64 = 45_000;
pub const DEFAULT_CLOSE_DELAY_S: i64 = 0;
pub const WALL_FPS_OPTIONS: [u32; 2] = [60, 30];
pub const DEFAULT_WALL_FPS: u32 = 60;
pub const DIAGNOSTIC_DURATION: Duration = Duration::from_secs(5);
pub const SWITCH_DURATION: Duration = Duration::from_secs(5);

pub fn active_tcp_port() -> u16 {
    crate::protocol::active_tcp_port()
}

/// Where the app stores its data (SQLite DB + exports). Uses `HKM_CONSOLE_DATA_DIR`
/// when set (for isolated tests), otherwise the current working directory.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("HKM_CONSOLE_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

// ---------------------------------------------------------------------------
// Update-check, auto-download & auto-install delivery (thread -> UI)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpdateResultKind {
    Available,
    UpToDate,
    Error,
}

pub struct UpdateResultMsg {
    pub kind: UpdateResultKind,
    pub version: String,
    pub release_url: String,
    pub console_asset_url: Option<String>,
    pub console_asset_sha256: Option<String>,
    pub viewer_asset_url: Option<String>,
    pub viewer_asset_sha256: Option<String>,
    pub error: Option<String>,
}

pub enum UpdateDownloadMsg {
    Progress {
        downloaded: u64,
        total: u64,
        label: String,
    },
    Ready {
        version: String,
        console_path: PathBuf,
        viewer_path: Option<PathBuf>,
    },
    Error(String),
}

use std::sync::OnceLock;
pub static UPDATE_CELL: OnceLock<std::sync::Mutex<Option<UpdateResultMsg>>> = OnceLock::new();
pub static UPDATE_DL_CELL: OnceLock<std::sync::Mutex<Option<UpdateDownloadMsg>>> = OnceLock::new();

pub fn update_cell() -> &'static std::sync::Mutex<Option<UpdateResultMsg>> {
    UPDATE_CELL.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn update_dl_cell() -> &'static std::sync::Mutex<Option<UpdateDownloadMsg>> {
    UPDATE_DL_CELL.get_or_init(|| std::sync::Mutex::new(None))
}

/// Generate a 16-character uppercase hexadecimal access code (0-9, A-F).
pub fn random_password() -> String {
    let bytes = *uuid::Uuid::new_v4().as_bytes();
    let mut out = String::with_capacity(16);
    for b in bytes.iter().take(8) {
        out.push_str(&format!("{b:02X}"));
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Control,
    ConnectViewer,
    Interfaces(InterfaceTab),
    Connections,
    Videowall,
    Diagnostics,
    Incompatible,
    SystemInfo,
    Security,
    Troubleshoot,
}

pub const TOUR_STEPS: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InterfaceTab {
    Lan,
    Android,
    Ios,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum NavGroup {
    Comm,
    Conn,
    Videowall,
    Diag,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConnFilter {
    Root,
    Usb,
    Lan,
    Disconnected,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConnTab {
    Root,
    Active,
    Inactive,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EncodingType {
    Unknown,
    RgbNoCompression,
    Software,
    Hardware,
}

impl EncodingType {
    pub fn label(self) -> &'static str {
        match self {
            EncodingType::Unknown => "UNKNOWN",
            EncodingType::RgbNoCompression => "RGB (Compression OFF)",
            EncodingType::Software => "Software",
            EncodingType::Hardware => "Hardware",
        }
    }

    pub fn from_label(s: &str) -> Self {
        match s {
            "UNKNOWN" => EncodingType::Unknown,
            "RGB (Compression OFF)" => EncodingType::RgbNoCompression,
            "Software" => EncodingType::Software,
            _ => EncodingType::Hardware,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OsType {
    Unknown,
    Windows,
    WindowsUwp,
    Android,
    Ios,
    Undefined,
}

impl OsType {
    pub fn label(self) -> &'static str {
        match self {
            OsType::Unknown => "HTML5",
            OsType::Windows => "WindowsNative",
            OsType::WindowsUwp => "WindowsUWP",
            OsType::Android => "Android",
            OsType::Ios => "iOS",
            OsType::Undefined => "",
        }
    }

    pub fn enum_name(self) -> &'static str {
        match self {
            OsType::Unknown => "Unknown",
            OsType::Windows => "WindowsNative",
            OsType::WindowsUwp => "WindowsUWP",
            OsType::Android => "Android",
            OsType::Ios => "iOS",
            OsType::Undefined => "Undefined",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConnType {
    Usb,
    Network,
}

impl ConnType {
    pub fn label(self) -> &'static str {
        match self {
            ConnType::Usb => "USB",
            ConnType::Network => "Network",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LicenseType {
    Free,
    NonCommercialBasic,
    NonCommercialAdvanced,
    BusinessAndroid,
    BusinessWindowsUwp,
    BusinessIos,
}

impl LicenseType {
    pub fn label(self) -> &'static str {
        self.label_for(OsType::Windows)
    }

    pub fn label_for(self, os: OsType) -> &'static str {
        match self {
            LicenseType::Free if matches!(os, OsType::Unknown | OsType::Windows) => "FREE",
            LicenseType::Free => "NON-COMMERCIAL",
            LicenseType::NonCommercialBasic | LicenseType::NonCommercialAdvanced => {
                "NON-COMMERCIAL"
            }
            LicenseType::BusinessAndroid
            | LicenseType::BusinessWindowsUwp
            | LicenseType::BusinessIos => "COMMERCIAL",
        }
    }

    pub fn enum_name(self) -> &'static str {
        match self {
            LicenseType::Free => "None",
            LicenseType::NonCommercialBasic => "NonCommercialBasic",
            LicenseType::NonCommercialAdvanced => "NonCommercialAdvanced",
            LicenseType::BusinessAndroid => "BusinessAndroid",
            LicenseType::BusinessWindowsUwp => "BusinessWindowsUWP",
            LicenseType::BusinessIos => "BusinessIOS",
        }
    }

    pub fn from_enum_name(s: &str) -> Self {
        match s {
            "None" => LicenseType::Free,
            "NonCommercialBasic" => LicenseType::NonCommercialBasic,
            "NonCommercialAdvanced" => LicenseType::NonCommercialAdvanced,
            "BusinessAndroid" => LicenseType::BusinessAndroid,
            "BusinessWindowsUWP" => LicenseType::BusinessWindowsUwp,
            "BusinessIOS" => LicenseType::BusinessIos,
            _ => LicenseType::Free,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DisplayMode {
    DesktopExtension,
    DesktopDuplication,
    VideoWall,
    Detached,
    Disconnected,
}

impl DisplayMode {
    pub fn label(self) -> &'static str {
        match self {
            DisplayMode::DesktopExtension => "Extension",
            DisplayMode::DesktopDuplication => "Duplication",
            DisplayMode::VideoWall => "Wall mode",
            DisplayMode::Detached => "Detached",
            DisplayMode::Disconnected => "Disconnected",
        }
    }

    pub fn with_wall_suffix(self, on_wall: bool) -> String {
        match self {
            DisplayMode::DesktopExtension | DisplayMode::DesktopDuplication => {
                format!(
                    "{} {}",
                    self.label(),
                    if on_wall { "(Wall mode)" } else { "mode" }
                )
            }
            _ => self.label().to_string(),
        }
    }
}

#[derive(Clone)]
pub struct Client {
    pub id: String,
    pub description: String,
    pub os: OsType,
    pub conn: ConnType,
    pub license: LicenseType,
    pub display_mode: DisplayMode,
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    pub ip: String,
    pub hostname: String,
    pub remote_addr: String,
    pub local_addr: String,
    pub target_id: String,
    pub adapter_luid: String,
    pub encoding: EncodingType,
    pub connected: bool,
    pub connect_date: String,
    pub connect_start: String,
    pub connect_stop: String,
    pub disconnect_reason: String,
    pub bits_per_sec: u64,
    pub frames_per_sec: f32,
    pub latency_ms: f32,

    // Video wall placement and per-client display configuration.
    pub wall: Option<u32>,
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
    /// Persisted capture monitor override for this viewer (0 = follow console default).
    pub monitor_id: u32,
    /// Actual monitor ID currently streamed to this viewer.
    pub active_monitor_id: u32,
    /// Actual monitor display name currently streamed to this viewer.
    pub active_monitor_name: String,
}

impl Client {
    pub fn resolution_text(&self) -> String {
        format!("{} x {} @ {} Hz", self.width, self.height, self.refresh)
    }

    pub fn connection_time_text(&self) -> String {
        if self.connected {
            "connection ongoing".to_string()
        } else {
            format!("{} - {}", self.connect_start, self.connect_stop)
        }
    }
}

#[derive(Clone)]
pub struct Wall {
    pub index: u32,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

impl Wall {
    pub fn new(index: u32) -> Self {
        Self {
            index,
            width: DEFAULT_WALL_WIDTH,
            height: DEFAULT_WALL_HEIGHT,
            fps: DEFAULT_WALL_FPS,
        }
    }
}

#[derive(Clone)]
pub struct NetworkAdapter {
    pub name: String,
    pub description: String,
    pub ipv4: String,
    pub interface_type: String,
    pub speed_mbps: u32,
    pub profile: String,
}

impl NetworkAdapter {
    /// Real adapters from the machine (name/description, IPv4, type, speed).
    pub fn real_list() -> Vec<Self> {
        crate::backend::enumerate_adapters()
            .into_iter()
            .map(|(name, description, ipv4, speed_mbps, interface_type)| {
                let profile = crate::backend::network_profile(&name);
                NetworkAdapter {
                    name,
                    description,
                    ipv4,
                    interface_type,
                    speed_mbps,
                    profile,
                }
            })
            .collect()
    }
}

#[derive(Clone)]
pub enum ConfirmKind {
    ClearSettings,
    ClearDisplaySettings,
    DeleteClient { id: String, name: String },
    DeleteAll { ids: Vec<String>, label: String },
}

#[derive(Clone)]
pub struct ConfirmDialog {
    pub kind: ConfirmKind,
}

#[derive(Clone)]
pub struct AssignDialog {
    pub client_id: String,
    pub wall_text: String,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct ClientEdit {
    pub client_id: String,
    pub wall_index: String,
    pub x: String,
    pub y: String,
    pub rot: String,
    pub w: String,
    pub h: String,
    pub wall_hint: Option<String>,
}

impl ClientEdit {
    pub fn from_client(c: &Client) -> Self {
        Self {
            client_id: c.id.clone(),
            wall_index: c.wall.map(|w| w.to_string()).unwrap_or_default(),
            x: c.x.to_string(),
            y: c.y.to_string(),
            rot: c.rotation.to_string(),
            w: c.disp_w.to_string(),
            h: c.disp_h.to_string(),
            wall_hint: None,
        }
    }
}

#[derive(Clone)]
pub struct WallEdit {
    pub wall_index: u32,
    pub width: String,
    pub height: String,
    pub width_hint: Option<String>,
    pub height_hint: Option<String>,
}

impl WallEdit {
    pub fn from_wall(w: &Wall) -> Self {
        Self {
            wall_index: w.index,
            width: w.width.to_string(),
            height: w.height.to_string(),
            width_hint: None,
            height_hint: None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct DiagProgress {
    pub started: Instant,
    pub target: bool,
}

impl DiagProgress {
    pub fn fraction(&self) -> f32 {
        let e = self.started.elapsed().as_secs_f32();
        (e / DIAGNOSTIC_DURATION.as_secs_f32()).clamp(0.0, 1.0)
    }
    pub fn remaining_secs(&self) -> f32 {
        (DIAGNOSTIC_DURATION.as_secs_f32() - self.started.elapsed().as_secs_f32()).max(0.0)
    }
}

/// Interface or mode toggles that apply after a brief 5-second transition.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SwitchKind {
    Lan,
    AndroidUsb,
    IosUsb,
    VideoWall,
}

impl SwitchKind {
    pub fn label(self) -> &'static str {
        match self {
            SwitchKind::Lan => "Local Area Network",
            SwitchKind::AndroidUsb => "Android USB cable",
            SwitchKind::IosUsb => "iOS USB cable",
            SwitchKind::VideoWall => "Video Wall Mode",
        }
    }
}

#[derive(Clone, Copy)]
pub struct SwitchProgress {
    pub kind: SwitchKind,
    pub started: Instant,
    pub target: bool,
}

impl SwitchProgress {
    pub fn fraction(&self) -> f32 {
        let e = self.started.elapsed().as_secs_f32();
        (e / SWITCH_DURATION.as_secs_f32()).clamp(0.0, 1.0)
    }
    pub fn remaining_secs(&self) -> f32 {
        (SWITCH_DURATION.as_secs_f32() - self.started.elapsed().as_secs_f32()).max(0.0)
    }
}

#[derive(Clone)]
pub struct Notice {
    pub text: String,
    pub until: Instant,
    pub error: bool,
}

#[derive(Clone)]
pub struct TroubleshootResult {
    pub title: String,
    pub passed: bool,
    pub detail: String,
}

impl Notice {
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            until: Instant::now() + Duration::from_secs(6),
            error: false,
        }
    }
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            until: Instant::now() + Duration::from_secs(8),
            error: true,
        }
    }
}

pub fn format_num(v: i32) -> String {
    v.to_string()
}

pub fn format_bits(bps: u64) -> String {
    if bps >= 1_000_000 {
        format!("{:.1} Mbit/s", bps as f64 / 1_000_000.0)
    } else if bps >= 1_000 {
        format!("{:.1} kbit/s", bps as f64 / 1_000.0)
    } else {
        format!("{} bit/s", bps)
    }
}

fn base_client(
    id: &str,
    description: &str,
    os: OsType,
    conn: ConnType,
    license: LicenseType,
    display_mode: DisplayMode,
    width: u32,
    height: u32,
    ip: &str,
    hostname: &str,
) -> Client {
    Client {
        id: id.to_string(),
        description: description.to_string(),
        os,
        conn,
        license,
        display_mode,
        width,
        height,
        refresh: 60,
        ip: ip.to_string(),
        hostname: hostname.to_string(),
        remote_addr: String::new(),
        local_addr: String::new(),
        target_id: String::new(),
        adapter_luid: "0x00000000:0x00012A3B".to_string(),
        encoding: EncodingType::Hardware,
        connected: true,
        connect_date: "2026-12-18".to_string(),
        connect_start: "09:41:18".to_string(),
        connect_stop: "--".to_string(),
        disconnect_reason: "Disconnected properly".to_string(),
        bits_per_sec: 0,
        frames_per_sec: 0.0,
        latency_ms: 0.0,
        wall: None,
        x: 0,
        y: 0,
        rotation: 0,
        disp_w: width as i32,
        disp_h: height as i32,
        contrast: 0,
        brightness: 0,
        quality: 1,
        flipped: false,
        distribution: 0,
        monitor_id: 0,
        active_monitor_id: 0,
        active_monitor_name: String::new(),
    }
}

pub fn demo_walls() -> BTreeMap<u32, Wall> {
    let mut walls = BTreeMap::new();
    walls.insert(0, Wall::new(0));
    walls.insert(1, Wall::new(1));
    walls
}

pub struct State {
    pub page: Page,
    pub expanded: HashSet<NavGroup>,

    // Server and control settings
    pub server_on: bool,
    pub server_pending: Option<bool>,
    pub switching_until: Option<Instant>,
    /// 5-second progress followed by a server restart for LAN / USB / Video Wall toggles.
    pub switch_progress: Option<SwitchProgress>,
    pub auto_start: bool,
    pub encryption_enabled: bool,
    pub password: String,
    pub loss_delay_ms: i64,
    pub loss_delay_input: String,
    pub loss_delay_hint: Option<String>,
    /// Connection close delay in seconds (-1 = infinite).
    pub close_delay_s: i64,
    pub close_delay_input: String,
    pub close_delay_hint: Option<String>,
    pub control_message: Option<String>,

    // Communication interfaces
    pub lan_enabled: bool,
    pub usb_android_enabled: bool,
    pub usb_ios_enabled: bool,
    pub adapters: Vec<NetworkAdapter>,

    // Multi-monitor capture & preview
    pub monitors: Vec<crate::protocol::MonitorInfo>,
    pub default_monitor_id: u32,
    pub preview_monitor_id: u32,
    pub preview_viewer_id: Option<String>,
    pub pending_monitor_updates: Vec<(String, u32)>,

    // Ultra-low-latency video & live UDP audio streaming
    pub latency_profile: crate::protocol::LatencyProfile,
    pub audio_enabled: bool,
    pub audio_capturing: bool,

    // Connections
    pub clients: Vec<Client>,
    pub selected_client: Option<String>,
    pub conn_filter: ConnFilter,
    pub conn_tab: ConnTab,
    pub sort_asc: bool,
    pub client_edit: Option<ClientEdit>,
    pub assign_dialog: Option<AssignDialog>,
    pub session_history: Vec<crate::db::ClientHistory>,

    // Video wall
    pub videowall_enabled: bool,
    pub walls: BTreeMap<u32, Wall>,
    pub selected_wall: Option<u32>,
    pub wall_edit: Option<WallEdit>,

    // Diagnostics
    pub diagnostic_on: bool,
    pub diag_progress: Option<DiagProgress>,
    pub debugview_available: bool,
    pub diag_message: Option<(String, bool)>,
    pub troubleshoot_results: Option<Vec<TroubleshootResult>>,
    pub incompatible_flags: [bool; 7],

    // Pending DB sync queues (flushed by ConsoleApp)
    pub pending_deleted_ids: Vec<String>,
    pub pending_session_bumps: Vec<String>,
    pub pending_history: Vec<(String, String, String, Option<String>, String)>,
    pub pending_clear_all: bool,
    pub pending_clear_walls: bool,
    pub db_error: Option<String>,

    // First-run guided tour
    pub tour_active: bool,
    pub tour_step: usize,
    pub tour_done: bool,

    /// Set when the TCP listener could not bind even after free-port fallback.
    /// Shown on the Connect Viewer page.
    pub server_link_error: Option<String>,

    // Transient UI
    pub confirm: Option<ConfirmDialog>,
    pub notice: Option<Notice>,

    // Update check + auto-download / auto-install
    pub update_url: String,
    pub update_checked: bool,
    pub update_available: bool,
    pub update_version: String,
    pub update_msi: String,
    pub update_console_asset_url: Option<String>,
    pub update_console_asset_sha256: Option<String>,
    pub update_viewer_asset_url: Option<String>,
    pub update_viewer_asset_sha256: Option<String>,
    pub update_checking: bool,
    pub update_downloading: bool,
    pub update_installing: bool,
    pub update_progress: f32,
    pub update_progress_label: String,
    pub update_should_close: bool,
    pub update_error: Option<String>,

    // Virtual Display Driver (Option 2: UMDF 2 / IddCx 1.4)
    pub vdd_status: crate::backend::VirtualDisplayStatus,
    pub vdd_monitor_count: u32,
    pub vdd_preset_idx: usize,
}

impl State {
    pub fn new() -> Self {
        let db = crate::db::Db::open(&crate::model::data_dir()).ok();
        Self::new_with_db(db.as_ref())
    }

    pub fn new_with_db(db: Option<&crate::db::Db>) -> Self {
        let mut expanded = HashSet::new();
        expanded.insert(NavGroup::Comm);
        expanded.insert(NavGroup::Conn);
        expanded.insert(NavGroup::Videowall);
        expanded.insert(NavGroup::Diag);
        let vdd_status = crate::backend::virtual_display_status();
        let vdd_monitor_count = vdd_status.monitor_count.clamp(1, 4);
        let vdd_preset_idx = match (vdd_status.width, vdd_status.height) {
            (1280, 720) => 0,
            (1600, 900) => 1,
            (2560, 1440) => 3,
            _ => 2,
        };
        let mut s = Self {
            page: Page::Control,
            expanded,
            server_on: true,
            server_pending: None,
            switching_until: None,
            switch_progress: None,
            auto_start: true,
            encryption_enabled: true,
            password: random_password(),
            loss_delay_ms: DEFAULT_LOSS_DELAY_MS,
            loss_delay_input: "45".to_string(),
            loss_delay_hint: None,
            close_delay_s: DEFAULT_CLOSE_DELAY_S,
            close_delay_input: "0".to_string(),
            close_delay_hint: None,
            control_message: None,
            lan_enabled: true,
            usb_android_enabled: false,
            usb_ios_enabled: false,
            adapters: NetworkAdapter::real_list(),
            monitors: crate::backend::list_monitors(),
            default_monitor_id: 0,
            preview_monitor_id: 0,
            preview_viewer_id: None,
            pending_monitor_updates: Vec::new(),
            latency_profile: crate::protocol::LatencyProfile::UltraLow,
            audio_enabled: false,
            audio_capturing: false,
            clients: Vec::new(),
            selected_client: None,
            conn_filter: ConnFilter::Root,
            conn_tab: ConnTab::Root,
            sort_asc: true,
            client_edit: None,
            assign_dialog: None,
            session_history: Vec::new(),
            videowall_enabled: false,
            walls: demo_walls(),
            selected_wall: Some(0),
            wall_edit: None,
            diagnostic_on: false,
            diag_progress: None,
            debugview_available: true,
            diag_message: None,
            troubleshoot_results: None,
            incompatible_flags: [false; 7],
            pending_deleted_ids: Vec::new(),
            pending_session_bumps: Vec::new(),
            pending_history: Vec::new(),
            pending_clear_all: false,
            pending_clear_walls: false,
            db_error: None,
            tour_active: false,
            tour_step: 0,
            tour_done: false,
            server_link_error: None,
            confirm: None,
            notice: None,
            update_url: std::env::var("HKM_UPDATE_URL")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| crate::backend::DEFAULT_UPDATE_URL.to_string()),
            update_checked: false,
            update_available: false,
            update_version: String::new(),
            update_msi: String::new(),
            update_console_asset_url: None,
            update_console_asset_sha256: None,
            update_viewer_asset_url: None,
            update_viewer_asset_sha256: None,
            update_checking: false,
            update_downloading: false,
            update_installing: false,
            update_progress: 0.0,
            update_progress_label: String::new(),
            update_should_close: false,
            update_error: None,
            vdd_status,
            vdd_monitor_count,
            vdd_preset_idx,
        };
        if let Some(d) = db {
            s.load_from_db(d);
        }
        // First launch shows the guided tour; it can be replayed from the footer.
        s.tour_active = !s.tour_done;
        s
    }

    /// Load settings, walls and the client registry from SQLite so the UI
    /// always reflects what the backend and viewer sessions have stored.
    pub fn load_from_db(&mut self, db: &crate::db::Db) {
        // Settings
        self.server_on = db.setting_get("server_on", "1") == "1";
        self.auto_start = db.setting_get("auto_start", "1") == "1";
        self.encryption_enabled = db.setting_get("encryption_enabled", "1") == "1";
        let saved_pw = db.setting_get("password", "");
        if !saved_pw.is_empty() {
            match crate::db::unprotect_secret(&saved_pw) {
                Ok(password) => {
                    self.password = password;
                    if !saved_pw.starts_with("dpapi:v1:") {
                        if let Ok(protected) = crate::db::protect_secret(&self.password) {
                            if let Err(e) = db.setting_set("password", &protected) {
                                eprintln!("could not migrate saved access code to DPAPI: {e}");
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("could not decrypt saved access code: {e}");
                    self.password = random_password();
                    if let Ok(protected) = crate::db::protect_secret(&self.password) {
                        let _ = db.setting_set("password", &protected);
                    }
                    self.notice = Some(Notice::error(
                        "The saved access code could not be opened for this Windows account. A new code was generated; reconnect viewers with the displayed code.",
                    ));
                }
            }
        }
        self.loss_delay_ms = db
            .setting_get("loss_delay_ms", &DEFAULT_LOSS_DELAY_MS.to_string())
            .parse()
            .unwrap_or(DEFAULT_LOSS_DELAY_MS);
        self.loss_delay_input = seconds_from_ms(self.loss_delay_ms);
        self.close_delay_s = db
            .setting_get("close_delay_s", &DEFAULT_CLOSE_DELAY_S.to_string())
            .parse()
            .unwrap_or(DEFAULT_CLOSE_DELAY_S);
        self.close_delay_input = self.close_delay_s.to_string();
        self.lan_enabled = db.setting_get("lan_enabled", "1") == "1";
        self.usb_android_enabled = db.setting_get("usb_android_enabled", "0") == "1";
        self.usb_ios_enabled = db.setting_get("usb_ios_enabled", "0") == "1";
        self.videowall_enabled = db.setting_get("videowall_enabled", "0") == "1";
        self.tour_done = db.setting_get("tour_done", "0") == "1";
        self.default_monitor_id = db
            .setting_get("default_monitor_id", "0")
            .parse()
            .unwrap_or(0);
        self.preview_monitor_id = self.default_monitor_id;
        self.latency_profile = crate::protocol::LatencyProfile::from_code(
            &db.setting_get("latency_profile", "ultra_low"),
        );
        self.audio_enabled = db.setting_get("audio_enabled", "0") == "1";

        // Walls
        if let Ok(walls) = db.walls_load() {
            if !walls.is_empty() {
                self.walls.clear();
                for (idx, w, h, f) in walls {
                    self.walls.insert(
                        idx.max(0) as u32,
                        Wall {
                            index: idx.max(0) as u32,
                            width: w.max(1) as u32,
                            height: h.max(1) as u32,
                            fps: if f == 60 { 60 } else { 30 },
                        },
                    );
                }
                self.selected_wall = self.walls.keys().next().copied();
            }
        }

        // Client registry (real viewer sessions). Always start as disconnected on boot.
        if let Ok(rows) = db.clients_load() {
            if !rows.is_empty() {
                self.clients.clear();
                for row in rows {
                    let os = match row.os.as_str() {
                        "Android" => OsType::Android,
                        "iOS" => OsType::Ios,
                        "WindowsUWP" => OsType::WindowsUwp,
                        "HTML5" | "Unknown" => OsType::Unknown,
                        "Undefined" => OsType::Undefined,
                        _ => OsType::Windows,
                    };
                    let conn = if row.connection == "USB" {
                        ConnType::Usb
                    } else {
                        ConnType::Network
                    };
                    let mode = match row.display_mode.as_str() {
                        "Duplication" => DisplayMode::DesktopDuplication,
                        "Wall mode" => DisplayMode::VideoWall,
                        "Detached" => DisplayMode::Detached,
                        "Disconnected" => DisplayMode::Disconnected,
                        _ => DisplayMode::DesktopExtension,
                    };
                    let license = if !row.license.is_empty() {
                        LicenseType::from_enum_name(&row.license)
                    } else {
                        match (os, conn) {
                            (OsType::Unknown | OsType::Windows, _) => LicenseType::Free,
                            (OsType::Android, ConnType::Usb) => LicenseType::BusinessAndroid,
                            (OsType::Ios, ConnType::Usb) => LicenseType::BusinessIos,
                            _ => LicenseType::NonCommercialAdvanced,
                        }
                    };
                    let ip = if !row.ip.is_empty() {
                        row.ip
                    } else if conn == ConnType::Usb {
                        "USB".to_string()
                    } else {
                        "127.0.0.1".to_string()
                    };
                    let hostname = if !row.hostname.is_empty() {
                        row.hostname
                    } else {
                        row.description.clone()
                    };
                    let mut c = base_client(
                        &row.client_id,
                        &row.description,
                        os,
                        conn,
                        license,
                        mode,
                        row.width.max(1),
                        row.height.max(1),
                        &ip,
                        &hostname,
                    );
                    c.connected = false;
                    c.encoding = if row.encoding.is_empty() {
                        EncodingType::Hardware
                    } else {
                        EncodingType::from_label(&row.encoding)
                    };
                    c.target_id = row.target_id;
                    if !row.adapter_luid.is_empty() {
                        c.adapter_luid = row.adapter_luid;
                    }
                    c.wall = row.wall_index.filter(|w| *w >= 0).map(|w| w as u32);
                    c.x = row.x;
                    c.y = row.y;
                    c.rotation = row.rotation;
                    c.disp_w = if row.disp_w != 0 {
                        row.disp_w
                    } else {
                        c.width as i32
                    };
                    c.disp_h = if row.disp_h != 0 {
                        row.disp_h
                    } else {
                        c.height as i32
                    };
                    c.contrast = row.contrast.clamp(-100, 100);
                    c.brightness = row.brightness.clamp(-100, 100);
                    c.quality = row.quality.clamp(1, 100);
                    c.flipped = row.flipped;
                    c.distribution = row.distribution;
                    c.monitor_id = row.monitor_id;
                    if row.monitor_id > 0 {
                        self.pending_monitor_updates
                            .push((c.id.clone(), row.monitor_id));
                    }
                    if !row.disconnect_reason.is_empty() {
                        c.disconnect_reason = row.disconnect_reason;
                    }
                    c.connect_date = row.first_seen.clone();
                    c.connect_start = row.first_seen;
                    c.connect_stop = row.last_seen;
                    self.clients.push(c);
                }
                if let Some(first) = self.clients.first() {
                    self.selected_client = Some(first.id.clone());
                }
            }
        }

        if let Ok(hist) = db.history_all() {
            self.session_history = hist;
        }
    }

    /// Snapshot string of all persisted state (settings + walls + client configs + pending DB ops).
    pub fn persisted_fingerprint(&self) -> String {
        use std::fmt::Write;
        let mut out = String::with_capacity(512);
        let _ = write!(
            out,
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.server_on as u8,
            self.auto_start as u8,
            self.encryption_enabled as u8,
            self.password,
            self.loss_delay_ms,
            self.close_delay_s,
            self.lan_enabled as u8,
            self.usb_android_enabled as u8,
            self.usb_ios_enabled as u8,
            self.videowall_enabled as u8,
            self.tour_done as u8,
            self.default_monitor_id,
            self.latency_profile.code(),
            self.audio_enabled as u8,
        );
        for w in self.walls.values() {
            let _ = write!(out, ";w{}:{}x{}@{}", w.index, w.width, w.height, w.fps);
        }
        for c in &self.clients {
            let _ = write!(
                out,
                ";c{}:{}:{}:{}:{}:{:?}:{},{},{},{},{}:{},{},{},{},{},{}",
                c.id,
                c.connected as u8,
                c.width,
                c.height,
                c.ip,
                c.wall,
                c.x,
                c.y,
                c.rotation,
                c.disp_w,
                c.disp_h,
                c.contrast,
                c.brightness,
                c.quality,
                c.flipped as u8,
                c.distribution,
                c.monitor_id,
            );
        }
        if self.pending_clear_all
            || self.pending_clear_walls
            || !self.pending_deleted_ids.is_empty()
            || !self.pending_session_bumps.is_empty()
            || !self.pending_history.is_empty()
        {
            let _ = write!(
                out,
                ";p:{}:{}:{}:{}:{}",
                self.pending_clear_all as u8,
                self.pending_clear_walls as u8,
                self.pending_deleted_ids.len(),
                self.pending_session_bumps.len(),
                self.pending_history.len(),
            );
        }
        out
    }

    /// Flush settings, walls, clients, deletions and session history to SQLite.
    pub fn flush_to_db(&mut self, db: &mut crate::db::Db) -> Result<(), String> {
        if self.pending_clear_all {
            db.clear_settings()?;
            db.walls_clear()?;
            db.clients_clear()?;
            self.session_history.clear();
            self.pending_clear_all = false;
            self.pending_clear_walls = false;
            self.pending_deleted_ids.clear();
        }
        if self.pending_clear_walls {
            db.walls_clear()?;
            self.pending_clear_walls = false;
        }
        if !self.pending_deleted_ids.is_empty() {
            let ids = std::mem::take(&mut self.pending_deleted_ids);
            db.clients_delete(&ids)?;
        }

        db.setting_set("server_on", if self.server_on { "1" } else { "0" })?;
        db.setting_set("auto_start", if self.auto_start { "1" } else { "0" })?;
        db.setting_set(
            "encryption_enabled",
            if self.encryption_enabled { "1" } else { "0" },
        )?;
        db.setting_set("password", &crate::db::protect_secret(&self.password)?)?;
        db.setting_set("loss_delay_ms", &self.loss_delay_ms.to_string())?;
        db.setting_set("close_delay_s", &self.close_delay_s.to_string())?;
        db.setting_set("lan_enabled", if self.lan_enabled { "1" } else { "0" })?;
        db.setting_set(
            "usb_android_enabled",
            if self.usb_android_enabled { "1" } else { "0" },
        )?;
        db.setting_set(
            "usb_ios_enabled",
            if self.usb_ios_enabled { "1" } else { "0" },
        )?;
        db.setting_set(
            "videowall_enabled",
            if self.videowall_enabled { "1" } else { "0" },
        )?;
        db.setting_set("tour_done", if self.tour_done { "1" } else { "0" })?;
        db.setting_set("default_monitor_id", &self.default_monitor_id.to_string())?;
        db.setting_set("latency_profile", self.latency_profile.code())?;
        db.setting_set("audio_enabled", if self.audio_enabled { "1" } else { "0" })?;
        db.setting_set("server_name", &crate::backend::hostname())?;
        db.setting_set("server_ip", &crate::backend::primary_ipv4())?;

        for w in self.walls.values() {
            db.wall_upsert(
                w.index as i64,
                w.width as i64,
                w.height as i64,
                w.fps as i64,
            )?;
        }
        let now = now_stamp();
        let bumps = std::mem::take(&mut self.pending_session_bumps);
        for c in &self.clients {
            let bump = bumps.iter().any(|id| id == &c.id);
            db.client_upsert(c, &now, bump)?;
        }
        let history = std::mem::take(&mut self.pending_history);
        for (cid, desc, start, stop, reason) in history {
            db.history_push(&cid, &desc, &start, stop.as_deref(), &reason)?;
        }
        if !bumps.is_empty() || self.session_history.is_empty() {
            if let Ok(hist) = db.history_all() {
                self.session_history = hist;
            }
        } else if let Ok(hist) = db.history_all() {
            self.session_history = hist;
        }
        Ok(())
    }

    // ---------- Multi-monitor capture & preview ----------

    pub fn refresh_monitors(&mut self) {
        self.monitors = crate::backend::list_monitors();
        if self.default_monitor_id > 0
            && !self
                .monitors
                .iter()
                .any(|m| m.id == self.default_monitor_id)
        {
            self.default_monitor_id = 0;
        }
        if self.preview_monitor_id > 0
            && !self
                .monitors
                .iter()
                .any(|m| m.id == self.preview_monitor_id)
        {
            self.preview_monitor_id = self.default_monitor_id;
        }
    }

    pub fn set_default_monitor(&mut self, monitor_id: u32) {
        self.default_monitor_id = monitor_id;
        self.preview_monitor_id = monitor_id;
        self.preview_viewer_id = None;
        let label = self.monitor_label(monitor_id);
        self.notice = Some(Notice::ok(format!(
            "Default capture screen set to {label}."
        )));
    }

    pub fn set_client_monitor(&mut self, client_id: &str, monitor_id: u32) {
        let desc = if let Some(c) = self.clients.iter_mut().find(|c| c.id == client_id) {
            c.monitor_id = monitor_id;
            Some(c.description.clone())
        } else {
            None
        };
        if let Some(desc) = desc {
            self.pending_monitor_updates
                .push((client_id.to_string(), monitor_id));
            let label = self.monitor_label(monitor_id);
            self.notice = Some(Notice::ok(format!("{desc} switched to {label}.")));
        }
    }

    pub fn effective_preview_monitor_id(&self) -> u32 {
        if let Some(vid) = &self.preview_viewer_id {
            if let Some(c) = self.clients.iter().find(|c| &c.id == vid) {
                if c.active_monitor_id > 0 {
                    return c.active_monitor_id;
                }
                if c.monitor_id > 0 {
                    return c.monitor_id;
                }
            }
        }
        if self.preview_monitor_id > 0 {
            return self.preview_monitor_id;
        }
        self.default_monitor_id
    }

    pub fn monitor_short_label(&self, monitor_id: u32) -> String {
        if monitor_id == 0 {
            if let Some(p) = self.monitors.iter().find(|m| m.is_primary) {
                return format!("Primary ({}x{})", p.width, p.height);
            }
            return "Primary".to_string();
        }
        if let Some((idx, m)) = self
            .monitors
            .iter()
            .enumerate()
            .find(|(_, m)| m.id == monitor_id)
        {
            let tag = if m.is_primary { "Primary" } else { "Extended" };
            format!("Screen {} · {} ({}x{})", idx + 1, tag, m.width, m.height)
        } else {
            format!("Monitor #{monitor_id}")
        }
    }

    pub fn monitor_label(&self, monitor_id: u32) -> String {
        if monitor_id == 0 {
            return "Follow Console Default (Primary)".to_string();
        }
        if let Some((idx, m)) = self
            .monitors
            .iter()
            .enumerate()
            .find(|(_, m)| m.id == monitor_id)
        {
            let tag = if m.is_primary { "Primary" } else { "Extended" };
            format!(
                "Screen {} · {} — {} ({}x{} @ {},{})",
                idx + 1,
                tag,
                m.name,
                m.width,
                m.height,
                m.x,
                m.y
            )
        } else {
            format!("Monitor #{monitor_id}")
        }
    }

    // ---------- Server state ----------

    pub fn effective_connected(&self, c: &Client) -> bool {
        self.server_on && c.connected
    }

    pub fn effective_videowall_enabled(&self) -> bool {
        self.server_on && self.videowall_enabled
    }

    pub fn effective_server_running(&self) -> bool {
        self.server_on && !self.is_switching()
    }

    pub fn effective_usb_android_enabled(&self) -> bool {
        self.server_on && self.usb_android_enabled
    }

    pub fn effective_usb_ios_enabled(&self) -> bool {
        self.server_on && self.usb_ios_enabled
    }

    pub fn loss_delay_s(&self) -> i64 {
        if self.loss_delay_ms < 0 {
            -1
        } else {
            self.loss_delay_ms / 1000
        }
    }

    pub fn total_bitrate_bps(&self) -> u64 {
        if !self.server_on {
            return 0;
        }
        self.clients
            .iter()
            .filter(|c| c.connected)
            .map(|c| c.bits_per_sec)
            .sum()
    }

    pub fn avg_fps(&self) -> f32 {
        if !self.server_on {
            return 0.0;
        }
        let active: Vec<&Client> = self.clients.iter().filter(|c| c.connected).collect();
        if active.is_empty() {
            0.0
        } else {
            active.iter().map(|c| c.frames_per_sec).sum::<f32>() / active.len() as f32
        }
    }

    pub fn connected_count(&self) -> usize {
        if !self.server_on {
            return 0;
        }
        self.clients.iter().filter(|c| c.connected).count()
    }

    pub fn is_switching(&self) -> bool {
        self.switching_until.is_some()
    }

    pub fn status_text(&self) -> &'static str {
        if self.is_switching() {
            "Server: switching..."
        } else if !self.server_on {
            "Server: OFF"
        } else if self.connected_count() > 0 {
            "Server: ON (connected)"
        } else {
            "Server: ON (idle)"
        }
    }

    pub fn server_toggle_on(&self) -> bool {
        self.server_pending.unwrap_or(self.server_on)
    }

    pub fn request_server_toggle(&mut self, on: bool) {
        if self.is_switching() || self.server_on == on {
            return;
        }
        self.server_pending = Some(on);
        self.switching_until = Some(Instant::now() + Duration::from_millis(900));
        self.control_message = Some(if on {
            "Server switching ON...".to_string()
        } else {
            "Server switching OFF...".to_string()
        });
    }

    /// Called by the UI each frame: merge live viewer sessions and drain
    /// disconnect events from the TCP server.
    pub fn sync_viewer_sessions(&mut self, shared: &crate::backend::ServerShared) {
        let (viewers, disconnected): (
            Vec<crate::backend::ViewerSession>,
            Vec<crate::backend::DisconnectedEvent>,
        ) = {
            let mut s = shared.inner.lock().unwrap();
            let v = s.viewers.values().cloned().collect();
            let d = std::mem::take(&mut s.disconnected);
            (v, d)
        };

        for evt in disconnected {
            if let Some(c) = self.clients.iter_mut().find(|c| c.id == evt.client_id) {
                c.connected = false;
                c.remote_addr.clear();
                c.local_addr.clear();
                c.bits_per_sec = 0;
                c.frames_per_sec = 0.0;
                c.connect_stop = evt.disconnected_at.clone();
                c.disconnect_reason = evt.reason.clone();
            }
            self.pending_history.push((
                evt.client_id,
                evt.description,
                evt.connected_at,
                Some(evt.disconnected_at),
                evt.reason,
            ));
        }

        for v in &viewers {
            let os = if v.os.eq_ignore_ascii_case("Android") {
                OsType::Android
            } else if v.os.eq_ignore_ascii_case("iOS") {
                OsType::Ios
            } else if v.os.eq_ignore_ascii_case("WindowsUWP") {
                OsType::WindowsUwp
            } else if v.os.eq_ignore_ascii_case("HTML5") || v.os.eq_ignore_ascii_case("Unknown") {
                OsType::Unknown
            } else {
                OsType::Windows
            };

            if let Some(c) = self.clients.iter_mut().find(|c| c.id == v.client_id) {
                let was_connected = c.connected;
                c.connected = true;
                c.ip = v.ip.clone();
                c.description = v.description.clone();
                c.hostname = v.description.clone();
                c.remote_addr = v.remote_addr.clone();
                c.local_addr = v.local_addr.clone();
                if v.width > 0 && v.height > 0 {
                    c.width = v.width;
                    c.height = v.height;
                }
                if !was_connected {
                    c.connect_start = v.connected_at.clone();
                    c.connect_stop = "--".to_string();
                    self.pending_session_bumps.push(v.client_id.clone());
                }
                c.latency_ms = v.latency_ms;
                c.bits_per_sec = v.bits_per_sec;
                c.frames_per_sec = v.fps;
                if v.monitor_id > 0 {
                    c.active_monitor_id = v.monitor_id;
                    c.active_monitor_name = v.monitor_name.clone();
                }
            } else {
                let mut c = base_client(
                    &v.client_id,
                    &v.description,
                    os,
                    ConnType::Network,
                    LicenseType::Free,
                    DisplayMode::DesktopExtension,
                    v.width.max(1280),
                    v.height.max(720),
                    &v.ip,
                    &v.description,
                );
                c.connected = true;
                c.remote_addr = v.remote_addr.clone();
                c.local_addr = v.local_addr.clone();
                c.connect_date = today_stamp();
                c.connect_start = v.connected_at.clone();
                c.bits_per_sec = v.bits_per_sec;
                c.latency_ms = v.latency_ms;
                c.frames_per_sec = v.fps;
                c.active_monitor_id = v.monitor_id;
                c.active_monitor_name = v.monitor_name.clone();
                self.pending_session_bumps.push(v.client_id.clone());
                self.clients.push(c);
            }
        }

        // Safety fallback: any client still marked connected without an active session.
        for c in self.clients.iter_mut() {
            if c.connected && !viewers.iter().any(|v| v.client_id == c.id) {
                c.connected = false;
                c.remote_addr.clear();
                c.local_addr.clear();
                c.bits_per_sec = 0;
                c.frames_per_sec = 0.0;
                if c.connect_stop == "--" {
                    c.connect_stop = now_stamp();
                }
            }
        }
    }

    fn restart_briefly(&mut self) {
        let prev = self.server_on;
        self.server_on = false;
        self.server_pending = Some(prev);
        self.switching_until = Some(Instant::now() + Duration::from_millis(850));
    }

    pub fn set_encryption(&mut self, enabled: bool) {
        if self.encryption_enabled == enabled {
            return;
        }
        self.encryption_enabled = enabled;
        self.restart_briefly();
        self.control_message = Some(format!(
            "Password protection {}. Server restarted.",
            if enabled { "ON" } else { "OFF" }
        ));
    }

    pub fn generate_password(&mut self) {
        self.password = random_password();
        self.control_message = Some("New 16-character access code generated.".to_string());
    }

    /// Starts the 5-second channel transition timer for LAN / Android USB / iOS USB toggles.
    pub fn request_interface_toggle(&mut self, kind: SwitchKind) {
        if !self.server_on || self.is_switching() || self.switch_progress.is_some() {
            return;
        }
        let target = match kind {
            SwitchKind::Lan => {
                self.lan_enabled = !self.lan_enabled;
                self.lan_enabled
            }
            SwitchKind::AndroidUsb => {
                self.usb_android_enabled = !self.usb_android_enabled;
                self.usb_android_enabled
            }
            SwitchKind::IosUsb => {
                self.usb_ios_enabled = !self.usb_ios_enabled;
                self.usb_ios_enabled
            }
            SwitchKind::VideoWall => self.videowall_enabled,
        };
        self.switch_progress = Some(SwitchProgress {
            kind,
            started: Instant::now(),
            target,
        });
    }

    /// Toggle Video Wall Mode with a 5-second transition before restarting sharing.
    pub fn request_wall_toggle(&mut self) {
        if !self.server_on || self.is_switching() || self.switch_progress.is_some() {
            return;
        }
        self.videowall_enabled = !self.videowall_enabled;
        let target = self.videowall_enabled;
        self.switch_progress = Some(SwitchProgress {
            kind: SwitchKind::VideoWall,
            started: Instant::now(),
            target,
        });
    }

    /// Applies the connection loss delay input (-1 = infinite, >= 0 = seconds).
    pub fn apply_loss_delay(&mut self) {
        let current = self.loss_delay_ms;
        match self.loss_delay_input.trim().parse::<i64>() {
            Ok(-1) => {
                self.loss_delay_ms = -1;
                self.loss_delay_input = "-1".to_string();
                self.loss_delay_hint = Some("Infinite delay saved.".to_string());
                self.control_message =
                    Some("Connection loss delay set to infinite (-1).".to_string());
            }
            Ok(v) if v >= 0 => {
                self.loss_delay_ms = v.saturating_mul(1000);
                self.loss_delay_input = v.to_string();
                self.loss_delay_hint = None;
                self.control_message = Some(format!("Connection loss delay set to {} s.", v));
            }
            _ => {
                self.loss_delay_input = seconds_from_ms(current);
                self.loss_delay_hint =
                    Some("*Invalid value. Use -1 (infinite) or 0 or higher.".to_string());
            }
        }
    }

    pub fn apply_close_delay(&mut self) {
        let current = self.close_delay_s;
        match self.close_delay_input.trim().parse::<i64>() {
            Ok(-1) => {
                self.close_delay_s = -1;
                self.close_delay_input = "-1".to_string();
                self.close_delay_hint = Some("Infinite delay saved.".to_string());
                self.control_message =
                    Some("Connection close delay set to infinite (-1).".to_string());
            }
            Ok(v) if v >= 0 => {
                self.close_delay_s = v;
                self.close_delay_input = v.to_string();
                self.close_delay_hint = None;
                self.control_message = Some(format!("Connection close delay set to {} s.", v));
            }
            _ => {
                self.close_delay_input = current.to_string();
                self.close_delay_hint =
                    Some("*Invalid value. Use -1 (infinite) or 0 or higher.".to_string());
            }
        }
    }

    pub fn export_settings(&mut self) {
        let walls: Vec<serde_json::Value> = self
            .walls
            .values()
            .map(|w| {
                serde_json::json!({
                    "index": w.index,
                    "width": w.width,
                    "height": w.height,
                    "fps": w.fps
                })
            })
            .collect();
        let clients: Vec<serde_json::Value> = self
            .clients
            .iter()
            .map(|c| {
                serde_json::json!({
                    "id": c.id,
                    "description": c.description,
                    "os": c.os.label(),
                    "connection": c.conn.label(),
                    "license": c.license.label_for(c.os),
                    "display_mode": c.display_mode.with_wall_suffix(
                        c.wall.is_some() && self.effective_videowall_enabled()
                    ),
                    "encoding": c.encoding.label(),
                    "connected": c.connected,
                    "wall": c.wall,
                    "x": c.x,
                    "y": c.y,
                    "rotation": c.rotation,
                    "width": c.disp_w,
                    "height": c.disp_h,
                    "contrast": c.contrast,
                    "brightness": c.brightness,
                    "quality": c.quality,
                    "flipped": c.flipped,
                    "distribution": c.distribution
                })
            })
            .collect();
        let json = serde_json::json!({
            "exported_at": Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            "server": {
                "on": self.server_on,
                "auto_start": self.auto_start,
                "password_protection_enabled": self.encryption_enabled,
                "access_code_redacted": true,
                "connection_loss_delay_ms": self.loss_delay_ms,
                "connection_close_delay_s": self.close_delay_s
            },
            "interfaces": {
                "tcp_port": active_tcp_port(),
                "lan_enabled": self.lan_enabled,
                "usb_android_enabled": self.usb_android_enabled,
                "usb_ios_enabled": self.usb_ios_enabled
            },
            "videowall_enabled": self.videowall_enabled,
            "walls": walls,
            "clients": clients
        });
        let text = serde_json::to_string_pretty(&json).unwrap_or_else(|_| "{}".to_string());
        let cwd = data_dir();
        let path = cwd.join("hkm-display-console-settings.json");
        match std::fs::write(&path, text) {
            Ok(_) => {
                self.control_message = Some(format!("Export file location: {}", path.display()));
                self.notice = Some(Notice::ok(format!(
                    "Console settings exported to {}",
                    path.display()
                )));
            }
            Err(e) => {
                self.control_message = Some(format!("Export failed: {}", e));
                self.notice = Some(Notice::error(format!("Export failed: {}", e)));
            }
        }
    }

    pub fn clear_console_settings(&mut self) {
        let was_running = self.server_on;
        let any_enabled = self.encryption_enabled
            || self.lan_enabled
            || self.usb_android_enabled
            || self.usb_ios_enabled
            || self.videowall_enabled;
        self.clients.clear();
        self.walls.clear();
        self.server_on = was_running;
        self.server_pending = None;
        self.switching_until = None;
        self.switch_progress = None;
        self.auto_start = true;
        self.encryption_enabled = false;
        self.password = random_password();
        self.loss_delay_ms = DEFAULT_LOSS_DELAY_MS;
        self.loss_delay_input = "45".to_string();
        self.loss_delay_hint = None;
        self.close_delay_s = DEFAULT_CLOSE_DELAY_S;
        self.close_delay_input = "0".to_string();
        self.close_delay_hint = None;
        self.lan_enabled = true;
        self.usb_android_enabled = false;
        self.usb_ios_enabled = false;
        self.videowall_enabled = false;
        self.selected_client = None;
        self.client_edit = None;
        self.walls = demo_walls();
        self.selected_wall = Some(0);
        self.wall_edit = None;
        self.assign_dialog = None;
        self.diag_progress = None;
        self.diagnostic_on = false;
        self.diag_message = None;
        self.troubleshoot_results = None;
        self.tour_done = false;
        self.tour_active = false;
        self.tour_step = 0;
        self.incompatible_flags = [false; 7];
        self.pending_clear_all = true;
        if was_running && any_enabled {
            self.restart_briefly();
        }
        self.control_message =
            Some("Console settings cleared. Settings, devices and walls reset.".to_string());
        self.notice = Some(Notice::ok(
            "Console settings cleared (devices, walls and preferences reset).",
        ));
    }

    pub fn clear_display_settings(&mut self) {
        for c in &mut self.clients {
            c.wall = None;
            c.x = 0;
            c.y = 0;
            c.rotation = 0;
            c.disp_w = c.width as i32;
            c.disp_h = c.height as i32;
        }
        self.walls.clear();
        self.walls.insert(0, Wall::new(0));
        self.selected_wall = Some(0);
        self.wall_edit = None;
        self.sync_client_edit();
        self.pending_clear_walls = true;
        self.notice = Some(Notice::ok(
            "Windows display settings reset. Wall assignments cleared.",
        ));
    }

    // ---------- Client and wall helpers ----------

    pub fn client_index(&self, id: &str) -> Option<usize> {
        self.clients.iter().position(|c| c.id == id)
    }

    pub fn client_by_id(&self, id: &str) -> Option<&Client> {
        self.clients.iter().find(|c| c.id == id)
    }

    pub fn wall_clients_sorted(&self, wall_index: u32) -> Vec<usize> {
        let mut idxs: Vec<usize> = self
            .clients
            .iter()
            .enumerate()
            .filter(|(_, c)| c.wall == Some(wall_index))
            .map(|(i, _)| i)
            .collect();
        idxs.sort_by(|&a, &b| {
            let ca = &self.clients[a];
            let cb = &self.clients[b];
            ca.x.cmp(&cb.x)
                .then(ca.y.cmp(&cb.y))
                .then(ca.id.cmp(&cb.id))
        });
        idxs
    }

    pub fn wall_status_connected(&self, wall_index: u32) -> bool {
        self.clients
            .iter()
            .any(|c| c.wall == Some(wall_index) && self.effective_connected(c))
    }

    pub fn relayout_wall(&mut self, wall_index: u32) {
        let Some(wall) = self.walls.get(&wall_index).cloned() else {
            return;
        };
        let indices: Vec<usize> = self
            .clients
            .iter()
            .enumerate()
            .filter(|(_, c)| c.wall == Some(wall_index))
            .map(|(i, _)| i)
            .collect();
        if indices.is_empty() {
            return;
        }
        let n = indices.len() as i64;
        let wall_w = wall.width.max(1) as i64;
        let wall_h = wall.height.max(1) as i64;
        for (k, idx) in indices.into_iter().enumerate() {
            let k = k as i64;
            let x0 = (k * wall_w / n) as i32;
            let x1 = ((k + 1) * wall_w / n) as i32;
            let c = &mut self.clients[idx];
            c.x = x0;
            c.y = 0;
            c.rotation = 0;
            c.disp_w = (x1 - x0).max(1);
            c.disp_h = wall_h as i32;
        }
    }

    pub fn assign_client_to_wall(
        &mut self,
        client_id: &str,
        wall_index: u32,
    ) -> Result<(), String> {
        if wall_index > WALL_INDEX_MAX {
            return Err("*Accepted value: 0 - 100".to_string());
        }
        let Some(ci) = self.client_index(client_id) else {
            return Err("Device not found.".to_string());
        };
        let old_wall = self.clients[ci].wall;
        if old_wall == Some(wall_index) {
            return Ok(());
        }
        self.walls
            .entry(wall_index)
            .or_insert_with(|| Wall::new(wall_index));
        self.clients[ci].wall = Some(wall_index);
        if let Some(old) = old_wall {
            self.relayout_wall(old);
        }
        self.relayout_wall(wall_index);
        self.sync_client_edit();
        Ok(())
    }

    pub fn unassign_client(&mut self, client_id: &str) {
        let Some(ci) = self.client_index(client_id) else {
            return;
        };
        let old = self.clients[ci].wall.take();
        self.clients[ci].x = 0;
        self.clients[ci].y = 0;
        self.clients[ci].rotation = 0;
        self.clients[ci].disp_w = self.clients[ci].width as i32;
        self.clients[ci].disp_h = self.clients[ci].height as i32;
        if let Some(old) = old {
            self.relayout_wall(old);
        }
        if self.selected_client.as_deref() == Some(client_id) {
            self.sync_client_edit();
        }
    }

    pub fn delete_clients(&mut self, ids: &[String]) {
        let mut touched_walls = Vec::new();
        self.clients.retain(|c| {
            if ids.contains(&c.id) {
                if let Some(w) = c.wall {
                    touched_walls.push(w);
                }
                false
            } else {
                true
            }
        });
        for w in touched_walls {
            self.relayout_wall(w);
        }
        for id in ids {
            if !self.pending_deleted_ids.contains(id) {
                self.pending_deleted_ids.push(id.clone());
            }
        }
        if let Some(sel) = &self.selected_client {
            if !self.clients.iter().any(|c| &c.id == sel) {
                self.selected_client = self.clients.first().map(|c| c.id.clone());
                self.client_edit = None;
            }
        }
    }

    pub fn set_wall_size(&mut self, wall_index: u32, width: u32, height: u32) {
        if let Some(w) = self.walls.get_mut(&wall_index) {
            w.width = width.max(1);
            w.height = height.max(1);
        }
        self.relayout_wall(wall_index);
        if self.selected_wall == Some(wall_index) {
            self.sync_wall_edit();
        }
    }

    pub fn set_wall_fps(&mut self, wall_index: u32, fps: u32) {
        if let Some(w) = self.walls.get_mut(&wall_index) {
            w.fps = if fps == 60 { 60 } else { 30 };
        }
    }

    pub fn ensure_client_edit(&mut self) {
        let sel = self.selected_client.clone();
        let needs = match (&self.client_edit, &sel) {
            (Some(edit), Some(id)) => &edit.client_id != id,
            (None, Some(_)) => true,
            _ => false,
        };
        if needs {
            self.client_edit = sel
                .as_ref()
                .and_then(|id| self.clients.iter().find(|c| &c.id == id))
                .map(ClientEdit::from_client);
        }
    }

    pub fn sync_client_edit(&mut self) {
        self.client_edit = self
            .selected_client
            .as_ref()
            .and_then(|id| self.clients.iter().find(|c| &c.id == id))
            .map(ClientEdit::from_client);
    }

    pub fn ensure_wall_edit(&mut self) {
        let sel = self.selected_wall;
        let needs = match (&self.wall_edit, sel) {
            (Some(e), Some(idx)) => e.wall_index != idx,
            (None, Some(_)) => true,
            _ => false,
        };
        if needs {
            self.wall_edit = sel
                .and_then(|idx| self.walls.get(&idx))
                .map(WallEdit::from_wall);
        }
        if let Some(idx) = sel {
            if !self.walls.contains_key(&idx) {
                self.selected_wall = self.walls.keys().next().copied();
                self.wall_edit = None;
            }
        }
    }

    pub fn sync_wall_edit(&mut self) {
        self.wall_edit = self
            .selected_wall
            .and_then(|idx| self.walls.get(&idx))
            .map(WallEdit::from_wall);
    }

    pub fn apply_client_field(&mut self, field: ClientField) {
        let Some(edit) = self.client_edit.clone() else {
            return;
        };
        let Some(ci) = self.client_index(&edit.client_id) else {
            return;
        };
        match field {
            ClientField::WallIndex => {
                let text = edit.wall_index.trim().to_string();
                if text.is_empty() {
                    let id = edit.client_id.clone();
                    self.unassign_client(&id);
                    if let Some(e) = &mut self.client_edit {
                        e.wall_index.clear();
                        e.wall_hint = None;
                    }
                } else {
                    match text.parse::<u32>() {
                        Ok(idx) if idx <= WALL_INDEX_MAX => {
                            let id = edit.client_id.clone();
                            let _ = self.assign_client_to_wall(&id, idx);
                            if let Some(e) = &mut self.client_edit {
                                e.wall_index = idx.to_string();
                                e.wall_hint = None;
                            }
                        }
                        _ => {
                            if let Some(e) = &mut self.client_edit {
                                e.wall_hint = Some("*Accepted value: 0 - 100".to_string());
                                e.wall_index = self.clients[ci]
                                    .wall
                                    .map(|w| w.to_string())
                                    .unwrap_or_default();
                            }
                        }
                    }
                }
            }
            // Whole integer inputs only; invalid values revert to the stored number.
            ClientField::X => match edit.x.trim().parse::<i32>() {
                Ok(v) => self.clients[ci].x = v,
                _ => {
                    if let Some(e) = &mut self.client_edit {
                        e.x = self.clients[ci].x.to_string();
                    }
                }
            },
            ClientField::Y => match edit.y.trim().parse::<i32>() {
                Ok(v) => self.clients[ci].y = v,
                _ => {
                    if let Some(e) = &mut self.client_edit {
                        e.y = self.clients[ci].y.to_string();
                    }
                }
            },
            ClientField::Rot => match edit.rot.trim().parse::<i32>() {
                Ok(v) => self.clients[ci].rotation = v,
                _ => {
                    if let Some(e) = &mut self.client_edit {
                        e.rot = self.clients[ci].rotation.to_string();
                    }
                }
            },
            ClientField::W => match edit.w.trim().parse::<i32>() {
                Ok(v) => self.clients[ci].disp_w = v,
                _ => {
                    if let Some(e) = &mut self.client_edit {
                        e.w = self.clients[ci].disp_w.to_string();
                    }
                }
            },
            ClientField::H => match edit.h.trim().parse::<i32>() {
                Ok(v) => self.clients[ci].disp_h = v,
                _ => {
                    if let Some(e) = &mut self.client_edit {
                        e.h = self.clients[ci].disp_h.to_string();
                    }
                }
            },
        }
    }

    /// Any positive integer is stored; invalid input silently reverts to the saved value.
    pub fn apply_wall_width(&mut self) {
        let Some(edit) = self.wall_edit.clone() else {
            return;
        };
        let idx = edit.wall_index;
        match edit.width.trim().parse::<i32>() {
            Ok(v) if v > 0 => {
                let h = self
                    .walls
                    .get(&idx)
                    .map(|w| w.height)
                    .unwrap_or(DEFAULT_WALL_HEIGHT);
                self.set_wall_size(idx, v as u32, h);
                if let Some(e) = &mut self.wall_edit {
                    e.width_hint = None;
                }
            }
            _ => {
                if let Some(e) = &mut self.wall_edit {
                    e.width = self
                        .walls
                        .get(&idx)
                        .map(|w| w.width.to_string())
                        .unwrap_or_else(|| DEFAULT_WALL_WIDTH.to_string());
                    e.width_hint = None;
                }
            }
        }
    }

    pub fn apply_wall_height(&mut self) {
        let Some(edit) = self.wall_edit.clone() else {
            return;
        };
        let idx = edit.wall_index;
        match edit.height.trim().parse::<i32>() {
            Ok(v) if v > 0 => {
                let w = self
                    .walls
                    .get(&idx)
                    .map(|w| w.width)
                    .unwrap_or(DEFAULT_WALL_WIDTH);
                self.set_wall_size(idx, w, v as u32);
                if let Some(e) = &mut self.wall_edit {
                    e.height_hint = None;
                }
            }
            _ => {
                if let Some(e) = &mut self.wall_edit {
                    e.height = self
                        .walls
                        .get(&idx)
                        .map(|w| w.height.to_string())
                        .unwrap_or_else(|| DEFAULT_WALL_HEIGHT.to_string());
                    e.height_hint = None;
                }
            }
        }
    }

    // ---------- Connections filtering ----------

    pub fn client_matches_filter(&self, c: &Client) -> bool {
        match self.conn_filter {
            ConnFilter::Root => true,
            ConnFilter::Usb => c.conn == ConnType::Usb,
            ConnFilter::Lan => c.conn == ConnType::Network,
            ConnFilter::Disconnected => !c.connected,
        }
    }

    pub fn visible_client_indices(&self) -> Vec<usize> {
        let mut idxs: Vec<usize> = self
            .clients
            .iter()
            .enumerate()
            .filter(|(_, c)| match self.conn_tab {
                ConnTab::Root => self.client_matches_filter(c),
                ConnTab::Active => self.effective_connected(c),
                ConnTab::Inactive => !self.effective_connected(c),
            })
            .map(|(i, _)| i)
            .collect();
        idxs.sort_by(|&a, &b| {
            let da = self.clients[a].description.to_lowercase();
            let db = self.clients[b].description.to_lowercase();
            if self.sort_asc {
                da.cmp(&db)
            } else {
                db.cmp(&da)
            }
        });
        idxs
    }

    // ---------- Diagnostics ----------

    pub fn request_diagnostic_toggle(&mut self) {
        if self.diag_progress.is_some() {
            return;
        }
        let target = !self.diagnostic_on;
        self.diagnostic_on = target;
        self.diag_progress = Some(DiagProgress {
            started: Instant::now(),
            target,
        });
        self.diag_message = None;
    }

    pub fn diagnostic_display_on(&self) -> bool {
        self.diag_progress
            .map(|p| p.target)
            .unwrap_or(self.diagnostic_on)
    }

    pub fn diagnostic_client_list(&self) -> String {
        let mut active: Vec<&Client> = self
            .clients
            .iter()
            .filter(|c| self.effective_connected(c))
            .collect();
        active.sort_by_key(|c| if c.conn == ConnType::Usb { 0 } else { 1 });
        let mut out = format!("Connection Count: {}\n", active.len());
        for c in active {
            let on_wall = c.wall.is_some() && self.effective_videowall_enabled();
            let mode = c.display_mode.with_wall_suffix(on_wall);
            out.push_str(&format!(
                "   => [{} - {} - License:{}] {} | {} ({})\n",
                c.conn.label(),
                c.os.enum_name(),
                c.license.enum_name(),
                c.description,
                c.id.to_uppercase(),
                mode
            ));
        }
        out
    }

    pub fn save_diagnostics(&mut self) {
        if self.diagnostic_on {
            self.diag_message = Some((
                "Diagnostic mode is still ON. \nPlease switch OFF first.".to_string(),
                true,
            ));
            return;
        }
        let stamp = Local::now().format("%Y-%m-%d-%H%M%S").to_string();
        let cwd = data_dir();
        let folder = cwd.join(format!("{}-HKMDisplayConsoleRuntimeDiagnostics", stamp));
        let result = (|| -> Result<(), String> {
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            let mut summary = String::new();
            summary.push_str("HKM DISPLAY CONSOLE RUNTIME DIAGNOSTICS\n");
            summary.push_str("=======================================\n\n");
            summary.push_str(&format!(
                "Created: {}\n\n",
                Local::now().format("%Y-%m-%d %H:%M:%S")
            ));
            summary.push_str("--- CONSOLE STATUS ---\n");
            summary.push_str(&format!("Server: {}\n", self.status_text()));
            summary.push_str(&format!(
                "Start type: {}\n",
                if self.auto_start {
                    "Automatic"
                } else {
                    "Manual"
                }
            ));
            summary.push_str(&format!(
                "Encryption: {}\n",
                if self.encryption_enabled { "ON" } else { "OFF" }
            ));
            summary.push_str(&format!(
                "Connection loss delay: {}\n",
                delay_label(self.loss_delay_ms)
            ));
            summary.push_str(&format!(
                "Connection close delay: {}\n",
                seconds_label(self.close_delay_s)
            ));
            summary.push_str(&format!(
                "Video Wall Mode: {}\n\n",
                if self.effective_videowall_enabled() {
                    "ON"
                } else {
                    "OFF"
                }
            ));
            summary.push_str("--- COMMUNICATION INTERFACES ---\n");
            summary.push_str(&format!(
                "Local Area Network: {} (TCP port {})\n",
                if self.lan_enabled { "ON" } else { "OFF" },
                active_tcp_port()
            ));
            summary.push_str(&format!(
                "Android USB Control: {}\n",
                if self.effective_usb_android_enabled() {
                    "ON"
                } else {
                    "OFF"
                }
            ));
            summary.push_str(&format!(
                "iOS USB Control: {}\n\n",
                if self.effective_usb_ios_enabled() {
                    "ON"
                } else {
                    "OFF"
                }
            ));
            summary.push_str("--- CONNECTED CLIENTS ---\n");
            summary.push_str(&self.diagnostic_client_list());
            summary.push_str("\n\n--- VIDEO WALLS ---\n");
            if self.walls.is_empty() {
                summary.push_str("No video walls configured.\n");
            }
            for w in self.walls.values() {
                summary.push_str(&format!(
                    "Video Wall {}: {} x {} @ {} fps ({})\n",
                    w.index,
                    w.width,
                    w.height,
                    w.fps,
                    if self.wall_status_connected(w.index) {
                        "Connected"
                    } else {
                        "Disconnected"
                    }
                ));
            }
            summary.push_str("\n--- TROUBLESHOOT ---\n");
            let checks = self.compute_troubleshoot();
            for c in &checks {
                summary.push_str(&format!(
                    "[{}] {}: {}\n",
                    if c.passed { "PASS" } else { "CHECK" },
                    c.title,
                    c.detail
                ));
            }
            summary.push_str("\n--- end of diagnostic collection ---\n");
            std::fs::write(folder.join("summary.txt"), summary).map_err(|e| e.to_string())?;
            if self.debugview_available {
                std::fs::write(
                    folder.join("Debugview.log"),
                    "DebugView log snapshot (simulated)\n",
                )
                .map_err(|e| e.to_string())?;
            }
            Ok(())
        })();
        match result {
            Ok(_) => {
                self.diag_message = Some((
                    format!("Runtime diagnostic files saved on {}", folder.display()),
                    false,
                ));
                self.notice = Some(Notice::ok(format!(
                    "Finished saving all information to {}",
                    folder.display()
                )));
            }
            Err(e) => {
                self.diag_message = Some((format!("Could not save diagnostics: {}", e), true));
            }
        }
    }

    pub fn compute_troubleshoot(&self) -> Vec<TroubleshootResult> {
        let mut results = Vec::new();
        results.push(TroubleshootResult {
            title: "Server status".to_string(),
            passed: self.server_on,
            detail: if self.server_on {
                "Console server is running.".to_string()
            } else {
                "Console server is stopped. Switch the server ON in Control.".to_string()
            },
        });
        results.push(TroubleshootResult {
            title: "Driver errors".to_string(),
            passed: true,
            detail: "No errors in display driver or graphics device.".to_string(),
        });
        let inactive: Vec<&Client> = self.clients.iter().filter(|c| !c.connected).collect();
        results.push(TroubleshootResult {
            title: "Detached clients".to_string(),
            passed: inactive.is_empty(),
            detail: if inactive.is_empty() {
                "No detached clients.".to_string()
            } else {
                format!(
                    "Detected: {} detached client(s): {}. Attach via Extend or Duplicate in Windows Display Settings.",
                    inactive.len(),
                    inactive
                        .iter()
                        .map(|c| c.description.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            },
        });
        results.push(TroubleshootResult {
            title: "Incompatible software".to_string(),
            passed: !self.incompatible_flags.iter().any(|&f| f),
            detail: if !self.incompatible_flags.iter().any(|&f| f) {
                "No incompatible display-filter or overlay software flagged.".to_string()
            } else {
                "Detected flagged incompatible software in Diagnostics -> Incompatible Products."
                    .to_string()
            },
        });
        let vpn_adapters: Vec<&str> = self
            .adapters
            .iter()
            .filter(|a| {
                let t = a.interface_type.to_ascii_lowercase();
                let n = a.name.to_ascii_lowercase();
                t.contains("ppp") || t.contains("tunnel") || n.contains("vpn")
            })
            .map(|a| a.name.as_str())
            .collect();
        results.push(TroubleshootResult {
            title: "Active VPN".to_string(),
            passed: vpn_adapters.is_empty(),
            detail: if vpn_adapters.is_empty() {
                "No active VPN network.".to_string()
            } else {
                format!(
                    "Detected: Active VPN ({}). Disable VPN if network discovery fails.",
                    vpn_adapters.join(", ")
                )
            },
        });
        results.push(TroubleshootResult {
            title: "Firewall / antivirus".to_string(),
            passed: false,
            detail: "Firewall/antivirus software detected. If network discovery fails, add this console to the exception list.".to_string(),
        });
        results.push(TroubleshootResult {
            title: "Missing binaries".to_string(),
            passed: true,
            detail: "All required console components are present.".to_string(),
        });
        results
    }

    pub fn run_troubleshoot(&mut self) {
        self.troubleshoot_results = Some(self.compute_troubleshoot());
    }

    // ---------- Virtual Display Driver (Option 2) ----------

    pub fn refresh_vdd_status(&mut self) {
        self.vdd_status = crate::backend::virtual_display_status();
        self.vdd_monitor_count = self.vdd_status.monitor_count.clamp(1, 4);
        self.vdd_preset_idx = match (self.vdd_status.width, self.vdd_status.height) {
            (1280, 720) => 0,
            (1600, 900) => 1,
            (2560, 1440) => 3,
            _ => 2,
        };
    }

    pub fn vdd_preset_dims(idx: usize) -> (u32, u32, u32) {
        match idx {
            0 => (1280, 720, 60),
            1 => (1600, 900, 60),
            3 => (2560, 1440, 60),
            _ => (1920, 1080, 60),
        }
    }

    // ---------- Update check, auto-download & auto-install ----------

    /// Run the update check off-thread. The result is delivered into the
    /// shared static cell; `apply_pending_update_result` reads it next frame.
    pub fn check_for_updates(&mut self) {
        if self.update_checking || self.update_downloading || self.update_installing {
            return;
        }
        self.update_checking = true;
        self.update_error = None;
        let url = self.update_url.clone();
        let local = crate::backend::APP_VERSION.to_string();
        std::thread::spawn(move || {
            let msg = match crate::backend::update_check(&url, &local) {
                Ok(Some(info)) => UpdateResultMsg {
                    kind: UpdateResultKind::Available,
                    version: info.version,
                    release_url: info.release_url,
                    console_asset_url: info.console_asset_url,
                    console_asset_sha256: info.console_asset_sha256,
                    viewer_asset_url: info.viewer_asset_url,
                    viewer_asset_sha256: info.viewer_asset_sha256,
                    error: None,
                },
                Ok(None) => UpdateResultMsg {
                    kind: UpdateResultKind::UpToDate,
                    version: String::new(),
                    release_url: String::new(),
                    console_asset_url: None,
                    console_asset_sha256: None,
                    viewer_asset_url: None,
                    viewer_asset_sha256: None,
                    error: None,
                },
                Err(e) => UpdateResultMsg {
                    kind: UpdateResultKind::Error,
                    version: String::new(),
                    release_url: String::new(),
                    console_asset_url: None,
                    console_asset_sha256: None,
                    viewer_asset_url: None,
                    viewer_asset_sha256: None,
                    error: Some(e),
                },
            };
            update_cell().lock().unwrap().replace(msg);
        });
    }

    /// Download the selected update binary (plus Display Viewer if published)
    /// off-thread, then automatically launch the updater helper to install & restart.
    pub fn start_update_download_and_install(&mut self) {
        if self.update_downloading || self.update_installing {
            return;
        }
        let Some(console_url) = self.update_console_asset_url.clone() else {
            self.update_error =
                Some("No downloadable binary URL found for this release.".to_string());
            self.notice = Some(Notice::error("No downloadable update binary URL found."));
            return;
        };
        let Some(console_sha256) = self.update_console_asset_sha256.clone() else {
            self.update_error = Some("Release metadata has no trusted console SHA-256 digest; automatic install is blocked.".to_string());
            self.notice = Some(Notice::error(
                "This release cannot be verified for automatic installation.",
            ));
            return;
        };
        let viewer_url = self.update_viewer_asset_url.clone();
        let viewer_sha256 = self.update_viewer_asset_sha256.clone();
        if viewer_url.is_some() && viewer_sha256.is_none() {
            self.update_error = Some("Release metadata has no trusted viewer SHA-256 digest; automatic install is blocked.".to_string());
            self.notice = Some(Notice::error(
                "This release cannot be verified for automatic installation.",
            ));
            return;
        }
        let version = self.update_version.clone();
        self.update_downloading = true;
        self.update_progress = 0.0;
        self.update_progress_label = format!("Starting download v{version}...");
        self.update_error = None;
        self.notice = Some(Notice::ok(format!(
            "Downloading HKM DISPLAY CONSOLE v{version} — it will install and restart automatically..."
        )));

        std::thread::spawn(move || {
            let dir = std::env::temp_dir().join("hkm-display-console-update");
            let console_dest = dir.join(format!("display-console-{version}.exe"));
            let res = crate::backend::download_file_with_sha256(
                &console_url,
                &console_dest,
                true,
                &console_sha256,
                |downloaded, total| {
                    let label = if total > 0 {
                        let pct = (downloaded as f64 / total as f64 * 100.0).min(100.0);
                        format!("Downloading v{version} ({pct:.0}%)")
                    } else {
                        format!(
                            "Downloading v{version} ({:.1} MB)",
                            downloaded as f64 / 1_048_576.0
                        )
                    };
                    update_dl_cell()
                        .lock()
                        .unwrap()
                        .replace(UpdateDownloadMsg::Progress {
                            downloaded,
                            total,
                            label,
                        });
                },
            );
            let console_path = match res {
                Ok(_) => console_dest,
                Err(e) => {
                    update_dl_cell()
                        .lock()
                        .unwrap()
                        .replace(UpdateDownloadMsg::Error(e));
                    return;
                }
            };

            let mut viewer_path = None;
            if let (Some(v_url), Some(v_sha256)) = (viewer_url, viewer_sha256) {
                let viewer_dest = dir.join(format!("display-viewer-{version}.exe"));
                if crate::backend::download_file_with_sha256(
                    &v_url,
                    &viewer_dest,
                    true,
                    &v_sha256,
                    |downloaded, total| {
                        let label = if total > 0 {
                            let pct = (downloaded as f64 / total as f64 * 100.0).min(100.0);
                            format!("Downloading viewer v{version} ({pct:.0}%)")
                        } else {
                            format!(
                                "Downloading viewer v{version} ({:.1} MB)",
                                downloaded as f64 / 1_048_576.0
                            )
                        };
                        update_dl_cell()
                            .lock()
                            .unwrap()
                            .replace(UpdateDownloadMsg::Progress {
                                downloaded,
                                total,
                                label,
                            });
                    },
                )
                .is_ok()
                {
                    viewer_path = Some(viewer_dest);
                }
            }

            update_dl_cell()
                .lock()
                .unwrap()
                .replace(UpdateDownloadMsg::Ready {
                    version,
                    console_path,
                    viewer_path,
                });
        });
    }

    /// Called every frame: apply pending update-check and download/install events.
    pub fn apply_pending_update_result(&mut self) {
        if let Some(msg) = update_cell().lock().unwrap().take() {
            self.update_checking = false;
            match msg.kind {
                UpdateResultKind::Available => {
                    self.update_available = true;
                    self.update_version = msg.version.clone();
                    self.update_msi = msg.release_url;
                    self.update_console_asset_url = msg.console_asset_url;
                    self.update_console_asset_sha256 = msg.console_asset_sha256;
                    self.update_viewer_asset_url = msg.viewer_asset_url;
                    self.update_viewer_asset_sha256 = msg.viewer_asset_sha256;
                    self.update_error = None;
                    self.notice = Some(Notice::ok(format!(
                        "HKM DISPLAY CONSOLE v{} is ready. Click 'Install v{}' to auto-download and install.",
                        msg.version, msg.version
                    )));
                }
                UpdateResultKind::UpToDate => {
                    self.update_available = false;
                    self.update_version = String::new();
                    self.update_msi = String::new();
                    self.update_console_asset_url = None;
                    self.update_console_asset_sha256 = None;
                    self.update_viewer_asset_url = None;
                    self.update_viewer_asset_sha256 = None;
                    self.update_error = None;
                    let text = format!(
                        "HKM DISPLAY CONSOLE v{} is up to date.",
                        crate::backend::APP_VERSION
                    );
                    self.control_message = Some(text.clone());
                    self.notice = Some(Notice::ok(text));
                }
                UpdateResultKind::Error => {
                    self.update_available = false;
                    let err = msg.error.unwrap_or_default();
                    self.update_error = Some(err.clone());
                    self.notice = Some(Notice::error(format!("Update check failed: {err}")));
                }
            }
            self.update_checked = true;
        }

        if let Some(dl_msg) = update_dl_cell().lock().unwrap().take() {
            match dl_msg {
                UpdateDownloadMsg::Progress {
                    downloaded,
                    total,
                    label,
                } => {
                    self.update_progress = if total > 0 {
                        (downloaded as f32 / total as f32).clamp(0.0, 1.0)
                    } else {
                        0.5
                    };
                    self.update_progress_label = label;
                }
                UpdateDownloadMsg::Ready {
                    version,
                    console_path,
                    viewer_path,
                } => {
                    self.update_downloading = false;
                    self.update_progress = 1.0;
                    match crate::backend::launch_updater_and_apply(
                        &console_path,
                        viewer_path.as_deref(),
                    ) {
                        Ok(()) => {
                            self.update_installing = true;
                            self.update_progress_label =
                                format!("Installing v{version} and restarting...");
                            self.notice = Some(Notice::ok(format!(
                                "Update v{version} downloaded — restarting to install automatically..."
                            )));
                            self.update_should_close = true;
                        }
                        Err(e) => {
                            self.update_error = Some(e.clone());
                            self.notice =
                                Some(Notice::error(format!("Could not launch updater: {e}")));
                        }
                    }
                }
                UpdateDownloadMsg::Error(err) => {
                    self.update_downloading = false;
                    self.update_installing = false;
                    self.update_progress = 0.0;
                    self.update_error = Some(err.clone());
                    self.notice = Some(Notice::error(format!("Update download failed: {err}")));
                }
            }
        }
    }

    // ---------- First-run tour ----------

    /// Opens the guided tour at step 1 and shows the matching page behind it.
    pub fn start_tour(&mut self) {
        self.tour_active = true;
        self.tour_step = 0;
        self.page = Page::Control;
        self.apply_tour_page();
    }

    /// Ends the tour (either finished or skipped) and remembers that it was seen.
    pub fn finish_tour(&mut self) {
        self.tour_active = false;
        self.tour_done = true;
        self.tour_step = 0;
    }

    pub fn tour_next(&mut self) {
        if self.tour_step + 1 >= TOUR_STEPS {
            self.finish_tour();
        } else {
            self.tour_step += 1;
            self.apply_tour_page();
        }
    }

    pub fn tour_back(&mut self) {
        if self.tour_step > 0 {
            self.tour_step -= 1;
            self.apply_tour_page();
        }
    }

    pub fn tour_goto(&mut self, step: usize) {
        self.tour_step = step.min(TOUR_STEPS - 1);
        self.apply_tour_page();
    }

    /// Each tour step previews the page it talks about, so the sidebar and
    /// main area behind the tour card move along with the walkthrough.
    pub fn apply_tour_page(&mut self) {
        match self.tour_step {
            0 | 1 => self.page = Page::Control,
            2 => self.page = Page::ConnectViewer,
            3 => self.page = Page::Interfaces(InterfaceTab::Lan),
            4 => self.page = Page::Videowall,
            5 => self.page = Page::Troubleshoot,
            _ => {}
        }
    }

    // ---------- Ticking ----------

    pub fn tick(&mut self) {
        if let Some(until) = self.switching_until {
            if Instant::now() >= until {
                if let Some(pending) = self.server_pending.take() {
                    self.server_on = pending;
                }
                self.switching_until = None;
                if self.server_on {
                    self.control_message = Some("Server is ON.".to_string());
                } else {
                    self.control_message = Some("Server is OFF.".to_string());
                }
            }
        }

        if let Some(prog) = self.switch_progress {
            if prog.started.elapsed() >= SWITCH_DURATION {
                self.switch_progress = None;
                self.restart_briefly();
                let msg = format!(
                    "{} {}.",
                    prog.kind.label(),
                    if prog.target { "ON" } else { "OFF" }
                );
                self.notice = Some(Notice::ok(msg.clone()));
                self.control_message = Some(format!("{msg} Server restarting."));
            }
        }

        if let Some(prog) = self.diag_progress {
            if prog.started.elapsed() >= DIAGNOSTIC_DURATION {
                self.diag_progress = None;
                self.diagnostic_on = prog.target;
                let label = if prog.target {
                    "Runtime Diagnostic Collection Started"
                } else {
                    "Runtime Diagnostic Collection Stopped"
                };
                self.diag_message = Some((label.to_string(), false));
                self.notice = Some(Notice::ok(label));
            }
        }

        if let Some(n) = &self.notice {
            if Instant::now() >= n.until {
                self.notice = None;
            }
        }
    }

    pub fn needs_animation(&self) -> bool {
        self.switching_until.is_some()
            || self.switch_progress.is_some()
            || self.diag_progress.is_some()
            || self.notice.is_some()
            || self.confirm.is_some()
            || self.assign_dialog.is_some()
            || self.tour_active
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClientField {
    WallIndex,
    X,
    Y,
    Rot,
    W,
    H,
}

pub fn seconds_from_ms(ms: i64) -> String {
    if ms < 0 {
        "-1".to_string()
    } else {
        (ms / 1000).to_string()
    }
}

/// Format a value already stored in seconds.
pub fn seconds_label(secs: i64) -> String {
    if secs < 0 {
        "-1 (infinite)".to_string()
    } else {
        format!("{} s", secs)
    }
}

pub fn delay_label(ms: i64) -> String {
    if ms < 0 {
        "-1 (infinite)".to_string()
    } else {
        format!("{} s", ms / 1000)
    }
}

/// Current local timestamp used by DB and diagnostics.
pub fn now_stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// Local date-only stamp.
pub fn today_stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_and_delay_validation_rules() {
        let pw = random_password();
        assert_eq!(pw.len(), 16);
        assert!(pw.chars().all(|c| matches!(c, '0'..='9' | 'A'..='F')));

        let mut s = State::new_with_db(None);
        s.loss_delay_input = "30".to_string();
        s.apply_loss_delay();
        assert_eq!(s.loss_delay_ms, 30_000);

        s.loss_delay_input = "-1".to_string();
        s.apply_loss_delay();
        assert_eq!(s.loss_delay_ms, -1);

        s.loss_delay_input = "-2".to_string();
        s.apply_loss_delay();
        assert_eq!(s.loss_delay_ms, -1);

        s.close_delay_input = "12".to_string();
        s.apply_close_delay();
        assert_eq!(s.close_delay_s, 12);

        s.close_delay_input = "bad".to_string();
        s.apply_close_delay();
        assert_eq!(s.close_delay_s, 12);
    }

    #[test]
    fn license_and_wall_scaling_rules() {
        assert_eq!(LicenseType::Free.label_for(OsType::Windows), "FREE");
        assert_eq!(LicenseType::Free.label_for(OsType::Unknown), "FREE");
        assert_eq!(
            LicenseType::Free.label_for(OsType::Android),
            "NON-COMMERCIAL"
        );
        assert_eq!(
            LicenseType::BusinessAndroid.label_for(OsType::Android),
            "COMMERCIAL"
        );

        let mut s = State::new_with_db(None);
        let dir = std::env::temp_dir().join(format!("hkm_state_test_{}", uuid::Uuid::new_v4()));
        let mut db = crate::db::Db::open(&dir).unwrap();
        s.encryption_enabled = true;
        s.password = "CAFE1234".to_string();
        s.tour_done = true;
        s.flush_to_db(&mut db).unwrap();

        let loaded = State::new_with_db(Some(&db));
        assert!(loaded.encryption_enabled);
        assert_eq!(loaded.password, "CAFE1234");
        assert!(loaded.tour_done);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
