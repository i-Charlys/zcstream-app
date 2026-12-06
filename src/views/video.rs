use rune::{Color, El, TextEdit, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, Kit, Progress, SegmentedControl, State, Switch, TextInput,
};

use crate::state::{
    AppState, NetConnectMode, NetRole, PacingMode, RESOLUTIONS, ScaleMode, StreamCodec,
    VsyncMode, host_supports_rio,
};
use crate::theme::{UiTheme, grouped_section, mono_tnum, row_title, setting_row};

pub fn view(s: &AppState, k: &Kit, t: &UiTheme) -> El {
    let running = s.net_stats.running;
    let (net_w, net_h) = s.effective_net_dims();
    let net_cur_fps = s.effective_net_fps();
    let net_is_auto_bw = s.is_net_bitrate_auto();
    let net_cur_mbps = s.effective_net_bitrate_mbps();
    let net_auto_mbps = AppState::auto_bitrate_mbps(net_w, net_h, net_cur_fps);
    let net_min_cur_mbps = AppState::min_mbps_for_mode(net_w, net_h, net_cur_fps);
    let effective_mbps = if net_is_auto_bw {
        net_auto_mbps
    } else {
        net_cur_mbps
    };
    let net_bw_limited = s.net_role == NetRole::Sender && !net_is_auto_bw;
    let net_fps_under_bw = net_bw_limited && net_cur_mbps < net_min_cur_mbps;

    // 1. ENCODER SELECTION (single grouped hairline list)
    let zcvid_title = if cfg!(target_os = "windows") {
        "Zcvid Unified"
    } else {
        "Zcvid Portable"
    };
    let codec_section = col()
        .key("net_codec_seg")
        .w_full()
        .min_w(0.0)
        .child(grouped_section(
            k,
            t,
            "video_codec_group",
            Some("Encodeur vidéo"),
            None,
            vec![
                codec_row(
                    s,
                    k,
                    t,
                    StreamCodec::Zcvid,
                    zcvid_title,
                    "Transform + CABAC v4 bit-exact · agnostique GPU/CPU (NVIDIA, AMD, Intel, ARM)",
                ),
                codec_row(
                    s,
                    k,
                    t,
                    StreamCodec::Nvenc,
                    "NVENC H.264",
                    "Encodeur matériel zéro-copie VRAM via nvEncodeAPI64 (Windows x64 NVIDIA)",
                ),
                codec_row(
                    s,
                    k,
                    t,
                    StreamCodec::H264,
                    "H.264 Universel (NVENC / AMD / Intel)",
                    "NVENC direct sur NVIDIA ou Media Foundation matériel/universel sur AMD & Intel",
                ),
                codec_row(
                    s,
                    k,
                    t,
                    StreamCodec::Hevc,
                    "HEVC / H.265 Matériel",
                    "Compression ~35% plus efficace via NVENC HEVC / Media Foundation (Windows)",
                ),
                codec_row(
                    s,
                    k,
                    t,
                    StreamCodec::Pyrowave,
                    "Pyrowave Wavelets",
                    "Ondelettes faible latence interop D3D11/Vulkan Compute (Windows x64)",
                ),
            ],
        ));

    // 2. RESOLUTION & FRAME RATE
    let mut hz_controls = row().w_full().min_w(0.0).shrink().flex_wrap().center_y().gap(6.0);
    for (hz, key) in [
        (24_u32, "net_hz_24"),
        (60_u32, "net_hz_60"),
        (120_u32, "net_hz_120"),
        (240_u32, "net_hz_240"),
        (480_u32, "net_hz_480"),
    ] {
        let enough_bw =
            !net_bw_limited || net_cur_mbps >= AppState::min_mbps_for_mode(net_w, net_h, hz);
        let selected = net_cur_fps == hz && enough_bw;
        hz_controls = hz_controls.child(
            Button::new(format!("{hz} Hz"))
                .variant(if selected {
                    ButtonVariant::Submit
                } else {
                    ButtonVariant::Outline
                })
                .control_size(ControlSize::Small)
                .disabled(running || !enough_bw)
                .on_press(move |s: &mut AppState| {
                    if !s.net_stats.running {
                        s.active_preset = None;
                        s.net_fps = hz;
                        s.net_fps_edit = TextEdit::new(hz.to_string());
                    }
                })
                .build(k)
                .key(key),
        );
    }
    hz_controls = hz_controls.child(
        row()
            .center_y()
            .gap(4.0)
            .child(
                TextInput::new(&s.net_fps_edit)
                    .placeholder("120")
                    .width(Some(60.0))
                    .disabled(running)
                    .on_edit(|s: &mut AppState| &mut s.net_fps_edit)
                    .build(k)
                    .key("net_fps_input"),
            )
            .child(text("Hz").font(k.ty.small).color(t.text_muted)),
    );

    let active_res_idx = RESOLUTIONS
        .iter()
        .position(|r| r.width == net_w && r.height == net_h);
    let mut res_pills = row().key("net_res_seg").min_w(0.0).shrink().flex_wrap().center_y().gap(4.0);
    for (i, label) in ["720p", "1080p", "1440p", "4K"].iter().enumerate() {
        let selected = active_res_idx == Some(i);
        res_pills = res_pills.child(
            Button::new(*label)
                .variant(if selected {
                    ButtonVariant::Submit
                } else {
                    ButtonVariant::Outline
                })
                .control_size(ControlSize::Small)
                .disabled(running)
                .on_press(move |s: &mut AppState| {
                    if !s.net_stats.running && i < RESOLUTIONS.len() {
                        s.active_preset = None;
                        s.net_res_idx = Some(i);
                        s.net_width_edit = TextEdit::new(RESOLUTIONS[i].width.to_string());
                        s.net_height_edit = TextEdit::new(RESOLUTIONS[i].height.to_string());
                    }
                })
                .build(k),
        );
    }

    let res_section = grouped_section(
        k,
        t,
        "video_res_group",
        Some("Définition & Cadence"),
        Some(
            text(format!("{net_w}×{net_h} @ {net_cur_fps} Hz"))
                .font(mono_tnum(k))
                .color(t.text_secondary),
        ),
        vec![
            setting_row(
                k,
                t,
                "Définition",
                Some("Dimensions de capture et de décodage"),
                row()
                    .min_w(0.0)
                    .shrink()
                    .flex_wrap()
                    .center_y()
                    .gap(8.0)
                    .child(res_pills)
                    .child(
                        row()
                            .center_y()
                            .gap(4.0)
                            .child(
                                TextInput::new(&s.net_width_edit)
                                    .placeholder("1920")
                                    .width(Some(66.0))
                                    .disabled(running)
                                    .on_edit(|s: &mut AppState| &mut s.net_width_edit)
                                    .build(k)
                                    .key("net_w_input"),
                            )
                            .child(text("×").font(k.ty.small).color(t.text_muted))
                            .child(
                                TextInput::new(&s.net_height_edit)
                                    .placeholder("1080")
                                    .width(Some(66.0))
                                    .disabled(running)
                                    .on_edit(|s: &mut AppState| &mut s.net_height_edit)
                                    .build(k)
                                    .key("net_h_input"),
                            ),
                    ),
            ),
            setting_row(
                k,
                t,
                "Cadence cible",
                Some("Fréquence d'images maximale du flux"),
                hz_controls,
            ),
        ],
    );

    // 3. BITRATE, FEC & TRANSPORT
    let headroom_ratio =
        (effective_mbps as f32 / (net_min_cur_mbps.max(1) as f32 * 2.5)).clamp(0.05, 1.0);
    let mut bitrate_pills = row().key("net_bitrate_seg").min_w(0.0).shrink().flex_wrap().center_y().gap(4.0);
    for mbps in [15_u32, 25, 50, 100, 200] {
        let selected = !net_is_auto_bw && net_cur_mbps == mbps;
        bitrate_pills = bitrate_pills.child(
            Button::new(mbps.to_string())
                .variant(if selected {
                    ButtonVariant::Submit
                } else {
                    ButtonVariant::Outline
                })
                .control_size(ControlSize::Small)
                .disabled(running)
                .on_press(move |s: &mut AppState| {
                    if !s.net_stats.running {
                        s.active_preset = None;
                        s.net_bitrate_mbps = mbps;
                        s.net_bitrate_edit = TextEdit::new(mbps.to_string());
                    }
                })
                .build(k),
        );
    }
    let mut net_rows = vec![
        setting_row(
            k,
            t,
            "Débit cible",
            Some("Auto ajuste la bande passante selon le ratio pixels/s"),
            row()
                .min_w(0.0)
                .shrink()
                .flex_wrap()
                .center_y()
                .gap(8.0)
                .child(
                    Button::new("Auto")
                        .variant(if net_is_auto_bw {
                            ButtonVariant::Submit
                        } else {
                            ButtonVariant::Outline
                        })
                        .control_size(ControlSize::Small)
                        .disabled(running)
                        .on_press(|s: &mut AppState| {
                            if !s.net_stats.running {
                                s.active_preset = None;
                                s.net_bitrate_edit = TextEdit::new("");
                            }
                        })
                        .build(k)
                        .key("net_bitrate_auto"),
                )
                .child(bitrate_pills)
                .child(
                    row()
                        .center_y()
                        .gap(4.0)
                        .child(
                            TextInput::new(&s.net_bitrate_edit)
                                .placeholder(format!("auto ({net_auto_mbps})"))
                                .width(Some(76.0))
                                .disabled(running)
                                .on_edit(|s: &mut AppState| &mut s.net_bitrate_edit)
                                .build(k)
                                .key("net_bitrate_input"),
                        )
                        .child(text("Mbps").font(k.ty.small).color(t.text_muted)),
                ),
        ),
        col()
            .w_full()
            .px(14.0)
            .py(10.0)
            .gap(6.0)
            .child(
                Progress::new(Some(headroom_ratio))
                    .label(format!(
                        "Marge bande passante (min. recommandé : {net_min_cur_mbps} Mbps)"
                    ))
                    .show_value()
                    .build(k),
            )
            .children(net_fps_under_bw.then(|| {
                text(format!(
                    "Débit insuffisant pour {net_w}×{net_h} @ {net_cur_fps} Hz — passez en Auto ou augmentez les Mbps."
                ))
                .font(k.ty.small)
                .color(t.danger)
                .wrap()
            })),
        row()
            .key("net_fec")
            .w_full()
            .min_w(0.0)
            .px(14.0)
            .py(10.0)
            .center_y()
            .justify_between()
            .flex_wrap()
            .gap(12.0)
            .child(
                col()
                    .min_w(0.0)
                    .shrink()
                    .grow(1.0)
                    .gap(2.0)
                    .child(
                        text("Parité FEC Cauchy GF(2⁸)")
                            .font(row_title(k))
                            .color(t.text_primary),
                    )
                    .child(
                        text("Shards de redondance récupérant les paquets perdus sans retransmission")
                            .font(k.ty.small)
                            .color(t.text_muted)
                            .wrap(),
                    ),
            )
            .child(
                row()
                    .center_y()
                    .gap(8.0)
                    .child(
                        Button::new("−")
                            .variant(ButtonVariant::Outline)
                            .control_size(ControlSize::Small)
                            .disabled(running || s.net_fec_shards == 0)
                            .on_press(|s: &mut AppState| {
                                s.net_fec_shards = s.net_fec_shards.saturating_sub(1);
                            })
                            .build(k)
                            .key("dec"),
                    )
                    .child(
                        el().min_w(78.0).center().child(
                            text(if s.net_fec_shards == 0 {
                                "Désactivé".to_owned()
                            } else {
                                format!("{} shard(s)", s.net_fec_shards)
                            })
                            .font(mono_tnum(k))
                            .color(t.text_primary),
                        ),
                    )
                    .child(
                        Button::new("+")
                            .variant(ButtonVariant::Outline)
                            .control_size(ControlSize::Small)
                            .disabled(running || s.net_fec_shards >= 4)
                            .on_press(|s: &mut AppState| {
                                s.net_fec_shards = (s.net_fec_shards + 1).min(4);
                            })
                            .build(k)
                            .key("inc"),
                    ),
            ),
    ];

    if s.net_role == NetRole::Sender {
        net_rows.push(setting_row(
            k,
            t,
            "Régulation zcmath (FEC & débit)",
            Some("Équilibre adaptatif Brualdi-Lyapunov et arène TX compactée sans pause"),
            Switch::new(s.zcmath_link_ctrl)
                .label("Régulation zcmath")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.zcmath_link_ctrl = !s.zcmath_link_ctrl;
                    }
                })
                .build(k)
                .key("net_sw_zcmath"),
        ));
        if s.net_codec == StreamCodec::Zcvid {
            net_rows.push(setting_row(
                k,
                t,
                "Stabilisation QP Hahn-Weil",
                Some("Certification spectrale U_G anti-pompage sur scènes dynamiques"),
                Switch::new(s.zcmath_rc)
                    .label("Stabilisation QP Hahn-Weil")
                    .hide_label()
                    .disabled(running)
                    .on_toggle(|s: &mut AppState| {
                        if !s.net_stats.running {
                            s.zcmath_rc = !s.zcmath_rc;
                        }
                    })
                    .build(k)
                    .key("net_sw_zcmath_rc"),
            ));
        }
    }

    if host_supports_rio() {
        net_rows.push(setting_row(
            k,
            t,
            "Winsock RIO (Registered I/O)",
            Some("Envoi UDP zéro-syscall sur l'émetteur Windows (IP directe)"),
            Switch::new(s.net_use_rio)
                .label("Winsock RIO")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.net_use_rio = !s.net_use_rio;
                    }
                })
                .build(k)
                .key("net_sw_rio"),
        ));
    }

    net_rows.push(setting_row(
        k,
        t,
        "HUD télémétrie en jeu (F9)",
        Some("Bandeau temps réel FPS · Débit · RTT · E2E dans la fenêtre vidéo"),
        Switch::new(s.hud_enabled)
            .label("HUD en jeu")
            .hide_label()
            .disabled(running)
            .on_toggle(|s: &mut AppState| {
                if !s.net_stats.running {
                    s.hud_enabled = !s.hud_enabled;
                }
            })
            .build(k)
            .key("net_sw_hud"),
    ));

    net_rows.push(setting_row(
        k,
        t,
        "Raccourcis en session",
        Some("F9 HUD · F11 Plein écran · Ctrl+Alt+Shift+M Souris FPS · 1–4 Écran · A Muet · R Resync · Q Quitter"),
        text("Actifs")
            .font(mono_tnum(k))
            .color(t.text_muted),
    ));

    let net_section = grouped_section(
        k,
        t,
        "video_net_card",
        Some("Débit, FEC & Transport"),
        Some(
            text(if net_is_auto_bw {
                format!("Auto · {net_auto_mbps} Mbps")
            } else {
                format!("{net_cur_mbps} Mbps")
            })
            .font(mono_tnum(k))
            .color(t.text_secondary),
        ),
        net_rows,
    );

    let pace_idx = match s.pacing_mode {
        PacingMode::UltraLow => 0,
        PacingMode::Balanced => 1,
        PacingMode::Smooth => 2,
    };
    let mut pace_seg = SegmentedControl::new(&["Ultra-Low", "Équilibré", "Fluide"], Some(pace_idx))
        .label("Cadencement RX")
        .fit();
    if running {
        for i in 0..3 {
            pace_seg = pace_seg.segment_state(i, State::Disabled);
        }
    } else {
        pace_seg = pace_seg.on_pick(|s: &mut AppState, idx, _| {
            if !s.net_stats.running {
                s.pacing_mode = match idx {
                    0 => PacingMode::UltraLow,
                    2 => PacingMode::Smooth,
                    _ => PacingMode::Balanced,
                };
            }
        });
    }

    let mut render_rows = vec![setting_row(
        k,
        t,
        "Cadencement & Gigue",
        Some("Ultra-Low réduit le buffer d'attente, Fluide lisse les micro-saccades Wi-Fi"),
        pace_seg.build(k).key("video_pace_seg"),
    )];

    render_rows.push(setting_row(
        k,
        t,
        "Curseur matériel séparé (ZCCR)",
        Some("Transmet le curseur hors flux vidéo pour une réactivité instantanée"),
        Switch::new(s.hw_cursor)
            .label("Curseur séparé")
            .hide_label()
            .disabled(running)
            .on_toggle(|s: &mut AppState| {
                if !s.net_stats.running {
                    s.hw_cursor = !s.hw_cursor;
                }
            })
            .build(k)
            .key("video_sw_hw_cursor"),
    ));

    if s.net_role == NetRole::Receiver {
        let scale_idx = match s.scale_mode {
            ScaleMode::Fit => 0,
            ScaleMode::Stretch => 1,
            ScaleMode::Fill => 2,
            ScaleMode::Integer => 3,
        };
        let mut scale_seg =
            SegmentedControl::new(&["Ajuster", "Étirer", "Remplir", "Entier ×N"], Some(scale_idx))
                .label("Mise à l'échelle")
                .fit();
        if running {
            for i in 0..4 {
                scale_seg = scale_seg.segment_state(i, State::Disabled);
            }
        } else {
            scale_seg = scale_seg.on_pick(|s: &mut AppState, idx, _| {
                if !s.net_stats.running {
                    s.scale_mode = match idx {
                        1 => ScaleMode::Stretch,
                        2 => ScaleMode::Fill,
                        3 => ScaleMode::Integer,
                        _ => ScaleMode::Fit,
                    };
                }
            });
        }
        render_rows.push(setting_row(
            k,
            t,
            "Mise à l'échelle",
            Some("Ratio d'image dans la fenêtre de lecture"),
            scale_seg.build(k).key("video_scale_seg"),
        ));

        let vsync_idx = match s.vsync_mode {
            VsyncMode::Off => 0,
            VsyncMode::On => 1,
            VsyncMode::Adaptive => 2,
        };
        let mut vsync_seg =
            SegmentedControl::new(&["Off", "V-Sync", "Adaptatif"], Some(vsync_idx))
                .label("Synchronisation verticale")
                .fit();
        if running {
            for i in 0..3 {
                vsync_seg = vsync_seg.segment_state(i, State::Disabled);
            }
        } else {
            vsync_seg = vsync_seg.on_pick(|s: &mut AppState, idx, _| {
                if !s.net_stats.running {
                    s.vsync_mode = match idx {
                        1 => VsyncMode::On,
                        2 => VsyncMode::Adaptive,
                        _ => VsyncMode::Off,
                    };
                }
            });
        }
        render_rows.push(setting_row(
            k,
            t,
            "V-Sync DXGI",
            Some("Off pour zéro latence (Allow Tearing), Adaptatif en cas de baisse de FPS"),
            vsync_seg.build(k).key("video_vsync_seg"),
        ));

        render_rows.push(setting_row(
            k,
            t,
            "Gamme colorimétrique complète (0-255)",
            Some("Active la plage RGB complète BT.709 au lieu de 16-235 limité"),
            Switch::new(s.full_range)
                .label("Gamme complète")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.full_range = !s.full_range;
                    }
                })
                .build(k)
                .key("video_sw_fullrange"),
        ));
    } else {
        render_rows.push(setting_row(
            k,
            t,
            "Adapter résolution de l'hôte",
            Some("Change temporairement l'écran Windows pour correspondre au flux (restauré à l'arrêt)"),
            Switch::new(s.match_display)
                .label("Adapter écran")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.match_display = !s.match_display;
                    }
                })
                .build(k)
                .key("video_sw_match_disp"),
        ));
        render_rows.push(setting_row(
            k,
            t,
            "Écran virtuel IDD (si présent)",
            Some("Se rattache automatiquement à un pilote d'affichage virtuel Windows installé"),
            Switch::new(s.virtual_display)
                .label("Écran virtuel")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.virtual_display = !s.virtual_display;
                    }
                })
                .build(k)
                .key("video_sw_virt_disp"),
        ));
    }

    let render_section = grouped_section(
        k,
        t,
        "video_render_card",
        Some("Affichage, Latence & Rendu"),
        None,
        render_rows,
    );

    let mut page = col()
        .key("video_view")
        .w_full()
        .min_w(0.0)
        .gap(20.0)
        .child(codec_section)
        .child(res_section)
        .child(net_section)
        .child(render_section);

    if s.net_connect_mode == NetConnectMode::ZpSync {
        let zp_section = grouped_section(
            k,
            t,
            "video_zpsync_group",
            Some("ZPSync NAT Traversal"),
            None,
            vec![
                setting_row(
                    k,
                    t,
                    "Pair & ports manuels",
                    Some("Laissez vide ou 0 pour résolution automatique via DHT"),
                    row()
                        .min_w(0.0)
                        .shrink()
                        .flex_wrap()
                        .center_y()
                        .gap(8.0)
                        .child(
                            TextInput::new(&s.zp_peer_ip_edit)
                                .placeholder("IP (auto DHT)")
                                .width(Some(132.0))
                                .disabled(running)
                                .on_edit(|s: &mut AppState| &mut s.zp_peer_ip_edit)
                                .build(k)
                                .key("zp_peer_ip_input"),
                        )
                        .child(
                            TextInput::new(&s.zp_peer_port_edit)
                                .placeholder("Port pair")
                                .width(Some(72.0))
                                .disabled(running)
                                .on_edit(|s: &mut AppState| &mut s.zp_peer_port_edit)
                                .build(k)
                                .key("zp_peer_port_input"),
                        )
                        .child(
                            TextInput::new(&s.zp_local_port_edit)
                                .placeholder("Port local")
                                .width(Some(72.0))
                                .disabled(running)
                                .on_edit(|s: &mut AppState| &mut s.zp_local_port_edit)
                                .build(k)
                                .key("zp_local_port_input"),
                        ),
                ),
                setting_row(
                    k,
                    t,
                    "Sentinelle de reprise",
                    Some("Surveille et relance le trou UDP si le NAT réalloue le port"),
                    Switch::new(s.zp_sentinel)
                        .label("Sentinelle de reprise")
                        .hide_label()
                        .disabled(running)
                        .on_toggle(|s: &mut AppState| {
                            if !s.net_stats.running {
                                s.zp_sentinel = !s.zp_sentinel;
                            }
                        })
                        .build(k)
                        .key("zp_sw_sentinel"),
                ),
                setting_row(
                    k,
                    t,
                    "Mode Birthday (NAT symétrique)",
                    Some("Salve multi-ports parallèles pour routeurs stricts"),
                    Switch::new(s.zp_birthday)
                        .label("Mode Birthday")
                        .hide_label()
                        .disabled(running)
                        .on_toggle(|s: &mut AppState| {
                            if !s.net_stats.running {
                                s.zp_birthday = !s.zp_birthday;
                            }
                        })
                        .build(k)
                        .key("zp_sw_birthday"),
                ),
            ],
        );
        page = page.child(zp_section);
    }

    page
}

