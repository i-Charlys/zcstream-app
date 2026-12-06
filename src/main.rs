mod icons;
mod net_udp;
mod profiles;
mod runner;
mod state;
mod theme;
mod views;

use rune::{AppSpec, Cx, El, Tx, Waker};

use crate::state::{
    AppEvent, AppState, AppTab, DeviceCatalog, DeviceEntry, GpuEntry, NetConnectMode, NetRole,
    NetSessionStats, StreamCodec, StreamPreset,
};

fn setup(s: &mut AppState, waker: Waker) {
    s.waker = Some(waker.clone());
    if s.saved_hosts.is_empty() {
        s.saved_hosts = profiles::load_saved_hosts();
    }
    for arg in std::env::args().skip(1) {
        if arg.starts_with("zcstream://") {
            let _ = s.apply_invite_input(&arg);
            break;
        }
    }
    if !s.devices.loaded {
        s.devices_probing = true;
        net_udp::probe_devices(false, s.tx.clone(), Some(waker.clone()));
    }
    if s.lan_hosts.is_empty() && !s.lan_scanning {
        s.lan_scanning = true;
        let ctrl_port = s.effective_net_port().saturating_add(1);
        net_udp::scan_lan_hosts(ctrl_port, s.tx.clone(), Some(waker));
    }
}

fn poll(s: &mut AppState, _t: f64, _tx: &mut Tx) -> bool {
    drain_events(s)
}

fn drain_events(s: &mut AppState) -> bool {
    let mut changed = false;
    while let Ok(ev) = s.rx.try_recv() {
        changed = true;
        match ev {
            AppEvent::NetStats { stats, sample_tick } => {
                if sample_tick {
                    s.record_telemetry_sample(&stats);
                }
                s.net_stats = stats;
            }
            AppEvent::NetLog(line) => {
                if s.net_logs.len() >= 300 {
                    s.net_logs.remove(0);
                }
                s.net_logs.push(line);
            }
            AppEvent::NetStopped { msg, is_error } => {
                s.net_stats.running = false;
                s.net_stopping = false;
                s.net_last_error = is_error;
                s.net_stats.status_msg = msg;
                s.net_session.stop = None;
                s.net_session.finished = None;
            }
            AppEvent::ZpProbeDone { summary, logs } => {
                s.zp_probing = false;
                s.zp_probe_info = Some(summary);
                for line in logs {
                    if s.net_logs.len() >= 300 {
                        s.net_logs.remove(0);
                    }
                    s.net_logs.push(line);
                }
            }
            AppEvent::DevicesListed { catalog, logs } => {
                s.devices_probing = false;
                if catalog.loaded {
                    s.devices = catalog;
                    if !s.devices.displays.is_empty()
                        && s.net_display_idx >= s.devices.displays.len()
                    {
                        s.net_display_idx = 0;
                    }
                    if s.net_audio_out_idx > s.devices.audio_outs.len() {
                        s.net_audio_out_idx = 0;
                    }
                    if s.net_audio_in_idx > s.devices.audio_ins.len() {
                        s.net_audio_in_idx = 0;
                    }
                    if !s.is_codec_supported(s.net_codec) {
                        s.net_codec = StreamCodec::Zcvid;
                    }
                }
                for line in logs {
                    if s.net_logs.len() >= 300 {
                        s.net_logs.remove(0);
                    }
                    s.net_logs.push(line);
                }
            }
            AppEvent::LanScanDone { hosts } => {
                s.lan_scanning = false;
                s.lan_hosts = hosts;
            }
        }
    }
    changed
}

fn seed_demo_devices() -> DeviceCatalog {
    DeviceCatalog {
        loaded: true,
        gpus: vec![GpuEntry {
            id: "0".to_owned(),
            vendor: "NVIDIA".to_owned(),
            name: "NVIDIA TITAN RTX".to_owned(),
            backend: "Vulkan/D3D11".to_owned(),
        }],
        displays: vec![
            DeviceEntry {
                id: "0".to_owned(),
                label: "Écran Principal · 2560×1440 @ 144Hz".to_owned(),
            },
            DeviceEntry {
                id: "1".to_owned(),
                label: "Moniteur Secondaire · 1920×1080 @ 60Hz".to_owned(),
            },
        ],
        audio_outs: vec![DeviceEntry {
            id: "0".to_owned(),
            label: "Haut-parleurs (Realtek / Minifuse)".to_owned(),
        }],
        audio_ins: vec![DeviceEntry {
            id: "0".to_owned(),
            label: "Micro Studio 48 kHz".to_owned(),
        }],
        gamepads: vec![DeviceEntry {
            id: "0".to_owned(),
            label: "Manette Xbox Series (XInput #1)".to_owned(),
        }],
    }
}

