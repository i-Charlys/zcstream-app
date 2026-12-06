use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use rune::Waker;

use crate::profiles::discover_lan_hosts;
use crate::runner::ensure_binary_available;
use crate::state::{
    AppEvent, DeviceCatalog, DeviceEntry, GpuEntry, NetConnectMode, NetRole, NetSessionStats,
    StreamCodec, bin_name, find_binary,
};

#[derive(Clone, Debug)]
pub struct ZpSyncLaunchOpts {
    pub secret: String,
    pub peer_ip: String,
    pub peer_port: u16,
    pub local_port: u16,
    pub birthday: bool,
    pub sentinel: bool,
}

#[derive(Clone, Debug)]
pub struct PeriphLaunchOpts {
    pub display_idx: u32,
    pub input: bool,
    pub mouse_relative: bool,
    pub gamepad: bool,
    pub audio: bool,
    pub mic: bool,
    pub clipboard: bool,
    pub fullscreen: bool,
    pub hud: bool,
    pub zcmath_link_ctrl: bool,
    pub zcmath_rc: bool,
    pub audio_out: String,
    pub audio_in: String,
    pub psk: String,
    pub pacing: String,
    pub scale_mode: String,
    pub vsync_mode: String,
    pub full_range: bool,
    pub match_display: bool,
    pub virtual_display: bool,
    pub hw_cursor: bool,
    pub mute_host: bool,
    pub aec: bool,
    pub immersive: bool,
    pub unicode_ime: bool,
    pub mouse_sens: f32,
    pub natural_scroll: bool,
    pub swap_meta_ctrl: bool,
    pub max_clients: u8,
    pub guest_input: bool,
    pub host2: String,
    pub port2: u16,
}

impl Default for PeriphLaunchOpts {
    fn default() -> Self {
        Self {
            display_idx: 0,
            input: true,
            mouse_relative: false,
            gamepad: true,
            audio: true,
            mic: false,
            clipboard: true,
            fullscreen: false,
            hud: true,
            zcmath_link_ctrl: true,
            zcmath_rc: false,
            audio_out: "default".to_owned(),
            audio_in: "default".to_owned(),
            psk: String::new(),
            pacing: "balanced".to_owned(),
            scale_mode: "fit".to_owned(),
            vsync_mode: "off".to_owned(),
            full_range: false,
            match_display: false,
            virtual_display: false,
            hw_cursor: false,
            mute_host: false,
            aec: false,
            immersive: false,
            unicode_ime: true,
            mouse_sens: 1.0,
            natural_scroll: false,
            swap_meta_ctrl: false,
            max_clients: 1,
            guest_input: true,
            host2: String::new(),
            port2: 0,
        }
    }
}

pub fn parse_device_list(raw: &str) -> DeviceCatalog {
    let mut cat = DeviceCatalog {
        loaded: true,
        ..Default::default()
    };
    for line in raw.lines() {
        let parts: Vec<&str> = line.trim().split('|').collect();
        if parts.len() < 3 {
            continue;
        }
        let id = parts[1].trim().to_owned();
        let name = parts[2].trim();
        match parts[0] {
            "GPU" => {
                let dev_name = if parts.len() >= 4 {
                    parts[3].trim().to_owned()
                } else {
                    name.to_owned()
                };
                let backend = if parts.len() >= 5 {
                    parts[4].trim().to_owned()
                } else {
                    "Portable".to_owned()
                };
                cat.gpus.push(GpuEntry {
                    id,
                    vendor: name.to_owned(),
                    name: dev_name,
                    backend,
                });
            }
            "DISPLAY" => {
                let label = if parts.len() >= 4 && !parts[3].trim().is_empty() {
                    format!("{name} ({})", parts[3].trim())
                } else {
                    name.to_owned()
                };
                cat.displays.push(DeviceEntry { id, label });
            }
            "AUDIO_OUT" => {
                cat.audio_outs.push(DeviceEntry {
                    id,
                    label: name.to_owned(),
                });
            }
            "AUDIO_IN" => {
                cat.audio_ins.push(DeviceEntry {
                    id,
                    label: name.to_owned(),
                });
            }
            "GAMEPAD" => {
                cat.gamepads.push(DeviceEntry {
                    id,
                    label: name.to_owned(),
                });
            }
            _ => {}
        }
    }
    cat
}

fn apply_no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

