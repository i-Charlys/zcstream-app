use rune::{El, TextEdit, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, Kit, SegmentedControl, State, TextInput,
};

use crate::icons;
use crate::profiles::{DiscoveredHost, SavedHost, format_invite_link, generate_invite_code};
use crate::state::{AppState, NetConnectMode, NetRole, StreamPreset};
use crate::theme::{UiTheme, flat_dot, grouped_section, mono_tnum, row_title, setting_row};

pub fn view(s: &AppState, k: &Kit, t: &UiTheme) -> El {
    let running = s.net_stats.running;
    let mode_idx = match s.net_connect_mode {
        NetConnectMode::DirectUdp => 0,
        NetConnectMode::ZpSync => 1,
    };

    let mut mode_seg = SegmentedControl::new(&["Direct UDP", "ZPSync"], Some(mode_idx))
        .label("Mode de transport")
        .width(None);
    if running {
        mode_seg = mode_seg
            .segment_state(0, State::Disabled)
            .segment_state(1, State::Disabled);
    } else {
        mode_seg = mode_seg.on_pick(|s: &mut AppState, idx, _| {
            if !s.net_stats.running {
                s.net_connect_mode = if idx == 0 {
                    NetConnectMode::DirectUdp
                } else {
                    NetConnectMode::ZpSync
                };
            }
        });
    }

    // 1. TRANSPORT & DESTINATION (flat grouped settings container)
    let mut transport_rows = vec![setting_row(
        k,
        t,
        "Mode de transport",
        Some("Direct UDP sur LAN, ou traversée NAT automatique ZPSync P2P"),
        el().w_full()
            .max_w(210.0)
            .min_w(0.0)
            .shrink()
            .child(mode_seg.build(k).key("net_mode_seg")),
    )];

    if s.net_connect_mode == NetConnectMode::DirectUdp {
        if s.net_role == NetRole::Sender {
            let is_standby = s.effective_net_host() == "auto";
            transport_rows.push(setting_row(
                k,
                t,
                "Destination ou veille",
                Some("« auto » met l'hôte en veille 0% GPU jusqu'à connexion client, ou indiquez une IP"),
                row()
                    .min_w(0.0)
                    .shrink()
                    .flex_wrap()
                    .center_y()
                    .gap(8.0)
                    .child(
                        TextInput::new(&s.net_host_edit)
                            .placeholder("auto")
                            .width(Some(138.0))
                            .disabled(running)
                            .on_edit(|s: &mut AppState| &mut s.net_host_edit)
                            .build(k)
                            .key("net_host_input"),
                    )
                    .child(text(":").font(mono_tnum(k)).color(t.text_muted))
                    .child(
                        TextInput::new(&s.net_port_edit)
                            .placeholder("9900")
                            .width(Some(72.0))
                            .disabled(running)
                            .on_edit(|s: &mut AppState| &mut s.net_port_edit)
                            .build(k)
                            .key("net_port_input"),
                    )
                    .child(
                        Button::new("Veille")
                            .variant(if is_standby {
                                ButtonVariant::Submit
                            } else {
                                ButtonVariant::Outline
                            })
                            .control_size(ControlSize::Small)
                            .disabled(running || is_standby)
                            .on_press(|s: &mut AppState| {
                                if !s.net_stats.running {
                                    s.net_host_edit = TextEdit::new("auto");
                                }
                            })
                            .build(k)
                            .key("btn_host_auto"),
                    ),
            ));
        } else {
            transport_rows.push(setting_row(
                k,
                t,
                "Hôte cible & port UDP",
                Some("Adresse IP de l'hôte en veille (attache automatique) et port du flux"),
                row()
                    .min_w(0.0)
                    .shrink()
                    .flex_wrap()
                    .center_y()
                    .gap(8.0)
                    .child(
                        TextInput::new(&s.net_host_edit)
                            .placeholder("127.0.0.1")
                            .width(Some(148.0))
                            .disabled(running)
                            .on_edit(|s: &mut AppState| &mut s.net_host_edit)
                            .build(k)
                            .key("net_host_input"),
                    )
                    .child(text(":").font(mono_tnum(k)).color(t.text_muted))
                    .child(
                        TextInput::new(&s.net_port_edit)
                            .placeholder("9900")
                            .width(Some(72.0))
                            .disabled(running)
                            .on_edit(|s: &mut AppState| &mut s.net_port_edit)
                            .build(k)
                            .key("net_port_input"),
                    ),
            ));
        }
    } else {
        let has_uri = s.zp_secret_edit.text.trim().starts_with("zcstream://");
        transport_rows.push(setting_row(
            k,
            t,
            "Code secret ou lien zcstream://",
            Some("Collez un lien zcstream://join?... ou partagez un code (chiffrement E2E X25519 + ChaCha20)"),
            row()
                .min_w(0.0)
                .shrink()
                .flex_wrap()
                .center_y()
                .gap(6.0)
                .child(
                    TextInput::new(&s.zp_secret_edit)
                        .placeholder("zc-XXXX-XXXX ou zcstream://join?...")
                        .width(Some(180.0))
                        .disabled(running)
                        .on_edit(|s: &mut AppState| &mut s.zp_secret_edit)
                        .build(k)
                        .key("zp_secret_input"),
                )
                .children(has_uri.then(|| {
                    Button::new("Importer")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Regular)
                        .disabled(running)
                        .on_press(|s: &mut AppState| {
                            let raw = s.zp_secret_edit.text.clone();
                            let _ = s.apply_invite_input(&raw);
                        })
                        .build(k)
                        .key("btn_zp_import")
                }))
                .child(
                    Button::new("Générer")
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Regular)
                        .disabled(running)
                        .on_press(|s: &mut AppState| {
                            if !s.net_stats.running {
                                s.zp_secret_edit = TextEdit::new(generate_invite_code());
                                s.copy_feedback = None;
                            }
                        })
                        .build(k)
                        .key("btn_zp_gen"),
                )
                .child(
                    Button::new(if s.copy_feedback.is_some() {
                        "Lien copié"
                    } else {
                        "Copier lien"
                    })
                    .variant(ButtonVariant::Outline)
                    .control_size(ControlSize::Regular)
                    .on_press_tx(|s: &mut AppState, tx: &mut rune::Tx| {
                        let code = s.zp_secret_edit.text.trim().to_owned();
                        if !code.is_empty() {
                            let (w, h) = s.effective_net_dims();
                            let fps = s.effective_net_fps();
                            let link = format_invite_link(&code, s.net_codec.as_arg(), w, h, fps);
                            tx.copy(&link);
                            s.copy_feedback = Some(format!("Lien copié : {link}"));
                        }
                    })
                    .build(k)
                    .key("btn_zp_copy"),
                )
                .child(
                    Button::new(if s.zp_probing { "Test..." } else { "Tester NAT" })
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Regular)
                        .disabled(s.zp_probing || running)
                        .on_press(|s: &mut AppState| {
                            s.copy_feedback = None;
                            s.zp_probing = true;
                            let lp: u16 = s.zp_local_port_edit.text.trim().parse().unwrap_or(0);
                            crate::net_udp::probe_zpsync_network(
                                lp,
                                s.tx.clone(),
                                s.waker.clone(),
                            );
                        })
                        .build(k)
                        .key("btn_zp_probe"),
                ),
        ));

        if s.copy_feedback.is_some() || s.zp_probe_info.is_some() {
            let feedback_msg = s
                .copy_feedback
                .as_deref()
                .or(s.zp_probe_info.as_deref())
                .unwrap_or_default();
            let feedback_color = if s.copy_feedback.is_some() {
                t.ok
            } else {
                t.text_secondary
            };
            transport_rows.push(
                row()
                    .w_full()
                    .min_w(0.0)
                    .px(14.0)
                    .py(8.0)
                    .center_y()
                    .gap(8.0)
                    .child(flat_dot(feedback_color, true))
                    .child(text(feedback_msg.to_owned()).font(k.ty.small).color(feedback_color).wrap()),
            );
        }
    }

    let transport_section = grouped_section(
        k,
        t,
        "connect_transport_section",
        Some("Connexion"),
        None,
        transport_rows,
    );

    // 2. PRESETS BAR (wrapping hairline grid so narrow viewports stack without clipping)
    let presets_bar = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(1.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(t.divider)
        .border(1.0, t.border)
        .child(preset_segment(
            s,
            k,
            t,
            "preset_fps",
            StreamPreset::FpsCompetitive,
            "FPS Compétitif",
            "1080p · 240 Hz · Auto",
        ))
        .child(preset_segment(
            s,
            k,
            t,
            "preset_1440p",
            StreamPreset::Balanced1440p,
            "Équilibré 1440p",
            "1440p · 120 Hz · Auto",
        ))
        .child(preset_segment(
            s,
            k,
            t,
            "preset_4k",
            StreamPreset::Studio4k,
            "Studio 4K",
            "2160p · 60 Hz · 80 Mbps",
        ))
        .child(preset_segment(
            s,
            k,
            t,
            "preset_wan",
            StreamPreset::WanLowBw,
            "WAN Bas Débit",
            "720p · 60 Hz · ZPSync",
        ));

    let presets_section = col()
        .key("connect_presets_section")
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(
            el().px(4.0).child(
                text("Profils rapides")
                    .font(crate::theme::section_label(k))
                    .color(t.text_muted),
            ),
        )
        .child(presets_bar);

    // 3. DISCOVERED LAN + SAVED HOSTS (clean hairline table rows)
    let mut host_rows: Vec<El> = Vec::new();
    for (idx, dh) in s.lan_hosts.iter().enumerate() {
        host_rows.push(lan_host_row(k, t, dh, idx, running));
    }
    for (idx, sh) in s.saved_hosts.iter().enumerate() {
        host_rows.push(saved_host_row(k, t, sh, idx, running));
    }
    if host_rows.is_empty() {
        host_rows.push(
            row()
                .w_full()
                .min_w(0.0)
                .px(14.0)
                .py(18.0)
                .center_y()
                .gap(8.0)
                .child(flat_dot(t.text_muted, false))
                .child(
                    text("Aucun poste détecté sur le réseau local. Lancez « Scanner le LAN » ou enregistrez la configuration actuelle.")
                        .font(k.ty.small)
                        .color(t.text_muted)
                        .wrap(),
                ),
        );
    }

    let hosts_trailing = row()
        .min_w(0.0)
        .shrink()
        .flex_wrap()
        .center_y()
        .gap(8.0)
        .child(
            Button::new(if s.lan_scanning {
                "Scan..."
            } else {
                "Scanner le LAN"
            })
            .icon(&icons::RADAR)
            .variant(ButtonVariant::Outline)
            .control_size(ControlSize::Small)
            .disabled(s.lan_scanning || running)
            .on_press(|s: &mut AppState| {
                s.lan_scanning = true;
                let ctrl_port = s.effective_net_port().saturating_add(1);
                crate::net_udp::scan_lan_hosts(ctrl_port, s.tx.clone(), s.waker.clone());
            })
            .build(k)
            .key("btn_lan_scan"),
        )
        .child(
            TextInput::new(&s.save_host_name_edit)
                .placeholder("Nom du favori")
                .width(Some(124.0))
                .on_edit(|s: &mut AppState| &mut s.save_host_name_edit)
                .build(k)
                .key("save_host_input"),
        )
        .child(
            Button::new("Enregistrer")
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut AppState| s.save_current_host())
                .build(k)
                .key("btn_save_host"),
        );

    let hosts_section = grouped_section(
        k,
        t,
        "net_quick_panel",
        Some("Ordinateurs"),
        Some(hosts_trailing),
        host_rows,
    );

    col()
        .key("connect_view")
        .w_full()
        .min_w(0.0)
        .gap(20.0)
        .child(transport_section)
        .child(presets_section)
        .child(hosts_section)
}