fn seed_connect_scene(s: &mut AppState) {
    s.active_tab = AppTab::Connect;
    s.devices = seed_demo_devices();
    s.apply_preset(StreamPreset::Balanced1440p);
    s.lan_hosts = vec![profiles::DiscoveredHost {
        name: "Rig-Salon-RTX".to_owned(),
        ip: "192.168.1.42".to_owned(),
        os_arch: "win-x64".to_owned(),
        codec: "zcvid".to_owned(),
        width: 2560,
        height: 1440,
        fps: 120,
        port: 9900,
    }];
    s.saved_hosts = vec![profiles::SavedHost {
        name: "Workstation ARM64".to_owned(),
        role_sender: false,
        use_zpsync: true,
        host: "192.168.1.88".to_owned(),
        port: 9900,
        zp_secret: "zc-A4F9-7K2M".to_owned(),
        codec: "zcvid".to_owned(),
        width: 1920,
        height: 1080,
        fps: 240,
        bitrate_mbps: 0,
        fec_shards: 1,
        mouse_relative: true,
        fullscreen: true,
        clipboard: true,
        mac_addr: String::new(),
    }];
}

fn seed_telemetry_scene(s: &mut AppState) {
    s.active_tab = AppTab::Telemetry;
    s.devices = seed_demo_devices();
    s.net_role = NetRole::Sender;
    s.net_stats = NetSessionStats {
        running: true,
        fps: 119.8,
        mbps: 42.4,
        enc_us: Some(680.0),
        dec_us: None,
        frames_tx: 14_376,
        frames_rx: 0,
        fec_recovered: 3,
        frames_dropped: 0,
        packets_total: 128_450,
        input_events: 984,
        gamepad_pkts: 412,
        audio_pkts: 5_990,
        status_msg: "Flux RUDP actif · Direct UDP 192.168.1.42:9900".to_owned(),
        zp_path: "DIRECT".to_owned(),
        zp_session: "zc-live-01".to_owned(),
        zp_rtt_ms: Some(2),
        live_rtt_ms: Some(1.4),
        e2e_crypto: "ChaCha20-Poly1305 (X25519 PFS + PSK)".to_owned(),
        peer_attached: true,
        zm_active: true,
        zm_link_eq: 14,
        zm_ug_certs: 14,
        zm_ug_holds: 118,
        zm_lyap_viol: 0,
        zm_fec_cur: 1,
        zm_fec_max: 4,
        zm_arena_live_kb: 2450,
        zm_arena_cap_kb: 8192,
        zm_max_pause_bytes: 16384,
        zm_hw_rc: true,
        zm_hw_ug: 42,
        zm_pace_cb: 28,
        zm_tlp_sent: 5,
        rx_early_nacks: 2,
    };
    for i in 0..24 {
        let wave = ((i as f64) * 0.45).sin();
        s.fps_history.push_back(119.2 + wave * 0.9);
        s.mbps_history
            .push_back(41.5 + wave * 3.8 + (i % 3) as f64 * 0.4);
        s.latency_history.push_back(665.0 + wave * 38.0);
    }
    s.net_logs = vec![
        "[SENDER] Initialisation DXGI Desktop Duplication + GPU NVIDIA TITAN RTX".to_owned(),
        "[ok] Codec Zcvid GPU calibré (2560x1440 @ 120 Hz, FEC k=1)".to_owned(),
        "[ZPSYNC] Socket UDP Winsock RIO démarré sur 0.0.0.0:9900 (RTT 2 ms)".to_owned(),
        "[PERIPH] Clavier/souris + XInput #1 + Audio 48 kHz + Clipboard ZCCB actifs".to_owned(),
        "[ZCMATH] link_eq=14 ug_cert=14 ug_hold=118 lyap_viol=0 fec=1/4 arena=2450/8192KB max_pause=16384B hw_rc=on hw_ug=42 pace_cb=28 tlp=5".to_owned(),
        "[warn] Micro-rafale LAN compensée par FEC Reed-Solomon (3 paquets récupérés, 0 perte)".to_owned(),
        "[ok] Latence moyenne pipeline encodage : 680 us · Zéro frame perdue".to_owned(),
    ];
}

fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let k = theme::studio_kit(s.dark);
    rune_kit::root(views::app_view(s, cx, &k), Vec::new())
}