pub fn probe_devices(auto_build: bool, tx: Sender<AppEvent>, waker: Option<Waker>) {
    thread::spawn(move || {
        let mut logs = Vec::new();
        let exe_opt = if auto_build {
            ensure_binary_available("zcrudp_stream", |line| logs.push(line))
        } else {
            find_binary("zcrudp_stream")
        };
        let Some(exe_path) = exe_opt else {
            if auto_build {
                logs.push(format!(
                    "Erreur: `{}` introuvable (vérifiez dist/ ou ZCSTREAM_BIN_DIR).",
                    bin_name("zcrudp_stream")
                ));
            }
            let _ = tx.send(AppEvent::DevicesListed {
                catalog: DeviceCatalog::default(),
                logs,
            });
            wake(&waker);
            return;
        };
        let work_dir = exe_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let mut catalog = DeviceCatalog::default();
        let mut cmd = Command::new(&exe_path);
        cmd.arg("--list-devices").current_dir(&work_dir);
        apply_no_window(&mut cmd);
        match cmd.output() {
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                if out.status.success() {
                    if !stdout.trim().is_empty() {
                        catalog = parse_device_list(&stdout);
                    }
                } else {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    if !stderr.trim().is_empty() {
                        logs.push(format!("[stderr] {}", stderr.trim()));
                    } else {
                        logs.push(format!(
                            "Erreur --list-devices ({})",
                            format_exit_status(out.status)
                        ));
                    }
                }
            }
            Err(e) => logs.push(format!("Erreur --list-devices: {e}")),
        }
        let _ = tx.send(AppEvent::DevicesListed { catalog, logs });
        wake(&waker);
    });
}

#[allow(clippy::too_many_arguments)]
pub fn build_stream_args(
    role: NetRole,
    connect_mode: NetConnectMode,
    codec: StreamCodec,
    width: u32,
    height: u32,
    host: &str,
    port: u16,
    zp_opts: Option<&ZpSyncLaunchOpts>,
    fps: u32,
    bitrate_mbps: u32,
    fec_shards: u8,
    use_rio: bool,
    periph: &PeriphLaunchOpts,
) -> Vec<String> {
    let mut args = vec![
        "--role".to_owned(),
        match role {
            NetRole::Sender => "sender".to_owned(),
            NetRole::Receiver => "receiver".to_owned(),
        },
        "--codec".to_owned(),
        codec.as_arg().to_owned(),
        "--width".to_owned(),
        width.to_string(),
        "--height".to_owned(),
        height.to_string(),
    ];

    match connect_mode {
        NetConnectMode::DirectUdp => {
            args.extend(["--port".to_owned(), port.to_string()]);
            let h = host.trim();
            if role == NetRole::Sender {
                let sender_h = if h.is_empty() { "auto" } else { h };
                args.extend(["--host".to_owned(), sender_h.to_owned()]);
            } else if !h.is_empty() && h != "auto" && h != "listen" {
                args.extend(["--host".to_owned(), h.to_owned()]);
            }
        }
        NetConnectMode::ZpSync => {
            if let Some(zp) = zp_opts {
                args.extend(["--zpsync".to_owned(), zp.secret.clone()]);
                if !zp.peer_ip.is_empty() {
                    args.extend(["--zp-peer".to_owned(), zp.peer_ip.clone()]);
                }
                if zp.peer_port > 0 {
                    args.extend(["--zp-port".to_owned(), zp.peer_port.to_string()]);
                }
                if zp.local_port > 0 {
                    args.extend(["--zp-local-port".to_owned(), zp.local_port.to_string()]);
                }
                if zp.birthday {
                    args.push("--zp-birthday".to_owned());
                }
                if !zp.sentinel {
                    args.push("--zp-no-sentinel".to_owned());
                }
            }
        }
    }

    args.extend(["--fps".to_owned(), fps.to_string()]);
    if role == NetRole::Sender {
        args.extend([
            "--bitrate".to_owned(),
            bitrate_mbps.to_string(),
            "--fec".to_owned(),
            fec_shards.to_string(),
            "--display".to_owned(),
            periph.display_idx.to_string(),
        ]);
        if !use_rio {
            args.push("--no-rio".to_owned());
        }
        if !periph.zcmath_link_ctrl {
            args.push("--no-zcmath".to_owned());
        }
        if periph.zcmath_rc && codec == StreamCodec::Zcvid {
            args.push("--zcmath-rc".to_owned());
        }
    } else if periph.input {
        args.extend([
            "--mouse-mode".to_owned(),
            if periph.mouse_relative { "rel" } else { "abs" }.to_owned(),
        ]);
    }

    args.push(
        if periph.input {
            "--input"
        } else {
            "--no-input"
        }
        .to_owned(),
    );
    args.push(
        if periph.gamepad {
            "--gamepad"
        } else {
            "--no-gamepad"
        }
        .to_owned(),
    );
    args.push(
        if periph.audio {
            "--audio"
        } else {
            "--no-audio"
        }
        .to_owned(),
    );
    args.push(if periph.mic { "--mic" } else { "--no-mic" }.to_owned());
    args.push(
        if periph.clipboard {
            "--clipboard"
        } else {
            "--no-clipboard"
        }
        .to_owned(),
    );
    if role == NetRole::Receiver {
        if periph.fullscreen {
            args.push("--fullscreen".to_owned());
        }
        args.push(if periph.hud { "--hud" } else { "--no-hud" }.to_owned());
    }
    if !periph.audio_out.is_empty() && periph.audio_out != "default" {
        args.extend(["--audio-out".to_owned(), periph.audio_out.clone()]);
    }
    if role == NetRole::Receiver
        && periph.mic
        && !periph.audio_in.is_empty()
        && periph.audio_in != "default"
    {
        args.extend(["--audio-in".to_owned(), periph.audio_in.clone()]);
    }
    if connect_mode == NetConnectMode::DirectUdp && !periph.psk.trim().is_empty() {
        args.extend(["--pin".to_owned(), periph.psk.trim().to_owned()]);
    }
    if !periph.pacing.is_empty() && periph.pacing != "balanced" {
        args.extend(["--pacing".to_owned(), periph.pacing.clone()]);
    }
    if role == NetRole::Receiver {
        if !periph.scale_mode.is_empty() && periph.scale_mode != "fit" {
            args.extend(["--scale".to_owned(), periph.scale_mode.clone()]);
        }
        if !periph.vsync_mode.is_empty() && periph.vsync_mode != "off" {
            args.extend(["--vsync".to_owned(), periph.vsync_mode.clone()]);
        }
        if periph.full_range {
            args.extend(["--color-range".to_owned(), "full".to_owned()]);
        }
        if periph.immersive {
            args.push("--immersive".to_owned());
        }
        if !periph.unicode_ime {
            args.push("--no-unicode".to_owned());
        }
        if (periph.mouse_sens - 1.0).abs() > 0.01 {
            args.extend(["--mouse-sens".to_owned(), format!("{:.2}", periph.mouse_sens)]);
        }
        if periph.natural_scroll {
            args.push("--natural-scroll".to_owned());
        }
        if periph.swap_meta_ctrl {
            args.push("--swap-meta-ctrl".to_owned());
        }
    } else {
        if periph.match_display {
            args.push("--match-display".to_owned());
        }
        if periph.virtual_display {
            args.push("--virtual-display".to_owned());
        }
        if periph.mute_host {
            args.push("--mute-host".to_owned());
        }
        if periph.max_clients > 1 {
            args.extend(["--max-clients".to_owned(), periph.max_clients.to_string()]);
            args.extend([
                "--guest-input".to_owned(),
                if periph.guest_input { "allow" } else { "view-only" }.to_owned(),
            ]);
        }
        if connect_mode == NetConnectMode::DirectUdp && !periph.host2.trim().is_empty() {
            args.extend(["--host2".to_owned(), periph.host2.trim().to_owned()]);
        }
    }
    if connect_mode == NetConnectMode::DirectUdp && periph.port2 > 0 {
        args.extend(["--port2".to_owned(), periph.port2.to_string()]);
    }
    if periph.hw_cursor {
        args.push("--hw-cursor".to_owned());
    }
    if periph.aec {
        args.push("--aec".to_owned());
    }
    args
}