fn codec_row(
    s: &AppState,
    k: &Kit,
    t: &UiTheme,
    codec: StreamCodec,
    title: &str,
    desc: &str,
) -> El {
    let selected = s.net_codec == codec;
    let supported = s.is_codec_supported(codec);
    let running = s.net_stats.running;

    let radio = el()
        .size(16.0, 16.0)
        .radius(8.0)
        .border(
            1.5,
            if selected {
                t.accent
            } else {
                t.border
            },
        )
        .center()
        .children(selected.then(|| el().size(8.0, 8.0).radius(4.0).fill(t.accent)));

    let mut r = row()
        .key(match codec {
            StreamCodec::Zcvid => "codec_zcvid",
            StreamCodec::Nvenc => "codec_nvenc",
            StreamCodec::H264 => "codec_h264",
            StreamCodec::Hevc => "codec_hevc",
            StreamCodec::Pyrowave => "codec_pyrowave",
        })
        .role("radio")
        .label(title)
        .focusable(supported && !running)
        .focus_selected(selected)
        .disabled(!supported || running)
        .focus_ring(2.0, 1.0, t.accent.alpha(0.75))
        .w_full()
        .min_w(0.0)
        .px(14.0)
        .py(11.0)
        .center_y()
        .justify_between()
        .gap(12.0)
        .fill(if selected {
            t.accent_soft
        } else {
            Color::TRANSPARENT
        })
        .hover(t.surface_hover)
        .child(
            col()
                .min_w(0.0)
                .shrink()
                .grow(1.0)
                .gap(2.0)
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text(title.to_owned())
                                .font(row_title(k))
                                .color(if supported {
                                    t.text_primary
                                } else {
                                    t.text_muted
                                }),
                        )
                        .children((!supported).then(|| {
                            text("(indisponible sur cet hôte)")
                                .font(k.ty.small)
                                .color(t.text_muted)
                        })),
                )
                .child(text(desc.to_owned()).font(k.ty.small).color(t.text_muted).wrap()),
        )
        .child(radio);

    if supported && !running {
        r = r.on_press(move |s: &mut AppState| s.net_codec = codec);
    }
    r
}