fn main() {
    rune::App::new(AppSpec::<AppState> {
        setup: Some(setup),
        poll: Some(poll),
        min_size: Some((420.0, 400.0)),
        fonts: rune_theme_opencode::FONTS,
        families: rune_theme_opencode::FAMILIES,
        scenes: &[
            ("connect", seed_connect_scene),
            ("connect_light", |s| {
                seed_connect_scene(s);
                s.dark = false;
            }),
            ("video", |s| {
                s.active_tab = AppTab::Video;
                s.devices = seed_demo_devices();
                s.net_codec = StreamCodec::Zcvid;
                s.net_fps = 120;
            }),
            ("peripherals", |s| {
                s.active_tab = AppTab::Peripherals;
                s.devices = seed_demo_devices();
            }),
            ("telemetry", seed_telemetry_scene),
            ("receiver", |s| {
                seed_connect_scene(s);
                s.net_role = NetRole::Receiver;
                s.net_connect_mode = NetConnectMode::ZpSync;
            }),
        ],
        ..AppSpec::new(
            "zcstream — Streaming Vidéo RUDP",
            (1200.0, 820.0),
            AppState::default,
            view,
        )
    })
    .titlebar(rune::Titlebar::new(38.0))
    .tab_visits_controls(true)
    .on_close(|s: &mut AppState, _| s.shutdown_session())
    .on_quit(|s: &mut AppState, _| s.shutdown_session())
    .run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn streaming_view_renders_cleanly() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut s = AppState::default();
        assert_eq!(s.net_codec, crate::state::StreamCodec::Zcvid);

        // Video tab controls
        s.active_tab = AppTab::Video;
        let mut rt = Runtime::new(s, view, (1200.0, 820.0), env);
        rt.frame(0.0);
        assert!(rt.find("header").is_some());
        assert!(rt.find("sidebar_rail").is_some());
        assert!(rt.find("net_codec_seg").is_some());
        assert!(rt.find("net_hz_480").is_some());
        assert!(rt.find("net_fps_input").is_some());
        assert!(rt.find("net_bitrate_auto").is_some());
        assert!(rt.find("net_bitrate_seg").is_some());
        assert!(rt.find("net_bitrate_input").is_some());

        // Auto bandwidth scales with resolution & fps; min_mbps gates high Hz when Mbps is low.
        assert!(AppState::min_mbps_for_mode(1920, 1080, 480) > 25);
        assert!(AppState::min_mbps_for_mode(1920, 1080, 120) <= 15);
        assert!(AppState::min_mbps_for_mode(3840, 2160, 60) > 15);
        assert!(AppState::auto_bitrate_mbps(1920, 1080, 480) >= 65);
        assert!(AppState::auto_bitrate_mbps(3840, 2160, 60) >= 40);

        // Connect tab with ZpSync + Pyrowave
        let net_state = AppState {
            active_tab: AppTab::Connect,
            net_connect_mode: crate::state::NetConnectMode::ZpSync,
            net_role: crate::state::NetRole::Receiver,
            net_codec: crate::state::StreamCodec::Pyrowave,
            ..AppState::default()
        };
        assert_eq!(crate::state::StreamCodec::Pyrowave.as_arg(), "pyrowave");
        let mut rt_net = Runtime::new(net_state, view, (1200.0, 820.0), env);
        rt_net.frame(0.0);
        assert!(rt_net.find("connect_hero").is_some());
        assert!(rt_net.find("btn_zp_probe").is_some());
        assert!(rt_net.find("zp_secret_input").is_some());
        assert!(rt_net.find("btn_net_start").is_some());

        // Video tab bitrate verification with Nvenc
        let net_sender = AppState {
            active_tab: AppTab::Video,
            net_role: crate::state::NetRole::Sender,
            net_codec: crate::state::StreamCodec::Nvenc,
            net_bitrate_edit: rune::TextEdit::new("15"),
            ..AppState::default()
        };
        assert_eq!(
            net_sender.net_codec.is_supported_on_platform(),
            crate::state::host_supports_nvenc()
        );
        let mut rt_sender = Runtime::new(net_sender, view, (1200.0, 820.0), env);
        rt_sender.frame(0.0);
        assert!(rt_sender.find("net_bitrate_auto").is_some());
        assert!(rt_sender.find("net_bitrate_input").is_some());

        // Platform agnosticism checks (OS/arch detection + universal Zcvid defaults)
        assert!(!crate::state::host_platform_badge().is_empty());
        assert!(crate::state::StreamCodec::Zcvid.is_supported_on_platform());
        assert_eq!(
            crate::state::StreamCodec::Pyrowave.is_supported_on_platform(),
            crate::state::host_supports_pyrowave()
        );
        assert_eq!(
            crate::state::bin_name("zcrudp_stream"),
            format!("zcrudp_stream{}", std::env::consts::EXE_SUFFIX)
        );
    }

    #[test]
    fn responsive_view_renders_across_unorthodox_viewports() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let viewports = [
            (420.0, 900.0),   // vertical phone / narrow portrait pane
            (640.0, 480.0),   // small 4:3 window
            (1800.0, 380.0),  // ultra-short ultra-wide ribbon
            (3440.0, 1440.0), // 21:9 ultrawide monitor
            (1200.0, 820.0),  // standard desktop
        ];
        for (w, h) in viewports {
            // 1. Connect tab (ZPSync Receiver)
            let zp_rx = AppState {
                active_tab: AppTab::Connect,
                net_role: crate::state::NetRole::Receiver,
                net_connect_mode: crate::state::NetConnectMode::ZpSync,
                ..AppState::default()
            };
            let mut rt_connect = Runtime::new(zp_rx, view, (w, h), env);
            rt_connect.frame(0.0);
            assert!(rt_connect.find("header").is_some());
            assert!(rt_connect.find("sidebar_rail").is_some());
            assert!(rt_connect.find("nav_connect").is_some());
            assert!(rt_connect.find("nav_video").is_some());
            assert!(rt_connect.find("nav_peripherals").is_some());
            assert!(rt_connect.find("nav_telemetry").is_some());
            assert!(rt_connect.find("connect_hero").is_some());
            assert!(rt_connect.find("net_quick_panel").is_some());
            assert!(rt_connect.find("btn_zp_probe").is_some());
            assert!(rt_connect.find("btn_zp_gen").is_some());
            assert!(rt_connect.find("btn_net_start").is_some());

            // 2. Video tab
            let mut rt_video = Runtime::new(
                AppState {
                    active_tab: AppTab::Video,
                    ..AppState::default()
                },
                view,
                (w, h),
                env,
            );
            rt_video.frame(0.0);
            assert!(rt_video.find("net_codec_seg").is_some());
            assert!(rt_video.find("net_hz_480").is_some());
            assert!(rt_video.find("net_bitrate_auto").is_some());

            // 3. Peripherals tab (Receiver exposes fullscreen + mouse relative mode)
            let mut rt_periph = Runtime::new(
                AppState {
                    active_tab: AppTab::Peripherals,
                    net_role: crate::state::NetRole::Receiver,
                    ..AppState::default()
                },
                view,
                (w, h),
                env,
            );
            rt_periph.frame(0.0);
            assert!(rt_periph.find("net_periph_panel").is_some());
            assert!(rt_periph.find("net_mouse_mode_seg").is_some());
            assert!(rt_periph.find("net_sw_fullscreen").is_some());

            // 4. Telemetry tab
            let mut s_tel = AppState::default();
            seed_telemetry_scene(&mut s_tel);
            let mut rt_tel = Runtime::new(s_tel, view, (w, h), env);
            rt_tel.frame(0.0);
            assert!(rt_tel.find("net_telemetry").is_some());
            assert!(rt_tel.find("net_kpi_fps").is_some());
            assert!(rt_tel.find("net_kpi_mbps").is_some());
            assert!(rt_tel.find("net_kpi_latency").is_some());
            assert!(rt_tel.find("net_kpi_health").is_some());
            assert!(rt_tel.find("net_kpi_periph").is_some());
            assert!(rt_tel.find("net_logs_panel").is_some());
        }
    }

    #[test]
    fn parse_device_list_parses_all_device_types() {
        let sample = "\
GPU|0|NVIDIA|NVIDIA TITAN RTX|Vulkan/D3D11\n\
GPU|1|AMD|AMD Radeon RX 7900 XTX|Vulkan\n\
DISPLAY|0|\\\\.\\DISPLAY1 (Principal)|1920x1080|0,0\n\
DISPLAY|1|\\\\.\\DISPLAY2|1440x2560|-1440,0\n\
AUDIO_OUT|0|Speakers (Minifuse 1)\n\
AUDIO_IN|0|Input 1 (Minifuse 1)\n\
GAMEPAD|0|XInput Controller #1\n";
        let cat = net_udp::parse_device_list(sample);
        assert!(cat.loaded);
        assert_eq!(cat.gpus.len(), 2);
        assert_eq!(cat.gpus[0].vendor, "NVIDIA");
        assert_eq!(cat.gpus[0].name, "NVIDIA TITAN RTX");
        assert_eq!(cat.gpus[1].vendor, "AMD");
        assert_eq!(cat.displays.len(), 2);
        assert_eq!(cat.displays[0].id, "0");
        assert!(cat.displays[1].label.contains("1440x2560"));
        assert_eq!(cat.audio_outs.len(), 1);
        assert_eq!(cat.audio_ins.len(), 1);
        assert_eq!(cat.gamepads.len(), 1);
        assert_eq!(cat.gamepads[0].label, "XInput Controller #1");
    }

    #[test]
    fn stream_args_include_peripheral_flags() {
        let periph = net_udp::PeriphLaunchOpts {
            display_idx: 1,
            input: true,
            mouse_relative: true,
            gamepad: true,
            audio: true,
            mic: true,
            clipboard: true,
            fullscreen: true,
            hud: true,
            zcmath_link_ctrl: true,
            zcmath_rc: false,
            audio_out: "2".to_owned(),
            audio_in: "1".to_owned(),
            ..Default::default()
        };
        let tx_args = net_udp::build_stream_args(
            crate::state::NetRole::Sender,
            crate::state::NetConnectMode::DirectUdp,
            crate::state::StreamCodec::Zcvid,
            1920,
            1080,
            "192.168.1.50",
            9900,
            None,
            120,
            0,
            1,
            false,
            &periph,
        );
        assert!(tx_args.windows(2).any(|w| w == ["--display", "1"]));
        assert!(tx_args.contains(&"--input".to_owned()));
        assert!(tx_args.contains(&"--gamepad".to_owned()));
        assert!(tx_args.contains(&"--audio".to_owned()));
        assert!(tx_args.contains(&"--mic".to_owned()));
        assert!(tx_args.contains(&"--clipboard".to_owned()));
        assert!(!tx_args.contains(&"--fullscreen".to_owned()));
        assert!(tx_args.windows(2).any(|w| w == ["--audio-out", "2"]));

        let rx_args = net_udp::build_stream_args(
            crate::state::NetRole::Receiver,
            crate::state::NetConnectMode::DirectUdp,
            crate::state::StreamCodec::Zcvid,
            1920,
            1080,
            "127.0.0.1",
            9900,
            None,
            120,
            0,
            1,
            false,
            &periph,
        );
        assert!(rx_args.windows(2).any(|w| w == ["--mouse-mode", "rel"]));
        assert!(rx_args.windows(2).any(|w| w == ["--audio-in", "1"]));
        assert!(rx_args.contains(&"--fullscreen".to_owned()));
        assert!(rx_args.contains(&"--clipboard".to_owned()));
    }

    #[test]
    fn presets_saved_hosts_lan_beacon_and_invite_codes_work() {
        let mut s = AppState::default();
        s.apply_preset(crate::state::StreamPreset::FpsCompetitive);
        assert_eq!(s.effective_net_dims(), (1920, 1080));
        assert_eq!(s.effective_net_fps(), 240);
        assert!(s.net_mouse_relative);

        s.apply_preset(crate::state::StreamPreset::WanLowBw);
        assert_eq!(s.effective_net_dims(), (1280, 720));
        assert_eq!(s.effective_net_fps(), 60);
        assert_eq!(s.net_fec_shards, 2);
        assert_eq!(s.net_connect_mode, crate::state::NetConnectMode::ZpSync);

        // Hardware-aware NVENC check: non-NVIDIA Windows host disables NVENC once probed
        s.devices = crate::state::DeviceCatalog {
            loaded: true,
            gpus: vec![crate::state::GpuEntry {
                id: "0".to_owned(),
                vendor: "AMD".to_owned(),
                name: "Radeon RX 7900 XTX".to_owned(),
                backend: "Vulkan".to_owned(),
            }],
            ..Default::default()
        };
        assert!(!s.has_nvidia_gpu());
        assert!(!s.is_codec_supported(crate::state::StreamCodec::Nvenc));
        assert!(s.is_codec_supported(crate::state::StreamCodec::Zcvid));
        assert_eq!(s.primary_gpu_label(), "AMD Radeon RX 7900 XTX");

        // SavedHost TSV serialization roundtrip
        let host = profiles::SavedHost {
            name: "Salon TV".to_owned(),
            role_sender: false,
            use_zpsync: false,
            host: "192.168.1.42".to_owned(),
            port: 9900,
            zp_secret: "zc-TEST-9999".to_owned(),
            codec: "zcvid".to_owned(),
            width: 2560,
            height: 1440,
            fps: 120,
            bitrate_mbps: 50,
            fec_shards: 1,
            mouse_relative: false,
            fullscreen: true,
            clipboard: true,
            mac_addr: String::new(),
        };
        let tsv = profiles::serialize_hosts(std::slice::from_ref(&host));
        let back = profiles::deserialize_hosts(&tsv);
        assert_eq!(back, vec![host]);

        // LAN beacon parser & apply_discovered_host
        let disc = profiles::parse_beacon_response(
            "192.168.1.77",
            "ZCHOST|Rig-Linux|linux-x64|zcvid|2560|1440|144|9900",
        )
        .expect("beacon should parse");
        assert_eq!(disc.name, "Rig-Linux");
        assert_eq!(disc.os_arch, "linux-x64");
        assert_eq!(disc.width, 2560);
        assert_eq!(disc.fps, 144);
        s.apply_discovered_host(&disc);
        assert_eq!(s.net_role, crate::state::NetRole::Receiver);
        assert_eq!(s.net_host_edit.text, "192.168.1.77");
        assert_eq!(s.effective_net_dims(), (2560, 1440));
        assert_eq!(s.effective_net_fps(), 144);

        // ZPSync Invite code format: zc-XXXX-XXXX
        let code = profiles::generate_invite_code();
        assert!(code.starts_with("zc-"));
        assert_eq!(code.len(), 12);
        assert_eq!(code.as_bytes()[7], b'-');
    }

    #[test]
    fn binary_and_repo_discovery_is_portable() {
        let base =
            std::env::temp_dir().join(format!("zcstream_app_disc_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let exe_dir = base.join("portable");
        let root = base.join("ws");
        let msvc_rel = root.join("zcstream").join("build").join("Release");
        let deps_zcvid = root
            .join("zcstream")
            .join("build")
            .join("_deps")
            .join("zcvid-src");
        let env_dir = base.join("override");

        std::fs::create_dir_all(&exe_dir).unwrap();
        std::fs::create_dir_all(&msvc_rel).unwrap();
        std::fs::create_dir_all(&deps_zcvid).unwrap();
        std::fs::create_dir_all(&env_dir).unwrap();

        let stream_name = crate::state::bin_name("zcrudp_stream");
        let msvc_bin = msvc_rel.join(&stream_name);
        std::fs::write(&msvc_bin, b"stub").unwrap();

        // 1. Multi-config MSVC Release/ subdir is discovered automatically
        assert_eq!(
            crate::state::find_binary_in("zcrudp_stream", None, Some(&exe_dir), &root, None),
            Some(msvc_bin.clone())
        );

        // 2. Portable bundle next to executable takes priority over workspace build dir
        let portable_bin = exe_dir.join(&stream_name);
        std::fs::write(&portable_bin, b"stub").unwrap();
        assert_eq!(
            crate::state::find_binary_in("zcrudp_stream", None, Some(&exe_dir), &root, None),
            Some(portable_bin.clone())
        );

        // 3. Explicit ZCSTREAM_BIN_DIR overrides everything
        let override_bin = env_dir.join(&stream_name);
        std::fs::write(&override_bin, b"stub").unwrap();
        assert_eq!(
            crate::state::find_binary_in(
                "zcrudp_stream",
                Some(&env_dir),
                Some(&exe_dir),
                &root,
                None
            ),
            Some(override_bin)
        );

        // 4. Missing binary returns None cleanly
        assert_eq!(
            crate::state::find_binary_in("nonexistent_tool_xyz", None, Some(&exe_dir), &root, None),
            None
        );

        // 5. Repo discovery falls back to CMake auto-fetched _deps/<name>-src
        assert_eq!(
            crate::state::find_repo_dir_in("zcvid", &root, Some(&exe_dir)),
            deps_zcvid
        );

        // 6. GitHub ZIP download (<repo>-main) takes priority over _deps
        let zip_zcvid = root.join("zcvid-main");
        std::fs::create_dir_all(&zip_zcvid).unwrap();
        assert_eq!(
            crate::state::find_repo_dir_in("zcvid", &root, Some(&exe_dir)),
            zip_zcvid
        );

        // 7. Direct sibling repo in workspace root takes priority over <repo>-main and _deps
        let sibling_zcvid = root.join("zcvid");
        std::fs::create_dir_all(&sibling_zcvid).unwrap();
        assert_eq!(
            crate::state::find_repo_dir_in("zcvid", &root, Some(&exe_dir)),
            sibling_zcvid
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn direct_udp_role_inputs_and_zpsync_validation_behave_cleanly() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };

        // Sender Direct UDP exposes listen/destination host + port + standby button
        let tx_state = AppState {
            active_tab: AppTab::Connect,
            net_role: NetRole::Sender,
            net_connect_mode: NetConnectMode::DirectUdp,
            ..AppState::default()
        };
        let mut rt_tx = Runtime::new(tx_state, view, (1200.0, 820.0), env);
        rt_tx.frame(0.0);
        assert!(rt_tx.find("net_host_input").is_some());
        assert!(rt_tx.find("net_port_input").is_some());
        assert!(rt_tx.find("btn_host_auto").is_some());

        // Receiver Direct UDP exposes target host (for active host attach) + port
        let rx_state = AppState {
            active_tab: AppTab::Connect,
            net_role: NetRole::Receiver,
            net_connect_mode: NetConnectMode::DirectUdp,
            ..AppState::default()
        };
        let mut rt_rx = Runtime::new(rx_state, view, (1200.0, 820.0), env);
        rt_rx.frame(0.0);
        assert!(rt_rx.find("net_host_input").is_some());
        assert!(rt_rx.find("net_port_input").is_some());

        // Empty ZPSync secret fails fast with actionable error rather than spawning
        let mut s = AppState {
            net_connect_mode: NetConnectMode::ZpSync,
            zp_secret_edit: rune::TextEdit::new("   "),
            ..AppState::default()
        };
        s.start_or_stop_session();
        assert!(!s.net_stats.running);
        assert!(s.net_last_error);
        assert!(s.net_stats.status_msg.contains("ZPSync"));

        // Effective host/port defaults: Sender -> "auto" standby, Receiver -> "127.0.0.1"
        let s_sender_empty = AppState {
            net_role: NetRole::Sender,
            net_host_edit: rune::TextEdit::new(""),
            net_port_edit: rune::TextEdit::new("0"),
            ..AppState::default()
        };
        assert_eq!(s_sender_empty.effective_net_host(), "auto");
        assert_eq!(s_sender_empty.effective_net_port(), 9900);

        let s_recv_empty = AppState {
            net_role: NetRole::Receiver,
            net_host_edit: rune::TextEdit::new("auto"),
            ..AppState::default()
        };
        assert_eq!(s_recv_empty.effective_net_host(), "127.0.0.1");

        // Invite link roundtrip & URI import
        let uri = crate::profiles::format_invite_link("zc-7F9A-K2P4", "zcvid", 2560, 1440, 120);
        let parsed = crate::profiles::parse_invite_input(&uri).unwrap();
        assert_eq!(parsed.secret, "zc-7F9A-K2P4");
        assert_eq!(parsed.width, Some(2560));
        assert_eq!(parsed.height, Some(1440));
        assert_eq!(parsed.fps, Some(120));
        let mut inv_state = AppState::default();
        assert!(inv_state.apply_invite_input(&uri));
        assert_eq!(inv_state.net_connect_mode, NetConnectMode::ZpSync);
        assert_eq!(inv_state.zp_secret_edit.text, "zc-7F9A-K2P4");
        assert_eq!(inv_state.effective_net_dims(), (2560, 1440));
        assert_eq!(inv_state.effective_net_fps(), 120);
    }

    #[test]
    fn telemetry_poll_deduplicates_non_rate_events() {
        let mut s = AppState::default();
        let stats1 = NetSessionStats {
            running: true,
            fps: 120.0,
            mbps: 42.0,
            enc_us: Some(650.0),
            ..Default::default()
        };
        let _ = s.tx.send(AppEvent::NetStats {
            stats: stats1.clone(),
            sample_tick: true,
        });
        let _ = s.tx.send(AppEvent::NetStats {
            stats: stats1.clone(),
            sample_tick: false,
        });
        let _ = s.tx.send(AppEvent::NetStats {
            stats: stats1,
            sample_tick: false,
        });
        assert!(drain_events(&mut s));
        assert_eq!(s.fps_history.len(), 1);
        assert_eq!(s.mbps_history.len(), 1);
        assert_eq!(s.latency_history.len(), 1);

        let _ = s.tx.send(AppEvent::NetStopped {
            msg: "zcrudp_stream arrêté (code 1) : bind failed".to_owned(),
            is_error: true,
        });
        assert!(drain_events(&mut s));
        assert!(!s.net_stats.running);
        assert!(s.net_last_error);
        assert!(s.net_stats.status_msg.contains("bind failed"));
    }

    #[test]
    fn saved_host_clears_zp_overrides_and_health_and_invite() {
        let mut s = AppState {
            zp_peer_ip_edit: rune::TextEdit::new("198.51.100.10"),
            zp_peer_port_edit: rune::TextEdit::new("51820"),
            zp_local_port_edit: rune::TextEdit::new("51821"),
            ..AppState::default()
        };
        let fav = crate::profiles::SavedHost {
            name: "Home".to_owned(),
            role_sender: false,
            use_zpsync: true,
            host: String::new(),
            port: 9900,
            zp_secret: "my-secret".to_owned(),
            codec: "zcvid".to_owned(),
            width: 1920,
            height: 1080,
            fps: 120,
            bitrate_mbps: 0,
            fec_shards: 2,
            mouse_relative: false,
            fullscreen: false,
            clipboard: true,
            mac_addr: String::new(),
        };
        s.apply_saved_host(&fav);
        assert_eq!(s.zp_secret_edit.text, "my-secret");
        assert!(s.zp_peer_ip_edit.text.is_empty());
        assert!(s.zp_peer_port_edit.text.is_empty());
        assert!(s.zp_local_port_edit.text.is_empty());

        let live_ok = NetSessionStats {
            running: true,
            live_rtt_ms: Some(12.0),
            zp_rtt_ms: Some(1500),
            ..Default::default()
        };
        assert_eq!(live_ok.connection_health(), ("Excellent", true));

        let sentinel_rtt = NetSessionStats {
            running: true,
            live_rtt_ms: None,
            zp_rtt_ms: Some(15_000),
            ..Default::default()
        };
        assert_eq!(sentinel_rtt.connection_health(), ("Excellent", true));

        let c1 = crate::profiles::generate_invite_code();
        let c2 = crate::profiles::generate_invite_code();
        assert_eq!(c1.len(), 12);
        assert!(c1.starts_with("zc-"));
        assert_ne!(c1, c2);
    }

    #[test]
    fn hosts_v1_v2_wol_mdns_and_new_cli_args_work() {
        // v1 (15 columns) -> empty mac_addr; v2 (16 columns) -> preserves mac_addr
        let v1_tsv = "Legacy\t0\t0\t192.168.1.10\t9900\t\tzcvid\t1920\t1080\t120\t50\t1\t0\t0\t1\n";
        let v1_parsed = profiles::deserialize_hosts(v1_tsv);
        assert_eq!(v1_parsed.len(), 1);
        assert_eq!(v1_parsed[0].mac_addr, "");

        let mut v2 = v1_parsed[0].clone();
        v2.mac_addr = "AA:BB:CC:DD:EE:FF".to_owned();
        let v2_tsv = profiles::serialize_hosts(std::slice::from_ref(&v2));
        let v2_parsed = profiles::deserialize_hosts(&v2_tsv);
        assert_eq!(v2_parsed, vec![v2]);

        let mac = profiles::parse_mac_addr("aa-bb-cc-dd-ee-ff").expect("mac parses");
        assert_eq!(mac, [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]);
        assert!(profiles::parse_mac_addr("bad-mac").is_none());
        let wol = profiles::build_wol_packet(mac);
        assert_eq!(wol.len(), 102);
        assert_eq!(&wol[0..6], &[0xFF; 6]);
        assert_eq!(&wol[6..12], &mac);
        assert_eq!(&wol[96..102], &mac);

        let mq = profiles::build_mdns_query();
        assert!(mq.len() > 16);
        // Crafted PTR+SRV+A mDNS response matching zc_mdns_build_response
        let mut resp = vec![
            0x00, 0x00, 0x84, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00,
        ];
        resp.extend_from_slice(&[5, b'm', b'y', b'p', b'c', b'1', 0, 0, 33, 0, 1, 0, 0, 0, 60, 0, 7, 0, 0, 0, 0, 0x26, 0xAC, 0]);
        resp.extend_from_slice(&[5, b'm', b'y', b'p', b'c', b'1', 0, 0, 16, 0, 1, 0, 0, 0, 60, 0, 20, 19]);
        resp.extend_from_slice(b"codec=hevc;fps=144;");
        resp.extend_from_slice(&[5, b'm', b'y', b'p', b'c', b'1', 0, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 10, 0, 0, 42]);
        let dh = profiles::parse_mdns_response(&resp, "127.0.0.1").expect("mdns response parses");
        assert_eq!(dh.name, "mypc1");
        assert_eq!(dh.ip, "10.0.0.42");
        assert_eq!(dh.port, 0x26AC);
        assert_eq!(dh.codec, "hevc");
        assert_eq!(dh.fps, 144);

        let opts = net_udp::PeriphLaunchOpts {
            psk: "4242".to_owned(),
            pacing: "ultra-low".to_owned(),
            scale_mode: "integer".to_owned(),
            vsync_mode: "adaptive".to_owned(),
            full_range: true,
            match_display: true,
            virtual_display: true,
            hw_cursor: true,
            mute_host: true,
            aec: true,
            immersive: true,
            unicode_ime: false,
            mouse_sens: 1.5,
            natural_scroll: true,
            swap_meta_ctrl: true,
            max_clients: 4,
            guest_input: false,
            host2: "10.0.0.2".to_owned(),
            port2: 9902,
            ..Default::default()
        };
        let rx_args = net_udp::build_stream_args(
            crate::state::NetRole::Receiver,
            crate::state::NetConnectMode::DirectUdp,
            crate::state::StreamCodec::Hevc,
            2560,
            1440,
            "192.168.1.99",
            9900,
            None,
            120,
            0,
            1,
            true,
            &opts,
        );
        assert!(rx_args.windows(2).any(|w| w == ["--codec", "hevc"]));
        assert!(rx_args.windows(2).any(|w| w == ["--pin", "4242"]));
        assert!(rx_args.windows(2).any(|w| w == ["--pacing", "ultra-low"]));
        assert!(rx_args.windows(2).any(|w| w == ["--scale", "integer"]));
        assert!(rx_args.windows(2).any(|w| w == ["--vsync", "adaptive"]));
        assert!(rx_args.windows(2).any(|w| w == ["--color-range", "full"]));
        assert!(rx_args.contains(&"--immersive".to_owned()));
        assert!(rx_args.contains(&"--no-unicode".to_owned()));
        assert!(rx_args.windows(2).any(|w| w == ["--mouse-sens", "1.50"]));
        assert!(rx_args.contains(&"--natural-scroll".to_owned()));
        assert!(rx_args.contains(&"--swap-meta-ctrl".to_owned()));
        assert!(rx_args.contains(&"--hw-cursor".to_owned()));
        assert!(rx_args.contains(&"--aec".to_owned()));
        assert!(rx_args.windows(2).any(|w| w == ["--port2", "9902"]));

        let tx_args = net_udp::build_stream_args(
            crate::state::NetRole::Sender,
            crate::state::NetConnectMode::DirectUdp,
            crate::state::StreamCodec::H264,
            1920,
            1080,
            "auto",
            9900,
            None,
            120,
            25,
            1,
            true,
            &opts,
        );
        assert!(tx_args.windows(2).any(|w| w == ["--codec", "h264"]));
        assert!(tx_args.contains(&"--match-display".to_owned()));
        assert!(tx_args.contains(&"--virtual-display".to_owned()));
        assert!(tx_args.contains(&"--mute-host".to_owned()));
        assert!(tx_args.windows(2).any(|w| w == ["--max-clients", "4"]));
        assert!(tx_args.windows(2).any(|w| w == ["--guest-input", "view-only"]));
        assert!(tx_args.windows(2).any(|w| w == ["--host2", "10.0.0.2"]));
    }
}