fn wake(waker: &Option<Waker>) {
    if let Some(w) = waker {
        w();
    }
}

pub fn scan_lan_hosts(ctrl_port: u16, tx: Sender<AppEvent>, waker: Option<Waker>) {
    thread::spawn(move || {
        let hosts = discover_lan_hosts(ctrl_port);
        let _ = tx.send(AppEvent::LanScanDone { hosts });
        wake(&waker);
    });
}

pub fn probe_zpsync_network(local_port: u16, tx: Sender<AppEvent>, waker: Option<Waker>) {
    thread::spawn(move || {
        let peer_bin = bin_name("zpsync_peer");
        let mut logs = Vec::new();
        let Some(exe_path) = ensure_binary_available("zpsync_peer", |line| {
            logs.push(line);
        }) else {
            logs.push(format!(
                "Erreur: `{peer_bin}` introuvable. Lancez ./install.ps1 ou ./install.sh (ou définissez ZCSTREAM_BIN_DIR)."
            ));
            let _ = tx.send(AppEvent::ZpProbeDone {
                summary: format!("{peer_bin} introuvable"),
                logs,
            });
            wake(&waker);
            return;
        };
        let work_dir = exe_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));

        let mut args = vec!["--probe".to_owned()];
        if local_port > 0 {
            args.push("--local-port".to_owned());
            args.push(local_port.to_string());
        }

        logs.push(format!("$ {} {}", exe_path.display(), args.join(" ")));
        let mut cmd = Command::new(&exe_path);
        cmd.args(&args).current_dir(&work_dir);
        apply_no_window(&mut cmd);
        match cmd.output() {
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let stderr = String::from_utf8_lossy(&out.stderr);
                let mut ipv6 = String::new();
                let mut pub_v4 = String::new();
                let mut nat = String::new();
                for line in stdout.lines() {
                    logs.push(line.to_owned());
                    let t = line.trim();
                    if let Some(rest) = t.strip_prefix("[zpsync] IPv6 available :") {
                        ipv6 = rest.trim().to_owned();
                    } else if let Some(rest) = t.strip_prefix("[zpsync] Public IPv4    :") {
                        pub_v4 = rest.trim().to_owned();
                    } else if let Some(rest) = t.strip_prefix("[zpsync] NAT type       :") {
                        nat = rest.trim().to_owned();
                    }
                }
                for line in stderr.lines() {
                    if !line.trim().is_empty() {
                        logs.push(format!("[stderr] {line}"));
                    }
                }
                let summary = if out.status.success() {
                    format!(
                        "NAT: {} | IPv6: {} | Pub: {}",
                        if nat.is_empty() { "Inconnu" } else { &nat },
                        if ipv6.is_empty() { "?" } else { &ipv6 },
                        if pub_v4.is_empty() { "N/A" } else { &pub_v4 }
                    )
                } else {
                    format!("Échec STUN/IPv6 ({})", format_exit_status(out.status))
                };
                let _ = tx.send(AppEvent::ZpProbeDone { summary, logs });
            }
            Err(e) => {
                logs.push(format!("Erreur lancement: {e}"));
                let _ = tx.send(AppEvent::ZpProbeDone {
                    summary: format!("Erreur: {e}"),
                    logs,
                });
            }
        }
        wake(&waker);
    });
}

