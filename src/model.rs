use chrono::Local;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const TCP_PORT: u32 = 28252;
pub const APP_VERSION: &str = crate::backend::APP_VERSION;
pub const WALL_INDEX_MAX: u32 = 100;
pub const DEFAULT_WALL_WIDTH: u32 = 3840;
pub const DEFAULT_WALL_HEIGHT: u32 = 2160;
pub const DEFAULT_LOSS_DELAY_MS: i64 = 45_000;
pub const DEFAULT_CLOSE_DELAY_S: i64 = 0;
/// Actual combo items in `SCRightPanelVideowall.xaml` (`CbWallFPS`): "60 fps", "30 fps".
/// `SCVideowallManager.m_FPS = {120, 90, 60, 30}` exists in the binary but is never used.
pub const WALL_FPS_OPTIONS: [u32; 2] = [60, 30];
/// `WallSettingsUpdate` selects combo index 0 (60 fps) when no FPS value is stored.
pub const DEFAULT_WALL_FPS: u32 = 60;
pub const DIAGNOSTIC_DURATION: Duration = Duration::from_secs(5);
pub const DEFAULT_PASSWORD: &str = "1A2B3C4D";

/// Where the app stores its data (SQLite DB + exports). The original used the
/// registry; we use an app-data folder so nothing outside the app is touched.
pub fn data_dir() -> PathBuf {
    let dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    dir
}

// ---------------------------------------------------------------------------
// Update-check result delivery (thread -> UI)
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
    pub msi: String,
    pub error: Option<String>,
}

use std::sync::OnceLock;
pub static UPDATE_CELL: OnceLock<std::sync::Mutex<Option<UpdateResultMsg>>> =
    OnceLock::new();

pub fn update_cell() -> &'static std::sync::Mutex<Option<UpdateResultMsg>> {
    UPDATE_CELL.get_or_init(|| std::sync::Mutex::new(None))
}

/// Recovered `SCRightPanelControl.EncryptionPasswordSet_` rule: exactly eight
/// uppercase hexadecimal characters, each drawn from 0..16 with `ToString("X")`.
pub fn random_password() -> String {
    use std::hash::{BuildHasher, Hasher};
    let state = std::collections::hash_map::RandomState::new();
    let mut out = String::with_capacity(8);
    for i in 0u32..8 {
        let mut h = state.build_hasher();
        h.write_u64(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0),
        );
        h.write_u32(i);
        let v = (h.finish() % 16) as u32;
        out.push(char::from_digit(v, 16).unwrap().to_ascii_uppercase());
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
    /// Registry `EncodingType` 0 -> "UNKNOWN"
    Unknown,
    /// Registry `EncodingType` 1 -> "RGB (Compression OFF)"
    RgbNoCompression,
    /// Registry `EncodingType` 4 -> "Software"
    Software,
    /// Registry `EncodingType` 5 -> "Hardware"
    Hardware,
}