fn preset_segment(
    s: &AppState,
    k: &Kit,
    t: &UiTheme,
    key: &'static str,
    preset: StreamPreset,
    title: &str,
    spec: &str,
) -> El {
    let active = s.active_preset == Some(preset);
    let running = s.net_stats.running;
    let mut cell = col()
        .key(key)
        .role("button")
        .label(title)
        .focusable(!running)
        .disabled(running)
        .focus_ring(2.0, 1.0, t.accent.alpha(0.75))
        .grow(1.0)
        .shrink()
        .min_w(140.0)
        .px(12.0)
        .py(10.0)
        .gap(2.0)
        .fill(if active {
            t.accent_soft
        } else {
            t.surface
        })
        .hover(t.surface_hover)
        .child(
            text(title.to_owned())
                .font(row_title(k))
                .color(if active { t.accent } else { t.text_primary })
                .truncate(),
        )
        .child(
            text(spec.to_owned())
                .font(mono_tnum(k))
                .color(t.text_muted)
                .truncate(),
        );

    if !running {
        cell = cell.on_press(move |s: &mut AppState| s.apply_preset(preset));
    }
    cell
}

fn lan_host_row(k: &Kit, t: &UiTheme, dh: &DiscoveredHost, idx: usize, running: bool) -> El {
    let dh_load = dh.clone();
    let dh_conn = dh.clone();
    row()
        .key(format!("lan_host_{idx}"))
        .w_full()
        .min_w(0.0)
        .px(14.0)
        .py(10.0)
        .center_y()
        .justify_between()
        .flex_wrap()
        .gap(12.0)
        .child(
            row()
                .min_w(140.0)
                .shrink()
                .grow(1.0)
                .center_y()
                .gap(10.0)
                .child(flat_dot(t.ok, true))
                .child(
                    col()
                        .min_w(0.0)
                        .shrink()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text(dh.name.clone())
                                .font(row_title(k))
                                .color(t.text_primary)
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "LAN · {}:{} · {} · {} {}×{} @ {} Hz",
                                dh.ip,
                                dh.port,
                                dh.os_arch,
                                dh.codec.to_uppercase(),
                                dh.width,
                                dh.height,
                                dh.fps
                            ))
                            .font(mono_tnum(k))
                            .color(t.text_muted)
                            .truncate(),
                        ),
                ),
        )
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(
                    Button::new("Charger")
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Small)
                        .disabled(running)
                        .on_press(move |s: &mut AppState| s.apply_discovered_host(&dh_load))
                        .build(k),
                )
                .child(
                    Button::new("Connecter")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .disabled(running)
                        .on_press(move |s: &mut AppState| s.connect_to_lan_host_now(&dh_conn))
                        .build(k)
                        .key(format!("lan_conn_{idx}")),
                ),
        )
}