fn format_exit_status(status: ExitStatus) -> String {
    if let Some(code) = status.code() {
        #[cfg(windows)]
        if !(-999..=65535).contains(&code) {
            return format!("code 0x{:08X}", code as u32);
        }
        return format!("code {code}");
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return format!("signal {sig}");
        }
    }
    "code inconnu".to_owned()
}

pub(crate) fn terminate_child(child: &mut Child, stdin: Option<ChildStdin>) -> Option<ExitStatus> {
    use std::time::Instant;
    if let Some(mut sin) = stdin {
        let _ = sin.write_all(b"QUIT\n");
        let _ = sin.flush();
        drop(sin);
    }
    let start = Instant::now();
    let soft_deadline = start + Duration::from_millis(350);
    while Instant::now() < soft_deadline {
        match child.try_wait() {
            Ok(Some(st)) => return Some(st),
            Ok(None) => thread::sleep(Duration::from_millis(15)),
            Err(_) => break,
        }
    }
    #[cfg(unix)]
    {
        let pid_str = child.id().to_string();
        let _ = Command::new("kill")
            .args(["-TERM", &pid_str])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let hard_deadline = start + Duration::from_millis(700);
    while Instant::now() < hard_deadline {
        match child.try_wait() {
            Ok(Some(st)) => return Some(st),
            Ok(None) => thread::sleep(Duration::from_millis(15)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    child.wait().ok()
}

struct FinishGuard {
    flag: Arc<AtomicBool>,
}

impl Drop for FinishGuard {
    fn drop(&mut self) {
        self.flag.store(true, Ordering::Release);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn start_network_session(
    role: NetRole,
    connect_mode: NetConnectMode,
    codec: StreamCodec,
    width: u32,
    height: u32,
    host: String,
    port: u16,
    zp_opts: Option<ZpSyncLaunchOpts>,
    fps: u32,
    bitrate_mbps: u32,
    fec_shards: u8,
    use_rio: bool,
    periph: PeriphLaunchOpts,
    tx: Sender<AppEvent>,
    waker: Option<Waker>,
    stop: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let _guard = FinishGuard { flag: finished };
        let tx_log = tx.clone();
        let waker_log = waker.clone();
        let Some(exe_path) = ensure_binary_available("zcrudp_stream", move |line| {
            let _ = tx_log.send(AppEvent::NetLog(line));
            wake(&waker_log);
        }) else {
            let _ = tx.send(AppEvent::NetStopped {
                msg: format!(
                    "Exécutable `{}` introuvable. Lancez ./install.ps1 ou ./install.sh (ou définissez ZCSTREAM_BIN_DIR).",
                    bin_name("zcrudp_stream")
                ),
                is_error: true,
            });
            wake(&waker);
            return;
        };
        if stop.load(Ordering::Relaxed) {
            let _ = tx.send(AppEvent::NetStopped {
                msg: "Session annulée.".to_owned(),
                is_error: false,
            });
            wake(&waker);
            return;
        }
        let work_dir = exe_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));

        let args = build_stream_args(
            role,
            connect_mode,
            codec,
            width,
            height,
            &host,
            port,
            zp_opts.as_ref(),
            fps,
            bitrate_mbps,
            fec_shards,
            use_rio,
            &periph,
        );

        let redacted = redact_stream_args(&args);
        let _ = tx.send(AppEvent::NetLog(format!(
            "$ {} {}",
            exe_path.display(),
            redacted.join(" ")
        )));
        wake(&waker);

        let mut cmd = Command::new(&exe_path);
        cmd.args(&args)
            .current_dir(&work_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        apply_no_window(&mut cmd);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(AppEvent::NetStopped {
                    msg: format!("Erreur lancement : {e}"),
                    is_error: true,
                });
                wake(&waker);
                return;
            }
        };

        let mut child_stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let tx_err = tx.clone();
        let waker_err = waker.clone();
        let err_handle = thread::spawn(move || -> Option<String> {
            let mut last_err: Option<String> = None;
            if let Some(err) = stderr {
                let reader = BufReader::new(err);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        last_err = Some(trimmed.to_owned());
                    }
                    let _ = tx_err.send(AppEvent::NetLog(format!("[stderr] {line}")));
                    wake(&waker_err);
                }
            }
            last_err
        });

        let tx_out = tx.clone();
        let waker_out = waker.clone();
        let out_handle = thread::spawn(move || -> Option<String> {
            let mut last_err: Option<String> = None;
            let mut stats = NetSessionStats {
                running: true,
                status_msg: match (connect_mode, role) {
                    (NetConnectMode::DirectUdp, NetRole::Sender) => {
                        format!("Émission vers {host}:{port} ({})...", codec.as_arg())
                    }
                    (NetConnectMode::DirectUdp, NetRole::Receiver) => {
                        format!("Réception sur 0.0.0.0:{port} ({})...", codec.as_arg())
                    }
                    (NetConnectMode::ZpSync, NetRole::Sender) => {
                        format!("ZPSync P2P Émetteur ({})...", codec.as_arg())
                    }
                    (NetConnectMode::ZpSync, NetRole::Receiver) => {
                        format!("ZPSync P2P Récepteur ({})...", codec.as_arg())
                    }
                },
                ..Default::default()
            };
            if let Some(out) = stdout {
                let reader = BufReader::new(out);
                for line in reader.lines().map_while(Result::ok) {
                    let t = line.trim();
                    if t.contains("Connection failed")
                        || t.contains("failed (")
                        || t.starts_with("[err]")
                    {
                        last_err = Some(t.to_owned());
                    }
                    match parse_stream_line(&mut stats, &line) {
                        ParseOutcome::StatsTick => {
                            let _ = tx_out.send(AppEvent::NetStats {
                                stats: stats.clone(),
                                sample_tick: true,
                            });
                        }
                        ParseOutcome::StatusOnly => {
                            let _ = tx_out.send(AppEvent::NetStats {
                                stats: stats.clone(),
                                sample_tick: false,
                            });
                        }
                        ParseOutcome::None => {}
                    }
                    let _ = tx_out.send(AppEvent::NetLog(line));
                    wake(&waker_out);
                }
            }
            last_err
        });

        let mut user_stopped = false;
        let exit_status: Option<ExitStatus> = loop {
            if stop.load(Ordering::Relaxed) {
                user_stopped = true;
                break terminate_child(&mut child, child_stdin.take());
            }
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => thread::sleep(Duration::from_millis(25)),
                Err(_) => break None,
            }
        };

        let out_err = out_handle.join().ok().flatten();
        let stderr_err = err_handle.join().ok().flatten();
        let detail = stderr_err.or(out_err);

        let (msg, is_error) = if user_stopped {
            ("Session zcrudp_stream arrêtée.".to_owned(), false)
        } else {
            match exit_status {
                Some(st) if st.success() => ("Session zcrudp_stream arrêtée.".to_owned(), false),
                Some(st) => {
                    let code_str = format_exit_status(st);
                    let m = match detail {
                        Some(d) => format!("zcrudp_stream arrêté ({code_str}) : {d}"),
                        None => format!("zcrudp_stream terminé avec erreur ({code_str})."),
                    };
                    (m, true)
                }
                None => {
                    let m = match detail {
                        Some(d) => format!("zcrudp_stream interrompu : {d}"),
                        None => "Impossible de lire l'état de zcrudp_stream.".to_owned(),
                    };
                    (m, true)
                }
            }
        };
        let _ = tx.send(AppEvent::NetStopped { msg, is_error });
        wake(&waker);
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParseOutcome {
    None,
    StatusOnly,
    StatsTick,
}

fn parse_stream_line(stats: &mut NetSessionStats, line: &str) -> ParseOutcome {
    let t = line.trim();
    if let Some(rest) = t.strip_prefix("[ZPSYNC]") {
        let r = rest.trim();
        stats.status_msg = format!("ZPSync : {r}");
        if let Some(suite) = r.strip_prefix("E2E Crypto:") {
            stats.e2e_crypto = suite.trim().to_owned();
        } else if r.starts_with("Connected!") {
            for seg in r.split('|') {
                let s = seg.trim();
                if let Some(val) = s.strip_prefix("Connected! Path=") {
                    stats.zp_path = val.trim().to_owned();
                } else if let Some(val) = s.strip_prefix("Session=") {
                    stats.zp_session = val.trim().to_owned();
                } else if let Some(val) = s.strip_prefix("RTT=")
                    && let Some(num) = val
                        .split_whitespace()
                        .next()
                        .and_then(|n| n.parse::<u32>().ok())
                {
                    stats.zp_rtt_ms = Some(num);
                    if stats.live_rtt_ms.is_none() {
                        stats.live_rtt_ms = Some(num as f64);
                    }
                }
            }
        }
        return ParseOutcome::StatusOnly;
    }
    if let Some(rest) = t.strip_prefix("Capture  :") {
        stats.status_msg = format!("Capture : {}", rest.trim());
        return ParseOutcome::StatusOnly;
    }
    if let Some(rest) = t.strip_prefix("[SENDER]") {
        let rt = rest.trim();
        if rt.starts_with("Standby") {
            stats.peer_attached = false;
            stats.status_msg = "En veille · en attente d'un client...".to_owned();
            return ParseOutcome::StatusOnly;
        }
        if let Some(peer) = rt.strip_prefix("Client attached:") {
            stats.peer_attached = true;
            stats.status_msg = format!("Client connecté · {}", peer.trim());
            return ParseOutcome::StatusOnly;
        }
        if rt.starts_with("Client detached") || rt.starts_with("Client idle timeout") {
            stats.peer_attached = false;
            stats.status_msg = "Client déconnecté · en veille".to_owned();
            return ParseOutcome::StatusOnly;
        }
        // e.g. "120.0 fps | 24.85 Mbps | total=600 frames | pkts=15000 | errs=0 | ... | enc_us=680"
        let mut saw_rate = false;
        for seg in rest.split('|') {
            let s = seg.trim();
            if s.ends_with("fps") {
                if let Some(v) = s
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse::<f64>().ok())
                {
                    stats.fps = v;
                    saw_rate = true;
                }
            } else if s.ends_with("Mbps") {
                if let Some(v) = s
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse::<f64>().ok())
                {
                    stats.mbps = v;
                    saw_rate = true;
                }
            } else if let Some(val) = s.strip_prefix("total=") {
                if let Some(v) = val
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse::<u64>().ok())
                {
                    stats.frames_tx = v;
                }
            } else if let Some(val) = s.strip_prefix("pkts=") {
                if let Ok(v) = val.trim().parse::<u64>() {
                    stats.packets_total = v;
                }
            } else if let Some(val) = s.strip_prefix("errs=")
                && let Ok(v) = val.trim().parse::<u64>()
            {
                stats.frames_dropped = v;
            } else if let Some(val) = s.strip_prefix("enc_us=")
                && let Ok(v) = val.trim().parse::<f64>()
            {
                stats.enc_us = Some(v);
            }
        }
        return if saw_rate {
            ParseOutcome::StatsTick
        } else {
            ParseOutcome::None
        };
    }
    if let Some(rest) = t.strip_prefix("[RECEIVER]") {
        // e.g. "120.0 fps | 24.85 Mbps | decoded=600 | fec_rec=0 | dropped=0 | ... | dec_us=55"
        let mut saw_rate = false;
        for seg in rest.split('|') {
            let s = seg.trim();
            if s.ends_with("fps") {
                if let Some(v) = s
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse::<f64>().ok())
                {
                    stats.fps = v;
                    saw_rate = true;
                }
            } else if s.ends_with("Mbps") {
                if let Some(v) = s
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse::<f64>().ok())
                {
                    stats.mbps = v;
                    saw_rate = true;
                }
            } else if let Some(val) = s.strip_prefix("decoded=") {
                if let Ok(v) = val.trim().parse::<u64>() {
                    stats.frames_rx = v;
                }
            } else if let Some(val) = s.strip_prefix("fec_rec=") {
                if let Ok(v) = val.trim().parse::<u64>() {
                    stats.fec_recovered = v;
                }
            } else if let Some(val) = s.strip_prefix("dropped=")
                && let Ok(v) = val.trim().parse::<u64>()
            {
                stats.frames_dropped = v;
            } else if let Some(val) = s.strip_prefix("pkts=")
                && let Ok(v) = val.trim().parse::<u64>()
            {
                stats.packets_total = stats.packets_total.saturating_add(v);
            } else if let Some(val) = s.strip_prefix("dec_us=")
                && let Ok(v) = val.trim().parse::<f64>()
            {
                stats.dec_us = Some(v);
            } else if let Some(val) = s.strip_prefix("rtt_ms=")
                && let Ok(v) = val.trim().parse::<f64>()
                && v > 0.0
            {
                stats.live_rtt_ms = Some(v);
            } else if let Some(val) = s.strip_prefix("early_nk=")
                && let Ok(v) = val.trim().parse::<u64>()
            {
                stats.rx_early_nacks = v;
            }
        }
        return if saw_rate {
            ParseOutcome::StatsTick
        } else {
            ParseOutcome::None
        };
    }
    if let Some(rest) = t.strip_prefix("[ZCMATH]") {
        stats.zm_active = true;
        for tok in rest.split_whitespace() {
            if let Some(val) = tok.strip_prefix("link_eq=")
                && let Ok(v) = val.parse::<u64>()
            {
                stats.zm_link_eq = v;
            } else if let Some(val) = tok.strip_prefix("ug_cert=")
                && let Ok(v) = val.parse::<u64>()
            {
                stats.zm_ug_certs = v;
            } else if let Some(val) = tok.strip_prefix("ug_hold=")
                && let Ok(v) = val.parse::<u64>()
            {
                stats.zm_ug_holds = v;
            } else if let Some(val) = tok.strip_prefix("lyap_viol=")
                && let Ok(v) = val.parse::<u64>()
            {
                stats.zm_lyap_viol = v;
            } else if let Some(val) = tok.strip_prefix("fec=")
                && let Some((cur, max)) = val.split_once('/')
            {
                if let Ok(c) = cur.parse::<u8>() {
                    stats.zm_fec_cur = c;
                }
                if let Ok(m) = max.parse::<u8>() {
                    stats.zm_fec_max = m;
                }
            } else if let Some(val) = tok.strip_prefix("arena=")
                && let Some((live, cap)) = val.trim_end_matches("KB").split_once('/')
            {
                if let Ok(l) = live.parse::<u32>() {
                    stats.zm_arena_live_kb = l;
                }
                if let Ok(c) = cap.parse::<u32>() {
                    stats.zm_arena_cap_kb = c;
                }
            } else if let Some(val) = tok.strip_prefix("max_pause=")
                && let Ok(v) = val.trim_end_matches('B').parse::<u64>()
            {
                stats.zm_max_pause_bytes = v;
            } else if let Some(val) = tok.strip_prefix("hw_rc=") {
                stats.zm_hw_rc = val == "on";
            } else if let Some(val) = tok.strip_prefix("hw_ug=")
                && let Ok(v) = val.parse::<u64>()
            {
                stats.zm_hw_ug = v;
            } else if let Some(val) = tok.strip_prefix("pace_cb=")
                && let Ok(v) = val.parse::<u64>()
            {
                stats.zm_pace_cb = v;
            } else if let Some(val) = tok.strip_prefix("tlp=")
                && let Ok(v) = val.parse::<u64>()
            {
                stats.zm_tlp_sent = v;
            }
        }
        return ParseOutcome::StatusOnly;
    }
    if let Some(rest) = t.strip_prefix("[PERIPH]") {
        // e.g. "hid=12 gp=3 audio=100 mic=0"
        for tok in rest.split_whitespace() {
            if let Some(val) = tok.strip_prefix("hid=")
                && let Ok(v) = val.parse::<u64>()
            {
                stats.input_events = v;
            } else if let Some(val) = tok.strip_prefix("gp=")
                && let Ok(v) = val.parse::<u64>()
            {
                stats.gamepad_pkts = v;
            } else if let Some(val) = tok.strip_prefix("audio=")
                && let Ok(v) = val.parse::<u64>()
            {
                stats.audio_pkts = v;
            }
        }
        return ParseOutcome::StatusOnly;
    }
    ParseOutcome::None
}

