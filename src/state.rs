use std::collections::VecDeque;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use rune::{TextEdit, Waker};

use crate::net_udp::{PeriphLaunchOpts, ZpSyncLaunchOpts, start_network_session};
use crate::profiles::{DiscoveredHost, SavedHost, parse_invite_input, save_saved_hosts};

pub fn workspace_root() -> PathBuf {
    if let Some(root) = std::env::var_os("ZCSTREAM_ROOT") {
        let p = PathBuf::from(root);
        if p.exists() {
            return p;
        }
    }
    let has_repos = |p: &Path| {
        [
            "zcstream",
            "zcstream-main",
            "zcvid",
            "zcvid-main",
            "zcrudp",
            "zcrudp-main",
            "zpsync",
            "zpsync-main",
            "zcstream-app",
            "zcstream-app-main",
        ]
        .iter()
        .any(|d| p.join(d).is_dir())
    };
    let is_single_repo_root = |p: &Path| {
        (p.join("Cargo.toml").is_file() || p.join("src").join("stream_live.c").is_file())
            && !p.join("zcstream").is_dir()
    };
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().skip(1) {
            if has_repos(anc) {
                return anc.to_path_buf();
            }
            if is_single_repo_root(anc)
                && let Some(parent) = anc.parent()
            {
                return parent.to_path_buf();
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for anc in cwd.ancestors() {
            if has_repos(anc) {
                return anc.to_path_buf();
            }
            if is_single_repo_root(anc)
                && let Some(parent) = anc.parent()
            {
                return parent.to_path_buf();
            }
        }
        return cwd;
    }
    PathBuf::from(".")
}

pub fn find_repo_dir_in(name: &str, root: &Path, exe_dir: Option<&Path>) -> PathBuf {
    for suffix in ["", "-main", "-master"] {
        let cand = root.join(format!("{name}{suffix}"));
        if cand.is_dir() {
            return cand;
        }
    }
    if let Some(ed) = exe_dir {
        for suffix in ["", "-main", "-master"] {
            let beside = ed.join(format!("{name}{suffix}"));
            if beside.is_dir() {
                return beside;
            }
        }
    }
    for zc_name in ["zcstream", "zcstream-main", "zcstream-master"] {
        let fetched = root
            .join(zc_name)
            .join("build")
            .join("_deps")
            .join(format!("{name}-src"));
        if fetched.is_dir() {
            return fetched;
        }
        let nested = root.join(zc_name).join("deps").join(name);
        if nested.is_dir() {
            return nested;
        }
    }
    root.join(name)
}

pub fn find_repo_dir(name: &str) -> PathBuf {
    let root = workspace_root();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    find_repo_dir_in(name, &root, exe_dir.as_deref())
}

pub fn zcstream_dir() -> PathBuf {
    find_repo_dir("zcstream")
}

pub fn bin_name(base: &str) -> String {
    format!("{base}{}", std::env::consts::EXE_SUFFIX)
}

pub fn find_binary_in(
    base: &str,
    env_bin_dir: Option<&Path>,
    exe_dir: Option<&Path>,
    root: &Path,
    path_env: Option<&OsStr>,
) -> Option<PathBuf> {
    let name = bin_name(base);
    let mut dirs: Vec<PathBuf> = Vec::new();

    if let Some(dir) = env_bin_dir {
        dirs.push(dir.to_path_buf());
    }
    if let Some(ed) = exe_dir {
        dirs.push(ed.to_path_buf());
        dirs.push(ed.join("bin"));
    }

    for build_base in [
        root.join("zcstream").join("build"),
        root.join("zcstream-main").join("build"),
        root.join("zpsync").join("build"),
        root.join("zpsync-main").join("build"),
        root.join("zcstream-app").join("zcstream").join("build"),
    ] {
        dirs.push(build_base.clone());
        dirs.push(build_base.join("Release"));
        dirs.push(build_base.join("RelWithDebInfo"));
        dirs.push(build_base.join("Debug"));
    }

    dirs.push(root.join("dist"));

    for dir in dirs {
        let candidate = dir.join(&name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    if let Some(paths) = path_env {
        for dir in std::env::split_paths(paths) {
            let candidate = dir.join(&name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

pub fn find_binary(base: &str) -> Option<PathBuf> {
    let env_bin_dir = std::env::var_os("ZCSTREAM_BIN_DIR").map(PathBuf::from);
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let root = workspace_root();
    let path_env = std::env::var_os("PATH");
    find_binary_in(
        base,
        env_bin_dir.as_deref(),
        exe_dir.as_deref(),
        &root,
        path_env.as_deref(),
    )
}

pub fn host_os_label() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows",
        "linux" => "Linux",
        "macos" => "macOS",
        other => other,
    }
}

pub fn host_arch_label() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "ARM64",
        other => other,
    }
}

pub fn host_platform_badge() -> String {
    format!("{} {}", host_os_label(), host_arch_label())
}

pub fn host_supports_nvenc() -> bool {
    cfg!(all(target_os = "windows", target_arch = "x86_64"))
}

pub fn host_supports_pyrowave() -> bool {
    cfg!(all(target_os = "windows", target_arch = "x86_64"))
}

pub fn host_supports_rio() -> bool {
    cfg!(target_os = "windows")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolutionPreset {
    pub label: &'static str,
    pub width: u32,
    pub height: u32,
}

pub const RESOLUTIONS: &[ResolutionPreset] = &[
    ResolutionPreset {
        label: "1280×720",
        width: 1280,
        height: 720,
    },
    ResolutionPreset {
        label: "1920×1080",
        width: 1920,
        height: 1080,
    },
    ResolutionPreset {
        label: "2560×1440",
        width: 2560,
        height: 1440,
    },
    ResolutionPreset {
        label: "3840×2160",
        width: 3840,
        height: 2160,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetRole {
    Sender,
    Receiver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetConnectMode {
    DirectUdp,
    ZpSync,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamCodec {
    Nvenc,
    H264,
    Hevc,
    Pyrowave,
    Zcvid,
}

impl StreamCodec {
    pub fn as_arg(self) -> &'static str {
        match self {
            StreamCodec::Nvenc => "nvenc",
            StreamCodec::H264 => "h264",
            StreamCodec::Hevc => "hevc",
            StreamCodec::Pyrowave => "pyrowave",
            StreamCodec::Zcvid => "zcvid",
        }
    }

    #[allow(dead_code)]
    pub fn is_supported_on_platform(self) -> bool {
        match self {
            StreamCodec::Nvenc => host_supports_nvenc(),
            StreamCodec::H264 | StreamCodec::Hevc => host_supports_rio(),
            StreamCodec::Pyrowave => host_supports_pyrowave(),
            StreamCodec::Zcvid => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScaleMode {
    Fit,
    Stretch,
    Fill,
    Integer,
}

impl ScaleMode {
    pub fn as_arg(self) -> &'static str {
        match self {
            ScaleMode::Fit => "fit",
            ScaleMode::Stretch => "stretch",
            ScaleMode::Fill => "fill",
            ScaleMode::Integer => "integer",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VsyncMode {
    Off,
    On,
    Adaptive,
}

impl VsyncMode {
    pub fn as_arg(self) -> &'static str {
        match self {
            VsyncMode::Off => "off",
            VsyncMode::On => "on",
            VsyncMode::Adaptive => "adaptive",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PacingMode {
    UltraLow,
    Balanced,
    Smooth,
}

impl PacingMode {
    pub fn as_arg(self) -> &'static str {
        match self {
            PacingMode::UltraLow => "ultra-low",
            PacingMode::Balanced => "balanced",
            PacingMode::Smooth => "smooth",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppTab {
    Connect,
    Video,
    Peripherals,
    Telemetry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamPreset {
    FpsCompetitive,
    Studio4k,
    Balanced1440p,
    WanLowBw,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GpuEntry {
    pub id: String,
    pub vendor: String,
    pub name: String,
    pub backend: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceEntry {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceCatalog {
    pub gpus: Vec<GpuEntry>,
    pub displays: Vec<DeviceEntry>,
    pub audio_outs: Vec<DeviceEntry>,
    pub audio_ins: Vec<DeviceEntry>,
    pub gamepads: Vec<DeviceEntry>,
    pub loaded: bool,
}

#[derive(Clone, Debug, Default)]
pub struct NetSessionStats {
    pub running: bool,
    pub fps: f64,
    pub mbps: f64,
    pub enc_us: Option<f64>,
    pub dec_us: Option<f64>,
    pub frames_tx: u64,
    pub frames_rx: u64,
    pub fec_recovered: u64,
    pub frames_dropped: u64,
    pub packets_total: u64,
    pub input_events: u64,
    pub gamepad_pkts: u64,
    pub audio_pkts: u64,
    pub status_msg: String,
    pub zp_path: String,
    pub zp_session: String,
    pub zp_rtt_ms: Option<u32>,
    pub live_rtt_ms: Option<f64>,
    pub e2e_crypto: String,
    pub peer_attached: bool,
    pub zm_active: bool,
    pub zm_link_eq: u64,
    pub zm_ug_certs: u64,
    pub zm_ug_holds: u64,
    pub zm_lyap_viol: u64,
    pub zm_fec_cur: u8,
    pub zm_fec_max: u8,
    pub zm_arena_live_kb: u32,
    pub zm_arena_cap_kb: u32,
    pub zm_max_pause_bytes: u64,
    pub zm_hw_rc: bool,
    pub zm_hw_ug: u64,
    pub zm_pace_cb: u64,
    pub zm_tlp_sent: u64,
    pub rx_early_nacks: u64,
}

impl NetSessionStats {
    pub fn connection_health(&self) -> (&'static str, bool) {
        if !self.running {
            return ("Prêt", true);
        }
        if self.frames_dropped > 0 {
            return ("Dégradé", false);
        }
        let high_rtt = if let Some(r) = self.live_rtt_ms {
            r > 60.0
        } else {
            self.zp_rtt_ms.is_some_and(|r| r > 60 && r < 10_000)
        };
        if high_rtt {
            return ("Moyen", false);
        }
        if self.fec_recovered > 0 {
            return ("Stable (FEC)", true);
        }
        ("Excellent", true)
    }
}

pub enum AppEvent {
    NetStats {
        stats: NetSessionStats,
        sample_tick: bool,
    },
    NetLog(String),
    NetStopped {
        msg: String,
        is_error: bool,
    },
    ZpProbeDone {
        summary: String,
        logs: Vec<String>,
    },
    DevicesListed {
        catalog: DeviceCatalog,
        logs: Vec<String>,
    },
    LanScanDone {
        hosts: Vec<DiscoveredHost>,
    },
}

#[derive(Default)]
pub struct SessionGuard {
    pub stop: Option<Arc<AtomicBool>>,
    pub finished: Option<Arc<AtomicBool>>,
}

impl SessionGuard {
    pub fn signal_stop(&self) {
        if let Some(stop) = &self.stop {
            stop.store(true, Ordering::Relaxed);
        }
    }

    pub fn shutdown(&mut self) {
        self.signal_stop();
        if let Some(fin) = &self.finished {
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1000);
            while !fin.load(Ordering::Acquire) && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
    }
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub struct AppState {
    pub dark: bool,
    pub active_tab: AppTab,
    pub waker: Option<Waker>,
    pub tx: Sender<AppEvent>,
    pub rx: Receiver<AppEvent>,

    // Network streaming state
    pub net_role: NetRole,
    pub net_connect_mode: NetConnectMode,
    pub net_codec: StreamCodec,
    pub active_preset: Option<StreamPreset>,
    pub net_res_idx: Option<usize>,
    pub net_width_edit: TextEdit,
    pub net_height_edit: TextEdit,
    pub net_host_edit: TextEdit,
    pub net_port_edit: TextEdit,
    pub zp_secret_edit: TextEdit,
    pub zp_peer_ip_edit: TextEdit,
    pub zp_peer_port_edit: TextEdit,
    pub zp_local_port_edit: TextEdit,
    pub zp_birthday: bool,
    pub zp_sentinel: bool,
    pub zp_probing: bool,
    pub zp_probe_info: Option<String>,
    pub net_fps: u32,
    pub net_fps_edit: TextEdit,
    pub net_bitrate_mbps: u32,
    pub net_bitrate_edit: TextEdit,
    pub net_fec_shards: u8,
    pub net_use_rio: bool,
    pub zcmath_link_ctrl: bool,
    pub zcmath_rc: bool,
    // Peripheral I/O state (Parsec / Moonlight parity)
    pub net_input_enabled: bool,
    pub net_mouse_relative: bool,
    pub net_gamepad_enabled: bool,
    pub net_audio_enabled: bool,
    pub net_mic_enabled: bool,
    pub net_clipboard_enabled: bool,
    pub net_fullscreen: bool,
    pub hud_enabled: bool,
    pub net_display_idx: usize,
    pub net_audio_out_idx: usize,
    pub net_audio_in_idx: usize,
    pub devices: DeviceCatalog,
    pub devices_probing: bool,
    // Parsec / Moonlight parity controls
    pub scale_mode: ScaleMode,
    pub vsync_mode: VsyncMode,
    pub pacing_mode: PacingMode,
    pub full_range: bool,
    pub match_display: bool,
    pub virtual_display: bool,
    pub hw_cursor: bool,
    pub immersive_mode: bool,
    pub unicode_ime: bool,
    pub mouse_sens: f32,
    pub natural_scroll: bool,
    pub swap_meta_ctrl: bool,
    pub aec_enabled: bool,
    pub mute_host: bool,
    pub lan_pin_edit: TextEdit,
    pub max_clients: u8,
    pub guest_input_allowed: bool,
    pub mp_peer2_edit: TextEdit,
    pub mp_port2_edit: TextEdit,
    pub host_mac_edit: TextEdit,
    pub wol_feedback: Option<String>,
    // Parsec/Moonlight quick profiles & LAN discovery
    pub saved_hosts: Vec<SavedHost>,
    pub save_host_name_edit: TextEdit,
    pub lan_hosts: Vec<DiscoveredHost>,
    pub lan_scanning: bool,
    pub copy_feedback: Option<String>,
    pub net_session: SessionGuard,
    pub net_stopping: bool,
    pub net_last_error: bool,
    pub net_stats: NetSessionStats,
    pub fps_history: VecDeque<f64>,
    pub mbps_history: VecDeque<f64>,
    pub latency_history: VecDeque<f64>,
    pub net_logs: Vec<String>,
}

impl Default for AppState {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        let net_host_edit = TextEdit::new("auto");
        let net_port_edit = TextEdit::new("9900");
        let net_width_edit = TextEdit::new("1920");
        let net_height_edit = TextEdit::new("1080");
        let net_fps_edit = TextEdit::new("120");
        let net_bitrate_edit = TextEdit::new("");
        let zp_secret_edit = TextEdit::new("zcstream-p2p");
        let zp_peer_ip_edit = TextEdit::new("");
        let zp_peer_port_edit = TextEdit::new("0");
        let zp_local_port_edit = TextEdit::new("0");
        let save_host_name_edit = TextEdit::new("PC Gaming");

        Self {
            dark: true,
            active_tab: AppTab::Connect,
            waker: None,
            tx,
            rx,
            net_role: NetRole::Sender,
            net_connect_mode: NetConnectMode::DirectUdp,
            net_codec: StreamCodec::Zcvid,
            active_preset: None,
            net_res_idx: Some(1),
            net_width_edit,
            net_height_edit,
            net_host_edit,
            net_port_edit,
            zp_secret_edit,
            zp_peer_ip_edit,
            zp_peer_port_edit,
            zp_local_port_edit,
            zp_birthday: false,
            zp_sentinel: true,
            zp_probing: false,
            zp_probe_info: None,
            net_fps: 120,
            net_fps_edit,
            net_bitrate_mbps: 50,
            net_bitrate_edit,
            net_fec_shards: 1,
            net_use_rio: host_supports_rio(),
            zcmath_link_ctrl: true,
            zcmath_rc: false,
            net_input_enabled: true,
            net_mouse_relative: false,
            net_gamepad_enabled: true,
            net_audio_enabled: true,
            net_mic_enabled: false,
            net_clipboard_enabled: true,
            net_fullscreen: false,
            hud_enabled: true,
            net_display_idx: 0,
            net_audio_out_idx: 0,
            net_audio_in_idx: 0,
            devices: DeviceCatalog::default(),
            devices_probing: false,
            scale_mode: ScaleMode::Fit,
            vsync_mode: VsyncMode::Off,
            pacing_mode: PacingMode::Balanced,
            full_range: false,
            match_display: false,
            virtual_display: false,
            hw_cursor: false,
            immersive_mode: false,
            unicode_ime: true,
            mouse_sens: 1.0,
            natural_scroll: false,
            swap_meta_ctrl: false,
            aec_enabled: false,
            mute_host: false,
            lan_pin_edit: TextEdit::new(""),
            max_clients: 1,
            guest_input_allowed: true,
            mp_peer2_edit: TextEdit::new(""),
            mp_port2_edit: TextEdit::new(""),
            host_mac_edit: TextEdit::new(""),
            wol_feedback: None,
            saved_hosts: Vec::new(),
            save_host_name_edit,
            lan_hosts: Vec::new(),
            lan_scanning: false,
            copy_feedback: None,
            net_session: SessionGuard::default(),
            net_stopping: false,
            net_last_error: false,
            net_stats: NetSessionStats {
                status_msg: format!(
                    "Prêt à lancer {} ({}).",
                    bin_name("zcrudp_stream"),
                    host_platform_badge()
                ),
                ..Default::default()
            },
            fps_history: VecDeque::with_capacity(48),
            mbps_history: VecDeque::with_capacity(48),
            latency_history: VecDeque::with_capacity(48),
            net_logs: Vec::new(),
        }
    }
}

impl AppState {
    pub fn has_nvidia_gpu(&self) -> bool {
        if !self.devices.loaded || self.devices.gpus.is_empty() {
            return true;
        }
        self.devices
            .gpus
            .iter()
            .any(|g| g.vendor.eq_ignore_ascii_case("NVIDIA"))
    }

    pub fn is_codec_supported(&self, codec: StreamCodec) -> bool {
        match codec {
            StreamCodec::Nvenc => host_supports_nvenc() && self.has_nvidia_gpu(),
            StreamCodec::H264 | StreamCodec::Hevc => host_supports_rio(),
            StreamCodec::Pyrowave => host_supports_pyrowave(),
            StreamCodec::Zcvid => true,
        }
    }

    pub fn primary_gpu_label(&self) -> String {
        if let Some(g) = self.devices.gpus.first() {
            if g.name.eq_ignore_ascii_case("CPU SIMD/Scalar") {
                "Portable CPU".to_owned()
            } else if g.name.contains(&g.vendor) || g.vendor == "Unknown" {
                g.name.clone()
            } else {
                format!("{} {}", g.vendor, g.name)
            }
        } else {
            "Zcvid Agnostique".to_owned()
        }
    }

    pub fn apply_preset(&mut self, preset: StreamPreset) {
        if self.net_stats.running {
            return;
        }
        self.active_preset = Some(preset);
        match preset {
            StreamPreset::FpsCompetitive => {
                self.net_res_idx = Some(1);
                self.net_width_edit = TextEdit::new("1920");
                self.net_height_edit = TextEdit::new("1080");
                self.net_fps = 240;
                self.net_fps_edit = TextEdit::new("240");
                self.net_bitrate_edit = TextEdit::new("");
                self.net_fec_shards = 1;
                self.net_mouse_relative = true;
                self.net_codec = StreamCodec::Zcvid;
            }
            StreamPreset::Studio4k => {
                self.net_res_idx = Some(3);
                self.net_width_edit = TextEdit::new("3840");
                self.net_height_edit = TextEdit::new("2160");
                self.net_fps = 60;
                self.net_fps_edit = TextEdit::new("60");
                self.net_bitrate_mbps = 80;
                self.net_bitrate_edit = TextEdit::new("80");
                self.net_fec_shards = 1;
                self.net_mouse_relative = false;
                self.net_codec = StreamCodec::Zcvid;
            }
            StreamPreset::Balanced1440p => {
                self.net_res_idx = Some(2);
                self.net_width_edit = TextEdit::new("2560");
                self.net_height_edit = TextEdit::new("1440");
                self.net_fps = 120;
                self.net_fps_edit = TextEdit::new("120");
                self.net_bitrate_edit = TextEdit::new("");
                self.net_fec_shards = 1;
                self.net_codec = StreamCodec::Zcvid;
            }
            StreamPreset::WanLowBw => {
                self.net_res_idx = Some(0);
                self.net_width_edit = TextEdit::new("1280");
                self.net_height_edit = TextEdit::new("720");
                self.net_fps = 60;
                self.net_fps_edit = TextEdit::new("60");
                self.net_bitrate_mbps = 15;
                self.net_bitrate_edit = TextEdit::new("15");
                self.net_fec_shards = 2;
                self.net_connect_mode = NetConnectMode::ZpSync;
                self.net_codec = StreamCodec::Zcvid;
            }
        }
    }

    pub fn save_current_host(&mut self) {
        let name = self.save_host_name_edit.text.trim();
        let final_name = if name.is_empty() {
            let mut n = self.saved_hosts.len() + 1;
            loop {
                let cand = format!("Hôte {n}");
                if !self.saved_hosts.iter().any(|h| h.name == cand) {
                    break cand;
                }
                n += 1;
            }
        } else {
            name.to_owned()
        };
        let (w, h) = self.effective_net_dims();
        let entry = SavedHost {
            name: final_name.clone(),
            role_sender: self.net_role == NetRole::Sender,
            use_zpsync: self.net_connect_mode == NetConnectMode::ZpSync,
            host: self.effective_net_host(),
            port: self.effective_net_port(),
            zp_secret: self.zp_secret_edit.text.trim().to_owned(),
            codec: self.net_codec.as_arg().to_owned(),
            width: w,
            height: h,
            fps: self.effective_net_fps(),
            bitrate_mbps: if self.is_net_bitrate_auto() {
                0
            } else {
                self.effective_net_bitrate_mbps()
            },
            fec_shards: self.net_fec_shards,
            mouse_relative: self.net_mouse_relative,
            fullscreen: self.net_fullscreen,
            clipboard: self.net_clipboard_enabled,
            mac_addr: self.host_mac_edit.text.trim().to_owned(),
        };
        if let Some(pos) = self.saved_hosts.iter().position(|x| x.name == final_name) {
            self.saved_hosts[pos] = entry;
        } else {
            self.saved_hosts.push(entry);
        }
        match save_saved_hosts(&self.saved_hosts) {
            Ok(()) => {
                if !self.net_stats.running {
                    self.net_last_error = false;
                    self.net_stats.status_msg = format!("Favori « {final_name} » enregistré.");
                }
            }
            Err(e) => {
                if !self.net_stats.running {
                    self.net_last_error = true;
                    self.net_stats.status_msg = e;
                }
            }
        }
    }

    pub fn apply_saved_host(&mut self, h: &SavedHost) {
        if self.net_stats.running {
            return;
        }
        self.net_last_error = false;
        self.net_role = if h.role_sender {
            NetRole::Sender
        } else {
            NetRole::Receiver
        };
        self.net_connect_mode = if h.use_zpsync {
            NetConnectMode::ZpSync
        } else {
            NetConnectMode::DirectUdp
        };
        self.net_host_edit = TextEdit::new(&h.host);
        let port = if h.port == 0 { 9900 } else { h.port };
        self.net_port_edit = TextEdit::new(port.to_string());
        self.zp_secret_edit = TextEdit::new(&h.zp_secret);
        self.zp_peer_ip_edit = TextEdit::new("");
        self.zp_peer_port_edit = TextEdit::new("");
        self.zp_local_port_edit = TextEdit::new("");
        self.net_codec = match h.codec.as_str() {
            "nvenc" if self.is_codec_supported(StreamCodec::Nvenc) => StreamCodec::Nvenc,
            "h264" if self.is_codec_supported(StreamCodec::H264) => StreamCodec::H264,
            "hevc" if self.is_codec_supported(StreamCodec::Hevc) => StreamCodec::Hevc,
            "pyrowave" if self.is_codec_supported(StreamCodec::Pyrowave) => StreamCodec::Pyrowave,
            _ => StreamCodec::Zcvid,
        };
        let w = h.width.clamp(64, 7680);
        let h_px = h.height.clamp(64, 4320);
        self.net_width_edit = TextEdit::new(w.to_string());
        self.net_height_edit = TextEdit::new(h_px.to_string());
        self.net_res_idx = RESOLUTIONS
            .iter()
            .position(|r| r.width == w && r.height == h_px);
        self.net_fps = h.fps.clamp(1, 1000);
        self.net_fps_edit = TextEdit::new(self.net_fps.to_string());
        if h.bitrate_mbps == 0 {
            self.net_bitrate_edit = TextEdit::new("");
        } else {
            self.net_bitrate_mbps = h.bitrate_mbps.min(1000);
            self.net_bitrate_edit = TextEdit::new(self.net_bitrate_mbps.to_string());
        }
        self.net_fec_shards = h.fec_shards.min(4);
        self.net_mouse_relative = h.mouse_relative;
        self.net_fullscreen = h.fullscreen;
        self.net_clipboard_enabled = h.clipboard;
        self.host_mac_edit = TextEdit::new(&h.mac_addr);
        self.net_stats.status_msg = format!("Favori « {} » chargé.", h.name);
    }

    pub fn apply_discovered_host(&mut self, d: &DiscoveredHost) {
        if self.net_stats.running {
            return;
        }
        self.net_last_error = false;
        self.net_role = NetRole::Receiver;
        self.net_connect_mode = NetConnectMode::DirectUdp;
        self.net_host_edit = TextEdit::new(&d.ip);
        let port = if d.port == 0 { 9900 } else { d.port };
        self.net_port_edit = TextEdit::new(port.to_string());
        self.net_codec = match d.codec.as_str() {
            "nvenc" if self.is_codec_supported(StreamCodec::Nvenc) => StreamCodec::Nvenc,
            "h264" if self.is_codec_supported(StreamCodec::H264) => StreamCodec::H264,
            "hevc" if self.is_codec_supported(StreamCodec::Hevc) => StreamCodec::Hevc,
            "pyrowave" if self.is_codec_supported(StreamCodec::Pyrowave) => StreamCodec::Pyrowave,
            _ => StreamCodec::Zcvid,
        };
        let w = d.width.clamp(64, 7680);
        let h_px = d.height.clamp(64, 4320);
        self.net_width_edit = TextEdit::new(w.to_string());
        self.net_height_edit = TextEdit::new(h_px.to_string());
        self.net_res_idx = RESOLUTIONS
            .iter()
            .position(|r| r.width == w && r.height == h_px);
        self.net_fps = d.fps.clamp(1, 1000);
        self.net_fps_edit = TextEdit::new(self.net_fps.to_string());
        self.net_stats.status_msg = format!(
            "Hôte LAN sélectionné : {} ({}:{}, {} {}×{}@{}Hz).",
            d.name, d.ip, port, d.codec, w, h_px, self.net_fps
        );
    }

    pub fn set_net_role(&mut self, role: NetRole) {
        if self.net_stats.running || self.net_role == role {
            return;
        }
        self.net_role = role;
        let cur = self.net_host_edit.text.trim();
        match role {
            NetRole::Sender => {
                if cur.is_empty() {
                    self.net_host_edit = TextEdit::new("auto");
                }
            }
            NetRole::Receiver => {
                if cur.is_empty() || cur == "auto" || cur == "listen" {
                    self.net_host_edit = TextEdit::new("127.0.0.1");
                }
            }
        }
    }

    pub fn apply_invite_input(&mut self, raw: &str) -> bool {
        let Some(inv) = parse_invite_input(raw) else {
            return false;
        };
        if self.net_stats.running {
            return false;
        }
        self.net_connect_mode = NetConnectMode::ZpSync;
        self.zp_secret_edit = TextEdit::new(&inv.secret);
        if let Some(ref c) = inv.codec {
            self.net_codec = match c.as_str() {
                "nvenc" if self.is_codec_supported(StreamCodec::Nvenc) => StreamCodec::Nvenc,
                "h264" if self.is_codec_supported(StreamCodec::H264) => StreamCodec::H264,
                "hevc" if self.is_codec_supported(StreamCodec::Hevc) => StreamCodec::Hevc,
                "pyrowave" if self.is_codec_supported(StreamCodec::Pyrowave) => {
                    StreamCodec::Pyrowave
                }
                _ => StreamCodec::Zcvid,
            };
        }
        if let (Some(w), Some(h)) = (inv.width, inv.height) {
            self.net_width_edit = TextEdit::new(w.to_string());
            self.net_height_edit = TextEdit::new(h.to_string());
            self.net_res_idx = RESOLUTIONS
                .iter()
                .position(|r| r.width == w && r.height == h);
        }
        if let Some(fps) = inv.fps {
            self.net_fps = fps;
            self.net_fps_edit = TextEdit::new(fps.to_string());
        }
        self.net_last_error = false;
        self.net_stats.status_msg = format!("Lien d'invitation appliqué ({}).", inv.secret);
        true
    }

    pub fn connect_to_lan_host_now(&mut self, d: &DiscoveredHost) {
        if self.net_stats.running {
            return;
        }
        self.apply_discovered_host(d);
        self.start_or_stop_session();
    }

    pub fn connect_to_saved_host_now(&mut self, h: &SavedHost) {
        if self.net_stats.running {
            return;
        }
        self.apply_saved_host(h);
        self.start_or_stop_session();
    }

    pub fn remove_saved_host(&mut self, idx: usize) {
        if idx < self.saved_hosts.len() {
            self.saved_hosts.remove(idx);
            if let Err(e) = save_saved_hosts(&self.saved_hosts)
                && !self.net_stats.running
            {
                self.net_last_error = true;
                self.net_stats.status_msg = e;
            }
        }
    }

    pub fn record_telemetry_sample(&mut self, stats: &NetSessionStats) {
        const CAP: usize = 48;
        let push_bounded = |q: &mut VecDeque<f64>, v: f64| {
            if q.len() >= CAP {
                q.pop_front();
            }
            q.push_back(v);
        };
        if stats.fps > 0.0 || !self.fps_history.is_empty() {
            push_bounded(&mut self.fps_history, stats.fps);
        }
        if stats.mbps > 0.0 || !self.mbps_history.is_empty() {
            push_bounded(&mut self.mbps_history, stats.mbps);
        }
        if let Some(us) = stats.enc_us.or(stats.dec_us) {
            push_bounded(&mut self.latency_history, us);
        }
    }

    pub fn shutdown_session(&mut self) {
        self.net_session.shutdown();
    }

    pub fn start_or_stop_session(&mut self) {
        if self.net_stats.running {
            if !self.net_stopping {
                self.net_stopping = true;
                self.net_stats.status_msg = "Arrêt de la session en cours...".to_owned();
                self.net_session.signal_stop();
            }
            return;
        }
        if !self.is_codec_supported(self.net_codec) {
            self.net_last_error = true;
            self.net_stats.status_msg = "Erreur : encodeur indisponible sur cet hôte.".to_owned();
            return;
        }
        if self.net_connect_mode == NetConnectMode::ZpSync
            && self.zp_secret_edit.text.trim().starts_with("zcstream://")
        {
            let raw_uri = self.zp_secret_edit.text.clone();
            let _ = self.apply_invite_input(&raw_uri);
        }
        if self.net_connect_mode == NetConnectMode::ZpSync
            && self.zp_secret_edit.text.trim().is_empty()
        {
            self.net_last_error = true;
            self.net_stats.status_msg =
                "Erreur : saisissez ou générez un code secret ZPSync.".to_owned();
            return;
        }
        let port = self.effective_net_port();
        let (width, height) = self.effective_net_dims();
        let host = self.effective_net_host();
        let zp_opts = if self.net_connect_mode == NetConnectMode::ZpSync {
            Some(ZpSyncLaunchOpts {
                secret: self.zp_secret_edit.text.trim().to_owned(),
                peer_ip: self.zp_peer_ip_edit.text.trim().to_owned(),
                peer_port: self.zp_peer_port_edit.text.trim().parse().unwrap_or(0),
                local_port: self.zp_local_port_edit.text.trim().parse().unwrap_or(0),
                birthday: self.zp_birthday,
                sentinel: self.zp_sentinel,
            })
        } else {
            None
        };
        let stop = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        self.net_session = SessionGuard {
            stop: Some(stop.clone()),
            finished: Some(finished.clone()),
        };
        self.net_stopping = false;
        self.net_last_error = false;
        self.net_stats = NetSessionStats {
            running: true,
            status_msg: format!(
                "Lancement de {} ({})...",
                bin_name("zcrudp_stream"),
                host_platform_badge()
            ),
            ..Default::default()
        };
        self.fps_history.clear();
        self.mbps_history.clear();
        self.latency_history.clear();
        self.net_logs.clear();
        let fps = self.effective_net_fps();
        let bitrate_mbps = if self.is_net_bitrate_auto() {
            if matches!(self.net_codec, StreamCodec::Zcvid | StreamCodec::Pyrowave) {
                0
            } else {
                AppState::auto_bitrate_mbps(width, height, fps)
            }
        } else {
            self.effective_net_bitrate_mbps()
        };
        let display_idx = self
            .devices
            .displays
            .get(self.net_display_idx)
            .and_then(|d| d.id.parse::<u32>().ok())
            .unwrap_or(self.net_display_idx as u32);
        let audio_out = if self.net_audio_out_idx == 0 {
            "default".to_owned()
        } else {
            self.devices
                .audio_outs
                .get(self.net_audio_out_idx - 1)
                .map(|d| d.id.clone())
                .unwrap_or_else(|| "default".to_owned())
        };
        let audio_in = if self.net_audio_in_idx == 0 {
            "default".to_owned()
        } else {
            self.devices
                .audio_ins
                .get(self.net_audio_in_idx - 1)
                .map(|d| d.id.clone())
                .unwrap_or_else(|| "default".to_owned())
        };
        let periph = PeriphLaunchOpts {
            display_idx,
            input: self.net_input_enabled,
            mouse_relative: self.net_mouse_relative,
            gamepad: self.net_gamepad_enabled,
            audio: self.net_audio_enabled,
            mic: self.net_mic_enabled,
            clipboard: self.net_clipboard_enabled,
            fullscreen: self.net_fullscreen,
            hud: self.hud_enabled,
            zcmath_link_ctrl: self.zcmath_link_ctrl,
            zcmath_rc: self.zcmath_rc,
            audio_out,
            audio_in,
            psk: self.lan_pin_edit.text.trim().to_owned(),
            pacing: self.pacing_mode.as_arg().to_owned(),
            scale_mode: self.scale_mode.as_arg().to_owned(),
            vsync_mode: self.vsync_mode.as_arg().to_owned(),
            full_range: self.full_range,
            match_display: self.match_display,
            virtual_display: self.virtual_display,
            hw_cursor: self.hw_cursor,
            mute_host: self.mute_host,
            aec: self.aec_enabled,
            immersive: self.immersive_mode,
            unicode_ime: self.unicode_ime,
            mouse_sens: self.mouse_sens,
            natural_scroll: self.natural_scroll,
            swap_meta_ctrl: self.swap_meta_ctrl,
            max_clients: self.max_clients,
            guest_input: self.guest_input_allowed,
            host2: self.mp_peer2_edit.text.trim().to_owned(),
            port2: self.mp_port2_edit.text.trim().parse().unwrap_or(0),
        };
        self.net_fps = fps;
        self.net_bitrate_mbps = bitrate_mbps;
        start_network_session(
            self.net_role,
            self.net_connect_mode,
            self.net_codec,
            width,
            height,
            host,
            port,
            zp_opts,
            fps,
            bitrate_mbps,
            self.net_fec_shards,
            self.net_use_rio,
            periph,
            self.tx.clone(),
            self.waker.clone(),
            stop,
            finished,
        );
    }

    pub fn effective_net_host(&self) -> String {
        let h = self.net_host_edit.text.trim();
        if self.net_role == NetRole::Sender {
            if h.is_empty() {
                "auto".to_owned()
            } else {
                h.to_owned()
            }
        } else if h.is_empty() || h == "auto" || h == "listen" {
            "127.0.0.1".to_owned()
        } else {
            h.to_owned()
        }
    }

    pub fn effective_net_port(&self) -> u16 {
        self.net_port_edit
            .text
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|&p| p > 0)
            .unwrap_or(9900)
    }

    /// Recommended auto bandwidth (Mbps) from pixel rate (matches zcrudp_stream).
    pub fn auto_bitrate_mbps(width: u32, height: u32, fps: u32) -> u32 {
        let px_per_sec = width as u64 * height as u64 * fps.max(1) as u64;
        let auto = 20 + px_per_sec / 20_000_000;
        (auto as u32).clamp(25, 200)
    }

    /// Minimum bandwidth (Mbps) required to sustain a given resolution and refresh rate cleanly.
    pub fn min_mbps_for_mode(width: u32, height: u32, fps: u32) -> u32 {
        let px_per_sec = width as u64 * height as u64 * fps.max(1) as u64;
        let mbps = 3 + px_per_sec.div_ceil(25_000_000);
        (mbps as u32).max(4)
    }

    pub fn effective_net_dims(&self) -> (u32, u32) {
        let w = self
            .net_width_edit
            .text
            .trim()
            .parse::<u32>()
            .unwrap_or(1920)
            .clamp(64, 7680);
        let h = self
            .net_height_edit
            .text
            .trim()
            .parse::<u32>()
            .unwrap_or(1080)
            .clamp(64, 4320);
        (w, h)
    }

    pub fn effective_net_fps(&self) -> u32 {
        self.net_fps_edit
            .text
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|&v| v > 0)
            .unwrap_or(self.net_fps)
            .clamp(1, 1000)
    }

    pub fn is_net_bitrate_auto(&self) -> bool {
        let raw = self.net_bitrate_edit.text.trim();
        raw.is_empty() || raw == "0"
    }

    pub fn effective_net_bitrate_mbps(&self) -> u32 {
        if self.is_net_bitrate_auto() {
            return 0; // auto (computed by zcrudp_stream or auto_bitrate_mbps)
        }
        self.net_bitrate_edit
            .text
            .trim()
            .parse::<u32>()
            .unwrap_or(self.net_bitrate_mbps)
            .min(1000)
    }
}