fn saved_host_row(k: &Kit, t: &UiTheme, sh: &SavedHost, idx: usize, running: bool) -> El {
    let sh_load = sh.clone();
    let sh_conn = sh.clone();
    let endpoint = if sh.use_zpsync {
        format!("ZPSync · {}", sh.zp_secret)
    } else {
        format!("UDP · {}:{}", sh.host, sh.port)
    };
    row()
        .key(format!("saved_host_{idx}"))
        .w_full()
        .min_w(0.0)
        .px(14.0)
        .py(10.0)
        .center_y()
        .justify_between()
        .flex_wrap()
        .gap(12.0)
        .child(
            row()
                .min_w(140.0)
                .shrink()
                .grow(1.0)
                .center_y()
                .gap(10.0)
                .child(flat_dot(t.text_muted, false))
                .child(
                    col()
                        .min_w(0.0)
                        .shrink()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text(sh.name.clone())
                                .font(row_title(k))
                                .color(t.text_primary)
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "{endpoint} · {} {}×{} @ {} Hz",
                                sh.codec.to_uppercase(),
                                sh.width,
                                sh.height,
                                sh.fps
                            ))
                            .font(mono_tnum(k))
                            .color(t.text_muted)
                            .truncate(),
                        ),
                ),
        )
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(
                    Button::new("Charger")
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Small)
                        .disabled(running)
                        .on_press(move |s: &mut AppState| s.apply_saved_host(&sh_load))
                        .build(k),
                )
                .child(
                    Button::new("Connecter")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .disabled(running)
                        .on_press(move |s: &mut AppState| s.connect_to_saved_host_now(&sh_conn))
                        .build(k)
                        .key(format!("saved_conn_{idx}")),
                )
                .child(
                    Button::new("×")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut AppState| s.remove_saved_host(idx))
                        .build(k)
                        .key(format!("del_host_{idx}")),
                ),
        )
}