pub(crate) fn redact_stream_args(args: &[String]) -> Vec<String> {
    let mut out = args.to_vec();
    let mut i = 0usize;
    while i + 1 < out.len() {
        if out[i] == "--zpsync" {
            out[i + 1] = "***".to_owned();
            i += 2;
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsec_args_and_telemetry_lines_parse_cleanly() {
        let periph = PeriphLaunchOpts {
            display_idx: 0,
            input: true,
            mouse_relative: false,
            gamepad: true,
            audio: true,
            mic: false,
            clipboard: true,
            fullscreen: false,
            hud: false,
            zcmath_link_ctrl: true,
            zcmath_rc: false,
            audio_out: "default".to_owned(),
            audio_in: "default".to_owned(),
            ..Default::default()
        };
        let rx_args = build_stream_args(
            NetRole::Receiver,
            NetConnectMode::DirectUdp,
            StreamCodec::Zcvid,
            1920,
            1080,
            "192.168.1.42",
            9900,
            None,
            120,
            0,
            1,
            true,
            &periph,
        );
        assert!(rx_args.windows(2).any(|w| w == ["--host", "192.168.1.42"]));
        assert!(rx_args.iter().any(|a| a == "--no-hud"));

        let mut st = NetSessionStats {
            running: true,
            ..Default::default()
        };
        assert_eq!(
            parse_stream_line(
                &mut st,
                "[SENDER] Standby — waiting for client on UDP :9900 (beacon ON)"
            ),
            ParseOutcome::StatusOnly
        );
        assert!(!st.peer_attached);
        assert_eq!(
            parse_stream_line(&mut st, "[SENDER] Client attached: 192.168.1.50:9900"),
            ParseOutcome::StatusOnly
        );
        assert!(st.peer_attached);
        assert_eq!(
            parse_stream_line(
                &mut st,
                "[ZPSYNC] E2E Crypto: ChaCha20-Poly1305 (X25519 PFS + PSK)"
            ),
            ParseOutcome::StatusOnly
        );
        assert!(st.e2e_crypto.contains("ChaCha20-Poly1305"));
        assert_eq!(
            parse_stream_line(
                &mut st,
                "[RECEIVER] 120.0 fps | 35.50 Mbps | decoded=120 | fec_rec=0 | dropped=0 | requests=0 | pkts=420 | rx_err=0 | dec_fail=0 | dec_us=680 | rtt_ms=1.4 | early_nk=3"
            ),
            ParseOutcome::StatsTick
        );
        assert_eq!(st.live_rtt_ms, Some(1.4));
        assert_eq!(st.rx_early_nacks, 3);

        let periph_zm = PeriphLaunchOpts {
            zcmath_link_ctrl: false,
            zcmath_rc: true,
            ..periph
        };
        let tx_args = build_stream_args(
            NetRole::Sender,
            NetConnectMode::DirectUdp,
            StreamCodec::Zcvid,
            1920,
            1080,
            "auto",
            9900,
            None,
            120,
            0,
            4,
            true,
            &periph_zm,
        );
        assert!(tx_args.iter().any(|a| a == "--no-zcmath"));
        assert!(tx_args.iter().any(|a| a == "--zcmath-rc"));

        assert_eq!(
            parse_stream_line(
                &mut st,
                "[ZCMATH] link_eq=14 ug_cert=14 ug_hold=9 lyap_viol=0 fec=1/4 arena=2450/8192KB max_pause=12480B hw_rc=on hw_ug=42 pace_cb=28 tlp=5"
            ),
            ParseOutcome::StatusOnly
        );
        assert!(st.zm_active);
        assert_eq!(st.zm_link_eq, 14);
        assert_eq!(st.zm_ug_certs, 14);
        assert_eq!(st.zm_ug_holds, 9);
        assert_eq!(st.zm_lyap_viol, 0);
        assert_eq!(st.zm_fec_cur, 1);
        assert_eq!(st.zm_fec_max, 4);
        assert_eq!(st.zm_arena_live_kb, 2450);
        assert_eq!(st.zm_arena_cap_kb, 8192);
        assert_eq!(st.zm_max_pause_bytes, 12480);
        assert!(st.zm_hw_rc);
        assert_eq!(st.zm_hw_ug, 42);
        assert_eq!(st.zm_pace_cb, 28);
        assert_eq!(st.zm_tlp_sent, 5);

        let raw_args: Vec<String> = [
            "send",
            "--host",
            "auto",
            "--zpsync",
            "super-secret-code",
            "--fps",
            "120",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let safe_args = redact_stream_args(&raw_args);
        assert_eq!(
            safe_args,
            vec!["send", "--host", "auto", "--zpsync", "***", "--fps", "120"]
        );
    }

    #[test]
    fn terminate_child_graceful_exit_on_stdin_quit() {
        use std::time::Instant;
        #[cfg(windows)]
        let mut cmd = {
            let mut c = Command::new("cmd");
            c.args([
                "/V:ON",
                "/C",
                "set /p line= & if \"!line!\"==\"QUIT\" (exit 0) else (exit 3)",
            ]);
            c
        };
        #[cfg(not(windows))]
        let mut cmd = {
            let mut c = Command::new("sh");
            c.args(["-c", "read line && [ \"$line\" = \"QUIT\" ]"]);
            c
        };
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        apply_no_window(&mut cmd);
        let mut child = cmd.spawn().expect("spawn cooperative child");
        let stdin = child.stdin.take();
        let t0 = Instant::now();
        let st = terminate_child(&mut child, stdin).expect("exit status");
        let elapsed = t0.elapsed();
        assert!(st.success(), "expected graceful exit 0, got {st:?}");
        assert!(
            elapsed < Duration::from_millis(650),
            "expected graceful exit before 700ms timeout, took {elapsed:?}"
        );
    }

    #[test]
    fn terminate_child_kills_after_grace_timeout() {
        use std::time::Instant;
        #[cfg(windows)]
        let mut cmd = {
            let mut c = Command::new("ping");
            c.args(["-n", "10", "127.0.0.1"]);
            c
        };
        #[cfg(not(windows))]
        let mut cmd = {
            let mut c = Command::new("sh");
            c.args(["-c", "trap '' TERM; sleep 10"]);
            c
        };
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        apply_no_window(&mut cmd);
        let mut child = cmd.spawn().expect("spawn stubborn child");
        let stdin = child.stdin.take();
        let t0 = Instant::now();
        let st = terminate_child(&mut child, stdin).expect("exit status");
        let elapsed = t0.elapsed();
        assert!(!st.success(), "expected killed status, got {st:?}");
        assert!(
            elapsed >= Duration::from_millis(650),
            "expected >=650ms graceful wait before kill, took {elapsed:?}"
        );
    }
}