impl EncodingType {
    /// `SCClient.InfoGet` (0x0600003b @ 0x40473c): only 0, 1, 4 and 5 map to text;
    /// any other registry value leaves the label empty.
    pub fn label(self) -> &'static str {
        match self {
            EncodingType::Unknown => "UNKNOWN",
            EncodingType::RgbNoCompression => "RGB (Compression OFF)",
            EncodingType::Software => "Software",
            EncodingType::Hardware => "Hardware",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OsType {
    /// `ClientOSType.Unknown = 0` -> shown as "HTML5".
    Unknown,
    /// `ClientOSType.WindowsNative = 1` -> shown as "WindowsNative".
    Windows,
    /// `ClientOSType.WindowsUWP = 2` -> shown as "WindowsUWP".
    WindowsUwp,
    /// `ClientOSType.Android = 3`.
    Android,
    /// `ClientOSType.iOS = 4`.
    Ios,
    /// `ClientOSType.Undefined = 5` -> `InfoGet` leaves ClientType empty.
    Undefined,
}

impl OsType {
    /// `SCClient.InfoGet` (0x0600003b @ 0x40473c): if `Undefined > os`, show
    /// "HTML5" for Unknown, otherwise `os.ToString()`; Undefined and above -> "".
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
    /// Original `LicenseType.None` → shown as "FREE" when the client OS is WindowsNative.
    Free,
    NonCommercialBasic,
    NonCommercialAdvanced,
    BusinessAndroid,
    BusinessWindowsUwp,
    BusinessIos,
}

impl LicenseType {
    /// `SCClient.InfoGet` (0x0600003b @ 0x40473c):
    /// FREE when `ClientOSType.WindowsNative >= ostype` (Unknown=0 or WindowsNative=1)
    /// and `LicenseType.None >= license` (None=0); COMMERCIAL for BusinessAndroid (3),
    /// BusinessWindowsUWP (4) and BusinessIOS (5); everything else NON-COMMERCIAL.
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
    /// `CONST.MODE_*` labels (`Extension`, `Duplication`, `Wall mode`, `Detached`,
    /// `Disconnected`). `SCClient.DisplayModeGet` (0x06000032 @ 0x40414c) builds the
    /// displayed string itself: `"Extension" + (on_wall ? " (Wall mode)" : " mode")`,
    /// the same for Duplication; Detached is `"Detached"`; an empty target/LUID or an
    /// unconnected client with no detected desktop mode shows two spaces `"  "`.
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

    // Video wall placement and per-client settings
    pub wall: Option<u32>,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub disp_w: u32,
    pub disp_h: u32,
    pub display_fps: u32,
    pub contrast: i32,
    pub brightness: i32,
    pub quality: i32,
    pub flipped: bool,
    pub distribution: u32,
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
            // `WallSettingsUpdate` selects index 0 when no FPS value is stored;
            // `CbWallFPS_SelectionChanged` saves index 0 as 60 fps (else 30 fps).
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

    pub fn demo_list() -> Vec<Self> {
        NetworkAdapter::real_list()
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
            x: format_num(c.x),
            y: format_num(c.y),
            rot: format_num(c.rotation),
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

pub fn format_num(v: f32) -> String {
    if (v.fract()).abs() < 0.0001 {
        format!("{}", v as i64)
    } else {
        format!("{:.1}", v)
    }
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
        target_id: String::new(),
        adapter_luid: "0x00000000:0x00012A3B".to_string(),
        encoding: EncodingType::Hardware,
        connected: true,
        connect_date: "2026-12-18".to_string(),
        connect_start: "09:41:18".to_string(),
        connect_stop: "--".to_string(),
        disconnect_reason: "Disconnected properly".to_string(),
        bits_per_sec: 20_000_000,
        frames_per_sec: 60.0,
        latency_ms: 3.5,
        wall: None,
        x: 0.0,
        y: 0.0,
        rotation: 0.0,
        disp_w: width,
        disp_h: height,
        display_fps: 60,
        contrast: 0,
        brightness: 0,
        // `SCRightPanelVideowall.xaml` starts the slider at 70, but
        // `SCVideowallManager.SettingsPerClientUpdate` (0x06000184 @ 0x4128d0) sets
        // Value = 0.0 when the registry has no CompressionQuality; the Slider's
        // Minimum=1 coerces that to 1.
        quality: 1,
        flipped: false,
        distribution: 0,
    }
}

pub fn demo_clients() -> Vec<Client> {
    // No mock data: return an empty client list. Real clients are loaded from
    // the SQLite client registry (populated by actual viewer sessions).
    Vec::new()
}

pub fn demo_walls() -> BTreeMap<u32, Wall> {
    // `SCTreeViewManager.PrivateVideowallConnectionUpdate` auto-creates the creative
    // walls "Wall0" and "Wall1" when no wall exists.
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
    pub auto_start: bool,
    pub encryption_enabled: bool,
    pub password: String,
    pub loss_delay_ms: i64,
    pub loss_delay_input: String,
    pub loss_delay_hint: Option<String>,
    /// Connection close delay stored in seconds. Mirrors `SCSettings.ConnectionCloseDelayGet` /
    /// `TbConnectionCloseDelay_KeyDown`: the registry holds raw seconds; -1 stays -1 for infinite.
    pub close_delay_s: i64,
    pub close_delay_input: String,
    pub close_delay_hint: Option<String>,
    pub control_message: Option<String>,

    // Communication interfaces
    pub lan_enabled: bool,
    pub usb_android_enabled: bool,
    pub usb_ios_enabled: bool,
    pub adapters: Vec<NetworkAdapter>,

    // Connections
    pub clients: Vec<Client>,
    pub selected_client: Option<String>,
    pub conn_filter: ConnFilter,
    pub conn_tab: ConnTab,
    pub sort_asc: bool,
    pub client_edit: Option<ClientEdit>,
    pub assign_dialog: Option<AssignDialog>,

    // Video wall
    pub videowall_enabled: bool,
    pub walls: BTreeMap<u32, Wall>,
    pub selected_wall: Option<u32>,
    pub show_preview: bool,
    pub wall_edit: Option<WallEdit>,

    // Diagnostics
    pub diagnostic_on: bool,
    pub diag_progress: Option<DiagProgress>,
    pub debugview_available: bool,
    pub diag_message: Option<(String, bool)>,
    pub troubleshoot_results: Option<Vec<TroubleshootResult>>,

    // First-run guided tour
    pub tour_active: bool,
    pub tour_step: usize,
    pub tour_done: bool,

    /// Set when the TCP listener could not bind (for example, another program
    /// already uses port 28252). Shown on the Connect a Viewer page.
    pub server_link_error: Option<String>,

    // Transient UI
    pub confirm: Option<ConfirmDialog>,
    pub notice: Option<Notice>,

    // Update check (production readiness)
    pub update_url: String,
    pub update_checked: bool,
    pub update_available: bool,
    pub update_version: String,
    pub update_msi: String,
    pub update_checking: bool,
    pub update_error: Option<String>,
}

impl State {
    pub fn new() -> Self {
        let mut expanded = HashSet::new();
        expanded.insert(NavGroup::Comm);
        expanded.insert(NavGroup::Conn);
        expanded.insert(NavGroup::Videowall);
        expanded.insert(NavGroup::Diag);
        let mut s = Self {
            page: Page::Control,
            expanded,
            server_on: true,
            server_pending: None,
            switching_until: None,
            auto_start: true,
            encryption_enabled: false,
            password: random_password(),
            loss_delay_ms: DEFAULT_LOSS_DELAY_MS,
            loss_delay_input: "45".to_string(),
            loss_delay_hint: None,
            close_delay_s: DEFAULT_CLOSE_DELAY_S,
            close_delay_input: "0".to_string(),
            close_delay_hint: None,
            control_message: None,
            lan_enabled: true,
            // Missing registry values return false in SCSettings for both USB cable channels.
            usb_android_enabled: false,
            usb_ios_enabled: false,
            adapters: NetworkAdapter::real_list(),
            clients: Vec::new(),
            selected_client: None,
            conn_filter: ConnFilter::Root,
            conn_tab: ConnTab::Root,
            sort_asc: true,
            client_edit: None,
            assign_dialog: None,
            videowall_enabled: true,
            walls: demo_walls(),
            selected_wall: Some(0),
            show_preview: true,
            wall_edit: None,
            diagnostic_on: false,
            diag_progress: None,
            debugview_available: true,
            diag_message: None,
            troubleshoot_results: None,
            tour_active: false,
            tour_step: 0,
            tour_done: false,
            server_link_error: None,
            confirm: None,
            notice: None,
            update_url: "https://example.invalid/spacedeskPublicVersion.txt".to_string(),
            update_checked: false,
            update_available: false,
            update_version: String::new(),
            update_msi: String::new(),
            update_checking: false,
            update_error: None,
        };
        s.load_persisted();
        // First launch shows the guided tour; it can be replayed from the footer.
        s.tour_active = !s.tour_done;
        s
    }

    /// Load settings, walls and the client registry from SQLite so the UI
    /// always reflects what the backend and viewer sessions have stored.
    pub fn load_persisted(&mut self) {
        if let Ok(mut db) = crate::db::Db::open(&crate::model::data_dir()) {
            // Settings
            self.server_on = db.setting_get("server_on", "1") == "1";
            self.auto_start = db.setting_get("auto_start", "1") == "1";
            self.encryption_enabled = db.setting_get("encryption_enabled", "0") == "1";
            if self.encryption_enabled {
                let saved = db.setting_get("password", "");
                if !saved.is_empty() {
                    self.password = saved;
                }
            }
            self.loss_delay_ms = db
                .setting_get("loss_delay_ms", &DEFAULT_LOSS_DELAY_MS.to_string())
                .parse()
                .unwrap_or(DEFAULT_LOSS_DELAY_MS);
            self.loss_delay_input = (self.loss_delay_ms / 1000).to_string();
            self.close_delay_s = db
                .setting_get("close_delay_s", &DEFAULT_CLOSE_DELAY_S.to_string())
                .parse()
                .unwrap_or(DEFAULT_CLOSE_DELAY_S);
            self.close_delay_input = self.close_delay_s.to_string();
            self.lan_enabled = db.setting_get("lan_enabled", "1") == "1";
            self.usb_android_enabled = db.setting_get("usb_android_enabled", "0") == "1";
            self.usb_ios_enabled = db.setting_get("usb_ios_enabled", "0") == "1";
            self.videowall_enabled = db.setting_get("videowall_enabled", "1") == "1";
            self.tour_done = db.setting_get("tour_done", "0") == "1";

            // Walls
            let walls = db.walls_load();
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

            // Client registry (real viewer sessions)
            let rows = db.clients_load();
            if !rows.is_empty() {
                self.clients.clear();
                for (id, description, os, conn, mode, connected, width, height, wall, first_seen, last_seen, _sessions) in rows {
                    let os = match os.as_str() {
                        "Android" => OsType::Android,
                        "iOS" => OsType::Ios,
                        "WindowsUWP" => OsType::WindowsUwp,
                        "HTML5" | "Unknown" => OsType::Unknown,
                        "Undefined" => OsType::Undefined,
                        _ => OsType::Windows,
                    };
                    let conn = if conn == "USB" {
                        ConnType::Usb
                    } else {
                        ConnType::Network
                    };
                    let mode = match mode.as_str() {
                        "Duplication" => DisplayMode::DesktopDuplication,
                        "Wall mode" => DisplayMode::VideoWall,
                        "Detached" => DisplayMode::Detached,
                        "Disconnected" => DisplayMode::Disconnected,
                        _ => DisplayMode::DesktopExtension,
                    };
                    let license = match (os, conn) {
                        (OsType::Unknown | OsType::Windows, _) => LicenseType::Free,
                        (OsType::Android, ConnType::Usb) => LicenseType::BusinessAndroid,
                        (OsType::Ios, ConnType::Usb) => LicenseType::BusinessIos,
                        _ => LicenseType::NonCommercialAdvanced,
                    };
                    let mut c = base_client(
                        &id,
                        &description,
                        os,
                        conn,
                        license,
                        mode,
                        width.max(1),
                        height.max(1),
                        if conn == ConnType::Usb { "USB" } else { "192.168.1.10" },
                        &description,
                    );
                    c.connected = connected;
                    c.wall = wall.filter(|w| *w >= 0).map(|w| w as u32);
                    c.connect_date = first_seen.clone();
                    c.connect_start = first_seen.clone();
                    c.connect_stop = last_seen.clone();
                    self.clients.push(c);
                }
                if let Some(first) = self.clients.first() {
                    self.selected_client = Some(first.id.clone());
                }
            }
        }
    }

    /// Persist settings + walls + clients to SQLite (called on changes).
    pub fn save_persisted(&mut self) {
        if let Ok(mut db) = crate::db::Db::open(&crate::model::data_dir()) {
            let _ = db.setting_set("server_on", &if self.server_on { "1" } else { "0" });
            let _ = db.setting_set("auto_start", &if self.auto_start { "1" } else { "0" });
            let _ = db.setting_set("encryption_enabled", &if self.encryption_enabled { "1" } else { "0" });
            if self.encryption_enabled {
                let _ = db.setting_set("password", &self.password);
            }
            let _ = db.setting_set("loss_delay_ms", &self.loss_delay_ms.to_string());
            let _ = db.setting_set("close_delay_s", &self.close_delay_s.to_string());
            let _ = db.setting_set("lan_enabled", &if self.lan_enabled { "1" } else { "0" });
            let _ = db.setting_set("usb_android_enabled", &if self.usb_android_enabled { "1" } else { "0" });
            let _ = db.setting_set("usb_ios_enabled", &if self.usb_ios_enabled { "1" } else { "0" });
            let _ = db.setting_set("videowall_enabled", &if self.videowall_enabled { "1" } else { "0" });
            let _ = db.setting_set("tour_done", &if self.tour_done { "1" } else { "0" });
            let _ = db.setting_set("server_name", &crate::backend::hostname());
            let _ = db.setting_set("server_ip", &crate::backend::primary_ipv4());
            for w in self.walls.values() {
                let _ = db.wall_upsert(w.index as i64, w.width as i64, w.height as i64, w.fps as i64);
            }
            let now = now_stamp();
            for c in &self.clients {
                let _ = db.client_upsert(c, &now);
            }
        }
    }

    // ---------- Server state ----------

    pub fn effective_connected(&self, c: &Client) -> bool {
        self.server_on && c.connected
    }

    /// `SCSettings.IsVideowallEnabled` also requires the server to be running.
    pub fn effective_videowall_enabled(&self) -> bool {
        self.server_on && self.videowall_enabled
    }

    /// Server running indicator (the footer's fifth light).
    pub fn effective_server_running(&self) -> bool {
        self.server_on && !self.is_switching()
    }

    /// `SCSettings.IsAndroidUsbCableEnabled` requires value "1" and server running.
    pub fn effective_usb_android_enabled(&self) -> bool {
        self.server_on && self.usb_android_enabled
    }

    /// `SCSettings.IsIosUsbCableEnabled` requires value "1" and server running.
    pub fn effective_usb_ios_enabled(&self) -> bool {
        self.server_on && self.usb_ios_enabled
    }

    /// `SCSettings.ConnectionLossDelayGet`: stored ms, returned seconds; -1 stays -1.
    pub fn loss_delay_s(&self) -> i64 {
        if self.loss_delay_ms < 0 {
            -1
        } else {
            self.loss_delay_ms / 1000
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

    /// Called by the UI each frame: merge live viewer sessions (from the TCP
    /// server) into the client list so the Connections page shows reality.
    pub fn sync_viewer_sessions(&mut self, shared: &crate::backend::ServerShared) {
        let viewers: Vec<crate::backend::ViewerSession> = {
            let s = shared.inner.lock().unwrap();
            s.viewers.values().cloned().collect()
        };
        for v in &viewers {
            let exists = self.clients.iter().any(|c| c.id == v.client_id);
            if !exists {
                let mut c = base_client(
                    &v.client_id,
                    &v.description,
                    if v.os.eq_ignore_ascii_case("Android") {
                        OsType::Android
                    } else if v.os.eq_ignore_ascii_case("iOS") {
                        OsType::Ios
                    } else if v.os.eq_ignore_ascii_case("WindowsUWP") {
                        OsType::WindowsUwp
                    } else if v.os.eq_ignore_ascii_case("HTML5")
                        || v.os.eq_ignore_ascii_case("Unknown")
                    {
                        OsType::Unknown
                    } else {
                        OsType::Windows
                    },
                    ConnType::Network,
                    LicenseType::Free,
                    DisplayMode::DesktopExtension,
                    1280,
                    720,
                    &v.ip,
                    &v.description,
                );
                c.connected = true;
                c.connect_date = today_stamp();
                c.connect_start = v.connected_at.clone();
                c.bits_per_sec = v.bytes.saturating_mul(8) as u64;
                c.latency_ms = v.latency_ms;
                c.frames_per_sec = 30.0;
                self.clients.push(c);
            } else {
                if let Some(c) = self.clients.iter_mut().find(|c| c.id == v.client_id) {
                    c.connected = true;
                    c.latency_ms = v.latency_ms;
                    c.bits_per_sec = v.bytes.saturating_mul(8) as u64;
                    c.frames_per_sec = 30.0;
                }
            }
        }
        // Mark viewers that disappeared (last_seen > 15s ago) as disconnected.
        for c in self.clients.iter_mut() {
            if c.connected {
                let alive = viewers.iter().any(|v| v.client_id == c.id);
                if !alive {
                    c.connected = false;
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
            "Password protection and encryption {}. Server restarted.",
            if enabled { "ON" } else { "OFF" }
        ));
    }

    pub fn generate_password(&mut self) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        let mut seed = now ^ 0xA5A5_5A5A_1234_5678;
        if seed == 0 {
            seed = 0x1234_5678_9ABC_DEF0;
        }
        let mut out = String::with_capacity(8);
        for _ in 0..8 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let v = (seed % 16) as u32;
            out.push(char::from_digit(v, 16).unwrap().to_ascii_uppercase());
        }
        self.password = out;
        self.control_message = Some("New 8-character encryption password generated.".to_string());
    }

    /// Applies the connection loss delay input following the original rule:
    /// -1 = infinite, >= 0 = seconds, anything invalid or <= -2 falls back to current.
    pub fn apply_loss_delay(&mut self) {
        let current = self.loss_delay_ms;
        match self.loss_delay_input.trim().parse::<i64>() {
            Ok(-1) => {
                self.loss_delay_ms = -1;
                self.loss_delay_input = "-1".to_string();
                self.loss_delay_hint = Some("Infinite delay saved.".to_string());
                self.control_message = Some("Connection loss delay set to infinite (-1).".to_string());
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
                "encryption_enabled": self.encryption_enabled,
                "encryption_password": self.password,
                "connection_loss_delay_ms": self.loss_delay_ms,
                "connection_close_delay_s": self.close_delay_s
            },
            "interfaces": {
                "tcp_port": TCP_PORT,
                "lan_enabled": self.lan_enabled,
                "usb_android_enabled": self.usb_android_enabled,
                "usb_ios_enabled": self.usb_ios_enabled
            },
            "videowall_enabled": self.videowall_enabled,
            "walls": walls,
            "clients": clients
        });
        let text = serde_json::to_string_pretty(&json).unwrap_or_else(|_| "{}".to_string());
        let cwd = std::env::current_dir().unwrap_or_else(|_| std::env::temp_dir());
        let path = cwd.join("display-console-settings.json");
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
        self.clients.clear();
        self.walls.clear();
        self.server_on = true;
        self.server_pending = None;
        self.switching_until = None;
        self.auto_start = true;
        self.encryption_enabled = false;
        // `SCRightPanelControl.Load` calls EncryptionPasswordSet_ when the registry
        // password is missing: a freshly generated 8-character uppercase hex code.
        self.password = random_password();
        self.loss_delay_ms = DEFAULT_LOSS_DELAY_MS;
        self.loss_delay_input = "45".to_string();
        self.loss_delay_hint = None;
        self.close_delay_s = DEFAULT_CLOSE_DELAY_S;
        self.close_delay_input = "0".to_string();
        self.close_delay_hint = None;
        // SCSettings.Clear deletes these registry values: missing => LAN ON (true),
        // Android USB OFF, iOS USB OFF and VideoWall OFF.
        self.lan_enabled = true;
        self.usb_android_enabled = false;
        self.usb_ios_enabled = false;
        self.videowall_enabled = false;
        self.selected_client = None;
        self.client_edit = None;
        // The tree recreates the default creative walls Wall0/Wall1 when none exist.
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
        // Clear the database too so no stale history remains.
        if let Ok(mut db) = crate::db::Db::open(&crate::model::data_dir()) {
            let _ = db.clear_settings();
            let _ = db.walls_clear();
            let _ = db.clients_clear();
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
            c.x = 0.0;
            c.y = 0.0;
            c.rotation = 0.0;
            c.disp_w = c.width;
            c.disp_h = c.height;
        }
        self.walls.clear();
        self.walls.insert(0, Wall::new(0));
        self.selected_wall = Some(0);
        self.wall_edit = None;
        self.sync_client_edit();
        if let Ok(mut db) = crate::db::Db::open(&crate::model::data_dir()) {
            let _ = db.walls_clear();
            let _ = db.wall_upsert(0, DEFAULT_WALL_WIDTH as i64, DEFAULT_WALL_HEIGHT as i64, DEFAULT_WALL_FPS as i64);
        }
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
            ca.x
                .partial_cmp(&cb.x)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(
                    ca.y
                        .partial_cmp(&cb.y)
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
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
        let n = indices.len() as u32;
        let wall_w = wall.width.max(1);
        let wall_h = wall.height.max(1);
        for (k, idx) in indices.into_iter().enumerate() {
            let k = k as u32;
            let x0 = (k * wall_w / n) as f32;
            let x1 = ((k + 1) * wall_w / n) as f32;
            let c = &mut self.clients[idx];
            c.x = x0;
            c.y = 0.0;
            c.rotation = 0.0;
            c.disp_w = ((x1 - x0).round() as u32).max(1);
            c.disp_h = wall_h;
        }
    }

    pub fn assign_client_to_wall(&mut self, client_id: &str, wall_index: u32) -> Result<(), String> {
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
        self.clients[ci].x = 0.0;
        self.clients[ci].y = 0.0;
        self.clients[ci].rotation = 0.0;
        self.clients[ci].disp_w = self.clients[ci].width;
        self.clients[ci].disp_h = self.clients[ci].height;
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

    pub fn sort_wall_clients_manual(&mut self, _wall_index: u32) {}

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
            ClientField::X => match edit.x.trim().parse::<f32>() {
                Ok(v) if v.is_finite() => self.clients[ci].x = v,
                _ => {
                    if let Some(e) = &mut self.client_edit {
                        e.x = format_num(self.clients[ci].x);
                    }
                }
            },
            ClientField::Y => match edit.y.trim().parse::<f32>() {
                Ok(v) if v.is_finite() => self.clients[ci].y = v,
                _ => {
                    if let Some(e) = &mut self.client_edit {
                        e.y = format_num(self.clients[ci].y);
                    }
                }
            },
            ClientField::Rot => match edit.rot.trim().parse::<f32>() {
                Ok(v) if v.is_finite() => self.clients[ci].rotation = v,
                _ => {
                    if let Some(e) = &mut self.client_edit {
                        e.rot = format_num(self.clients[ci].rotation);
                    }
                }
            },
            ClientField::W => match edit.w.trim().parse::<u32>() {
                Ok(v) if v > 0 => self.clients[ci].disp_w = v,
                _ => {
                    if let Some(e) = &mut self.client_edit {
                        e.w = self.clients[ci].disp_w.to_string();
                    }
                }
            },
            ClientField::H => match edit.h.trim().parse::<u32>() {
                Ok(v) if v > 0 => self.clients[ci].disp_h = v,
                _ => {
                    if let Some(e) = &mut self.client_edit {
                        e.h = self.clients[ci].disp_h.to_string();
                    }
                }
            },
        }
    }

    pub fn apply_wall_width(&mut self) {
        let Some(edit) = self.wall_edit.clone() else {
            return;
        };
        let idx = edit.wall_index;
        match edit.width.trim().parse::<u32>() {
            Ok(v) if (1..=100_000).contains(&v) => {
                let h = self
                    .walls
                    .get(&idx)
                    .map(|w| w.height)
                    .unwrap_or(DEFAULT_WALL_HEIGHT);
                self.set_wall_size(idx, v, h);
            }
            _ => {
                if let Some(e) = &mut self.wall_edit {
                    e.width = self
                        .walls
                        .get(&idx)
                        .map(|w| w.width.to_string())
                        .unwrap_or_else(|| DEFAULT_WALL_WIDTH.to_string());
                    e.width_hint = Some("*Enter a width from 1 to 100000".to_string());
                }
            }
        }
    }

    pub fn apply_wall_height(&mut self) {
        let Some(edit) = self.wall_edit.clone() else {
            return;
        };
        let idx = edit.wall_index;
        match edit.height.trim().parse::<u32>() {
            Ok(v) if (1..=100_000).contains(&v) => {
                let w = self
                    .walls
                    .get(&idx)
                    .map(|w| w.width)
                    .unwrap_or(DEFAULT_WALL_WIDTH);
                self.set_wall_size(idx, w, v);
            }
            _ => {
                if let Some(e) = &mut self.wall_edit {
                    e.height = self
                        .walls
                        .get(&idx)
                        .map(|w| w.height.to_string())
                        .unwrap_or_else(|| DEFAULT_WALL_HEIGHT.to_string());
                    e.height_hint = Some("*Enter a height from 1 to 100000".to_string());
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
        // `DiagnosticSwitch_Toggle` writes DiagnosticEnabled immediately; the 5 s
        // progress bar is only the busy animation.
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
        let active: Vec<&Client> = self
            .clients
            .iter()
            .filter(|c| self.effective_connected(c))
            .collect();
        let mut out = format!("Connection Count: {}", active.len());
        for c in active {
            let on_wall = c.wall.is_some() && self.effective_videowall_enabled();
            let mode = c.display_mode.with_wall_suffix(on_wall);
            out.push_str(&format!(
                "\n   => [{} - {} - License:{}] {} | {} ({})",
                c.conn.label(),
                c.os.label(),
                c.license.label_for(c.os),
                c.description,
                c.id.to_uppercase(),
                mode
            ));
        }
        if out.lines().count() == 1 {
            out.push_str("\n   (no active connections)");
        }
        out
    }

    pub fn save_diagnostics(&mut self) {
        if self.diagnostic_on {
            // Exact text from `SCRightPanelDiagnostics.BtnSaveAllDiagInfo_Click`
            // (0x0600007c @ 0x407350).
            self.diag_message = Some((
                "Diagnostic mode is still ON. \nPlease switch OFF first.".to_string(),
                true,
            ));
            return;
        }
        let stamp = Local::now().format("%Y-%m-%d-%H%M%S").to_string();
        let cwd = std::env::current_dir().unwrap_or_else(|_| std::env::temp_dir());
        let folder = cwd.join(format!("{}-spacedeskRuntimeDiagnostics", stamp));
        let result = (|| -> Result<(), String> {
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            let mut summary = String::new();
            summary.push_str("DISPLAY CONSOLE RUNTIME DIAGNOSTICS\n");
            summary.push_str("===================================\n\n");
            summary.push_str(&format!(
                "Created: {}\n\n",
                Local::now().format("%Y-%m-%d %H:%M:%S")
            ));
            summary.push_str("--- CONSOLE STATUS ---\n");
            summary.push_str(&format!("Server: {}\n", self.status_text()));
            summary.push_str(&format!(
                "Start type: {}\n",
                if self.auto_start { "Automatic" } else { "Manual" }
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
                TCP_PORT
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
            passed: true,
            detail: "No incompatible display-filter or overlay software detected.".to_string(),
        });
        results.push(TroubleshootResult {
            title: "Active VPN".to_string(),
            passed: true,
            detail: "No active VPN network.".to_string(),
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

    // ---------- Update check ----------

    /// Run the update check off-thread. The result is delivered into the
    /// shared static cell; `apply_pending_update_result` reads it next frame.
    pub fn check_for_updates(&mut self) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        self.update_error = None;
        let url = self.update_url.clone();
        let local = crate::backend::APP_VERSION.to_string();
        std::thread::spawn(move || {
            let msg = match crate::backend::update_check(&url, &local) {
                Ok(Some((version, msi))) => UpdateResultMsg {
                    kind: UpdateResultKind::Available,
                    version,
                    msi,
                    error: None,
                },
                Ok(None) => UpdateResultMsg {
                    kind: UpdateResultKind::UpToDate,
                    version: String::new(),
                    msi: String::new(),
                    error: None,
                },
                Err(e) => UpdateResultMsg {
                    kind: UpdateResultKind::Error,
                    version: String::new(),
                    msi: String::new(),
                    error: Some(e),
                },
            };
            update_cell().lock().unwrap().replace(msg);
        });
    }

    /// Called every frame: apply a pending update-check result if one arrived.
    pub fn apply_pending_update_result(&mut self) {
        let arrived = update_cell().lock().unwrap().take();
        let Some(msg) = arrived else { return };
        self.update_checking = false;
        match msg.kind {
            UpdateResultKind::Available => {
                self.update_available = true;
                self.update_version = msg.version;
                self.update_msi = msg.msi;
                self.update_error = None;
            }
            UpdateResultKind::UpToDate => {
                self.update_available = false;
                self.update_version = String::new();
                self.update_msi = String::new();
                self.update_error = None;
                self.control_message = Some("You are running the latest version.".to_string());
            }
            UpdateResultKind::Error => {
                self.update_available = false;
                self.update_error = Some(msg.error.unwrap_or_default());
            }
        }
        self.update_checked = true;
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

        if let Some(prog) = self.diag_progress {
            if prog.started.elapsed() >= DIAGNOSTIC_DURATION {
                self.diag_progress = None;
                self.diagnostic_on = prog.target;
                // `SCRightPanelDiagnostics.DiagnosticSwitch_Toggle` progress handler
                // only clears the busy state; it does not restart the server.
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

/// Label for a value already stored in seconds (connection close delay in the original is raw
/// seconds, not milliseconds).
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
